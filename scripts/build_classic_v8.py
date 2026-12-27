"""Generate archive-verified Classic Illidan and Spiteful Smith as v73."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v7"
RELEASE = "classic-4944-classes-v8"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "1fc895790ccfbab30a7e55fe82750f3a3bf22954d7dc71031f8b0f1cbfd3712a",
    f"content/releases/{PREVIOUS}.json": "1f70c20bab70c391102a3b8b47e7d3343655e9e6acf8008d88ce56684e8ceca3",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SOURCE = {
    "EX1_614": {
        "enUS": ("Illidan Stormrage", "Whenever you play a card, summon a 2/1 Flame of Azzinoth."),
        "zhCN": ("伊利丹·怒风", "每当你使用一张牌时，召唤一个2/1的埃辛诺斯之焰。"),
        "stats": (6, 7, 5, "LEGENDARY", True),
    },
    "EX1_614t": {
        "enUS": ("Flame of Azzinoth", None),
        "zhCN": ("埃辛诺斯之焰", None),
        "stats": (1, 2, 1, None, False),
    },
    "CS2_221": {
        "enUS": ("Spiteful Smith", "<b>Enrage:</b> Your weapon has +2 Attack."),
        "zhCN": ("恶毒铁匠", "<b>激怒：</b>你的武器获得+2攻击力。"),
        "stats": (5, 4, 6, "COMMON", True),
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
                    card.get("playRequirements") is not None)):
                raise SystemExit(f"4944 {card_id} mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    for card_id in SOURCE:
        if any(card["id"] == card_id for card in cards):
            raise SystemExit(f"{card_id} already present")

    def base(card_id: str, extra: dict) -> dict:
        spec = SOURCE[card_id]
        cost, attack, health, rarity, collectible = spec["stats"]
        definition = dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"}, kind="Minion", cost=cost, attack=attack,
                          health=health, durability=0, collectible=collectible)
        if rarity is not None:
            definition["rarity"] = rarity.title()
        definition.update(keywords=[], effects=[])
        definition.update(extra)
        return definition

    cards.append(base("EX1_614", {"card_play_summon": "EX1_614t"}))
    cards.append(base("EX1_614t", {}))
    cards.append(base("CS2_221", {"damaged_weapon_attack": 2}))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v73",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v73 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v72 frozen")


if __name__ == "__main__":
    main()
