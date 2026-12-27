"""Generate archive-verified Classic Alarm-o-Bot and Flesheating Ghoul as v77."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v11"
RELEASE = "classic-4944-classes-v12"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "8d58955214872b593fa9d8dd7bbc971a81463ea2f9f5e9df373943c00b727e03",
    f"content/releases/{PREVIOUS}.json": "f5cbe6e16cae8fa8a120fba432298736563e7431d52611f22085d3b8772a74e9",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SOURCE = {
    "EX1_006": {
        "enUS": ("Alarm-o-Bot", "At the start of your turn, swap this minion with a random one in your hand."),
        "zhCN": ("报警机器人", "在你的回合开始时，随机将你的手牌中的一张随从牌与该随从交换。"),
        "stats": (3, 0, 3, "RARE", True),
        "start_of_turn": [{"op": "SwapWithRandomHandMinion"}],
    },
    "tt_004": {
        "enUS": ("Flesheating Ghoul", "Whenever a minion dies, gain +1 Attack."),
        "zhCN": ("腐肉食尸鬼", "每当一个随从死亡时，获得+1攻击力。"),
        "stats": (3, 2, 3, "COMMON", True),
        "minion_death_attack": 1,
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
                    (card.get("collectible") is True) is not collectible)):
                raise SystemExit(f"4944 {card_id} mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    for card_id in SOURCE:
        if any(card["id"] == card_id for card in cards):
            raise SystemExit(f"{card_id} already present")
    for card_id, spec in SOURCE.items():
        cost, attack, health, rarity, collectible = spec["stats"]
        definition = dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"}, kind="Minion", cost=cost, attack=attack,
                          health=health, durability=0, collectible=collectible,
                          rarity=rarity.title(), keywords=[], effects=[])
        if "start_of_turn" in spec:
            definition["start_of_turn"] = spec["start_of_turn"]
        if "minion_death_attack" in spec:
            definition["minion_death_attack"] = spec["minion_death_attack"]
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v77",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v77 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v76 frozen")


if __name__ == "__main__":
    main()
