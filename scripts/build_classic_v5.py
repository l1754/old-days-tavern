"""Generate two archive-verified Classic minion-cost aura cards as v70.

The 4944 bilingual archives and both v69 catalog files are pinned immutable.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v4"
RELEASE = "classic-4944-classes-v5"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "51dc3a4a82cb429a1b7490f354f785405dd491d4ccb022f030c4bc51317fc171",
    f"content/releases/{PREVIOUS}.json": "eadc1ba4c13c5266d40fed704089834f932e2302777d06bf6a28e9110d7ec5a5",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SPECS = [
    ("EX1_616", "法力怨魂", "Mana Wraith", 2, 2, 2, "RARE",
     "ALL minions cost (1) more.", "召唤所有随从的法力值消耗增加（1）点。",
     {"global_minion_cost_increase": 1}),
    ("CS2_227", "风险投资公司雇佣兵", "Venture Co. Mercenary", 5, 7, 6, "COMMON",
     "Your minions cost (3) more.", "你的随从牌的法力值消耗增加（3）点。",
     {"friendly_minion_cost_increase": 3}),
]
RARITY = {"RARE": "Rare", "COMMON": "Common"}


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
            card["id"]: card
            for card in json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        }
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    old_ids = {card["id"] for card in cards}
    for id, name, en_name, cost, attack, health, rarity, en_text, zh_text, aura in SPECS:
        en, zh = source["enUS"][id], source["zhCN"][id]
        if id in old_ids:
            raise SystemExit(f"Card already in frozen catalog: {id}")
        for card, expected_name, expected_text in ((en, en_name, en_text), (zh, name, zh_text)):
            if any((card.get("name") != expected_name, card.get("text") != expected_text,
                    card.get("cost") != cost, card.get("attack") != attack,
                    card.get("health") != health, card.get("rarity") != rarity,
                    card.get("type") != "MINION", card.get("collectible") is not True,
                    card.get("playerClass", "NEUTRAL") != "NEUTRAL",
                    card.get("mechanics") != ["AURA"])):
                raise SystemExit(f"4944 {id} does not match verified {expected_name}")
        cards.append(dict(id=id, revision="4944-r1", name=name, **{"class": "Neutral"},
                          kind="Minion", cost=cost, attack=attack, health=health,
                          durability=0, collectible=True, rarity=RARITY[rarity],
                          keywords=[], effects=[], **aura))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v70",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v70 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v69 frozen")


if __name__ == "__main__":
    main()
