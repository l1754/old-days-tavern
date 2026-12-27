"""Generate archive-verified Classic neutral triggers and battlecries as v78."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v12"
RELEASE = "classic-4944-classes-v13"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "7842a542ddd2ebaf8c87229dca72847d8e4395daF6a84611fbaccaf8a9a52a3c",
    f"content/releases/{PREVIOUS}.json": "cca6b6772316c8ac38f4cf26ae476021008fdf5d4af2d6ac79f81bac8461351f",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SOURCE = {
    "EX1_595": {
        "enUS": ("Cult Master", "Whenever one of your other minions dies, draw a card."),
        "zhCN": ("诅咒教派领袖", "每当你的其他随从死亡时，抽一张牌。"),
        "stats": (4, 4, 2, "COMMON"), "mechanics": [], "requirements": {},
        "friendly_minion_death_draw": 1,
    },
    "EX1_059": {
        "enUS": ("Crazed Alchemist", "<b>Battlecry:</b> Swap the Attack and Health of a minion."),
        "zhCN": ("疯狂的炼金师", "<b>战吼：</b>使一个随从的攻击力和生命值互换。"),
        "stats": (2, 2, 2, "RARE"), "mechanics": ["BATTLECRY"],
        "requirements": {"REQ_MINION_TARGET": 0, "REQ_TARGET_IF_AVAILABLE": 0},
        "effects": [{"op": "SwapMinionAttackHealth"}], "targeting": {"kind": "Minion", "requirement": "IfAvailable"},
    },
    "EX1_089": {
        "enUS": ("Arcane Golem", "<b>Charge</b>. <b>Battlecry:</b> Give your opponent a Mana Crystal."),
        "zhCN": ("奥术傀儡", "<b>冲锋</b>，<b>战吼：</b>使你的对手获得一个法力水晶。"),
        "stats": (3, 4, 2, "RARE"), "mechanics": ["BATTLECRY", "CHARGE"], "requirements": {},
        "effects": [{"op": "GrantOpponentManaCrystal"}], "keywords": ["Charge"],
    },
    "EX1_049": {
        "enUS": ("Youthful Brewmaster", "<b>Battlecry:</b> Return a friendly minion from the battlefield to your hand."),
        "zhCN": ("年轻的酒仙", "<b>战吼：</b>使一个友方随从从战场上移回你的手牌。"),
        "stats": (2, 3, 2, "COMMON"), "mechanics": ["BATTLECRY"],
        "requirements": {"REQ_FRIENDLY_TARGET": 0, "REQ_MINION_TARGET": 0, "REQ_NONSELF_TARGET": 0, "REQ_TARGET_IF_AVAILABLE": 0},
        "effects": [{"op": "ReturnOtherFriendlyMinionToHand"}], "targeting": {"kind": "Minion", "requirement": "IfAvailable"},
    },
    "EX1_057": {
        "enUS": ("Ancient Brewmaster", "<b>Battlecry:</b> Return a friendly minion from the battlefield to your hand."),
        "zhCN": ("年迈的酒仙", "<b>战吼：</b>使一个友方随从从战场上移回你的手牌。"),
        "stats": (4, 5, 4, "COMMON"), "mechanics": ["BATTLECRY"],
        "requirements": {"REQ_FRIENDLY_TARGET": 0, "REQ_MINION_TARGET": 0, "REQ_NONSELF_TARGET": 0, "REQ_TARGET_IF_AVAILABLE": 0},
        "effects": [{"op": "ReturnOtherFriendlyMinionToHand"}], "targeting": {"kind": "Minion", "requirement": "IfAvailable"},
    },
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected.lower():
            raise SystemExit(f"Frozen input drift: {relative}")
    for language in ("enUS", "zhCN"):
        items = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        for card_id, spec in SOURCE.items():
            matches = [item for item in items if item["id"] == card_id]
            if len(matches) != 1:
                raise SystemExit(f"4944 {card_id} count mismatch in {language}")
            card = matches[0]
            cost, attack, health, rarity = spec["stats"]
            name, text = spec[language]
            if any((card.get("name") != name, card.get("text") != text,
                    card.get("cost") != cost, card.get("attack") != attack,
                    card.get("health") != health, card.get("rarity") != rarity,
                    card.get("mechanics", []) != spec["mechanics"],
                    card.get("playRequirements", {}) != spec["requirements"],
                    card.get("type") != "MINION", card.get("collectible") is not True,
                    card.get("playerClass", "NEUTRAL") != "NEUTRAL")):
                raise SystemExit(f"4944 {card_id} mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    for card_id in SOURCE:
        if any(card["id"] == card_id for card in cards):
            raise SystemExit(f"{card_id} already present")
    for card_id, spec in SOURCE.items():
        cost, attack, health, rarity = spec["stats"]
        definition = dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"}, kind="Minion", cost=cost, attack=attack,
                          health=health, durability=0, collectible=True, rarity=rarity.title(),
                          keywords=spec.get("keywords", []), effects=spec.get("effects", []))
        for field in ("friendly_minion_death_draw", "targeting"):
            if field in spec:
                definition[field] = spec[field]
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v78",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v78 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v77 frozen")


if __name__ == "__main__":
    main()
