"""Pinned classic finishers: validate source bytes before generating content."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
CARDS = {
    "EX1_279": dict(cost=10, rarity="EPIC", type="SPELL", playerClass="MAGE"),
    "CS2_112": dict(cost=5, attack=5, durability=2, rarity="COMMON", type="WEAPON", playerClass="WARRIOR"),
}
TAGS = {
    "EX1_279": dict(COST=10,CARD_SET=3,CLASS=4,FACTION=3,CARDTYPE=5,RARITY=4,AttackVisualType=3,DevState=2,COLLECTIBLE=1),
    "CS2_112": dict(ATK=5,COST=5,CARD_SET=2,DURABILITY=2,CLASS=10,FACTION=3,CARDTYPE=7,RARITY=1,AttackVisualType=6,COLLECTIBLE=1),
}

def check(root=ROOT):
    source=root/"content/sources"
    hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS","zhCN"]:
        name=f"4944.{locale}.cards.json"; data=(source/name).read_bytes()
        assert hashlib.sha256(data).hexdigest()==hashes[name]
        cards={c["id"]:c for c in json.loads(data)}
        for id,expected in CARDS.items():
            c=cards[id]; assert c["collectible"]
            assert {k:c[k] for k in expected}==expected
            if id=="EX1_279":
                assert c["playRequirements"]=={"REQ_TARGET_TO_PLAY":0}
                if locale=="enUS": assert c["text"]=="Deal $10 damage."
    for build in ["6284","7234","8416","9786"]:
        name=f"{build}.CardDefs.xml";data=(source/name).read_bytes()
        assert hashlib.sha256(data).hexdigest()==hashes[name]
        cards={c.get("CardID"):c for c in ET.fromstring(data)}
        for id,expected in TAGS.items():
            tags={t.get("name"):t for t in cards[id].findall("Tag")}
            assert {k:int(t.get("value")) for k,t in tags.items() if t.get("type")=="Int"}==expected
            assert tags["CARDNAME"].findtext("zhCN")==("炎爆术" if id=="EX1_279" else "奥金斧")
            if id=="EX1_279":assert tags["CARDTEXT_INHAND"].findtext("enUS")=="Deal $10 damage."
        print(f"Verified {build}: Pyroblast 10 Epic; Arcanite Reaper 5 mana 5/2 Common")

if __name__=="__main__":check()
