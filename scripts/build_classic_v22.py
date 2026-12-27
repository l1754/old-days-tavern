"""Generate and verify archive-backed Classic v22 Nozdormu.

Nozdormu changes the turn clock, not the board: the card is a plain 9-mana
8/8 Dragon and the 15 second rule lives in the session timer. Rules move to
v86 so a replay containing a recorded `TurnTimeout` is only accepted by an
engine that understands it.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v21"
RELEASE = "classic-4944-classes-v22"
CARD = "EX1_560"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "2d1ad91055e0afb4b8a12928fcc86ceb2ce452649bcbf67de3b5ee0b7551f72a",
    f"content/releases/{PREVIOUS}.json": "c2bf6d2e3087a600e4811a8bd167cd0f27d5fc03e9bec3348099f1ba5b204ab3",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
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
        card = source.get(CARD)
        if card is None:
            raise SystemExit(f"4944 {language} missing {CARD}")
        expected = dict(cost=9, attack=8, health=8, type="MINION", rarity="LEGENDARY",
                        set="EXPERT1", race="DRAGON", playerClass=None)
        for field, value in expected.items():
            if card.get(field) != value:
                raise SystemExit(f"4944 {language}/{CARD} {field} mismatch: {card.get(field)!r} != {value!r}")
        if card.get("collectible") is not True:
            raise SystemExit(f"4944 {language}/{CARD} collectible mismatch")
        if "playRequirements" in card or "mechanics" in card or "entourage" in card:
            raise SystemExit(f"4944 {language}/{CARD} unexpected optional field")
        text = "Players only have 15 seconds to take their turns."
        if language == "enUS" and (card.get("name"), card.get("text")) != ("Nozdormu", text):
            raise SystemExit("4944 enUS/EX1_560 wording mismatch")
        if language == "zhCN" and (not card.get("name") or card.get("text") != "所有玩家只有15秒的时间来进行他们的回合。"):
            raise SystemExit("4944 zhCN/EX1_560 wording mismatch")
        indexed[language] = source
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    existing = {card["id"] for card in cards}
    if len(cards) != 266 or len(existing) != len(cards) or CARD in existing:
        raise SystemExit("v21 catalog drift")
    card = indexed["zhCN"][CARD]
    cards.append(dict(id=CARD, revision="4944-r1", name=card["name"], **{"class": "Neutral"},
                      kind="Minion", cost=9, attack=8, health=8, durability=0,
                      collectible=True, rarity="Legendary", keywords=[], effects=[], race="Dragon"))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v86", card_ids=[card["id"] for card in cards])
    if len(cards) != 267 or len(set(manifest["card_ids"])) != 267:
        raise SystemExit("v22 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v86 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v21 frozen")


if __name__ == "__main__":
    main()
