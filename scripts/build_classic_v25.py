"""Generate archive-backed Classic v25 Swipe without touching v24."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v24"
RELEASE = "classic-4944-classes-v25"
CARD = "CS2_012"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "2a1aa089fceb7aee5b6944462dad88228323e383440b0efa0ea54dbe21bb4e73",
    f"content/releases/{PREVIOUS}.json": "9983c81ed270cec60641a8bb719fa4ba3dd161e3889bdd0c902a388668699e4a",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
EXPECTED = dict(cost=4, type="SPELL", rarity="COMMON", set="CORE", playerClass="DRUID", collectible=True, playRequirements={"REQ_ENEMY_TARGET": 0, "REQ_TARGET_TO_PLAY": 0})
WORDS = {
    "enUS": ("Swipe", "Deal $4 damage to an enemy and $1 damage to all other enemies."),
    "zhCN": ("横扫", "对一个敌人造成$4点伤害，并对所有其他敌人造成$1点伤害。"),
}

def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected_hash in FROZEN.items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected_hash:
            raise SystemExit(f"Frozen input drift: {relative}")
    archives = {}
    for language in WORDS:
        archive = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        if len({card["id"] for card in archive}) != len(archive):
            raise SystemExit(f"Duplicate archive ID: {language}")
        source = next(card for card in archive if card["id"] == CARD)
        for field, value in EXPECTED.items():
            if source.get(field) != value:
                raise SystemExit(f"{language}/{CARD} {field}: {source.get(field)!r} != {value!r}")
        if (source.get("name"), source.get("text")) != WORDS[language]:
            raise SystemExit(f"{language}/{CARD} wording drift")
        archives[language] = source
    cards = json.loads((ROOT / f"content/cards/{PREVIOUS}.json").read_text(encoding="utf-8"))
    if len(cards) != 270 or len({card["id"] for card in cards}) != 270 or any(card["id"] == CARD for card in cards):
        raise SystemExit("v24 catalog drift")
    source = archives["zhCN"]
    cards.append(dict(id=CARD, revision="4944-r1", name=source["name"], **{"class": "Druid"},
                      kind="Spell", cost=source["cost"], attack=0, health=0, durability=0,
                      collectible=True, rarity="Common", keywords=[],
                      effects=[{"op": "SwipeEnemyCharacters", "primary": 4, "others": 1}],
                      targeting={"kind": "Character", "requirement": "Required"}))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v88", card_ids=[card["id"] for card in cards])
    if len(cards) != 271 or len(set(manifest["card_ids"])) != 271:
        raise SystemExit("v25 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v25 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v24 frozen")

if __name__ == "__main__":
    main()
