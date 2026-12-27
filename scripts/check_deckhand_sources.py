"""Pinned Southsea Deckhand identity and conditional charge."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="Has <b>Charge</b> while you have a weapon equipped."
ZH="当你装备一把武器时，该随从获得<b>冲锋</b>。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="CS2_146")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c.get("mechanics",[]))==(1,2,1,"COMMON","MINION",[])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Southsea Deckhand" if locale=="enUS" else "南海船工")
  assert c["text"]==(EN if locale=="enUS" else ZH) and not c.get("playRequirements")
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="CS2_146")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(HEALTH=1,ATK=2,COST=1,CARD_SET=3,CARDRACE=23,FACTION=2,CARDTYPE=4,RARITY=1,AttackVisualType=1,COLLECTIBLE=1)
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
  assert not list(c.iter("PlayRequirement"))
 print("Verified Southsea Deckhand bilingual 4944 and four XML/SHA metadata")
if __name__=="__main__":check()
