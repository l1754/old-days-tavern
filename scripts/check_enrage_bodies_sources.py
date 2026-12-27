"""Pinned Tauren Warrior and Angry Chicken Enrage definitions."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
SPECS={
 "EX1_390": (3,2,3,"COMMON",1,"Tauren Warrior","牛头人战士",["ENRAGED","TAUNT"],"<b>Taunt</b>. <b>Enrage:</b> +3 Attack","<b>嘲讽</b>，<b>激怒：</b>+3攻击力。"),
 "EX1_009": (1,1,1,"RARE",3,"Angry Chicken","愤怒的小鸡",["ENRAGED"],"<b>Enrage:</b> +5 Attack.","<b>激怒：</b>+5攻击力。"),
}
def check(root=ROOT):
 source=root/"content/sources"
 hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  cards={c["id"]:c for c in json.loads(read(f"4944.{locale}.cards.json"))}
  for id,(cost,attack,health,rarity,_,en_name,zh_name,mechanics,en,zh) in SPECS.items():
   c=cards[id]
   assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c["mechanics"])==(cost,attack,health,rarity,"MINION",mechanics)
   assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
   assert c["name"]==(en_name if locale=="enUS" else zh_name)
   assert c["text"]==(en if locale=="enUS" else zh)
   assert not c.get("playRequirements")
   if id=="EX1_009":assert c["race"]=="BEAST"
 for build in ["6284","7234","8416","9786"]:
  cards={c.get("CardID"):c for c in ET.fromstring(read(f"{build}.CardDefs.xml"))}
  for id,(cost,attack,health,_,rarity,en_name,zh_name,mechanics,en,zh) in SPECS.items():
   c=cards[id];tags={t.get("name"):t for t in c.findall("Tag")}
   expected=dict(HEALTH=health,ATK=attack,COST=cost,CARD_SET=3,CARDTYPE=4,RARITY=rarity,ENRAGED=1,COLLECTIBLE=1)
   if id=="EX1_390":expected.update(TAUNT=1,FACTION=3,AttackVisualType=1)
   else:expected.update(CARDRACE=20)
   assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==expected
   assert tags["CARDTEXT_INHAND"].findtext("enUS")==en and tags["CARDTEXT_INHAND"].findtext("zhCN")==zh
   assert tags["CARDNAME"].findtext("enUS")==en_name and tags["CARDNAME"].findtext("zhCN")==zh_name
   assert not list(c.iter("PlayRequirement"))
 print("Verified Tauren Warrior/Angry Chicken bilingual 4944 and four XML/SHA metadata")
if __name__=="__main__":check()
