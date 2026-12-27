"""Generate and verify archive-backed Classic v18 dream and Power Chord cards."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v17"
RELEASE = "classic-4944-classes-v18"
DREAMS = [f"DREAM_0{i}" for i in range(1, 6)]
CHORDS = ["PRO_001a", "PRO_001b", "PRO_001c"]
HORDE = ["CS2_121", "EX1_021", "EX1_023", "EX1_110", "EX1_390", "CS2_179"]
IDS = ["EX1_572", *DREAMS, "PRO_001", *CHORDS, "PRO_001at"]
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "0ec727b194a8dc5abb2fd28652e68d320e8e3a2f8032f12468160fd69531d815",
    f"content/releases/{PREVIOUS}.json": "f02f10f421b20463d0292edf73718a26502cfd4622611ddb4ebcf77643d2d21c",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
# Checked in both independently frozen locale archives, including exact English punctuation.
ENGLISH = {
    "EX1_572": ("Ysera", "At the end of your turn, draw a Dream Card.", 9, 4, 12, "MINION", "LEGENDARY", "EXPERT1", "DRAGON", None, DREAMS, {}, []),
    "DREAM_01": ("Laughing Sister", "Can't be targeted by Spells or Hero Powers.", 3, 3, 5, "MINION", None, "EXPERT1", None, "DREAM", None, {}, ["CANT_BE_TARGETED_BY_SPELLS", "CANT_BE_TARGETED_BY_HERO_POWERS"]),
    "DREAM_02": ("Ysera Awakens", "Deal $5 damage to all characters except Ysera.", 2, None, None, "SPELL", None, "EXPERT1", None, "DREAM", None, {}, []),
    "DREAM_03": ("Emerald Drake", None, 4, 7, 6, "MINION", None, "EXPERT1", "DRAGON", "DREAM", None, {}, []),
    "DREAM_04": ("Dream", "Return a minion to its owner's hand.", 0, None, None, "SPELL", None, "EXPERT1", None, "DREAM", None, {"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0}, []),
    "DREAM_05": ("Nightmare", "Give a minion +5/+5.  At the start of your next turn, destroy it.", 0, None, None, "SPELL", None, "EXPERT1", None, "DREAM", None, {"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0}, []),
    "PRO_001": ("Elite Tauren Chieftain", "<b>Battlecry:</b> Give both players the power to ROCK! (with a Power Chord card)", 5, 5, 5, "MINION", "LEGENDARY", "PROMO", None, None, CHORDS, {}, ["BATTLECRY"]),
    "PRO_001a": ("I Am Murloc", "Summon three, four, or five 1/1 Murlocs.", 4, None, None, "SPELL", None, "PROMO", None, None, None, {}, []),
    "PRO_001b": ("Rogues Do It...", "Deal $4 damage. Draw a card.", 4, None, None, "SPELL", None, "PROMO", None, None, None, {"REQ_TARGET_TO_PLAY": 0}, []),
    "PRO_001c": ("Power of the Horde", "Summon a random Horde Warrior.", 4, None, None, "SPELL", None, "PROMO", None, None, HORDE, {}, []),
    "PRO_001at": ("Murloc", None, 1, 1, 1, "MINION", None, "PROMO", "MURLOC", None, None, {}, []),
}
EFFECTS = {
    "EX1_572": {"end_of_turn": [{"op": "CreateRandomDreamCard", "cards": DREAMS}]},
    "DREAM_02": {"effects": [{"op": "DamageAllCharactersExceptCard", "amount": 5, "except": "EX1_572"}]},
    "DREAM_04": {"effects": [{"op": "ReturnChosenMinionToOwnerHand"}], "targeting": {"kind": "Minion", "requirement": "Required"}},
    "DREAM_05": {"effects": [{"op": "NightmareChosenMinion", "attack": 5, "health": 5}], "targeting": {"kind": "Minion", "requirement": "Required"}},
    "PRO_001": {"effects": [{"op": "GiveBothPlayersRandomPowerChord", "cards": CHORDS}]},
    "PRO_001a": {"effects": [{"op": "SummonRandomMurlocs", "card": "PRO_001at", "min": 3, "max": 5}]},
    "PRO_001b": {"effects": [{"op": "DamageChosenAndDraw", "amount": 4, "count": 1}], "targeting": {"kind": "Character", "requirement": "Required"}},
    "PRO_001c": {"effects": [{"op": "SummonRandomHordeChampion", "cards": HORDE}]},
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
        for card_id, expected in ENGLISH.items():
            card = source.get(card_id)
            if card is None:
                raise SystemExit(f"4944 {language} missing {card_id}")
            name, text, cost, attack, health, kind, rarity, card_set, race, player_class, entourage, requirements, mechanics = expected
            fields = ("cost", "attack", "health", "type", "rarity", "set", "race", "playerClass", "entourage", "playRequirements", "mechanics")
            values = (cost, attack, health, kind, rarity, card_set, race, player_class, entourage, requirements or None, mechanics or None)
            for field, value in zip(fields, values):
                if card.get(field) != value:
                    raise SystemExit(f"4944 {language}/{card_id} {field} mismatch: {card.get(field)!r} != {value!r}")
            if card.get("collectible") is not (card_id in ("EX1_572", "PRO_001") if card_id in ("EX1_572", "PRO_001") else None):
                raise SystemExit(f"4944 {language}/{card_id} collectible mismatch")
            if language == "enUS" and (card.get("name"), card.get("text")) != (name, text):
                raise SystemExit(f"4944 {language}/{card_id} wording mismatch")
            if language == "zhCN" and (not card.get("name") or (text is None) != (card.get("text") is None)):
                raise SystemExit(f"4944 {language}/{card_id} localized wording mismatch")
        indexed[language] = source
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    existing = {card["id"] for card in cards}
    if len(cards) != 246 or len(existing) != len(cards) or existing.intersection(IDS):
        raise SystemExit("v17 catalog drift")
    if not set(HORDE).issubset(existing):
        raise SystemExit("Horde entourage not present in v17 catalog")
    for card_id in IDS:
        card = indexed["zhCN"][card_id]
        definition = dict(id=card_id, revision="4944-r1", name=card["name"], **{"class": card.get("playerClass", "Neutral").title()},
                          kind=card["type"].title(), cost=card["cost"], attack=card.get("attack", 0),
                          health=card.get("health", 0), durability=0, collectible=card.get("collectible", False),
                          keywords=["Elusive"] if card_id == "DREAM_01" else [], effects=[])
        if "rarity" in card:
            definition["rarity"] = card["rarity"].title()
        if "race" in card:
            definition["race"] = card["race"].title()
        definition.update(EFFECTS.get(card_id, {}))
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v83", card_ids=[card["id"] for card in cards])
    if len(cards) != 257 or len(set(manifest["card_ids"])) != 257:
        raise SystemExit("v18 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v83 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v82 frozen")


if __name__ == "__main__":
    main()
