"""Pinned Alexstrasza card identity, hero targeting and remaining-health text."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Battlecry:</b> Set a hero's remaining Health to 15."
ZH="<b>战吼：</b>使一个英雄的剩余生命值成为15。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="EX1_561")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c["mechanics"])==(9,8,8,"LEGENDARY","MINION",["BATTLECRY"])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Alexstrasza" if locale=="enUS" else "阿莱克丝塔萨")
  assert c["text"]==(EN if locale=="enUS" else ZH)
  assert c["playRequirements"]==dict(REQ_TARGET_IF_AVAILABLE=0,REQ_HERO_TARGET=0)
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="EX1_561")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(HEALTH=8,ATK=8,COST=9,ELITE=1,CARD_SET=3,CARDRACE=24,FACTION=3,CARDTYPE=4,RARITY=5,BATTLECRY=1,AttackVisualType=3,COLLECTIBLE=1)
  assert [(r.get("reqID"),r.get("param")) for r in c.iter("PlayRequirement")]==[("17",""),("22","")]
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
 print("Verified Alexstrasza bilingual 4944 and four XML/SHA hero remaining-health requirements")
if __name__=="__main__":check()
