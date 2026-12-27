"""Generate and verify archive-backed Classic v19 Druid spells."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v18"
RELEASE = "classic-4944-classes-v19"
IDS = ["CS2_005", "CS2_007", "CS2_008", "EX1_169"]
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "65ce4309f2419d831f9d8718c3c03fab9ea15152658dc427331b1be9d5d3f87e",
    f"content/releases/{PREVIOUS}.json": "1451f011849c283c10034e7f439454a1702e3fbe4ab83a5298a38de41f4baa8c",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
# name, text, cost, rarity, playRequirements
ENGLISH = {
    "CS2_005": ("Claw", "Give your hero +2 Attack this turn and 2 Armor.", 1, "FREE", None),
    "CS2_007": ("Healing Touch", "Restore #8 Health.", 3, "FREE", {"REQ_TARGET_TO_PLAY": 0}),
    "CS2_008": ("Moonfire", "Deal $1 damage.", 0, "COMMON", {"REQ_TARGET_TO_PLAY": 0}),
    "EX1_169": ("Innervate", "Gain 2 Mana Crystals this turn only.", 0, "FREE", None),
}
EFFECTS = {
    # Both halves are unconditional and no Classic trigger observes either
    # order, so the English clause order is used deterministically.
    "CS2_005": {"effects": [{"op": "GainHeroAttackThisTurn", "amount": 2}, {"op": "Armor", "amount": 2}]},
    "CS2_007": {"effects": [{"op": "Heal", "amount": 8, "target": "Chosen"}], "targeting": {"kind": "Character", "requirement": "Required"}},
    "CS2_008": {"effects": [{"op": "Damage", "amount": 1, "target": "Chosen"}], "targeting": {"kind": "Character", "requirement": "Required"}},
    "EX1_169": {"effects": [{"op": "TemporaryMana", "amount": 2}]},
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"Frozen input drift: {relative}")
    indexed = {}
    for language in ("enUS", "zhCN"):
        archive = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        source = {item["id"]: item for item in archive}
        if len(source) != len(archive):
            raise SystemExit(f"4944 duplicate source ID in {language}")
        for card_id, (name, text, cost, rarity, requirements) in ENGLISH.items():
            card = source.get(card_id)
            if card is None:
                raise SystemExit(f"4944 {language} missing {card_id}")
            expected = dict(cost=cost, type="SPELL", rarity=rarity, set="CORE", playerClass="DRUID", playRequirements=requirements)
            for field, value in expected.items():
                if card.get(field) != value:
                    raise SystemExit(f"4944 {language}/{card_id} {field} mismatch: {card.get(field)!r} != {value!r}")
            if card.get("collectible") is not True:
                raise SystemExit(f"4944 {language}/{card_id} collectible mismatch")
            if "race" in card or "mechanics" in card or "entourage" in card:
                raise SystemExit(f"4944 {language}/{card_id} unexpected optional field")
            if language == "enUS" and (card.get("name"), card.get("text")) != (name, text):
                raise SystemExit(f"4944 {language}/{card_id} wording mismatch")
            if language == "zhCN" and (not card.get("name") or not card.get("text")):
                raise SystemExit(f"4944 {language}/{card_id} localized wording missing")
        if "CS2_006" in source:
            raise SystemExit("4944 unexpectedly gained CS2_006")
        indexed[language] = source
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    existing = {card["id"] for card in cards}
    if len(cards) != 257 or len(existing) != len(cards) or existing.intersection(IDS):
        raise SystemExit("v18 catalog drift")
    for card_id in IDS:
        card = indexed["zhCN"][card_id]
        definition = dict(id=card_id, revision="4944-r1", name=card["name"], **{"class": "Druid"},
                          kind="Spell", cost=card["cost"], attack=0, health=0, durability=0,
                          collectible=True, rarity=card["rarity"].title(), keywords=[], effects=[])
        definition.update(EFFECTS[card_id])
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v83", card_ids=[card["id"] for card in cards])
    if len(cards) != 261 or len(set(manifest["card_ids"])) != 261:
        raise SystemExit("v19 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v83 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v18 frozen")


if __name__ == "__main__":
    main()
