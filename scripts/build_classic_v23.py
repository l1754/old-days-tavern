"""Generate archive-backed Classic v23 Druid Ironbark Protector and Starfire."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v22"
RELEASE = "classic-4944-classes-v23"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "3538fee09a64ad3243f86ffe0f325b2751bbddd1d37fd42437ca1fd5995edbce",
    f"content/releases/{PREVIOUS}.json": "0c247517798332c594b4bb7b268482a1e4622cbf1249ada4ff02059c22e4f73a",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
EXPECTED = {
    "CS2_232": dict(cost=8, attack=8, health=8, type="MINION", rarity="COMMON", set="CORE", playerClass="DRUID", mechanics=["TAUNT"]),
    "EX1_173": dict(cost=6, type="SPELL", rarity="COMMON", set="CORE", playerClass="DRUID", playRequirements={"REQ_TARGET_TO_PLAY": 0}),
}
ENGLISH = {"CS2_232": ("Ironbark Protector", "<b>Taunt</b>"), "EX1_173": ("Starfire", "Deal $5 damage.  Draw a card.")}

def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"Frozen input drift: {relative}")
    archives = {}
    for language in ("enUS", "zhCN"):
        source = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        if len({card["id"] for card in source}) != len(source):
            raise SystemExit(f"Duplicate archive ID: {language}")
        archives[language] = {card["id"]: card for card in source}
        for card_id, expected in EXPECTED.items():
            card = archives[language][card_id]
            for field, value in expected.items():
                if card.get(field) != value:
                    raise SystemExit(f"{language}/{card_id} {field}: {card.get(field)!r} != {value!r}")
            if card.get("collectible") is not True:
                raise SystemExit(f"{language}/{card_id} is not collectible")
            if language == "enUS" and (card.get("name"), card.get("text")) != ENGLISH[card_id]:
                raise SystemExit(f"{language}/{card_id} wording drift")
            if language == "zhCN" and (not card.get("name") or not card.get("text")):
                raise SystemExit(f"{language}/{card_id} missing Chinese wording")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    if len(cards) != 267 or len({card["id"] for card in cards}) != 267 or any(card["id"] in EXPECTED for card in cards):
        raise SystemExit("v22 catalog drift")
    for card_id in EXPECTED:
        source = archives["zhCN"][card_id]
        definition = dict(id=card_id, revision="4944-r1", name=source["name"], **{"class": "Druid"},
                          kind="Minion" if card_id == "CS2_232" else "Spell", cost=source["cost"],
                          attack=source.get("attack", 0), health=source.get("health", 0), durability=0,
                          collectible=True, rarity="Common", keywords=["Taunt"] if card_id == "CS2_232" else [], effects=[])
        if card_id == "EX1_173":
            definition["effects"] = [{"op": "Damage", "amount": 5, "target": "Chosen"}, {"op": "Draw", "count": 1}]
            definition["targeting"] = {"kind": "Character", "requirement": "Required"}
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, card_ids=[card["id"] for card in cards])
    if len(cards) != 269 or len(set(manifest["card_ids"])) != 269:
        raise SystemExit("v23 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v23 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v22 frozen")

if __name__ == "__main__":
    main()
