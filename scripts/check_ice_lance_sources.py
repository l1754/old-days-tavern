"""Pinned Ice Lance definition; JSON + four XML archives."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Freeze</b> a character. If it was already <b>Frozen</b>, deal $4 damage instead."
ZH="使一个角色<b>冻结</b>，如果它已经被<b>冻结</b>，则改为对其造成$4点伤害。"
def check(root=ROOT):
    source=root/"content/sources"; hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS","zhCN"]:
        name=f"4944.{locale}.cards.json";data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name]
        c=next(c for c in json.loads(data) if c["id"]=="CS2_031")
        assert (c["cost"],c["playerClass"],c["type"],c["rarity"],c["collectible"],c["mechanics"])==(1,"MAGE","SPELL","COMMON",True,["FREEZE"])
        assert c["text"]==(EN if locale=="enUS" else ZH)
        assert c["playRequirements"]=={"REQ_TARGET_TO_PLAY":0}
        if locale=="zhCN":assert c["name"]=="冰枪术"
    for build in ["6284","7234","8416","9786"]:
        name=f"{build}.CardDefs.xml";data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name]
        c=next(c for c in ET.fromstring(data) if c.get("CardID")=="CS2_031");tags={t.get("name"):t for t in c.findall("Tag")}
        assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(COST=1,CARD_SET=3,CLASS=4,FACTION=3,CARDTYPE=5,RARITY=1,FREEZE=1,AttackVisualType=1,DevState=2,COLLECTIBLE=1)
        assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
        assert tags["CARDNAME"].findtext("zhCN")=="冰枪术"
    print("Verified Ice Lance: 4944 bilingual + four XML archives")
if __name__=="__main__":check()
