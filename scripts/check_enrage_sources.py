"""Pinned Grommash / Amani metadata with explicit historical text variants."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT = Path(__file__).resolve().parents[1]
CARDS = {
    "EX1_414": ("格罗玛什·地狱咆哮", "WARRIOR", 8, 4, 9, "LEGENDARY", 5, 6, "<b>Charge</b>. <b>Enrage:</b> +6 Attack", "<b>冲锋</b>，<b>激怒：</b>+6攻击力"),
    "EX1_393": ("阿曼尼狂战士", "NEUTRAL", 2, 2, 3, "COMMON", 1, 3, "<b>Enrage:</b> +3 Attack", "<b>激怒：</b>+3攻击力"),
}

def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    for locale in ["enUS", "zhCN"]:
        name = f"4944.{locale}.cards.json"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c["id"]: c for c in json.loads(data)}
        for id, (zh, cls, cost, attack, health, rarity, _, _, en, text) in CARDS.items():
            c = cards[id]
            assert (c["cost"], c["attack"], c["health"], c["rarity"]) == (cost, attack, health, rarity)
            assert c["type"] == "MINION" and c.get("playerClass", "NEUTRAL") == cls and c["collectible"]
            assert set(c["mechanics"]) == ({"CHARGE", "ENRAGED"} if id == "EX1_414" else {"ENRAGED"})
            assert " ".join(c["text"].split()) == (en if locale == "enUS" else text)
            if locale == "zhCN": assert c["name"] == zh
    for build in ["6284", "7234", "8416", "9786"]:
        name = f"{build}.CardDefs.xml"
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c.get("CardID"): c for c in ET.fromstring(data)}
        for id, (zh, cls, cost, attack, health, _, rarity, _, en, text) in CARDS.items():
            tags = {t.get("name"): t for t in cards[id].findall("Tag")}
            expected = dict(COST=cost, ATK=attack, HEALTH=health, CARD_SET=3, FACTION=3, CARDTYPE=4, RARITY=rarity, ENRAGED=1, COLLECTIBLE=1, AttackVisualType=6 if id == "EX1_414" else 1)
            if cls == "WARRIOR": expected.update(CLASS=10, CHARGE=1, ELITE=1)
            assert {k: int(t.get("value")) for k, t in tags.items() if t.get("type") == "Int"} == expected
            assert tags["CARDNAME"].findtext("zhCN") == zh
            if id == "EX1_414" and build != "6284":
                assert tags["CARDTEXT_INHAND"].findtext("enUS") == "<b>Charge</b>\n<b>Enrage:</b> +6 Attack"
                assert tags["CARDTEXT_INHAND"].findtext("zhCN") == "<b>冲锋</b>\n<b>激怒：</b>+6攻击力"
            else:
                assert " ".join(tags["CARDTEXT_INHAND"].findtext("enUS").split()) == en
                assert tags["CARDTEXT_INHAND"].findtext("zhCN") == text
        print(f"Verified {build}: Grommash and Amani Berserker")
if __name__ == "__main__": check()
