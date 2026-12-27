"""Heuristic audit: does the card text imply a feature the CardDef does not carry?

This is not a semantic proof. It flags cards where the archived rules text
mentions a keyword/trigger but the implemented definition has no matching field.
"""
from __future__ import annotations

import argparse
from functools import lru_cache
import json
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path
from coverage_matrix import latest_release

ROOT = Path(__file__).resolve().parents[1]
LATEST = [
    ("classic-4944", latest_release("classic-4944"), "json"),
    ("naxx-6284", "naxx-6284-slice-v1", "xml"),
    ("gvg-7234", "gvg-7234-slice-v1", "xml"),
    ("brm-8416", "brm-8416-slice-v1", "xml"),
    ("tgt-9786", "tgt-9786-ice-barrier-v1", "xml"),
]


def json_texts(patch: str) -> dict[str, str]:
    data = json.loads((ROOT / f"content/sources/{patch}.zhCN.cards.json").read_text(encoding="utf-8"))
    return {c["id"]: c.get("text") or "" for c in data}


def xml_texts(patch: str) -> dict[str, str]:
    root = ET.parse(ROOT / f"content/sources/{patch}.CardDefs.xml").getroot()
    out = {}
    for ent in root.findall("Entity"):
        text = ""
        for tag in ent.findall("Tag"):
            if tag.get("name") == "CARDTEXT_INHAND":
                node = tag.find("zhCN")
                text = (node.text or "") if node is not None else ""
        out[ent.get("CardID", "")] = text
    return out


def texts_for(patch: str, kind: str) -> dict[str, str]:
    return json_texts(patch) if kind == "json" else xml_texts(patch)


def has_any(c: dict, keys: tuple[str, ...]) -> bool:
    return any(c.get(key) for key in keys)


def represented_features(card: dict, by_id: dict) -> tuple[set[str], list[dict]]:
    """Read actual branch/form definitions, not a blanket Choose One exemption."""
    keywords = set(card.get("keywords") or [])
    effects = list(card.get("effects") or [])
    # Explicit form mapping also enforced by game-model and resolved by engine.
    choice_forms = {"EX1_165a": "EX1_165t1", "EX1_165b": "EX1_165t2"}
    for choice in card.get("choices") or []:
        branch_effects = choice.get("effects") or []
        effects.extend(branch_effects)
        for effect in branch_effects:
            if effect.get("op") == "BuffChosenMinionAndTaunt" or (effect.get("op") == "ChooseOneSelfBuff" and effect.get("taunt")):
                keywords.add("Taunt")
            if effect.get("op") == "SummonToken":
                token = by_id.get(effect.get("card"))
                if token is not None:
                    keywords.update(token.get("keywords") or [])
        form = by_id.get(choice_forms.get(choice.get("id")))
        if form is not None:
            keywords.update(form.get("keywords") or [])
    return keywords, effects


@lru_cache(maxsize=1)
def warlock_shapes() -> dict[str, dict]:
    from build_classic_v46 import IDS, archives, new_definition
    source = archives()
    return {cid: new_definition(cid, source) for cid in IDS}


@lru_cache(maxsize=1)
def shaman_shapes() -> dict[str, dict]:
    from build_classic_v47 import build
    cards, _ = build()
    return {card["id"]: card for card in cards}


