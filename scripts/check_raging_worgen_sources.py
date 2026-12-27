"""Pinned Raging Worgen card identity, Enrage attack and Windfury."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Enrage:</b> <b>Windfury</b> and +1 Attack"
ZH="<b>激怒：</b>+1攻击力并具有<b>风怒</b>"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="EX1_412")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c["mechanics"])==(3,3,3,"COMMON","MINION",["ENRAGED"])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Raging Worgen" if locale=="enUS" else "暴怒的狼人")
  assert c["text"]==(EN if locale=="enUS" else ZH)
  assert not c.get("playRequirements")
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="EX1_412")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(HEALTH=3,ATK=3,COST=3,CARD_SET=3,FACTION=3,CARDTYPE=4,RARITY=1,ENRAGED=1,AttackVisualType=1,COLLECTIBLE=1)
  assert [(r.get("reqID"),r.get("param")) for r in c.iter("PlayRequirement")]==[]
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
 print("Verified Raging Worgen bilingual 4944 and four XML/SHA Enrage metadata")
if __name__=="__main__":check()
