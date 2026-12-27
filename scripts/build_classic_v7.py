"""Generate archive-verified Classic healing and Secret triggers as v72."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v6"
RELEASE = "classic-4944-classes-v7"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "7581a852298210623bc6a08a95cbc3ba876f498979a19b5de1cc43225e9494c7",
    f"content/releases/{PREVIOUS}.json": "5f931cb063dc9f04c49d82f690dfdbe3b35b2c20ee8bb225f674febc40b37b2e",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
CARDS = {
    "EX1_001": {
        "enUS": ("Lightwarden", "Whenever a character is healed, gain +2 Attack."),
        "zhCN": ("圣光护卫者", "每当一个角色获得治疗时，便获得+2攻击力。"),
        "healed_character_attack": 2,
    },
    "EX1_080": {
        "enUS": ("Secretkeeper", "Whenever a <b>Secret</b> is played, gain +1/+1."),
        "zhCN": ("奥秘守护者", "每当有一张<b>奥秘</b>牌被使用时，便获得+1/+1。"),
        "secret_play_stats": 1,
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
        for card_id, spec in CARDS.items():
            card = next(item for item in items if item["id"] == card_id)
            if any((card.get("name") != spec[language][0], card.get("text") != spec[language][1],
                    card.get("cost") != 1, card.get("attack") != 1, card.get("health") != 2,
                    card.get("rarity") != "RARE", card.get("type") != "MINION",
                    card.get("set") != "EXPERT1", card.get("collectible") is not True,
                    card.get("playerClass", "NEUTRAL") != "NEUTRAL",
                    card.get("mechanics") is not None, card.get("playRequirements") is not None)):
                raise SystemExit(f"4944 {card_id} mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    for card_id, spec in CARDS.items():
        if any(card["id"] == card_id for card in cards):
            raise SystemExit(f"{card_id} already present")
        cards.append(dict(id=card_id, revision="4944-r1", name=spec["zhCN"][0],
                          **{"class": "Neutral"}, kind="Minion", cost=1, attack=1, health=2,
                          durability=0, collectible=True, rarity="Rare", keywords=[], effects=[],
                          **{key: value for key, value in spec.items() if key not in ("enUS", "zhCN")}))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v72",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v72 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v71 frozen")


if __name__ == "__main__":
    main()
