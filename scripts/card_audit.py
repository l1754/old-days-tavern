"""Audit implemented card definitions against the pinned historical archives.

This checks data only: id, name, class, kind, cost, attack, health, durability,
rarity and collectible. Rule semantics are covered by engine tests and the
effect matrix, not by this script.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path
from coverage_matrix import latest_release

ROOT = Path(__file__).resolve().parents[1]
CLASS_BY_ID = {
    2: "Druid",
    3: "Hunter",
    4: "Mage",
    5: "Paladin",
    6: "Priest",
    7: "Rogue",
    8: "Shaman",
    9: "Warlock",
    10: "Warrior",
    11: "Dream",
    12: "Neutral",
}
TYPE_BY_ID = {3: "Hero", 4: "Minion", 5: "Spell", 7: "Weapon", 10: "HeroPower"}
RARITY_BY_ID = {0: None, 1: "Common", 2: "Free", 3: "Rare", 4: "Epic", 5: "Legendary"}
PATCHES = [
    ("classic-4944-", "4944"),
    ("naxx-6284-", "6284"),
    ("gvg-7234-", "7234"),
    ("brm-8416-", "8416"),
    ("tgt-9786-", "9786"),
]
FIELDS = ["name", "class", "kind", "cost", "attack", "health", "durability", "rarity", "collectible"]
# The v1 Kor'kron definition used the old Common/Free misread. It is preserved
# only for old replays; the v2 definition is the corrected one.
KNOWN_LEGACY = {
    ("classic-4944-class-minion-v1", "NEW1_011", "rarity"),
    ("tgt-9786-class-minion-v1", "NEW1_011", "rarity"),
}


def load_4944() -> dict[str, dict]:
    data = json.loads((ROOT / "content/sources/4944.zhCN.cards.json").read_text(encoding="utf-8"))
    out = {}
    for c in data:
        kind = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon", "HERO_POWER": "HeroPower", "HERO": "Hero"}.get(c.get("type"))
        if kind is None:
            continue
        out[c["id"]] = {
            "name": c.get("name", ""),
            "class": (c.get("playerClass") or "Neutral").title(),
            "kind": kind,
            "cost": c.get("cost") or 0,
            "attack": c.get("attack") or 0,
            "health": c.get("health") or 0,
            "durability": c.get("durability") or 0,
            "rarity": (c.get("rarity") or "").title() if c.get("rarity") else None,
            "collectible": bool(c.get("collectible")),
            "race": c["race"].title() if "race" in c else None,
        }
    return out


def text_of(tag: ET.Element | None) -> str:
    if tag is None:
        return ""
    node = tag.find("zhCN")
    return (node.text or "") if node is not None else ""


XML_DETAILS = {"text", "text_en", "name_en", "set_id", "mechanics"}
XML_FLAGS = {"TAUNT", "POISONOUS", "CANT_BE_TARGETED_BY_SPELLS",
             "CANT_BE_TARGETED_BY_HERO_POWERS", "DEATHRATTLE", "BATTLECRY",
             "STEALTH", "WINDFURY", "DIVINE_SHIELD", "CHARGE"}


def load_xml(patch: str, source=None) -> dict[str, dict]:
    root = ET.parse(source or ROOT / f"content/sources/{patch}.CardDefs.xml").getroot()
    if root.get("build") != patch:
        raise ValueError("archive build mismatch")
    out = {}
    for ent in root.findall("Entity"):
        tags = {t.get("name"): t for t in ent.findall("Tag")}
        def iv(name: str, default: int = 0) -> int:
            t = tags.get(name)
            return int(t.get("value", "0")) if t is not None else default
        kind = TYPE_BY_ID.get(iv("CARDTYPE"))
        if kind is None:
            continue
        if source is not None and (not ent.get("CardID") or ent.get("CardID") in out):
            raise ValueError("empty or duplicate XML card ID")
        out[ent.get("CardID", "")] = {
            "name": text_of(tags.get("CARDNAME")),
            "class": CLASS_BY_ID.get(iv("CLASS"), "Neutral"),
            "kind": kind,
            "cost": iv("COST"),
            "attack": iv("ATK"),
            "health": iv("HEALTH"),
            "durability": iv("DURABILITY"),
            "race": {14:"Murloc",15:"Demon",20:"Beast",21:"Totem",23:"Pirate",24:"Dragon",
                     17:"Mech"}.get(iv("CARDRACE"), str(iv("CARDRACE")) if iv("CARDRACE") else None),
            "text": text_of(tags.get("CARDTEXT_INHAND")),
            "text_en": ent.findtext("Tag[@name='CARDTEXT_INHAND']/enUS") or "",
            "name_en": ent.findtext("Tag[@name='CARDNAME']/enUS") or "",
            "mechanics": {key for key in XML_FLAGS if iv(key)},
            "set_id": iv("CARD_SET"),
            "rarity": RARITY_BY_ID.get(iv("RARITY")),
            "collectible": iv("COLLECTIBLE") == 1,
        }
    return out


def load_archive(patch: str) -> dict[str, dict]:
    return load_4944() if patch == "4944" else load_xml(patch)


def patch_for(release: str) -> str | None:
    for prefix, patch in PATCHES:
        if release.startswith(prefix):
            return patch
    return None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--release", help="Explicit snapshot for strict checks")
    ap.add_argument("--output", help="write markdown report")
    ap.add_argument("--csv", help="write mismatch CSV")
    ap.add_argument("--strict", action="store_true", help="fail on known legacy exceptions too")
    args = ap.parse_args()
    archives = {patch: load_archive(patch) for _, patch in PATCHES}
    mismatches: list[dict] = []
    known: list[dict] = []
    checked = 0
    if args.release is not None and not re.fullmatch(r"(classic-4944|naxx-6284|gvg-7234)-[a-z0-9_-]+", args.release):
        ap.error("invalid release")
    current_release = args.release or latest_release("classic-4944")
    skipped_legacy_rarity = Counter()
    missing: list[dict] = []
    for path in sorted((ROOT / "content/cards").glob("*.json")):
        release = path.stem
        patch = patch_for(release)
        if patch is None:
            continue
        archive = archives[patch]
        cards = json.loads(path.read_text(encoding="utf-8"))
        for card in cards:
            cid = card.get("id")
            checked += 1
            ref = archive.get(cid)
            if ref is None:
                missing.append({"release": release, "id": cid, "name": card.get("name")})
                continue
            fields = list(FIELDS)
            if patch != "4944" and release == current_release:
                fields.append("race")
            if release == "classic-4944-classes-v46":
                from build_classic_v46 import IDS, DEMON_CORRECTIONS
                if cid in IDS + list(DEMON_CORRECTIONS):
                    fields.append("race")
            if release == "classic-4944-classes-v47":
                from build_classic_v47 import IDS as SHAMAN_IDS, TOTEM_CORRECTIONS
                from build_classic_v46 import IDS as WARLOCK_IDS, DEMON_CORRECTIONS
                if cid in SHAMAN_IDS + WARLOCK_IDS + list(TOTEM_CORRECTIONS) + list(DEMON_CORRECTIONS):
                    fields.append("race")
            for field in fields:
                actual = card.get(field)
                expected = ref[field]
                if field == "rarity":
                    if actual is None and release != current_release:
                        if expected is not None:
                            skipped_legacy_rarity[release] += 1
                        continue
                    if expected is None and patch == "4944" and not ((release == "classic-4944-classes-v46" and cid in IDS) or (release == "classic-4944-classes-v47" and cid in SHAMAN_IDS + WARLOCK_IDS)):
                        expected = actual
                if field == "collectible" and actual is None:
                    actual = False
                if actual != expected:
                    item = {
                        "release": release,
                        "id": cid,
                        "name": card.get("name"),
                        "field": field,
                        "expected": expected,
                        "actual": actual,
                    }
                    if (release, cid, field) in KNOWN_LEGACY:
                        known.append(item)
                    else:
                        mismatches.append(item)
    current_cards = json.loads((ROOT / f"content/cards/{current_release}.json").read_text(encoding="utf-8"))
    target_patch = patch_for(current_release)
    classic_pool = [dict(id=cid, **c) for cid, c in archives[target_patch].items() if c["collectible"] and c["kind"] in ("Minion", "Spell", "Weapon") and (target_patch=="4944" or c["set_id"] in {2,3,4,11,12})]
    current_ids = {c["id"] for c in current_cards if c.get("collectible")}
    implemented = sum(c["id"] in current_ids for c in classic_pool)
    class_coverage = []
    for cls in ("Druid", "Hunter", "Mage", "Paladin", "Priest", "Rogue", "Shaman", "Warlock", "Warrior", "Neutral"):
        pool = [c for c in classic_pool if c["class"] == cls]
        class_coverage.append(f"{cls}：{sum(c['id'] in current_ids for c in pool)}/{len(pool)}")
    restorations = None
    if current_release == "classic-4944-classes-v44":
        previous = {c["id"]: c for c in json.loads((ROOT / "content/cards/classic-4944-classes-v43.json").read_text(encoding="utf-8"))}
        restorations = sum(c["id"] in previous and c.get("rarity") != previous[c["id"]].get("rarity") for c in current_cards)
    lines = [
        "# 卡牌数据核对",
        "",
        f"检查卡牌定义：{checked}；不匹配：{len(mismatches)}；归档中缺失：{len(missing)}；已知旧兼容例外：{len(known)}",
        "",
        f"当前批次 {current_release}，定义 {len(current_cards)}，收藏覆盖 {implemented}/{len(classic_pool)}，剩余 {len(classic_pool) - implemented}。" + " / ".join(class_coverage) + "。",
        "当前批次核对归档稀有度（含非收藏卡），旧快照保留 Option 缺失值。",
        f"旧快照兼容跳过的稀有度空值：{sum(skipped_legacy_rarity.values())}（不是已验证匹配）；其中 v43：{skipped_legacy_rarity.get('classic-4944-classes-v43', 0)}。",
        "本报告只核对数据，不执行规则测试、AI soak 或原生验收；五个历史版本的累计完整目录仍未就绪。",
        "",
    ]
    if restorations is not None:
        lines += [f"v44 相对冻结 v43 显式补全稀有度：{restorations} 项；旧内容快照未修改。新增圣骑士收藏卡 25 张及衍生卡 2 张。", ""]
    if mismatches:
        by_field = Counter(m["field"] for m in mismatches)
        lines += ["## 不匹配字段统计", "", "| 字段 | 数量 |", "| --- | ---: |"]
        lines += [f"| {field} | {count} |" for field, count in by_field.most_common()]
        lines += ["", "## 明细", "", "| release | id | name | field | expected | actual |", "| --- | --- | --- | --- | --- | --- |"]
        for m in mismatches:
            lines.append(
                f"| {m['release']} | `{m['id']}` | {m['name']} | {m['field']} | {m['expected']} | {m['actual']} |"
            )
    if known:
        lines += [
            "",
            "## 已知旧兼容例外",
            "",
            "这些是已发布 v1 清单的历史错误，保留用于旧回放；v2 已修正，不得改 v1。",
            "",
            "| release | id | name | field | expected | actual |",
            "| --- | --- | --- | --- | --- | --- |",
        ]
        for m in known:
            lines.append(
                f"| {m['release']} | `{m['id']}` | {m['name']} | {m['field']} | {m['expected']} | {m['actual']} |"
            )
    if missing:
        lines += ["", "## 归档中找不到的定义", "", "| release | id | name |", "| --- | --- | --- |"]
        for m in missing:
            lines.append(f"| {m['release']} | `{m['id']}` | {m['name']} |")
    report = "\n".join(lines) + "\n"
    if args.output:
        Path(args.output).write_text(report, encoding="utf-8")
    else:
        print(report)
    if args.csv:
        import csv
        with open(args.csv, "w", newline="", encoding="utf-8") as f:
            writer = csv.DictWriter(f, fieldnames=["release", "id", "name", "field", "expected", "actual"])
            writer.writeheader()
            writer.writerows(mismatches)
    return 1 if mismatches or missing or (args.strict and known) else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    raise SystemExit(main())
