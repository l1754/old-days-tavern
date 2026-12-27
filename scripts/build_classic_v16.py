"""Generate archive-backed Classic v16 legendary content (rules v81)."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v15"
RELEASE = "classic-4944-classes-v16"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "6301eb6038851e6bc1c42ea7f1a64cafaec4c9cb11a973fb1cc1abbcda316938",
    f"content/releases/{PREVIOUS}.json": "56245dec0a84ab4323d37a8da4974fe2e42ba028593bc81eb6de729e2f1445ff",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SOURCE = {
    "EX1_100": {
        "enUS": ("Lorewalker Cho", "Whenever a player casts a spell, put a copy into the other player’s hand."),
        "zhCN": ("游学者周卓", "每当一个玩家施放一个法术时，复制该法术，将其置入另一个玩家的手牌。"),
        "stats": (2, 0, 4, "LEGENDARY"), "mechanics": [], "collectible": True,
        "spell_cast_copy_to_opponent": 1,
    },
    "NEW1_029": {
        "enUS": ("Millhouse Manastorm", "<b>Battlecry:</b> Enemy spells cost (0) next turn."),
        "zhCN": ("米尔豪斯·法力风暴", "<b>战吼：</b>下个回合敌方法术的法力值消耗为（0）点。"),
        "stats": (2, 4, 4, "LEGENDARY"), "mechanics": ["BATTLECRY"], "collectible": True,
        "effects": [{"op": "OpponentSpellsCostZeroNextTurn"}],
    },
    "EX1_083": {
        "enUS": ("Tinkmaster Overspark", "<b>Battlecry:</b> Transform another random minion into a 5/5 Devilsaur or a 1/1 Squirrel."),
        "zhCN": ("工匠大师欧沃斯巴克", "<b>战吼：</b>使另一个随机随从变形成为一个5/5的恐龙或一个1/1的松鼠。"),
        "stats": (3, 3, 3, "LEGENDARY"), "mechanics": ["BATTLECRY"], "collectible": True,
        "effects": [{"op": "TransformRandomOtherMinion", "devilsaur": "EX1_tk29", "squirrel": "EX1_tk28"}],
    },
    "EX1_tk29": {
        "enUS": ("Devilsaur", None), "zhCN": ("魔暴龙", None),
        "stats": (5, 5, 5, "COMMON"), "mechanics": [], "collectible": False, "race": "BEAST",
    },
    "EX1_tk28": {
        "enUS": ("Squirrel", None), "zhCN": ("松鼠", None),
        "stats": (1, 1, 1, "COMMON"), "mechanics": [], "collectible": False, "race": "BEAST",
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
        source = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        indexed = {card["id"]: card for card in source}
        if len(indexed) != len(source):
            raise SystemExit(f"4944 duplicate source ID in {language}")
        for card_id, spec in SOURCE.items():
            card = indexed.get(card_id)
            cost, attack, health, rarity = spec["stats"]
            if card is None or any((
                (card.get("name"), card.get("text")) != spec[language],
                (card.get("cost"), card.get("attack"), card.get("health"), card.get("rarity")) != (cost, attack, health, rarity),
                card.get("race") != spec.get("race"),
                card.get("mechanics", []) != spec["mechanics"],
                card.get("collectible") is not (True if spec["collectible"] else None),
                card.get("playRequirements", {}) != {},
                card.get("type") != "MINION",
                card.get("playerClass", "NEUTRAL") != "NEUTRAL",
            )):
                raise SystemExit(f"4944 {language}/{card_id} mismatch")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    old_ids = {card["id"] for card in cards}
    if len(cards) != 234 or len(old_ids) != len(cards) or old_ids & SOURCE.keys():
        raise SystemExit("v15 catalog drift")
    for card_id, spec in SOURCE.items():
        cost, attack, health, rarity = spec["stats"]
        definition = dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"}, kind="Minion", cost=cost, attack=attack,
                          health=health, durability=0, collectible=spec["collectible"],
                          rarity=rarity.title(), keywords=[], effects=spec.get("effects", []))
        if "race" in spec:
            definition["race"] = spec["race"].title()
        if "spell_cast_copy_to_opponent" in spec:
            definition["spell_cast_copy_to_opponent"] = spec["spell_cast_copy_to_opponent"]
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v81",
                    card_ids=[card["id"] for card in cards])
    if len(cards) != 239 or len(set(manifest["card_ids"])) != 239:
        raise SystemExit("v16 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v81 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v80 frozen")


if __name__ == "__main__":
    main()
