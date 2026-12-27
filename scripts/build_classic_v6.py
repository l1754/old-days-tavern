"""Generate archive-verified Classic Blood Knight as its own v71 slice."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v5"
RELEASE = "classic-4944-classes-v6"
CARD_ID = "EX1_590"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "eabea1daa77191a13006398b1e139fc61b9fb0594e1a187d46e50be4cb70c1ff",
    f"content/releases/{PREVIOUS}.json": "0a1bfa4a2e086ca3e19520842e828a6393b42b6705bdb1712141f0cc29d629df",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
SOURCE = {
    "enUS": ("Blood Knight", "<b>Battlecry:</b> All minions lose <b>Divine Shield</b>. Gain +3/+3 for each Shield lost."),
    "zhCN": ("血骑士", "<b>战吼：</b>所有随从失去<b>圣盾</b>。每有一个随从失去圣盾，便获得+3/+3。"),
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"Frozen input drift: {relative}")
    for language, (name, text) in SOURCE.items():
        items = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        card = next(item for item in items if item["id"] == CARD_ID)
        if any((card.get("name") != name, card.get("text") != text,
                card.get("cost") != 3, card.get("attack") != 3, card.get("health") != 3,
                card.get("rarity") != "EPIC", card.get("type") != "MINION",
                card.get("set") != "EXPERT1", card.get("collectible") is not True,
                card.get("playerClass", "NEUTRAL") != "NEUTRAL",
                card.get("mechanics") != ["BATTLECRY"], card.get("playRequirements") is not None)):
            raise SystemExit(f"4944 {CARD_ID} mismatch in {language}")
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    if any(card["id"] == CARD_ID for card in cards):
        raise SystemExit("Blood Knight already present")
    cards.append(dict(id=CARD_ID, revision="4944-r1", name="血骑士", **{"class": "Neutral"},
                      kind="Minion", cost=3, attack=3, health=3, durability=0,
                      collectible=True, rarity="Epic", keywords=[],
                      effects=[{"op": "ConsumeAllDivineShields", "per_shield": 3}]))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v71",
                    card_ids=[card["id"] for card in cards])
    outputs = {
        ROOT / f"content/cards/{RELEASE}.json": (json.dumps(cards, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        ROOT / f"content/releases/{RELEASE}.json": (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
    }
    for path, data in outputs.items():
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v71 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v70 frozen")


if __name__ == "__main__":
    main()
