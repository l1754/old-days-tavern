"""Generate and verify archive-backed Classic v17 inventions (rules v82)."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v16"
RELEASE = "classic-4944-classes-v17"
INVENTIONS = ["Mekka1", "Mekka2", "Mekka3", "Mekka4"]
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "09d0616acd93e506824933220b99ada76e78f2faa6befc09f35647679d7d024c",
    f"content/releases/{PREVIOUS}.json": "c486f170c78cb3ba6c9a5b4bf6aa423f4a63e201c18e8a5b26d91c84a863148a",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
# The archived wording is checked independently in both locales, not generated from translations.
SOURCE = {
    "EX1_564": (("Faceless Manipulator", "<b>Battlecry:</b> Choose a minion and become a copy of it."), ("无面操纵者", "<b>战吼：</b>选择一个随从，成为它的复制。"), 5, 3, 3, "EPIC", "EXPERT1", True, ["BATTLECRY"]),
    "EX1_112": (("Gelbin Mekkatorque", "<b>Battlecry:</b> Summon an AWESOME invention."), ("格尔宾·梅卡托克", "<b>战吼：</b>进行一次惊人的发明。"), 6, 6, 6, "LEGENDARY", "PROMO", True, ["BATTLECRY"]),
    "Mekka1": (("Homing Chicken", "At the start of your turn, destroy this minion and draw 3 cards."), ("导航小鸡", "在你的回合开始时，消灭该随从，并抽三张牌。"), 1, 0, 1, "COMMON", "PROMO", False, []),
    "Mekka2": (("Repair Bot", "At the end of your turn, restore 6 Health to a damaged character."), ("修理机器人", "在你的回合结束时，为一个受到伤害的角色恢复6点生命值。"), 1, 0, 3, "COMMON", "PROMO", False, []),
    "Mekka3": (("Emboldener 3000", "At the end of your turn, give a random minion +1/+1."), ("壮胆机器人3000型", "在你的回合结束时，使一个随机随从获得+1/+1。"), 1, 0, 4, "COMMON", "PROMO", False, []),
    "Mekka4": (("Poultryizer", "At the start of your turn, transform a random minion into a 1/1 Chicken."), ("变鸡器", "在你的回合开始时，随机将另一个随从变为1/1的小鸡。"), 1, 0, 3, "COMMON", "PROMO", False, []),
    "Mekka4t": (("Chicken", "<i>Hey Chicken!</i>"), ("小鸡", "<i>小鸡快跑！</i>"), 0, 1, 1, None, "PROMO", False, []),
}
EFFECTS = {
    "EX1_564": {"effects": [{"op": "CopyChosenMinion"}], "targeting": {"kind": "Minion", "requirement": "IfAvailable"}},
    "EX1_112": {"effects": [{"op": "SummonRandomInvention", "cards": INVENTIONS}]},
    "Mekka1": {"start_of_turn": [{"op": "DestroySelfAndDraw", "count": 3}]},
    "Mekka2": {"end_of_turn": [{"op": "HealRandomDamagedCharacter", "amount": 6}]},
    "Mekka3": {"end_of_turn": [{"op": "BuffRandomMinion", "attack": 1, "health": 1}]},
    "Mekka4": {"start_of_turn": [{"op": "TransformRandomOtherMinion", "into": "Mekka4t"}]},
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"Frozen input drift: {relative}")
    for language, locale_index in (("enUS", 0), ("zhCN", 1)):
        source = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        indexed = {card["id"]: card for card in source}
        if len(indexed) != len(source):
            raise SystemExit(f"4944 duplicate source ID in {language}")
        for card_id, (en, zh, cost, attack, health, rarity, card_set, collectible, mechanics) in SOURCE.items():
            card = indexed.get(card_id)
            if card is None or any((
                (card.get("name"), card.get("text")) != (en, zh)[locale_index],
                (card.get("cost"), card.get("attack"), card.get("health"), card.get("rarity")) != (cost, attack, health, rarity),
                card.get("set") != card_set,
                card.get("mechanics", []) != mechanics,
                card.get("collectible") is not (True if collectible else None),
                card.get("race") != ("BEAST" if card_id == "Mekka4t" else None),
                card.get("type") != "MINION",
                card.get("playerClass", "NEUTRAL") != "NEUTRAL",
                card.get("playRequirements", {}) != ({"REQ_MINION_TARGET": 0, "REQ_NONSELF_TARGET": 0, "REQ_TARGET_IF_AVAILABLE": 0} if card_id == "EX1_564" else {}),
                card.get("entourage") != (INVENTIONS if card_id == "EX1_112" else None),
            )):
                raise SystemExit(f"4944 {language}/{card_id} mismatch")
        for enchantment in ("Mekka3e", "Mekka4e"):
            if indexed[enchantment]["type"] != "ENCHANTMENT":
                raise SystemExit(f"Expected archived enchantment: {enchantment}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    old_ids = {card["id"] for card in cards}
    if len(cards) != 239 or len(old_ids) != len(cards) or old_ids & SOURCE.keys():
        raise SystemExit("v16 catalog drift")
    for card_id, spec in SOURCE.items():
        en, zh, cost, attack, health, rarity, _, collectible, _ = spec
        definition = dict(id=card_id, revision="4944-r1", name=zh[0], **{"class": "Neutral"},
                          kind="Minion", cost=cost, attack=attack, health=health,
                          durability=0, collectible=collectible,
                          keywords=[], effects=[])
        if rarity is not None:
            definition["rarity"] = rarity.title()
        if card_id == "Mekka4t":
            definition["race"] = "Beast"
        definition.update(EFFECTS.get(card_id, {}))
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v82",
                    card_ids=[card["id"] for card in cards])
    if len(cards) != 246 or len(set(manifest["card_ids"])) != 246:
        raise SystemExit("v17 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v82 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v81 frozen")


if __name__ == "__main__":
    main()
