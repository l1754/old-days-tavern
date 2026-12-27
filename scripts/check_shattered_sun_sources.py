"""Pin Shattered Sun Cleric metadata and optional friendly-minion battlecry."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
EN = "<b>Battlecry:</b> Give a friendly minion +1/+1."
LATER_EN = EN
ZH = "<b>战吼：</b>使一个友方随从获得+1/+1。"

def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    def read(name):
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name], name
        return data
    for locale in ["enUS", "zhCN"]:
        card = next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"] == "EX1_019")
        assert (card["cost"], card.get("playerClass", "NEUTRAL"), card["rarity"], card["type"], card["collectible"]) == (3, "NEUTRAL", "COMMON", "MINION", True)
        assert (card["attack"],card["health"],card["mechanics"]) == (3,2,["BATTLECRY"])
        assert card["playRequirements"] == {"REQ_FRIENDLY_TARGET": 0, "REQ_MINION_TARGET": 0, "REQ_TARGET_IF_AVAILABLE": 0}
        assert card["text"] == (EN if locale == "enUS" else ZH)
        assert card["name"] == ("Shattered Sun Cleric" if locale == "enUS" else "破碎残阳祭司")
    for build in ["6284", "7234", "8416", "9786"]:
        card = next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID") == "EX1_019")
        assert [(r.get("reqID"), r.get("param")) for r in card.iter("PlayRequirement")] == [("1", ""), ("2", ""), ("22", "")]
        tags = {t.get("name"): t for t in card.findall("Tag")}
        assert {n: int(t.get("value")) for n, t in tags.items() if t.get("type") == "Int"} == dict(HEALTH=2, ATK=3, COST=3, CARD_SET=2, FACTION=3, CARDTYPE=4, RARITY=1, BATTLECRY=1, AttackVisualType=5, COLLECTIBLE=1)
        assert tags["CARDTEXT_INHAND"].findtext("enUS") == (EN if build == "6284" else LATER_EN)
        assert tags["CARDTEXT_INHAND"].findtext("zhCN") == ZH
    print("Verified Shattered Sun Cleric bilingual 4944 + four XML/SHA battlecry requirements")

if __name__ == "__main__":
    check()
