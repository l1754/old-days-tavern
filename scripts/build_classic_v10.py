"""Generate archive-verified Classic Mad Bomber as v75."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v9"
RELEASE = "classic-4944-classes-v10"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "eacf1a6bdd9f1f2006f2940d7407c78482d706ce7c40da86812dbb00e74fadd7",
    f"content/releases/{PREVIOUS}.json": "b9e66a98ab4516740dcae2152cf915d4858ffb8076c8d706823fc5e2eeef12f6",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SOURCE = {
    "EX1_082": {
        "enUS": ("Mad Bomber", "<b>Battlecry:</b> Deal 3 damage randomly split between all other characters."),
        "zhCN": ("疯狂投弹者", "<b>战吼：</b>造成3点伤害，随机分配于其他角色身上。"),
        "stats": (2, 3, 2, "COMMON", True),
        "effects": [{"op": "DamageRandomOtherCharacters", "count": 3}],
    },
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"Frozen input drift: {relative}")
    for language in ("enUS", "zhCN"):
        items = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        for card_id, spec in SOURCE.items():
            card = next(item for item in items if item["id"] == card_id)
            cost, attack, health, rarity, collectible = spec["stats"]
            name, text = spec[language]
            if any((card.get("name") != name, card.get("text") != text,
                    card.get("cost") != cost, card.get("attack") != attack,
                    card.get("health") != health,
                    card.get("rarity") != rarity,
                    card.get("type") != "MINION",
                    card.get("playerClass", "NEUTRAL") != "NEUTRAL",
                    (card.get("collectible") is True) is not collectible,
                    card.get("playRequirements") is not None,
                    card.get("mechanics") != ["BATTLECRY"])):
                raise SystemExit(f"4944 {card_id} mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    for card_id in SOURCE:
        if any(card["id"] == card_id for card in cards):
            raise SystemExit(f"{card_id} already present")
    for card_id, spec in SOURCE.items():
        cost, attack, health, rarity, collectible = spec["stats"]
        cards.append(dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"}, kind="Minion", cost=cost, attack=attack,
                          health=health, durability=0, collectible=collectible,
                          rarity=rarity.title(), keywords=[], effects=spec["effects"]))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v75",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v75 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v74 frozen")


if __name__ == "__main__":
    main()
