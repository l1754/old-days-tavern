"""Generate three archive-verified 4944 start-of-turn neutral minions.

The v68 catalog is immutable. The new trigger timing belongs only to v69.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v3"
RELEASE = "classic-4944-classes-v4"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "873781d50e102d124ce1bcc9ee8153345ede173ce0f6033bc3c2252a6ac3202f",
    f"content/releases/{PREVIOUS}.json": "4aea85005a5bfd24e5e50b5f7e06423e800edb21641d2d962297bd6372fe755a",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SPECS = [
    ("EX1_102", "攻城车", "Demolisher", 3, 1, 4, "RARE",
     "At the start of your turn, deal 2 damage to a random enemy.",
     "在你的回合开始时，对一个随机敌人造成2点伤害。",
     {"op": "DamageRandomEnemyCharacter", "amount": 2}),
    ("EX1_557", "纳特·帕格", "Nat Pagle", 2, 0, 4, "LEGENDARY",
     "At the start of your turn, you have a 50% chance to draw an extra card.",
     "在你的回合开始时，你有50%的几率额外抽一张牌。",
     {"op": "DrawWithHalfChance"}),
    ("NEW1_021", "末日预言者", "Doomsayer", 2, 0, 7, "EPIC",
     "At the start of your turn, destroy ALL minions.",
     "在你的回合开始时，消灭所有随从。",
     {"op": "DestroyAllMinions"}),
]
RARITY = {"RARE": "Rare", "LEGENDARY": "Legendary", "EPIC": "Epic"}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"Frozen input drift: {relative}")
    source = {}
    for language in ("enUS", "zhCN"):
        source[language] = {
            c["id"]: c
            for c in json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        }
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    old_ids = {c["id"] for c in cards}
    for id, name, en_name, cost, attack, health, rarity, en_text, zh_text, effect in SPECS:
        en, zh = source["enUS"][id], source["zhCN"][id]
        if id in old_ids:
            raise SystemExit(f"Card already in frozen catalog: {id}")
        for c, expected_name, expected_text in ((en, en_name, en_text), (zh, name, zh_text)):
            if any((c.get("name") != expected_name, c.get("text") != expected_text,
                    c.get("cost") != cost, c.get("attack") != attack,
                    c.get("health") != health, c.get("rarity") != rarity,
                    c.get("type") != "MINION", c.get("collectible") is not True,
                    c.get("playerClass", "NEUTRAL") != "NEUTRAL")):
                raise SystemExit(f"4944 {id} does not match verified {expected_name}")
        cards.append(dict(id=id, revision="4944-r1", name=name, **{"class": "Neutral"},
                          kind="Minion", cost=cost, attack=attack, health=health,
                          durability=0, collectible=True, rarity=RARITY[rarity],
                          keywords=[], effects=[], start_of_turn=[effect]))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v69",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v69 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v68 frozen")


if __name__ == "__main__":
    main()
