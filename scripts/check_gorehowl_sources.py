"""Pinned 4944 bilingual and four XML gates for Gorehowl."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="Attacking a minion costs 1 Attack instead of 1 Durability."
ZH="攻击随从不会消耗耐久度，改为降低1点攻击力。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 for loc in ["enUS","zhCN"]:
  name=f"4944.{loc}.cards.json";data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name];c=next(c for c in json.loads(data) if c["id"]=="EX1_411")
  assert(c["cost"],c["attack"],c["durability"],c["playerClass"],c["rarity"],c["type"],c["collectible"])==(7,7,1,"WARRIOR","EPIC","WEAPON",True)
  assert c["text"]==(EN if loc=="enUS" else ZH) and not c.get("mechanics")
  if loc=="zhCN":assert c["name"]=="血吼"
 for b in ["6284","7234","8416","9786"]:
  name=f"{b}.CardDefs.xml";data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name];c=next(c for c in ET.fromstring(data) if c.get("CardID")=="EX1_411");t={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(v.get("value")) for n,v in t.items() if v.get("type")=="Int"}==dict(ATK=7,COST=7,CARD_SET=3,DURABILITY=1,CLASS=10,FACTION=3,CARDTYPE=7,RARITY=4,AttackVisualType=1,COLLECTIBLE=1)
  assert t["CARDTEXT_INHAND"].findtext("enUS")==EN and t["CARDTEXT_INHAND"].findtext("zhCN")==ZH
 print("Verified Gorehowl 4944 bilingual + four XML archives")
if __name__=="__main__":check()
