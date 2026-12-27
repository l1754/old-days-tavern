"""Pin Bloodmage Thalnos spell damage and draw deathrattle metadata."""
import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
EN = "<b>Spell Damage +1</b>. <b>Deathrattle:</b> Draw a card."
LATER_EN = EN
ZH = "<b>法术伤害+1</b>，<b>亡语：</b>抽一张牌。"

def check(root=ROOT):
    source = root / "content/sources"
    hashes = json.loads((source / "SHA256.json").read_text(encoding="utf-8"))
    def read(name):
        data = (source / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == hashes[name], name
        return data
    for locale in ["enUS", "zhCN"]:
        card = next(c for c in json.loads(read(f"4944.{locale}.cards.json")) if c["id"] == "EX1_012")
        assert (card["cost"], card.get("playerClass", "NEUTRAL"), card["rarity"], card["type"], card["collectible"]) == (2, "NEUTRAL", "LEGENDARY", "MINION", True)
        assert (card["attack"],card["health"],card["mechanics"]) == (1,1,["DEATHRATTLE"])
        assert not card.get("playRequirements") and card["spellDamage"] == 1
        assert card["text"] == (EN if locale == "enUS" else ZH)
        assert card["name"] == ("Bloodmage Thalnos" if locale == "enUS" else "血法师萨尔诺斯")
    for build in ["6284", "7234", "8416", "9786"]:
        card = next(c for c in ET.fromstring(read(f"{build}.CardDefs.xml")) if c.get("CardID") == "EX1_012")
        assert [(r.get("reqID"), r.get("param")) for r in card.iter("PlayRequirement")] == []
        tags = {t.get("name"): t for t in card.findall("Tag")}
        assert {n: int(t.get("value")) for n, t in tags.items() if t.get("type") == "Int"} == dict(HEALTH=1, ATK=1, COST=2, ELITE=1, CARD_SET=3, SPELLPOWER=1, FACTION=3, CARDTYPE=4, RARITY=5, DEATHRATTLE=1, AttackVisualType=4, COLLECTIBLE=1)
        assert tags["CARDTEXT_INHAND"].findtext("enUS") == (EN if build == "6284" else LATER_EN)
        assert tags["CARDTEXT_INHAND"].findtext("zhCN") == ZH
    print("Verified Bloodmage Thalnos bilingual 4944 + four XML/SHA spellpower/deathrattle")

if __name__ == "__main__":
    check()
