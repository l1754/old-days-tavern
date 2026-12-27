"""Verify the next classic spell slice against pinned local historical archives."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "content/sources"


def check(root=ROOT):
    SOURCE = root / "content/sources"
    hashes = json.loads((SOURCE / "SHA256.json").read_text(encoding="utf-8"))
    for name in ["4944.enUS.cards.json", "4944.zhCN.cards.json"]:
        assert hashlib.sha256((SOURCE / name).read_bytes()).hexdigest() == hashes[name]
    for locale in ["enUS", "zhCN"]:
        cards = {c["id"]: c for c in json.loads((SOURCE / f"4944.{locale}.cards.json").read_text(encoding="utf-8"))}
        mirror, token, execute = [cards[c] for c in ["CS2_027", "CS2_mirror", "CS2_108"]]
        assert mirror["cost"] == 1 and mirror["type"] == "SPELL" and mirror["playerClass"] == "MAGE"
        assert mirror["rarity"] == "COMMON" and mirror["collectible"]
        assert mirror["playRequirements"] == {"REQ_NUM_MINION_SLOTS": 1}
        assert token.get("cost", 0) == 0 and token["attack"] == 0 and token["health"] == 2
        assert token["type"] == "MINION" and token["mechanics"] == ["TAUNT"]
        assert token["rarity"] == "COMMON" and not token.get("collectible", False)
        assert execute["cost"] == 1 and execute["type"] == "SPELL" and execute["playerClass"] == "WARRIOR"
        assert execute["rarity"] == "FREE" and execute["collectible"]
        assert execute["playRequirements"] == {"REQ_ENEMY_TARGET": 0, "REQ_DAMAGED_TARGET": 0,
                                                "REQ_MINION_TARGET": 0, "REQ_TARGET_TO_PLAY": 0}
        if locale == "enUS":
            assert mirror["text"] == "Summon two 0/2 minions with <b>Taunt</b>."
            assert execute["text"] == "Destroy a damaged enemy minion."
    common = {"CARD_SET": 2, "FACTION": 3, "AttackVisualType": 1, "DevState": 2}
    expected = {
        "CS2_027": dict(common, COST=1, CLASS=4, CARDTYPE=5, RARITY=1, COLLECTIBLE=1),
        "CS2_mirror": dict(common, HEALTH=2, TAUNT=1, CLASS=4, CARDTYPE=4, RARITY=1),
        "CS2_108": dict(common, COST=1, CLASS=10, CARDTYPE=5, RARITY=2, COLLECTIBLE=1),
    }
    for build in ["6284", "7234", "8416", "9786"]:
        name = f"{build}.CardDefs.xml"
        data = (SOURCE / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name]
        cards = {c.get("CardID"): c for c in ET.fromstring(data)}
        for cid, values in expected.items():
            tags = {t.get("name"): t for t in cards[cid].findall("Tag")}
            assert {k: int(t.get("value")) for k, t in tags.items() if t.get("type") == "Int"} == values
            assert tags["CARDNAME"].findtext("zhCN") == ("斩杀" if cid == "CS2_108" else "镜像")
        print(f"Verified {build}: Mirror Image, token and Execute; explicit Common=1 / Free=2")


if __name__ == "__main__":
    check()
