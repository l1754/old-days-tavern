"""Card pool coverage matrix for the pinned historical archives.

Reads only the checked-in archives and implemented card snapshots. No network.
Usage:
  python scripts/coverage_matrix.py                 # markdown summary
  python scripts/coverage_matrix.py --json          # machine-readable
  python scripts/coverage_matrix.py --release classic-4944-ice-barrier-v1
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import xml.etree.ElementTree as ET
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CLASSES = ["Druid", "Hunter", "Mage", "Paladin", "Priest", "Rogue", "Shaman", "Warlock", "Warrior", "Neutral"]
CLASS_BY_ID = {2: "Druid", 3: "Hunter", 4: "Mage", 5: "Paladin", 6: "Priest", 7: "Rogue", 8: "Shaman", 9: "Warlock", 10: "Warrior", 12: "Neutral"}
SETS = {2: "CORE", 3: "EXPERT1", 4: "REWARD", 11: "PROMO", 12: "NAXX", 13: "GVG", 14: "BRM", 15: "TGT"}
TYPES = {4: "Minion", 5: "Spell", 7: "Weapon"}
VERSIONS = [
    ("4944", "Classic 2014", {2, 3, 4, 11}),
    ("6284", "Naxxramas 2014", {2, 3, 4, 11, 12}),
    ("7234", "Goblins vs Gnomes", {2, 3, 4, 11, 12, 13}),
    ("8416", "Blackrock Mountain", {2, 3, 4, 11, 12, 13, 14}),
    ("9786", "The Grand Tournament", {2, 3, 4, 11, 12, 13, 14, 15}),
]


def load_4944() -> list[dict]:
    data = json.loads((ROOT / "content/sources/4944.enUS.cards.json").read_text(encoding="utf-8"))
    out = []
    for c in data:
        if not c.get("collectible"):
            continue
        typ = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon"}.get(c.get("type"))
        if not typ:
            continue
        out.append({
            "id": c["id"],
            "name": c.get("name", ""),
            "class": (c.get("playerClass") or "Neutral").title(),
            "type": typ,
            "set": c.get("set", ""),
            "cost": c.get("cost"),
            "rarity": c.get("rarity", ""),
            "text": c.get("text", ""),
        })
    return out


def text_of(tag: ET.Element) -> str:
    node = tag.find("enUS")
    return (node.text or "") if node is not None else ""


def load_xml(patch: str) -> list[dict]:
    root = ET.parse(ROOT / f"content/sources/{patch}.CardDefs.xml").getroot()
    out = []
    for ent in root.findall("Entity"):
        tags = {t.get("name"): t for t in ent.findall("Tag")}
        def iv(name: str) -> int:
            t = tags.get(name)
            return int(t.get("value", "0")) if t is not None else 0
        if iv("COLLECTIBLE") != 1:
            continue
        typ = TYPES.get(iv("CARDTYPE"))
        if not typ:
            continue
        out.append({
            "id": ent.get("CardID", ""),
            "name": text_of(tags["CARDNAME"]) if "CARDNAME" in tags else "",
            "class": CLASS_BY_ID.get(iv("CLASS"), "Neutral"),
            "type": typ,
            "set": SETS.get(iv("CARD_SET"), str(iv("CARD_SET"))),
            "cost": iv("COST"),
            "rarity": iv("RARITY"),
            "text": text_of(tags["CARDTEXT_INHAND"]) if "CARDTEXT_INHAND" in tags else "",
        })
    return out


def pool_for(patch: str, sets: set[int]) -> list[dict]:
    if patch == "4944":
        return load_4944()
    return [c for c in load_xml(patch) if c["set"] in {SETS[s] for s in sets if s in SETS}]


def latest_release(prefix: str) -> str:
    best = None
    for p in (ROOT / "content/releases").glob(f"{prefix}-*.json"):
        m = json.loads(p.read_text(encoding="utf-8"))
        key = (int(m["ruleset_id"].rsplit("v", 1)[-1]), len(m["card_ids"]), m["release_id"])
        if best is None or key > best[0]:
            best = (key, m["release_id"])
    if best is None:
        raise SystemExit(f"no release named {prefix}-*")
    return best[1]


def implemented(release: str) -> list[dict]:
    return json.loads((ROOT / f"content/cards/{release}.json").read_text(encoding="utf-8"))


def summarize(patch: str, label: str, sets: set[int], release_prefix: str, explicit: str | None) -> dict:
    pool = pool_for(patch, sets)
    release = explicit or latest_release(release_prefix)
    cards = implemented(release)
    known = {c["id"] for c in cards if c.get("collectible")}
    by_class = {}
    for cls in CLASSES:
        ref = [c for c in pool if c["class"] == cls]
        if not ref:
            continue
        have = [c for c in ref if c["id"] in known]
        missing = [c for c in ref if c["id"] not in known]
        by_class[cls] = {
            "pool": len(ref),
            "implemented": len(have),
            "missing": sorted(missing, key=lambda c: (c["cost"] if c["cost"] is not None else 99, c["id"])),
        }
    return {
        "patch": patch,
        "version": label,
        "release": release,
        "pool": len(pool),
        "implemented": sum(v["implemented"] for v in by_class.values()),
        "classes": by_class,
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--release", help="explicit release id for the printed detail section")
    ap.add_argument("--output", help="write markdown to this UTF-8 file")
    args = ap.parse_args()
    reports = []
    prefix_by_patch = {"4944": "classic-4944", "6284": "naxx-6284", "7234": "gvg-7234", "8416": "brm-8416", "9786": "tgt-9786"}
    if args.release is not None and (
        not re.fullmatch(r"[a-z0-9][a-z0-9_-]*", args.release)
        or not any(args.release.startswith(prefix + "-") for prefix in prefix_by_patch.values())
    ):
        ap.error("unknown release prefix or invalid release id")
    for patch, label, sets in VERSIONS:
        prefix = prefix_by_patch[patch]
        explicit = args.release if args.release and args.release.startswith(prefix) else None
        try:
            reports.append(summarize(patch, label, sets, prefix, explicit))
        except Exception as exc:  # pragma: no cover - diagnostic tool
            reports.append({"patch": patch, "version": label, "error": str(exc)})
    # Keep partial diagnostics, but never silently accept an absent requested row.
    selected = [r for r in reports if not args.release or
                args.release.startswith(prefix_by_patch[r["patch"]] + "-")]
    failed = not selected or any(
        "error" in r or not r.get("pool") or not r.get("classes")
        or (args.release is not None and r.get("release") != args.release)
        for r in selected
    )
    if args.json:
        print(json.dumps(reports, ensure_ascii=False, indent=2))
        return int(failed)
    lines = ["# 卡池覆盖矩阵", "", "本报告仅统计归档与实现定义的覆盖，不执行规则测试、AI soak 或原生验收；覆盖数量不等于实际验收状态。", "五个历史版本的累计完整目录仍未就绪，下表保留各版本当前开发切片，不可视为五版本完整卡池。", "", "| 版本 | 总卡池 | 已实现 | 缺口 | 覆盖率 |", "| --- | ---: | ---: | ---: | ---: |"]
    for r in reports:
        if "error" in r:
            lines.append(f"| {r['version']} | ? | ? | ? | {r['error']} |")
            continue
        pct = 100.0 * r["implemented"] / r["pool"] if r["pool"] else 0.0
        lines.append(f"| {r['version']} ({r['patch']}) | {r['pool']} | {r['implemented']} | {r['pool'] - r['implemented']} | {pct:.1f}% |")
    current = reports[0]
    if "classes" in current:
        definitions = len(implemented(current["release"]))
        lines += ["", f"当前 Classic 定义：{definitions}；收藏覆盖：{current['implemented']}/{current['pool']}；剩余：{current['pool'] - current['implemented']}。"]
        lines += ["", f"## 当前开发切片（{current['release']}）", "", "| 职业 | 卡池 | 已实现 | 缺口 |", "| --- | ---: | ---: | ---: |"]
        for cls, v in current["classes"].items():
            lines.append(f"| {cls} | {v['pool']} | {v['implemented']} | {v['pool'] - v['implemented']} |")
        lines += ["", "上方为 Classic 4944 当前开发切片；下方明细与缺口清单仍针对最新 TGT 切片，不代表 Classic 当前缺口。"]
    detail = reports[-1]
    if "classes" in detail:
        lines += ["", f"## {detail['version']} 明细（{detail['release']}）", "", "| 职业 | 卡池 | 已实现 | 缺口 |", "| --- | ---: | ---: | ---: |"]
        for cls, v in detail["classes"].items():
            lines.append(f"| {cls} | {v['pool']} | {v['implemented']} | {v['pool'] - v['implemented']} |")
        lines += ["", "## 缺口清单", ""]
        for cls, v in detail["classes"].items():
            if not v["missing"]:
                continue
            lines.append(f"### {cls}（{len(v['missing'])}）")
            for c in v["missing"]:
                lines.append(f"- `{c['id']}` {c['name']}（{c['cost']}费 {c['type']}）")
            lines.append("")
    text = "\n".join(lines) + "\n"
    if args.output and not failed:
        Path(args.output).write_text(text, encoding="utf-8")
    else:
        print(text)
    return int(failed)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    raise SystemExit(main())
