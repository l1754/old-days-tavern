"""Pinned 4944 and four XML gates for Arcane Missiles."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="Deal $3 damage randomly split among enemy characters."
ZH="造成$3点伤害，随机分配给敌方角色。"
def check(root=ROOT):
    source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
    for loc in ["enUS","zhCN"]:
        name=f"4944.{loc}.cards.json";data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name]
        c=next(c for c in json.loads(data) if c["id"]=="EX1_277")
        assert (c["cost"],c["type"],c["playerClass"],c["rarity"],c["collectible"],c["mechanics"])==(1,"SPELL","MAGE","FREE",True,["ImmuneToSpellpower"])
        assert c["text"]==(EN if loc=="enUS" else ZH) and "playRequirements" not in c
        if loc=="zhCN":assert c["name"]=="奥术飞弹"
    for b in ["6284","7234","8416","9786"]:
        name=f"{b}.CardDefs.xml";data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name]
        c=next(c for c in ET.fromstring(data) if c.get("CardID")=="EX1_277");tags={t.get("name"):t for t in c.findall("Tag")}
        assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(COST=1,CARD_SET=2,CLASS=4,FACTION=3,CARDTYPE=5,RARITY=2,AttackVisualType=1,DevState=2,COLLECTIBLE=1,ImmuneToSpellpower=1)
        assert tags["CARDTEXT_INHAND"].findtext("enUS")== (EN if b in ["6284","7234"] else "Deal $3 damage randomly split among all enemies.")
        assert tags["CARDTEXT_INHAND"].findtext("zhCN")== (ZH if b in ["6284","7234"] else "造成$3点伤害，随机分配到所有敌人身上。")
    print("Verified Arcane Missiles 4944 bilingual and four XML archives")
if __name__=="__main__":check()
