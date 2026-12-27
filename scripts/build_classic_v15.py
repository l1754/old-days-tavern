"""Generate and verify archive-backed Classic v15 tribal content (rules v80)."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v14"
RELEASE = "classic-4944-classes-v15"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "106ffc12f6e1195df6656d1e424c4a0639965148eb0e41677075860cae907f79",
    f"content/releases/{PREVIOUS}.json": "1ed5ca615123a2067900ca0ab58c8395b6670f11b4b58cafa2b3347671e2b2ae",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
BEAST_IDS = {
    "CS2_119", "CS2_120", "CS2_125", "CS2_127", "CS2_169", "CS2_171",
    "CS2_172", "CS2_201", "CS2_203", "CS2_boar", "CS2_tk1", "EX1_009",
    "EX1_017", "EX1_028", "EX1_162", "EX1_170", "EX1_577", "NEW1_041",
    "EX1_014",
}
SOURCE = {
    "NEW1_016": {
        "enUS": ("Captain's Parrot", "<b>Battlecry:</b> Put a random Pirate from your deck into your hand."),
        "zhCN": ("船长的鹦鹉", "<b>战吼：</b>随机从你的牌库中将一张海盗牌置入你的手牌。"),
        "stats": (2, 1, 1, "EPIC"), "race": "BEAST", "mechanics": ["BATTLECRY"],
        "requirements": {}, "effects": [{"op": "DrawRandomPirateFromDeck"}],
    },
    "NEW1_017": {
        "enUS": ("Hungry Crab", "<b>Battlecry:</b> Destroy a Murloc and gain +2/+2."),
        "zhCN": ("鱼人杀手蟹", "<b>战吼：</b>消灭一个鱼人，并获得+2/+2。"),
        "stats": (1, 1, 2, "EPIC"), "race": "BEAST", "mechanics": ["BATTLECRY"],
        "requirements": {"REQ_TARGET_IF_AVAILABLE": 0, "REQ_TARGET_WITH_RACE": 14},
        "effects": [{"op": "DestroyMurlocAndGainStats", "attack": 2, "health": 2}],
        "targeting": {"kind": "Minion", "requirement": "IfAvailable"},
    },
    "EX1_062": {
        "enUS": ("Old Murk-Eye", "<b>Charge</b>. Has +1 Attack for each other Murloc on the battlefield."),
        "zhCN": ("老瞎眼", "<b>冲锋</b>，在战场上每有一个其他鱼人便获得+1攻击力。"),
        "stats": (4, 2, 4, "LEGENDARY"), "race": "MURLOC", "mechanics": ["CHARGE"],
        "requirements": {}, "keywords": ["Charge"], "murloc_other_attack_aura": 1,
    },
    "EX1_076": {
        "enUS": ("Pint-Sized Summoner", "The first minion you play each turn costs (1) less."),
        "zhCN": ("小个子召唤师", "你每个回合使用的第一张随从牌的法力值消耗减少（1）点。"),
        "stats": (2, 2, 2, "RARE"), "race": None, "mechanics": ["AURA"],
        "requirements": {}, "first_minion_cost_discount": 1,
    },
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"Frozen input drift: {relative}")
    sources = {}
    for language in ("enUS", "zhCN"):
        items = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        indexed = {item["id"]: item for item in items}
        if len(indexed) != len(items):
            raise SystemExit(f"4944 duplicate source ID in {language}")
        sources[language] = indexed
        for card_id, spec in SOURCE.items():
            card = indexed.get(card_id)
            cost, attack, health, rarity = spec["stats"]
            if card is None or any((
                (card.get("name"), card.get("text")) != spec[language],
                (card.get("cost"), card.get("attack"), card.get("health"), card.get("rarity"))
                != (cost, attack, health, rarity),
                card.get("race") != spec["race"],
                card.get("mechanics", []) != spec["mechanics"],
                card.get("playRequirements", {}) != spec["requirements"],
                card.get("type") != "MINION", card.get("collectible") is not True,
                card.get("playerClass", "NEUTRAL") != "NEUTRAL",
            )):
                raise SystemExit(f"4944 {card_id} mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    existing = {card["id"]: card for card in cards}
    if len(cards) != len(existing) or len(cards) != 230 or set(SOURCE) & existing.keys():
        raise SystemExit("v15 previous catalog drift")
    for language, indexed in sources.items():
        found = {card_id for card_id, card in existing.items()
                 if card["kind"] == "Minion" and indexed.get(card_id, {}).get("race") == "BEAST"}
        if found != BEAST_IDS:
            raise SystemExit(f"4944 existing Beast IDs mismatch in {language}: {found ^ BEAST_IDS}")
        for card_id, card in existing.items():
            if card.get("race") in ("Murloc", "Pirate") and indexed.get(card_id, {}).get("race") != card["race"].upper():
                raise SystemExit(f"4944 existing tribal race mismatch: {language}/{card_id}")
    for card_id in BEAST_IDS:
        if existing[card_id].get("race") is not None:
            raise SystemExit(f"v14 Beast race already set: {card_id}")
        existing[card_id]["race"] = "Beast"
    for card_id, spec in SOURCE.items():
        cost, attack, health, rarity = spec["stats"]
        definition = dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"}, kind="Minion", cost=cost, attack=attack,
                          health=health, durability=0, collectible=True, rarity=rarity.title(),
                          keywords=spec.get("keywords", []), effects=spec.get("effects", []))
        if spec["race"] is not None:
            definition["race"] = spec["race"].title()
        for field in ("targeting", "murloc_other_attack_aura", "first_minion_cost_discount"):
            if field in spec:
                definition[field] = spec[field]
        cards.append(definition)
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v80",
                    card_ids=[card["id"] for card in cards])
    assert len(cards) == 234 and len(set(manifest["card_ids"])) == 234
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v80 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v79 frozen")


if __name__ == "__main__":
    main()
