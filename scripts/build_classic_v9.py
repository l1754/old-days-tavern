"""Generate archive-verified Classic Mind Control Tech and Ancient Mage as v74."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v8"
RELEASE = "classic-4944-classes-v9"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "81196913772cd4f8bd858456e208a428b402f86214340fe68dddcfb23aa4ef8c",
    f"content/releases/{PREVIOUS}.json": "77414d0126d186ebcd276468689d83eddc1b73511a3edf1e227054db37daef4c",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SOURCE = {
    "EX1_085": {
        "enUS": ("Mind Control Tech", "<b>Battlecry:</b> If your opponent has 4 or more minions, take control of one at random."),
        "zhCN": ("精神控制技师", "<b>战吼：</b>如果你的对手拥有4个或者更多随从，随机控制其中一个。"),
        "stats": (3, 3, 3, "RARE", True),
        "effects": [{"op": "ControlRandomEnemyMinionIfAtLeast", "count": 4}],
    },
    "EX1_584": {
        "enUS": ("Ancient Mage", "<b>Battlecry:</b> Give adjacent minions <b>Spell Damage +1</b>."),
        "zhCN": ("年迈的法师", "<b>战吼：</b>使相邻的随从获得<b>法术伤害+1</b>。"),
        "stats": (4, 2, 5, "RARE", True),
        "effects": [{"op": "GrantAdjacentSpellDamage", "amount": 1}],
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
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v74",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v74 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v73 frozen")


if __name__ == "__main__":
    main()
