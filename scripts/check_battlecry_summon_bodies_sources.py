"""Pinned Murloc Tidehunter and Silver Hand Knight bodies."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT = Path(__file__).resolve().parents[1]
CARDS = {
    "EX1_506": (2, 2, 1, "Murloc Tidehunter", "鱼人猎潮者", True),
    "EX1_506a": (0, 1, 1, "Murloc Scout", "鱼人斥候", False),
    "CS2_151": (5, 4, 4, "Silver Hand Knight", "白银之手骑士", True),
    "CS2_152": (1, 2, 2, "Squire", "侍从", False),
}
TEXT = {
    "EX1_506": ("<b>Battlecry:</b> Summon a 1/1 Murloc Scout.", "<b>战吼：</b>召唤一个1/1的鱼人斥候。"),
    "CS2_151": ("<b>Battlecry:</b> Summon a 2/2 Squire.", "<b>战吼：</b>召唤一个2/2的侍从。"),
}
def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    def read(name):
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name], name
        return data
    for index, locale in enumerate(["enUS", "zhCN"]):
        cards = {c["id"]: c for c in json.loads(read(f"4944.{locale}.cards.json"))}
        for cid, (cost, attack, health, en, zh, collectible) in CARDS.items():
            c = cards[cid]
            assert (c["cost"], c["attack"], c["health"], c["type"], c["rarity"]) == (cost, attack, health, "MINION", "COMMON"), cid
            assert c["name"] == (en if index == 0 else zh), cid
            assert bool(c.get("collectible", False)) == collectible, cid
            assert c.get("playerClass", "NEUTRAL") == "NEUTRAL", cid
            assert not c.get("playRequirements"), cid
            if collectible:
                assert c["text"] == TEXT[cid][index] and c["mechanics"] == ["BATTLECRY"], cid
    for build in ["6284", "7234", "8416", "9786"]:
        cards = {c.get("CardID"): c for c in ET.fromstring(read(f"{build}.CardDefs.xml"))}
        for cid, (cost, attack, health, _, _, collectible) in CARDS.items():
            c = cards[cid]
            tags = {t.get("name"): t for t in c.findall("Tag")}
            ints = {name: int(t.get("value")) for name, t in tags.items() if t.get("type") == "Int"}
            assert all(ints.get(k, 0) == v for k, v in dict(COST=cost, ATK=attack, HEALTH=health, CARDTYPE=4, RARITY=1, CARD_SET=(2 if cid.startswith("EX1") else 3)).items()), (build, cid)
            assert bool(ints.get("COLLECTIBLE", 0)) == collectible, (build, cid)
            assert not list(c.iter("PlayRequirement")), (build, cid)
            if collectible:
                assert ints.get("BATTLECRY") == 1
                for index, locale in enumerate(["enUS", "zhCN"]):
                    assert tags["CARDTEXT_INHAND"].findtext(locale) == TEXT[cid][index], (build, cid, locale)
            assert ints.get("CARDRACE") == (14 if cid.startswith("EX1") else None), (build, cid)
    print("Verified Tidehunter/Knight and zero-cost Scout/one-cost Squire: bilingual 4944, four XML/SHA")
if __name__ == "__main__":
    check()
