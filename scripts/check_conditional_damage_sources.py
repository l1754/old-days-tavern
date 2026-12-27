"""Pinned metadata gates, including target requirements and spell-power tag."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
CARDS = {
    "EX1_410": ("盾牌猛击", 1, "EPIC", 4, "Deal 1 damage to a minion for each Armor you have.", "你每有1点护甲值，便对一个随从造成1点伤害。"),
    "EX1_408": ("致死打击", 4, "RARE", 3, "Deal $4 damage. If you have 12 or less Health, deal $6 instead.", "造成$4点伤害；如果你的生命值小于或等于12点，则改为造成$6点伤害。"),
}

def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS", "zhCN"]:
        name = f"4944.{locale}.cards.json"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c["id"]: c for c in json.loads(data)}
        for id, (zh, cost, rarity, _, en, text) in CARDS.items():
            c = cards[id]
            assert c["cost"] == cost and c["rarity"] == rarity
            assert c["type"] == "SPELL" and c["playerClass"] == "WARRIOR" and c["collectible"]
            expected = {"REQ_TARGET_TO_PLAY": 0}
            if id == "EX1_410": expected["REQ_MINION_TARGET"] = 0
            assert c["playRequirements"] == expected
            assert " ".join(c["text"].split()) == (en if locale == "enUS" else text)
            if locale == "zhCN": assert c["name"] == zh
    for build in ["6284", "7234", "8416", "9786"]:
        name = f"{build}.CardDefs.xml"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c.get("CardID"): c for c in ET.fromstring(data)}
        for id, (zh, cost, _, rarity, en, text) in CARDS.items():
            tags = {t.get("name"): t for t in cards[id].findall("Tag")}
            expected = dict(COST=cost, CARD_SET=3, CLASS=10, FACTION=3, CARDTYPE=5, RARITY=rarity, AttackVisualType=1, COLLECTIBLE=1)
            if id == "EX1_410": expected["AFFECTED_BY_SPELL_POWER"] = 1
            assert {k: int(t.get("value")) for k, t in tags.items() if t.get("type") == "Int"} == expected
            assert tags["CARDNAME"].findtext("zhCN") == zh
            assert " ".join(tags["CARDTEXT_INHAND"].findtext("enUS").split()) == en
            assert tags["CARDTEXT_INHAND"].findtext("zhCN") == text
        print(f"Verified {build}: Shield Slam and Mortal Strike")

if __name__ == "__main__": check()
