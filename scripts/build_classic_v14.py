"""Generate and verify archive-backed Classic v14 tribal content (rules v79)."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v13"
RELEASE = "classic-4944-classes-v14"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "e732cc268c24eaef489532d1a3d0c4eb0ed70ad809fa6ce00add8c20d6a858c8",
    f"content/releases/{PREVIOUS}.json": "6c36165dd9a6009051da4b1770728e2f0bb4e81d462a661a2b19834321f79414",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
# Explicit list: includes uncollectible Tidehunter's Murloc Scout.
EXISTING_RACES = {
    "EX1_506": "Murloc", "EX1_506a": "Murloc", "CS2_168": "Murloc",
    "CS2_173": "Murloc", "EX1_050": "Murloc",
    "NEW1_018": "Pirate", "CS2_146": "Pirate", "NEW1_022": "Pirate",
    "NEW1_025": "Pirate", "NEW1_024": "Pirate",
}
SOURCE = {
    "EX1_508": {
        "enUS": ("Grimscale Oracle", "ALL other Murlocs have +1 Attack."),
        "zhCN": ("暗鳞先知", "所有其他鱼人获得+1攻击力。"),
        "stats": (1, 1, 1, "COMMON"), "race": "Murloc", "mechanics": ["AURA"],
        "race_other_attack_aura": 1,
    },
    "EX1_509": {
        "enUS": ("Murloc Tidecaller", "Whenever a Murloc is summoned, gain +1 Attack."),
        "zhCN": ("鱼人招潮者", "每当有玩家召唤一个鱼人时，便获得+1攻击力。"),
        "stats": (1, 1, 2, "RARE"), "race": "Murloc", "mechanics": [],
        "murloc_summon_attack": 1,
    },
    "EX1_507": {
        "enUS": ("Murloc Warleader", "ALL other Murlocs have +2/+1."),
        "zhCN": ("鱼人领军", "所有其他鱼人获得+2/+1。"),
        "stats": (3, 3, 3, "EPIC"), "race": "Murloc", "mechanics": ["AURA"],
        "race_other_attack_aura": 2, "race_other_health_aura": 1,
    },
    "EX1_103": {
        "enUS": ("Coldlight Seer", "<b>Battlecry:</b> Give ALL other Murlocs +2 Health."),
        "zhCN": ("寒光先知", "<b>战吼：</b>使所有其他鱼人获得+2生命值。"),
        "stats": (3, 2, 3, "RARE"), "race": "Murloc", "mechanics": ["BATTLECRY"],
        "effects": [{"op": "BuffOtherMurlocsHealth", "amount": 2}],
    },
    "NEW1_027": {
        "enUS": ("Southsea Captain", "Your other Pirates have +1/+1."),
        "zhCN": ("南海船长", "你的其他海盗获得+1/+1。"),
        "stats": (3, 3, 3, "EPIC"), "race": "Pirate", "mechanics": ["AURA"],
        "race_other_attack_aura": 1, "race_other_health_aura": 1,
        "race_other_friendly_only": True,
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
        indexed = {item["id"]: item for item in items}
        if len(indexed) != len(items):
            raise SystemExit(f"4944 duplicate source ID in {language}")
        for card_id, spec in SOURCE.items():
            card = indexed.get(card_id)
            cost, attack, health, rarity = spec["stats"]
            if card is None or any((
                (card.get("name"), card.get("text")) != spec[language],
                (card.get("cost"), card.get("attack"), card.get("health"), card.get("rarity"))
                != (cost, attack, health, rarity),
                card.get("race") != spec["race"].upper(),
                card.get("mechanics", []) != spec["mechanics"],
                card.get("playRequirements", {}) != {},
                card.get("type") != "MINION", card.get("collectible") is not True,
                card.get("playerClass", "NEUTRAL") != "NEUTRAL",
            )):
                raise SystemExit(f"4944 {card_id} mismatch in {language}")
        for card_id, race in EXISTING_RACES.items():
            if indexed.get(card_id, {}).get("race") != race.upper():
                raise SystemExit(f"4944 {card_id} race mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    existing = {card["id"]: card for card in cards}
    if len(existing) != len(cards) or set(SOURCE).intersection(existing):
        raise SystemExit("v14 cards duplicate previous catalog")
    for card_id, race in EXISTING_RACES.items():
        if card_id not in existing or existing[card_id].get("race") is not None:
            raise SystemExit(f"v13 tribal card drift: {card_id}")
        existing[card_id]["race"] = race
    for card_id, spec in SOURCE.items():
        cost, attack, health, rarity = spec["stats"]
        definition = dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"}, kind="Minion", cost=cost, attack=attack,
                          health=health, durability=0, collectible=True, rarity=rarity.title(),
                          keywords=[], effects=spec.get("effects", []), race=spec["race"])
        for field in ("race_other_attack_aura", "race_other_health_aura",
                      "race_other_friendly_only", "murloc_summon_attack"):
            if field in spec:
                definition[field] = spec[field]
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v79",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v79 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v78 frozen")


if __name__ == "__main__":
    main()
