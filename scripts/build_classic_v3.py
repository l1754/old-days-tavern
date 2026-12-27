"""Add four archive-verified Classic neutral cards as the v68 nine-class catalog.

The frozen v67 catalog stays byte-identical so recorded replays keep their
identity. Only the pinned 4944 archives may supply names, stats and wording.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
V2 = "classic-4944-classes-v2"
V3 = "classic-4944-classes-v3"
FROZEN = {
    f"content/cards/{V2}.json": "9de635ecfb9b6beeee4bba78af68e7d42e5a8be80746d403382a653cb55402db",
    f"content/releases/{V2}.json": "a39976ddf423e3ded6cb244004dd540b36c1ae7418cab380a00948211636c73d",
}
ARCHIVES = {
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
RARITY = {"COMMON": "Common", "RARE": "Rare", "EPIC": "Epic", "LEGENDARY": "Legendary"}
SPECS = [
    {
        "id": "NEW1_020",
        "name": "狂野炎术师",
        "en_text": "After you cast a spell, deal 1 damage to ALL minions.",
        "zh_text": "每当你施放一个法术时，对所有随从造成1点伤害。",
        "en_cost": 2,
        "en_attack": 3,
        "en_health": 2,
        "rarity": "Rare",
        "extra": {"spell_cast_damage_all_minions": 1},
    },
    {
        "id": "NEW1_026",
        "name": "紫罗兰教师",
        "en_text": "Whenever you cast a spell, summon a 1/1 Violet Apprentice.",
        "zh_text": "每当你施放一个法术时，召唤一个1/1的紫罗兰学徒。",
        "en_cost": 4,
        "en_attack": 3,
        "en_health": 5,
        "rarity": "Rare",
        "extra": {"spell_cast_summon_card": "NEW1_026t"},
    },
    {
        "id": "EX1_055",
        "name": "魔瘾者",
        "en_text": "Whenever you cast a spell, gain +2 Attack this turn.",
        "zh_text": "在本回合中，每当你施放一个法术，便获得+2攻击力。",
        "en_cost": 2,
        "en_attack": 1,
        "en_health": 3,
        "rarity": "Rare",
        "extra": {"spell_cast_temporary_attack": 2},
    },
    {
        "id": "EX1_298",
        "name": "炎魔之王拉格纳罗斯",
        "en_text": "Can't Attack.  At the end of your turn, deal 8 damage to a random enemy.",
        "zh_text": "无法攻击，在你的回合结束时，对一个随机敌人造成8点伤害。",
        "en_cost": 8,
        "en_attack": 8,
        "en_health": 8,
        "rarity": "Legendary",
        "extra": {"end_of_turn": [{"op": "DamageRandomEnemyCharacter", "amount": 8}]},
    },
]
TOKEN = {
    "id": "NEW1_026t",
    "name": "紫罗兰学徒",
    "en_name": "Violet Apprentice",
    "cost": 0,
    "attack": 1,
    "health": 1,
}


def archive_cards() -> tuple[dict, dict]:
    result = []
    for relative, digest in ARCHIVES.items():
        data = (ROOT / relative).read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise SystemExit(f"Pinned archive drift: {relative}")
        result.append({card["id"]: card for card in json.loads(data)})
    return result[0], result[1]


def verified_definitions() -> list[dict]:
    english, chinese = archive_cards()
    cards = [
        dict(
            id=TOKEN["id"],
            revision="4944-r1",
            name=TOKEN["name"],
            **{"class": "Neutral"},
            kind="Minion",
            cost=TOKEN["cost"],
            attack=TOKEN["attack"],
            health=TOKEN["health"],
            durability=0,
            collectible=False,
            keywords=[],
            effects=[],
        )
    ]
    token = english[TOKEN["id"]]
    if (
        token.get("collectible")
        or token.get("cost") != TOKEN["cost"]
        or token.get("attack") != TOKEN["attack"]
        or token.get("health") != TOKEN["health"]
        or token.get("name") != TOKEN["en_name"]
        or chinese[TOKEN["id"]].get("name") != TOKEN["name"]
    ):
        raise SystemExit("Violet Apprentice token drifted from the archive")
    for spec in SPECS:
        source = english[spec["id"]]
        localized = chinese[spec["id"]]
        mechanics = source.get("mechanics") or []
        expected_keywords = ["CantAttack"] if "CANT_ATTACK" in mechanics else []
        if (
            source.get("cost") != spec["en_cost"]
            or source.get("attack") != spec["en_attack"]
            or source.get("health") != spec["en_health"]
            or RARITY.get(source.get("rarity", "")) != spec["rarity"]
            or source.get("collectible") is not True
            or source.get("type") != "MINION"
            or source.get("playerClass", "NEUTRAL") != "NEUTRAL"
            or (source.get("text") or "").strip() != spec["en_text"]
            or (localized.get("text") or "").strip() != spec["zh_text"]
            or localized.get("name") != spec["name"]
        ):
            raise SystemExit(f"{spec['id']} does not match the pinned 4944 archive")
        card = dict(
            id=spec["id"],
            revision="4944-r1",
            name=spec["name"],
            **{"class": "Neutral"},
            kind="Minion",
            cost=spec["en_cost"],
            attack=spec["en_attack"],
            health=spec["en_health"],
            durability=0,
            collectible=True,
            rarity=spec["rarity"],
            keywords=expected_keywords,
            effects=[],
        )
        card.update(spec["extra"])
        cards.append(card)
    return cards


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        actual = hashlib.sha256((ROOT / relative).read_bytes()).hexdigest()
        if actual != expected:
            raise SystemExit(f"Frozen v67 catalog drift: {relative}")
    cards = json.loads((ROOT / f"content/cards/{V2}.json").read_text(encoding="utf-8"))
    if any(card["id"] in {spec["id"] for spec in SPECS} | {TOKEN["id"]} for card in cards):
        raise SystemExit("A batch card already exists in v67")
    cards += verified_definitions()
    manifest = json.loads(
        (ROOT / f"content/releases/{V2}.json").read_text(encoding="utf-8")
    )
    manifest.update(
        release_id=V3,
        ruleset_id="classic-slice-rules-v68",
        card_ids=[card["id"] for card in cards],
    )
    output = {
        ROOT / f"content/cards/{V3}.json": (
            json.dumps(cards, ensure_ascii=False, indent=2) + "\n"
        ).encode("utf-8"),
        ROOT / f"content/releases/{V3}.json": (
            json.dumps(manifest, ensure_ascii=False, indent=2) + "\n"
        ).encode("utf-8"),
    }
    for path, data in output.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v68 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(
        f"{'Checked' if check else 'Generated'} {V3}: v67 frozen, "
        f"{len(cards)} definitions (+{len(SPECS)} collectible, +1 token)"
    )


if __name__ == "__main__":
    main()
