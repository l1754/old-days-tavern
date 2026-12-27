"""Pinned historical Water Elemental metadata; no gameplay claims."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]


def check(root=ROOT):
    source=root/"content/sources"
    hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS","zhCN"]:
        name=f"4944.{locale}.cards.json"
        data=(source/name).read_bytes()
        assert hashlib.sha256(data).hexdigest()==hashes[name]
        card=next(c for c in json.loads(data) if c["id"]=="CS2_033")
        assert (card["cost"],card["attack"],card["health"],card["rarity"])==(4,3,6,"COMMON")
        assert card["type"]=="MINION" and card["playerClass"]=="MAGE" and card["collectible"]
        assert card["mechanics"]==["FREEZE"]
        if locale=="enUS":assert card["text"]=="<b>Freeze</b> any character damaged by this minion."
    expected=dict(HEALTH=6,ATK=3,COST=4,CARD_SET=2,CLASS=4,FACTION=3,CARDTYPE=4,RARITY=1,FREEZE=1,AttackVisualType=1,DevState=2,COLLECTIBLE=1)
    for build in ["6284","7234","8416","9786"]:
        name=f"{build}.CardDefs.xml";data=(source/name).read_bytes()
        assert hashlib.sha256(data).hexdigest()==hashes[name]
        card=next(c for c in ET.fromstring(data) if c.get("CardID")=="CS2_033")
        tags={t.get("name"):t for t in card.findall("Tag")}
        assert {k:int(t.get("value")) for k,t in tags.items() if t.get("type")=="Int"}==expected
        assert tags["CARDNAME"].findtext("zhCN")=="水元素"
        assert tags["CARDTEXT_INHAND"].findtext("enUS")=="<b>Freeze</b> any character damaged by this minion."
        print(f"Verified {build}: Water Elemental 4 mana 3/6 Common, damage freeze")


if __name__=="__main__":check()
