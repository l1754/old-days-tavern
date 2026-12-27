"""Generate and verify archive-backed Classic v21 Druid bite and roar."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v20"
RELEASE = "classic-4944-classes-v21"
IDS = ["EX1_570", "CS2_011"]
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "6769d389bb76b49e847f979678fa39fb45eb16caf81bb943ce13d5bf52c8bc25",
    f"content/releases/{PREVIOUS}.json": "30b08461cf13e4a47bfe1f7e239fcd4e49421bba641a7b6c7f65b0f3fbaf13eb",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
# name, text, cost, rarity, card set
ENGLISH = {
    "EX1_570": ("Bite", "Give your hero +4 Attack this turn and 4 Armor.", 4, "RARE", "EXPERT1"),
    "CS2_011": ("Savage Roar", "Give your characters +2 Attack this turn.", 3, "COMMON", "CORE"),
}
EFFECTS = {
    # Same two unconditional halves as Claw, with the archived English order.
    "EX1_570": {"effects": [{"op": "GainHeroAttackThisTurn", "amount": 4}, {"op": "Armor", "amount": 4}]},
    "CS2_011": {"effects": [{"op": "BuffCharactersThisTurn", "attack": 2}]},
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
        for card_id, (name, text, cost, rarity, card_set) in ENGLISH.items():
            card = source.get(card_id)
            if card is None:
                raise SystemExit(f"4944 {language} missing {card_id}")
            expected = dict(cost=cost, type="SPELL", rarity=rarity, set=card_set, playerClass="DRUID")
            for field, value in expected.items():
                if card.get(field) != value:
                    raise SystemExit(f"4944 {language}/{card_id} {field} mismatch: {card.get(field)!r} != {value!r}")
            if card.get("collectible") is not True:
                raise SystemExit(f"4944 {language}/{card_id} collectible mismatch")
            if "playRequirements" in card or "race" in card or "mechanics" in card or "entourage" in card:
                raise SystemExit(f"4944 {language}/{card_id} unexpected optional field")
            if language == "enUS" and (card.get("name"), card.get("text")) != (name, text):
                raise SystemExit(f"4944 {language}/{card_id} wording mismatch")
            if language == "zhCN" and (not card.get("name") or not card.get("text")):
                raise SystemExit(f"4944 {language}/{card_id} localized wording missing")
        indexed[language] = source
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    existing = {card["id"] for card in cards}
    if len(cards) != 264 or len(existing) != len(cards) or existing.intersection(IDS):
        raise SystemExit("v20 catalog drift")
    for card_id in IDS:
        card = indexed["zhCN"][card_id]
        definition = dict(id=card_id, revision="4944-r1", name=card["name"], **{"class": "Druid"},
                          kind="Spell", cost=card["cost"], attack=0, health=0, durability=0,
                          collectible=True, rarity=card["rarity"].title(), keywords=[], effects=[])
        definition.update(EFFECTS[card_id])
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v85", card_ids=[card["id"] for card in cards])
    if len(cards) != 266 or len(set(manifest["card_ids"])) != 266:
        raise SystemExit("v21 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v85 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v20 frozen")


if __name__ == "__main__":
    main()
