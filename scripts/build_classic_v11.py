"""Generate archive-verified Classic Deathwing and King Mukla as v76."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v10"
RELEASE = "classic-4944-classes-v11"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "e9914cdc83ac175b21178e64dd3210ad7630970bf8b7cf3cca7001b6b1381abc",
    f"content/releases/{PREVIOUS}.json": "88c9309aa31af1d75368d293515c31056efc2c41085bdf325f421eddb4c853af",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SOURCE = {
    "NEW1_030": {
        "enUS": ("Deathwing", "<b>Battlecry:</b> Destroy all other minions and discard your hand."),
        "zhCN": ("死亡之翼", "<b>战吼：</b>消灭所有其他随从，并弃掉你的手牌。"),
        "stats": (10, 12, 12, "LEGENDARY", True),
        "effects": [{"op": "DiscardHandAndDestroyOtherMinions"}],
    },
    "EX1_014": {
        "enUS": ("King Mukla", "<b>Battlecry:</b> Give your opponent 2 Bananas."),
        "zhCN": ("穆克拉", "<b>战吼：</b>使你的对手获得2个香蕉。"),
        "stats": (3, 5, 5, "LEGENDARY", True),
        "effects": [{"op": "GiveOpponentCards", "card": "EX1_014t", "count": 2}],
    },
    "EX1_014t": {
        "enUS": ("Bananas", "Give a minion +1/+1."),
        "zhCN": ("香蕉", "使一个随从获得+1/+1。"),
        "stats": (1, 0, 0, None, False),
        "effects": [{"op": "BuffAnyMinion", "attack": 1, "health": 1}],
        "kind": "SPELL",
        "targeting": {"kind": "Minion", "requirement": "Required"},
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
            kind = spec.get("kind", "MINION")
            if any((card.get("name") != name, card.get("text") != text,
                    card.get("cost") != cost, card.get("attack", 0) != attack,
                    card.get("health", 0) != health,
                    card.get("rarity") != rarity,
                    card.get("type") != kind,
                    (card.get("collectible") is True) is not collectible)):
                raise SystemExit(f"4944 {card_id} mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    for card_id in SOURCE:
        if any(card["id"] == card_id for card in cards):
            raise SystemExit(f"{card_id} already present")
    for card_id, spec in SOURCE.items():
        cost, attack, health, rarity, collectible = spec["stats"]
        definition = dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"},
                          kind="Spell" if spec.get("kind") == "SPELL" else "Minion",
                          cost=cost, attack=attack, health=health, durability=0,
                          collectible=collectible)
        if rarity is not None:
            definition["rarity"] = rarity.title()
        definition["keywords"] = []
        definition["effects"] = spec["effects"]
        if "targeting" in spec:
            definition["targeting"] = spec["targeting"]
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v76",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v76 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v75 frozen")


if __name__ == "__main__":
    main()
