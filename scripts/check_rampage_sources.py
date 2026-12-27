"""Pin Rampage metadata and damaged-minion requirements."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
EN = "Give a damaged minion +3/+3."
LATER_EN = EN
ZH = "使一个受过伤害的随从获得+3/+3。"

def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    def read(name):
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name], name
        return data
    for locale in ["enUS", "zhCN"]:
        card = next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"] == "CS2_104")
        assert (card["cost"], card["playerClass"], card["rarity"], card["type"], card["collectible"]) == (2, "WARRIOR", "COMMON", "SPELL", True)
        assert card["playRequirements"] == {"REQ_TARGET_TO_PLAY": 0, "REQ_DAMAGED_TARGET": 0, "REQ_MINION_TARGET": 0}
        assert card["text"] == (EN if locale == "enUS" else ZH)
        assert card["name"] == ("Rampage" if locale == "enUS" else "狂暴")
    for build in ["6284", "7234", "8416", "9786"]:
        card = next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID") == "CS2_104")
        assert [(r.get("reqID"), r.get("param")) for r in card.iter("PlayRequirement")] == [("1", ""), ("11", ""), ("4", "")]
        tags = {t.get("name"): t for t in card.findall("Tag")}
        assert {n: int(t.get("value")) for n, t in tags.items() if t.get("type") == "Int"} == dict(COST=2, CARD_SET=3, CLASS=10, FACTION=3, CARDTYPE=5, RARITY=1, AttackVisualType=1, DevState=2, COLLECTIBLE=1)
        assert tags["CARDTEXT_INHAND"].findtext("enUS") == (EN if build == "6284" else LATER_EN)
        assert tags["CARDTEXT_INHAND"].findtext("zhCN") == (ZH if build == "6284" else "使一个受伤的随从获得+3/+3。")
    print("Verified Rampage bilingual 4944 + four XML/SHA damaged-target requirements")

if __name__ == "__main__":
    check()
