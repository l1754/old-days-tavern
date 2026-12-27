"""Pinned historical Battle Rage metadata; no gameplay claims."""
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
        card=next(c for c in json.loads(data) if c["id"]=="EX1_392")
        assert (card["cost"],card["rarity"])==(2,"COMMON")
        assert card["type"]=="SPELL" and card["playerClass"]=="WARRIOR" and card["collectible"]
        assert card["playRequirements"]=={"REQ_MINION_TARGET":0}
        if locale=="enUS":assert card["text"]=="Draw a card for each damaged friendly character."
    expected=dict(COST=2,CARD_SET=3,CLASS=10,FACTION=3,CARDTYPE=5,RARITY=1,AttackVisualType=1,COLLECTIBLE=1)
    for build in ["6284","7234","8416","9786"]:
        name=f"{build}.CardDefs.xml";data=(source/name).read_bytes()
        assert hashlib.sha256(data).hexdigest()==hashes[name]
        card=next(c for c in ET.fromstring(data) if c.get("CardID")=="EX1_392")
        tags={t.get("name"):t for t in card.findall("Tag")}
        assert {k:int(t.get("value")) for k,t in tags.items() if t.get("type")=="Int"}==expected
        assert tags["CARDNAME"].findtext("zhCN")=="战斗怒火"
        assert tags["CARDTEXT_INHAND"].findtext("enUS")=="Draw a card for each damaged friendly character."
        print(f"Verified {build}: Battle Rage 2 mana Common, damaged friendly character draw")


if __name__=="__main__":check()