def audit_card(c: dict, text: str, by_id: dict, release: str) -> list[dict]:
    issues = []
    keywords, effects = represented_features(c, by_id)
    deathrattle = c.get("deathrattle") or []
    end_of_turn = c.get("end_of_turn") or []
    secret = c.get("secret")
    special = bool(effects or deathrattle or end_of_turn or secret or c.get("spell_damage") or c.get("spell_cast_attack") or c.get("spell_cast_draw") or c.get("spell_cast_add_card") or c.get("card_play_stats") or c.get("friendly_summon_charge_max_attack") or c.get("friendly_beast_charge_aura") or c.get("spell_cost_discount") or c.get("cost_reduction"))
    def flag(field: str, reason: str) -> None:
        issues.append({"release": release, "id": c["id"], "name": c.get("name"), "field": field, "reason": reason, "text": text})
    if release == "classic-4944-classes-v47":
        expected = shaman_shapes().get(c["id"])
        if expected is None or c != expected:
            flag("v47_shape", "v47 source-bound inherited/new metadata and behavior shape mismatch")
        for effect in effects:
            for field in ("card", "into"):
                if effect.get(field) and effect[field] not in by_id:
                    flag("token", "v47 referenced entity token is missing")
    if release in ("classic-4944-classes-v46", "classic-4944-classes-v47"):
        expected = warlock_shapes().get(c["id"])
        if expected is not None and c != expected:
            flag("warlock_shape", "v46 source-bound metadata/target/op/keyword/race/Hero shape mismatch")
        if c["id"] in ("EX1_598", "EX1_614") and c.get("race") != "Demon":
            flag("race", "v46 inherited neutral Demon metadata is required")
    related = {"GrantFriendlyDeathrattle", "AncestralSpirit", "GrowOnDeathrattleSummon", "DoubleDeathrattles"}
    if "亡语" in text and not deathrattle and not any(
            effect.get("op") in related or (effect.get("op") == "Workshop"
            and effect.get("ability") in {"FeignDeath", "Exorcist", "Purifier"}) for effect in effects):
        flag("deathrattle", "text mentions 亡语 but deathrattle is empty")
    if "战吼" in text and not effects:
        flag("effects", "text mentions 战吼 but effects is empty")
    if ("奥秘：" in text or "奥秘:" in text) and not secret:
        flag("secret", "secret card text but secret is None")
    if "嘲讽" in text and "Taunt" not in keywords and not has_any(c, ("effects", "end_of_turn")):
        flag("keywords.Taunt", "text mentions 嘲讽 but no Taunt keyword/effect")
    if "圣盾" in text and "DivineShield" not in keywords and not has_any(c, ("effects", "end_of_turn")):
        flag("keywords.DivineShield", "text mentions 圣盾 but no DivineShield keyword/effect")
    if "潜行" in text and "Stealth" not in keywords and not has_any(c, ("effects", "end_of_turn")):
        flag("keywords.Stealth", "text mentions 潜行 but no Stealth keyword/effect")
    if "风怒" in text and "Windfury" not in keywords and not c.get("damaged_windfury") and not has_any(c, ("effects", "end_of_turn")):
        flag("keywords.Windfury", "text mentions 风怒 but no Windfury keyword/effect")
    if "剧毒" in text and "Poisonous" not in keywords and not has_any(c, ("effects", "end_of_turn")):
        flag("keywords.Poisonous", "text mentions 剧毒 but no Poisonous keyword/effect")
    if "法术伤害" in text and not c.get("spell_damage") and not special:
        flag("spell_damage", "text mentions 法术伤害 but spell_damage is zero")
    if "冲锋" in text and "Charge" not in keywords and "ChargeWhileWeapon" not in keywords and not special:
        flag("keywords.Charge", "text mentions 冲锋 but no Charge keyword/effect")
    return issues


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", help="Explicit snapshot for this audit")
    parser.add_argument("--output", type=Path, default=ROOT / "docs/RULE_AUDIT.md", help="Markdown report; default retains the standard docs path")
    args = parser.parse_args()
    if args.release is not None and not re.fullmatch(r"(classic-4944|naxx-6284|gvg-7234)-[a-z0-9_-]+", args.release):
        parser.error("invalid release")
    targets = [(prefix, args.release if args.release and args.release.startswith(prefix+"-") else release, kind)
               for prefix, release, kind in LATEST]
    issues = []
    checked = 0
    for prefix, release, kind in targets:
        patch = prefix.split("-")[1]
        texts = texts_for(patch, kind)
        cards = json.loads((ROOT / f"content/cards/{release}.json").read_text(encoding="utf-8"))
        by_id = {c["id"]: c for c in cards}
        for c in cards:
            closed = release == args.release or (release == "classic-4944-classes-v47") or (release == "classic-4944-classes-v46" and (c["id"] in warlock_shapes() or c["id"] in ("EX1_598", "EX1_614")))
            if not c.get("collectible") and not closed:
                continue
            text = texts.get(c["id"], "")
            if not text and not closed:
                continue
            checked += 1
            issues.extend(audit_card(c, text, by_id, release))
    lines = [
        "# 规则文本一致性（启发式）",
        "",
        f"检查有规则文本的可构筑卡及当前闭合定义：{checked}；疑点：{len(issues)}",
        "",
        "目录：" + "、".join(release for _, release, _ in targets),
        "这不是语义证明，只标出“文本提到关键词/触发但 CardDef 没有对应字段”的卡；",
        "有特殊 effects 的卡会被视为可能通过效果表达，避免大量误报。",
        "抉择读取分支 effects 与引擎已注册形态；授予亡语和野兽冲锋光环读取对应字段，不使用逐卡忽略名单。",
        "疑点为零不等于规则语义、自动测试或原生对战已通过。",
        "",
    ]
    if issues:
        lines += ["| release | id | name | field | reason | text |", "| --- | --- | --- | --- | --- | --- |"]
        for i in issues:
            text = i["text"].replace("|", "/").replace("\n", " ")
            lines.append(f"| {i['release']} | `{i['id']}` | {i['name']} | {i['field']} | {i['reason']} | {text} |")
    report = "\n".join(lines) + "\n"
    if args.output:
        args.output.write_text(report, encoding="utf-8")
        print(f"checked={checked} issues={len(issues)} -> {args.output}")
    else:
        print(report)
    return 1 if issues else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    raise SystemExit(main())
