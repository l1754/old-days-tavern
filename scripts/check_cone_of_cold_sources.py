"""Pinned Cone of Cold definition; JSON + four XML archives."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Freeze</b> a minion and the minions next to it, and deal $1 damage to them."
ZH="<b>冻结</b>一个随从和其相邻的随从，并对它们造成$1点伤害。"
def check(root=ROOT):
    source=root/"content/sources"; hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS","zhCN"]:
        name=f"4944.{locale}.cards.json";data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name]
        c=next(c for c in json.loads(data) if c["id"]=="EX1_275")
        assert (c["cost"],c["playerClass"],c["type"],c["rarity"],c["collectible"],c["mechanics"])==(4,"MAGE","SPELL","COMMON",True,["FREEZE"])
        assert c["text"]==(EN if locale=="enUS" else ZH)
        assert c["playRequirements"]=={"REQ_TARGET_TO_PLAY":0,"REQ_MINION_TARGET":0}
        if locale=="zhCN":assert c["name"]=="冰锥术"
    for build in ["6284","7234","8416","9786"]:
        name=f"{build}.CardDefs.xml";data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name]
        c=next(c for c in ET.fromstring(data) if c.get("CardID")=="EX1_275");tags={t.get("name"):t for t in c.findall("Tag")}
        assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(COST=4,CARD_SET=3,CLASS=4,FACTION=3,CARDTYPE=5,RARITY=1,FREEZE=1,AttackVisualType=1,DevState=2,COLLECTIBLE=1)
        assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
        assert tags["CARDNAME"].findtext("zhCN")=="冰锥术"
    print("Verified Cone of Cold: 4944 bilingual + four XML archives")
if __name__=="__main__":check()
