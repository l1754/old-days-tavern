"""Pinned Bloodsail Corsair identity and weapon durability battlecry."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Battlecry:</b> Remove 1 Durability from your opponent's weapon."
ZH="<b>战吼：</b>使对手的武器失去1点耐久度。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="NEW1_025")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c["mechanics"])==(1,1,2,"RARE","MINION",["BATTLECRY"])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Bloodsail Corsair" if locale=="enUS" else "血帆海盗")
  assert c["text"]==(EN if locale=="enUS" else ZH) and not c.get("playRequirements")
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="NEW1_025")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(HEALTH=2,ATK=1,COST=1,CARD_SET=3,CARDRACE=23,CARDTYPE=4,RARITY=3,BATTLECRY=1,COLLECTIBLE=1)
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
  assert not list(c.iter("PlayRequirement"))
 print("Verified Bloodsail Corsair bilingual 4944 and four XML/SHA metadata")
if __name__=="__main__":check()
