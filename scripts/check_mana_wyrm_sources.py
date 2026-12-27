"""Offline historical data gate for Mana Wyrm; not a gameplay implementation."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]


def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS", "zhCN"]:
        name = f"4944.{locale}.cards.json"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        card = next(c for c in json.loads(data) if c["id"] == "NEW1_012")
        assert (card["cost"], card["attack"], card["health"], card["rarity"]) == (1, 1, 3, "COMMON")
        assert card["type"] == "MINION" and card["playerClass"] == "MAGE" and card["collectible"]
        if locale == "enUS":
            assert card["text"] == "Whenever you cast a spell, gain +1 Attack."
    expected = dict(TRIGGER_VISUAL=1, HEALTH=3, ATK=1, COST=1, CARD_SET=3,
                    CLASS=4, CARDTYPE=4, RARITY=1, COLLECTIBLE=1)
    for build in ["6284", "7234", "8416", "9786"]:
        name = f"{build}.CardDefs.xml"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        card = next(c for c in ET.fromstring(data) if c.get("CardID") == "NEW1_012")
        tags = {t.get("name"): t for t in card.findall("Tag")}
        assert {k: int(t.get("value")) for k, t in tags.items() if t.get("type") == "Int"} == expected
        assert tags["CARDNAME"].findtext("zhCN") == "法力浮龙"
        assert tags["CARDTEXT_INHAND"].findtext("enUS") == "Whenever you cast a spell, gain +1 Attack."
        print(f"Verified {build}: Mana Wyrm 1 mana 1/3, Common, spell-cast trigger")


if __name__ == "__main__":
    check()
