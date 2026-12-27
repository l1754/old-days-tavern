"""Pin Brawl metadata, minimum-board requirement and historical text revisions."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
EN = "Destroy all minions except one.  (chosen randomly)"
LATER_EN = "Destroy all minions except one. <i>(chosen randomly)</i>"
ZH = "随机选择一个随从，消灭除了该随从外的所有其他随从。"

def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    def read(name):
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name], name
        return data
    for locale in ["enUS", "zhCN"]:
        card = next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"] == "EX1_407")
        assert (card["cost"], card["playerClass"], card["rarity"], card["type"], card["collectible"]) == (5, "WARRIOR", "EPIC", "SPELL", True)
        assert card["playRequirements"] == {"REQ_MINIMUM_TOTAL_MINIONS": 2}
        assert card["text"] == (EN if locale == "enUS" else ZH)
        assert card["name"] == ("Brawl" if locale == "enUS" else "绝命乱斗")
    for build in ["6284", "7234", "8416", "9786"]:
        card = next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID") == "EX1_407")
        assert [(r.get("reqID"), r.get("param")) for r in card.iter("PlayRequirement")] == [("45", "2")]
        tags = {t.get("name"): t for t in card.findall("Tag")}
        assert {n: int(t.get("value")) for n, t in tags.items() if t.get("type") == "Int"} == dict(COST=5, CARD_SET=3, CLASS=10, FACTION=3, CARDTYPE=5, RARITY=4, AttackVisualType=1, COLLECTIBLE=1)
        assert tags["CARDTEXT_INHAND"].findtext("enUS") == (EN if build == "6284" else LATER_EN)
        assert tags["CARDTEXT_INHAND"].findtext("zhCN") == ZH
    print("Verified Brawl bilingual 4944 requirements + four XML/SHA archives")

if __name__ == "__main__":
    check()
