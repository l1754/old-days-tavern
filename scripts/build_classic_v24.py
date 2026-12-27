"""Generate archive-backed Classic v24 Savagery without touching v23."""
from __future__ import annotations
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "classic-4944-classes-v23"
RELEASE = "classic-4944-classes-v24"
CARD = "EX1_578"
FROZEN = {
    f"content/cards/{PREVIOUS}.json": "308a08590a9f333550103d4b3f888572db71849eb3a89491bcaee96dbd2f3cf5",
    f"content/releases/{PREVIOUS}.json": "b09e5f504b4d8801ea2fbab3a37080d5c6946d7565f2447ad0c91ac393152d43",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
EXPECTED = dict(cost=1, type="SPELL", rarity="RARE", set="EXPERT1", playerClass="DRUID", collectible=True, playRequirements={"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0})
WORDS = {
    "enUS": ("Savagery", "Deal damage equal to your hero's Attack to a minion."),
    "zhCN": ("野蛮之击", "对一个随从造成等同于你的英雄攻击力的伤害。"),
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
    if len(cards) != 269 or len({card["id"] for card in cards}) != 269 or any(card["id"] == CARD for card in cards):
        raise SystemExit("v23 catalog drift")
    source = archives["zhCN"]
    cards.append(dict(id=CARD, revision="4944-r1", name=source["name"], **{"class": "Druid"},
                      kind="Spell", cost=source["cost"], attack=0, health=0, durability=0,
                      collectible=True, rarity="Rare", keywords=[],
                      effects=[{"op": "DamageEqualToHeroAttack"}],
                      targeting={"kind": "Minion", "requirement": "Required"}))
    manifest = json.loads((ROOT / f"content/releases/{PREVIOUS}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=RELEASE, ruleset_id="classic-slice-rules-v87", card_ids=[card["id"] for card in cards])
    if len(cards) != 270 or len(set(manifest["card_ids"])) != 270:
        raise SystemExit("v24 catalog count drift")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{RELEASE}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v24 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {RELEASE}: {len(cards)} definitions, v23 frozen")

if __name__ == "__main__":
    main()
