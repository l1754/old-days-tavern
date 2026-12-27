"""Pinned Big Game Hunter card identity, minion attack threshold targeting."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Battlecry:</b> Destroy a minion with an Attack of 7 or more."
ZH="<b>战吼：</b>消灭一个攻击力大于或等于7的随从。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="EX1_005")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c["mechanics"])==(3,4,2,"EPIC","MINION",["BATTLECRY"])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Big Game Hunter" if locale=="enUS" else "王牌猎人")
  assert c["text"]==(EN if locale=="enUS" else ZH)
  assert c["playRequirements"]==dict(REQ_TARGET_MIN_ATTACK=7,REQ_MINION_TARGET=0,REQ_TARGET_IF_AVAILABLE=0)
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="EX1_005")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(HEALTH=2,ATK=4,COST=3,CARD_SET=3,CARDTYPE=4,RARITY=4,BATTLECRY=1,COLLECTIBLE=1)
  assert [(r.get("reqID"),r.get("param")) for r in c.iter("PlayRequirement")]==[("1",""),("22",""),("41","7")]
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
 print("Verified Big Game Hunter bilingual 4944 and four XML/SHA minion threshold requirements")
if __name__=="__main__":check()
