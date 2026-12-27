"""Build immutable Hunter v34 from SHA-locked v33 and bilingual 4944."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v33"
NEW = "classic-4944-classes-v34"
FROZEN = {
    f"content/cards/{OLD}.json": "727f74e8bccc045dfff11e6c48c4a9facd88062f29ce124ef449d927381bfbb6",
    f"content/releases/{OLD}.json": "3486127ef30dfd5fc1848a8ee5676c0a2aaaebed4573af2c6db936441423efd5",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
ROWS = {
    "DS1_183": (4, "SPELL", "FREE", "CORE", None, None, None, None, True,
                "Multi-Shot", "Deal $3 damage to two random enemy minions.",
                "多重射击", "对两个随机敌方随从造成$3点伤害。", {"REQ_MINIMUM_ENEMY_MINIONS": 2}),
    "EX1_617": (3, "SPELL", "COMMON", "EXPERT1", None, None, None, None, True,
                "Deadly Shot", "Destroy a random enemy minion.",
                "致命射击", "随机消灭一个敌方随从。", {"REQ_MINIMUM_ENEMY_MINIONS": 1}),
    "EX1_534": (6, "MINION", "RARE", "EXPERT1", 6, 5, ["DEATHRATTLE"], "BEAST", True,
                "Savannah Highmane", "<b>Deathrattle:</b> Summon two 2/2 Hyenas.",
                "长鬃草原狮", "<b>亡语：</b>召唤两个2/2的土狼。", None),
    "EX1_534t": (2, "MINION", "RARE", "EXPERT1", 2, 2, None, "BEAST", None,
                "Hyena", None, "土狼", None, None),
}

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for path, digest in FROZEN.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise SystemExit("Frozen input drift: " + path)
    archives = {}
    for lang in ("enUS", "zhCN"):
        rows = json.loads((ROOT / f"content/sources/4944.{lang}.cards.json").read_text(encoding="utf-8"))
        assert len(rows) == len({row["id"] for row in rows}), "duplicate archive ID"
        archives[lang] = {row["id"]: row for row in rows if row["id"] in ROWS}
        assert set(archives[lang]) == set(ROWS)
        for id, (cost, kind, rarity, card_set, attack, health, mechanics, race, collectible,
                 en_name, en_text, zh_name, zh_text, requirements) in ROWS.items():
            row = archives[lang][id]
            assert (row.get("cost"), row.get("type"), row.get("rarity"), row.get("set"),
                    row.get("attack"), row.get("health"), row.get("mechanics"), row.get("race"),
                    row.get("collectible"), row.get("playerClass"), row.get("name"),
                    row.get("text"), row.get("playRequirements")) == (
                    cost, kind, rarity, card_set, attack, health, mechanics, race,
                    collectible, "HUNTER", en_name if lang == "enUS" else zh_name,
                    en_text if lang == "enUS" else zh_text, requirements), f"archive drift: {lang}/{id}"
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    manifest = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    assert len(cards) == 291 and manifest["card_ids"] == [card["id"] for card in cards]
    assert manifest["ruleset_id"] == "classic-slice-rules-v95"
    assert not set(ROWS) & {card["id"] for card in cards}
    def card(id, kind, cost, attack=0, health=0, collectible=True, rarity=None, race=None,
             effects=None, deathrattle=None):
        result = dict(id=id, revision="4944-r1", name=archives["zhCN"][id]["name"],
                      **{"class": "Hunter"}, kind=kind, cost=cost, attack=attack,
                      health=health, durability=0, collectible=collectible,
                      keywords=[], effects=effects or [])
        if rarity: result["rarity"] = rarity
        if race: result["race"] = race
        if deathrattle: result["deathrattle"] = deathrattle
        return result
    cards.append(card("DS1_183", "Spell", 4, rarity="Free",
                      effects=[{"op": "DamageRandomEnemyMinions", "amount": 3, "count": 2}]))
    cards.append(card("EX1_617", "Spell", 3, rarity="Common",
                      effects=[{"op": "DestroyRandomEnemyMinionAny"}]))
    cards.append(card("EX1_534", "Minion", 6, 6, 5, rarity="Rare", race="Beast",
                      deathrattle=[{"op": "SummonToken", "card": "EX1_534t", "count": 2}]))
    cards.append(card("EX1_534t", "Minion", 2, 2, 2, collectible=False, rarity="Rare", race="Beast"))
    manifest.update(release_id=NEW, ruleset_id="classic-slice-rules-v96",
                    card_ids=[card["id"] for card in cards])
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v34 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if check else "Generated") + " v34: 295 definitions, Hunter 5/25; frozen v33 and bilingual 4944 verified")

if __name__ == "__main__":
    main()
