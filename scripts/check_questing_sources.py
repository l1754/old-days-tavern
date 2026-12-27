"""Pinned Questing Adventurer identity and own card play stat trigger."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="Whenever you play a card, gain +1/+1."
ZH="每当你使用一张牌时，便获得+1/+1。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="EX1_044")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c.get("mechanics",[]))==(3,2,2,"RARE","MINION",[])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Questing Adventurer" if locale=="enUS" else "任务达人")
  assert c["text"]==(EN if locale=="enUS" else ZH) and not c.get("playRequirements")
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="EX1_044")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(TRIGGER_VISUAL=1,HEALTH=2,ATK=2,COST=3,CARD_SET=3,FACTION=2,CARDTYPE=4,RARITY=3,AttackVisualType=6,COLLECTIBLE=1)
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
  assert not list(c.iter("PlayRequirement"))
 print("Verified Questing Adventurer bilingual 4944 and four XML/SHA metadata")
if __name__=="__main__":check()
