"""Pinned Gadgetzan Auctioneer identity and era-specific mana costs."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="Whenever you cast a spell, draw a card."
ZH="每当你施放一个法术时，抽一张牌。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="EX1_095")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c.get("mechanics",[]))==(5,4,4,"RARE","MINION",[])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Gadgetzan Auctioneer" if locale=="enUS" else "加基森拍卖师")
  assert c["text"]==(EN if locale=="enUS" else ZH) and not c.get("playRequirements")
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="EX1_095")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(TRIGGER_VISUAL=1,HEALTH=4,ATK=4,COST=5 if build=="6284" else 6,CARD_SET=3,FACTION=3,CARDTYPE=4,RARITY=3,AttackVisualType=6,COLLECTIBLE=1)
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")== (ZH if build=="6284" else "每当你施放一个法术，抽一张牌。")
  assert not list(c.iter("PlayRequirement"))
 print("Verified Gadgetzan Auctioneer bilingual 4944 and four XML/SHA metadata")
if __name__=="__main__":check()
