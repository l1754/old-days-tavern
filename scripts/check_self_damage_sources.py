"""Verify pinned self-damage trigger identities; never execute historical scripts."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
CARDS = {
    "EX1_007": (3, 1, 3, "Acolyte of Pain", "苦痛侍僧",
                  "Whenever this minion takes damage, draw a card.",
                  "每当该随从受到伤害时，抽一张牌。"),
    "EX1_399": (5, 2, 7, "Gurubashi Berserker", "古拉巴什狂暴者",
                  "Whenever this minion takes damage, gain +3 Attack.",
                  "每当该随从受到伤害时，获得+3攻击力。"),
}


def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))

    def read(name):
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name], name
        return data

    for locale in ["enUS", "zhCN"]:
        cards = {c["id"]: c for c in json.loads(read(f"4944.{locale}.cards.json"))}
        for card_id, (cost, attack, health, en_name, zh_name, en, zh) in CARDS.items():
            c = cards[card_id]
            assert (c["cost"], c["attack"], c["health"], c["rarity"], c["type"]) == (
                cost, attack, health, "COMMON", "MINION")
            assert c.get("playerClass", "NEUTRAL") == "NEUTRAL" and c["collectible"]
            assert not c.get("mechanics") and not c.get("playRequirements")
            assert c["name"] == (en_name if locale == "enUS" else zh_name)
            assert c["text"] == (en if locale == "enUS" else zh)
    for build in ["6284", "7234", "8416", "9786"]:
        cards = {c.get("CardID"): c for c in ET.fromstring(read(f"{build}.CardDefs.xml"))}
        for card_id, (cost, attack, health, en_name, zh_name, en, zh) in CARDS.items():
            c = cards[card_id]
            tags = {t.get("name"): t for t in c.findall("Tag")}
            expected = dict(TRIGGER_VISUAL=1, HEALTH=health, ATK=attack, COST=cost,
                            CARD_SET=3, CARDTYPE=4, RARITY=1, COLLECTIBLE=1)
            if card_id == "EX1_399":
                expected.update(CARD_SET=2, FACTION=3, AttackVisualType=6)
                if build != "6284":
                    zh = "每当该随从受到伤害，便获得+3攻击力。"
            assert {n: int(t.get("value")) for n, t in tags.items()
                    if t.get("type") == "Int"} == expected
            assert not list(c.iter("PlayRequirement"))
            assert tags["CARDNAME"].findtext("enUS") == en_name
            assert tags["CARDNAME"].findtext("zhCN") == zh_name
            assert tags["CARDTEXT_INHAND"].findtext("enUS") == en
            assert tags["CARDTEXT_INHAND"].findtext("zhCN") == zh
    print("Verified Acolyte/Gurubashi bilingual 4944 and four XML/SHA metadata")


if __name__ == "__main__":
    check()
