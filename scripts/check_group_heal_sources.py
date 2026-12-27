"""Pinned Darkscale Healer identity and friendly-character scope."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN="<b>Battlecry:</b> Restore 2 Health to all friendly characters."
ZH="<b>战吼：</b>为所有友方角色恢复2点生命值。"
def check(root=ROOT):
 source=root/"content/sources";hashes=json.loads((source/"SHA256.json").read_text(encoding="utf-8"))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ["enUS","zhCN"]:
  c=next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"]=="DS1_055")
  assert (c["cost"],c["attack"],c["health"],c["rarity"],c["type"],c["mechanics"])==(5,4,5,"COMMON","MINION",["BATTLECRY"])
  assert c.get("playerClass","NEUTRAL")=="NEUTRAL" and c["collectible"]
  assert c["name"]==("Darkscale Healer" if locale=="enUS" else "暗鳞治愈者")
  assert c["text"]==(EN if locale=="enUS" else ZH) and not c.get("playRequirements")
 for build in ["6284","7234","8416","9786"]:
  c=next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID")=="DS1_055")
  tags={t.get("name"):t for t in c.findall("Tag")}
  assert {n:int(t.get("value")) for n,t in tags.items() if t.get("type")=="Int"}==dict(HEALTH=5,ATK=4,COST=5,CARD_SET=2,FACTION=3,CARDTYPE=4,RARITY=1,BATTLECRY=1,AttackVisualType=5,DevState=2,COLLECTIBLE=1)
  assert tags["CARDTEXT_INHAND"].findtext("enUS")==EN and tags["CARDTEXT_INHAND"].findtext("zhCN")==ZH
  assert not list(c.iter("PlayRequirement"))
 print("Verified Darkscale Healer bilingual 4944 and four XML/SHA metadata")
if __name__=="__main__":check()
