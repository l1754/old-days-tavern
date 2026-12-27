"""Verify shield bodies against pinned bilingual data and four XML archives."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
CARDS={
 "EX1_067": (6,4,2,"RARE",3,["CHARGE","DIVINE_SHIELD"],"Argent Commander","银色指挥官","<b>Charge</b>, <b>Divine Shield</b>","<b>冲锋</b>，<b>圣盾</b>。"),
 "EX1_020": (3,3,1,"COMMON",1,["DIVINE_SHIELD"],"Scarlet Crusader","血色十字军战士","<b>Divine Shield</b>","<b>圣盾</b>")}
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  cards=json.loads(read(f"4944.{locale}.cards.json"))
  for id,(cost,atk,hp,rarity,_,mechanics,en,zh,et,zt) in CARDS.items():
   c=next(c for c in cards if c["id"]==id)
   assert (c["cost"],c["attack"],c["health"],c["rarity"],c["mechanics"])==(cost,atk,hp,rarity,mechanics)
   assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"] and c["type"]=="MINION"
   assert c["name"]==(en if locale=="enUS" else zh) and c["text"]==(et if locale=="enUS" else zt)
   assert not c.get("playRequirements")
 for build in ["6284","7234","8416","9786"]:
  xml=ET.fromstring(read(f"{build}.CardDefs.xml"))
  for id,(cost,atk,hp,_,rarity,mechanics,en,zh,et,zt) in CARDS.items():
   c=next(c for c in xml if c.get("CardID")==id);tags={t.get("name"):t for t in c.findall("Tag")}
   expected=dict(HEALTH=hp,ATK=atk,COST=cost,CARD_SET=3,DIVINE_SHIELD=1,FACTION=3 if id=="EX1_067" else 2,CARDTYPE=4,RARITY=rarity,AttackVisualType=6,COLLECTIBLE=1)
   if id=="EX1_067":expected["CHARGE"]=1
   assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==expected
   assert list(c.iter("PlayRequirement"))==[]
   if build=="9786" and id=="EX1_067":et="<b>Charge</b>\n<b>Divine Shield</b>";zt="<b>冲锋</b>\n<b>圣盾</b>。"
   assert tags["CARDTEXT_INHAND"].findtext("enUS")==et and tags["CARDTEXT_INHAND"].findtext("zhCN")==zt
 print("Verified shield bodies bilingual 4944 and four XML/SHA archives")
if __name__=="__main__":check()
