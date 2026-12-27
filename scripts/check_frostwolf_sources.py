"""Pinned Frostwolf Warlord identity and scaling battlecry."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Battlecry:</b> Gain +1/+1 for each other friendly minion on the battlefield."
ZH="<b>战吼：</b>战场上每有一个其他友方随从，便获得+1/+1。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="CS2_226")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c["mechanics"])==(5,4,4,"COMMON","MINION",["BATTLECRY"])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Frostwolf Warlord" if locale=="enUS" else "霜狼督军")
  assert c["text"]==(EN if locale=="enUS" else ZH) and not c.get("playRequirements")
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="CS2_226")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(HEALTH=4,ATK=4,COST=5,CARD_SET=2,FACTION=1,CARDTYPE=4,RARITY=1,BATTLECRY=1,AttackVisualType=1,COLLECTIBLE=1)
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
  assert not list(c.iter("PlayRequirement"))
 print("Verified Frostwolf Warlord bilingual 4944 and four XML/SHA metadata")
if __name__=="__main__":check()
