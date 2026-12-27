"""Pinned historical metadata for Armorsmith and Frothing Berserker."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT = Path(__file__).resolve().parents[1]
CARDS = {
    "EX1_402": ("铸甲师", 2, 1, "Whenever a friendly minion takes damage, gain 1 Armor.", "每当一个友方随从受到伤害，便获得1点护甲值。"),
    "EX1_604": ("暴乱狂战士", 3, 2, "Whenever a minion takes damage, gain +1 Attack.", "每当一个随从受到伤害时，便获得+1攻击力。"),
}
def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS", "zhCN"]:
        name = f"4944.{locale}.cards.json"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c["id"]: c for c in json.loads(data)}
        for id, (zh, cost, attack, en, text) in CARDS.items():
            c = cards[id]
            assert (c["cost"], c["attack"], c["health"], c["rarity"]) == (cost, attack, 4, "RARE")
            assert c["type"] == "MINION" and c["playerClass"] == "WARRIOR" and c["collectible"]
            assert c["text"] == (en if locale == "enUS" else text)
            if locale == "zhCN": assert c["name"] == zh
    for build in ["6284", "7234", "8416", "9786"]:
        name = f"{build}.CardDefs.xml"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c.get("CardID"): c for c in ET.fromstring(data)}
        for id, (zh, cost, attack, en, text) in CARDS.items():
            tags = {t.get("name"): t for t in cards[id].findall("Tag")}
            expected = dict(TRIGGER_VISUAL=1, HEALTH=4, ATK=attack, COST=cost, CARD_SET=3, CLASS=10, FACTION=3, CARDTYPE=4, RARITY=3, COLLECTIBLE=1)
            if id == "EX1_402": expected["AttackVisualType"] = 1
            assert {k: int(t.get("value")) for k, t in tags.items() if t.get("type") == "Int"} == expected
            assert tags["CARDNAME"].findtext("zhCN") == zh
            assert tags["CARDTEXT_INHAND"].findtext("enUS") == en
        print(f"Verified {build}: Armorsmith and Frothing Berserker")
if __name__ == "__main__": check()

