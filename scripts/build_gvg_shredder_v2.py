"""Add archived Piloted Shredder to a new, partial GvG catalog without changing v1 replays."""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from pathlib import Path

from build_gvg_content import SOURCE_SHA

ROOT = Path(__file__).resolve().parents[1]
V1 = "gvg-7234-slice-v1"
V2 = "gvg-7234-slice-v2"
FROZEN = {
    f"content/cards/{V1}.json": "b92e4ff2d762ac4addc93e75480ad596cc4a7d1598edb1cecbb2791bc3a52bb3",
    f"content/releases/{V1}.json": "6fad8a1fdf477549d8f7d3b75ab1c53b5fab8d65441cccde9eb669a971cb7c11",
}
SHREDDER = {
    "id": "GVG_096", "revision": "7234-r1", "name": "载人收割机", "class": "Neutral",
    "kind": "Minion", "cost": 4, "attack": 4, "health": 3, "durability": 0,
    "collectible": True, "rarity": "Common", "keywords": [], "effects": [],
    "deathrattle": [{"op": "SummonRandomMinion", "cost": 2}],
}


def verify_archive() -> None:
    data = (ROOT / "content/sources/7234.CardDefs.xml").read_bytes()
    if hashlib.sha256(data).hexdigest() != SOURCE_SHA:
        raise SystemExit("Pinned 7234 CardDefs.xml drift")
    entity = next(e for e in ET.fromstring(data) if e.get("CardID") == "GVG_096")
    tags = {tag.get("name"): tag for tag in entity.findall("Tag")}
    numbers = {name: int(tag.get("value")) for name, tag in tags.items() if tag.get("type") == "Int"}
    expected = dict(HEALTH=3, ATK=4, COST=4, CARD_SET=13, CARDRACE=17,
                    CARDTYPE=4, RARITY=1, DEATHRATTLE=1, COLLECTIBLE=1)
    if numbers != expected:
        raise SystemExit(f"7234 shredder numerical drift: {numbers}")
    clean = lambda name, locale: re.sub(
        r"\s+", " ", re.sub(r"<[^>]+>", "", tags[name].findtext(locale) or "")
    ).strip()
    for locale, name, text in (
        ("zhCN", "CARDNAME", "载人收割机"),
        ("enUS", "CARDNAME", "Piloted Shredder"),
        ("zhCN", "CARDTEXT_INHAND", "亡语： 随机召唤一个法力值消耗为（2）点的随从。"),
        ("enUS", "CARDTEXT_INHAND", "Deathrattle: Summon a random 2-Cost minion."),
    ):
        if clean(name, locale) != text:
            raise SystemExit(f"7234 shredder {locale} {name} drift")
    if entity.find("Power") is None:
        raise SystemExit("7234 shredder Power definition missing")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for relative, expected in FROZEN.items():
        actual = hashlib.sha256((ROOT / relative).read_bytes()).hexdigest()
        if actual != expected:
            raise SystemExit(f"Frozen GvG v1 drift: {relative}: {actual}")
    verify_archive()
    original = json.loads((ROOT / f"content/cards/{V1}.json").read_text(encoding="utf-8"))
    previous = json.loads((ROOT / "content/cards/tgt-9786-random-summon-v1.json").read_text(encoding="utf-8"))
    shredder = next(card for card in previous if card["id"] == "GVG_096")
    if shredder != SHREDDER or any(card["id"] == "GVG_096" for card in original):
        raise SystemExit("Shredder definition drift or duplicate GvG card")
    cards = [*original, shredder]
    manifest = json.loads((ROOT / f"content/releases/{V1}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=V2, ruleset_id="gvg-slice-rules-v2",
                    card_ids=[card["id"] for card in cards])
    for path, obj in (
        (ROOT / f"content/cards/{V2}.json", cards),
        (ROOT / f"content/releases/{V2}.json", manifest),
    ):
        data = (json.dumps(obj, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"GvG v2 drift: {path}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {V2}: v1 frozen, {len(cards)} partial definitions")


if __name__ == "__main__":
    main()
