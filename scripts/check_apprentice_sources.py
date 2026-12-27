"""Pinned historical Sorcerer's Apprentice metadata; no gameplay claims."""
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
        card=next(c for c in json.loads(data) if c["id"]=="EX1_608")
        assert (card["cost"],card["attack"],card["health"],card["rarity"])==(2,3,2,"COMMON")
        assert card["type"]=="MINION" and card["playerClass"]=="MAGE" and card["collectible"]
        assert card["mechanics"]==["AURA"]
        if locale=="enUS":assert card["text"]=="Your spells cost (1) less."
    expected=dict(HEALTH=2,ATK=3,COST=2,CARD_SET=3,CLASS=4,FACTION=3,CARDTYPE=4,RARITY=1,COLLECTIBLE=1,AURA=1)
    for build in ["6284","7234","8416","9786"]:
        name=f"{build}.CardDefs.xml";data=(source/name).read_bytes()
        assert hashlib.sha256(data).hexdigest()==hashes[name]
        card=next(c for c in ET.fromstring(data) if c.get("CardID")=="EX1_608")
        tags={t.get("name"):t for t in card.findall("Tag")}
        assert {k:int(t.get("value")) for k,t in tags.items() if t.get("type")=="Int"}==expected
        assert tags["CARDNAME"].findtext("zhCN")=="巫师学徒"
        assert tags["CARDTEXT_INHAND"].findtext("enUS")=="Your spells cost (1) less."
        print(f"Verified {build}: Apprentice 2 mana 3/2 Common, spell cost aura")


if __name__=="__main__":check()
