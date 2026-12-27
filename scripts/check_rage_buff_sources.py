"""Pinned Inner Rage / Cruel Taskmaster metadata and targeting gates."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT = Path(__file__).resolve().parents[1]
CARDS = {
    "EX1_607": ("怒火中烧", 0, "Spell", "Deal $1 damage to a minion and give it +2 Attack.", "对一个随从造成$1点伤害，该随从获得+2攻击力。"),
    "EX1_603": ("严酷的监工", 2, "Minion", "<b>Battlecry:</b> Deal 1 damage to a minion and give it +2 Attack.", "<b>战吼：</b>对一个随从造成1点伤害，并使其获得+2攻击力。"),
}

def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS", "zhCN"]:
        name = f"4944.{locale}.cards.json"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c["id"]: c for c in json.loads(data)}
        for id, (zh, cost, kind, en, text) in CARDS.items():
            c = cards[id]
            assert (c["cost"], c["rarity"], c["type"], c["playerClass"], c["collectible"]) == (cost, "COMMON", kind.upper(), "WARRIOR", True)
            expected = {"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0} if kind == "Spell" else {"REQ_MINION_TARGET": 0, "REQ_NONSELF_TARGET": 0, "REQ_TARGET_IF_AVAILABLE": 0}
            assert c["playRequirements"] == expected
            if kind == "Minion": assert (c["attack"], c["health"]) == (2, 2)
            assert c["text"] == (en if locale == "enUS" else text)
            if locale == "zhCN": assert c["name"] == zh
    for build in ["6284", "7234", "8416", "9786"]:
        name = f"{build}.CardDefs.xml"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c.get("CardID"): c for c in ET.fromstring(data)}
        for id, (zh, cost, kind, en, text) in CARDS.items():
            tags = {t.get("name"): t for t in cards[id].findall("Tag")}
            expected = dict(CARD_SET=3, CLASS=10, FACTION=3, CARDTYPE=5 if kind == "Spell" else 4, RARITY=1, COLLECTIBLE=1)
            if kind == "Minion": expected.update(COST=cost, ATK=2, HEALTH=2, BATTLECRY=1)
            # These four Inner Rage XML records omit the zero-valued COST tag;
            # the exact omission and the explicit JSON cost=0 are both gated.
            assert {k: int(t.get("value")) for k, t in tags.items() if t.get("type") == "Int"} == expected
            assert tags["CARDNAME"].findtext("zhCN") == zh
            assert tags["CARDTEXT_INHAND"].findtext("enUS") == en
            assert tags["CARDTEXT_INHAND"].findtext("zhCN") == text
        print(f"Verified {build}: Inner Rage and Cruel Taskmaster")
if __name__ == "__main__": check()
