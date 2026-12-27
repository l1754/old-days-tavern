"""Pinned The Black Knight card identity, enemy taunt minion targeting."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Battlecry:</b> Destroy an enemy minion with <b>Taunt</b>."
ZH="<b>战吼：</b>消灭一个具有<b>嘲讽</b>的随从。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="EX1_002")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c["mechanics"])==(6,4,5,"LEGENDARY","MINION",["BATTLECRY"])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("The Black Knight" if locale=="enUS" else "黑骑士")
  assert c["text"]==(EN if locale=="enUS" else ZH)
  assert c["playRequirements"]==dict(REQ_ENEMY_TARGET=0,REQ_MINION_TARGET=0,REQ_MUST_TARGET_TAUNTER=0,REQ_TARGET_IF_AVAILABLE=0)
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="EX1_002")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(HEALTH=5,ATK=4,COST=6,ELITE=1,CARD_SET=3,CARDTYPE=4,RARITY=5,BATTLECRY=1,COLLECTIBLE=1)
  assert [(r.get("reqID"),r.get("param")) for r in c.iter("PlayRequirement")]==[("1",""),("3",""),("46",""),("22","")]
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")=="<b>战吼：</b>消灭一个具有<b>嘲讽</b>的敌方随从。"
 print("Verified The Black Knight bilingual 4944 and four XML/SHA enemy taunt requirements")
if __name__=="__main__":check()
