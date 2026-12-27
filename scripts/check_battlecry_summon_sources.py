"""Pinned battlecry summon candidates; does not enable these cards."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT = Path(__file__).resolve().parents[1]
CARDS = {
    "CS2_196": (3, 2, 3, "Razorfen Hunter", "剃刀猎手", True),
    "CS2_boar": (1, 1, 1, "Boar", "野猪", False),
    "EX1_025": (4, 2, 4, "Dragonling Mechanic", "机械幼龙技工", True),
    "EX1_025t": (1, 2, 1, "Mechanical Dragonling", "机械幼龙", False),
}
TEXT = {
    "CS2_196": ("<b>Battlecry:</b> Summon a 1/1 Boar.", "<b>战吼：</b>召唤一个1/1的野猪。"),
    "EX1_025": ("<b>Battlecry:</b> Summon a 2/1 Mechanical Dragonling.", "<b>战吼：</b>召唤一个2/1的机械幼龙。"),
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
            assert all(ints.get(k) == v for k, v in dict(COST=cost, ATK=attack, HEALTH=health, CARDTYPE=4, RARITY=1, CARD_SET=2).items()), (build, cid)
            assert bool(ints.get("COLLECTIBLE", 0)) == collectible, (build, cid)
            assert not list(c.iter("PlayRequirement")), (build, cid)
            if collectible:
                assert ints.get("BATTLECRY") == 1
                for index, locale in enumerate(["enUS", "zhCN"]):
                    assert tags["CARDTEXT_INHAND"].findtext(locale) == TEXT[cid][index], (build, cid, locale)
            else:
                assert ints.get("CARDRACE") == (20 if cid == "CS2_boar" else (None if build == "6284" else 17)), (build, cid)
    print("Verified four candidate bodies: bilingual 4944, four XML and pinned SHA; not yet enabled")
if __name__ == "__main__":
    check()
