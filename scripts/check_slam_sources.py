"""Pinned Slam metadata; rule claims are documented separately."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT = Path(__file__).resolve().parents[1]
EN = "Deal $2 damage to a minion. If it survives, draw a card."
ZH = "对一个随从造成$2点伤害，如果它依然存活，则抽一张牌。"

def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS", "zhCN"]:
        name = f"4944.{locale}.cards.json"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        card = next(c for c in json.loads(data) if c["id"] == "EX1_391")
        assert (card["cost"], card["rarity"], card["type"], card["playerClass"], card["collectible"]) == (2, "COMMON", "SPELL", "WARRIOR", True)
        assert card["playRequirements"] == {"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0}
        assert " ".join(card["text"].split()) == (EN if locale == "enUS" else ZH)
        if locale == "zhCN": assert card["name"] == "猛击"
    for build in ["6284", "7234", "8416", "9786"]:
        name = f"{build}.CardDefs.xml"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        card = next(c for c in ET.fromstring(data) if c.get("CardID") == "EX1_391")
        tags = {t.get("name"): t for t in card.findall("Tag")}
        assert {k: int(t.get("value")) for k, t in tags.items() if t.get("type") == "Int"} == dict(COST=2, CARD_SET=3, CLASS=10, FACTION=3, CARDTYPE=5, RARITY=1, AttackVisualType=1, COLLECTIBLE=1)
        assert tags["CARDNAME"].findtext("zhCN") == "猛击"
        assert " ".join(tags["CARDTEXT_INHAND"].findtext("enUS").split()) == EN
        assert tags["CARDTEXT_INHAND"].findtext("zhCN") == ZH
        print(f"Verified {build}: Slam 2 mana Common")
if __name__ == "__main__": check()
