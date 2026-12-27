"""Build Hunter v35 from hash-locked v34 and archived bilingual 4944."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v34"
NEW = "classic-4944-classes-v35"
FROZEN = {
    f"content/cards/{OLD}.json": "91541b86e7f29ba8e3ed39931a0bc508826e55090d268a8ad2a7c6af6ab90aed",
    f"content/releases/{OLD}.json": "976657b06dfa46ca1822a97345bc00d26af3be626a5386c132e2ebb99f030941",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
IDS = ("DS1_175", "NEW1_031", "NEW1_032", "NEW1_033", "NEW1_034", "EX1_538", "EX1_538t")
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--archive", action="store_true")
    args = parser.parse_args()
    for path, digest in FROZEN.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise SystemExit("Frozen input drift: " + path)
    archives = {}
    for lang in ("enUS", "zhCN"):
        rows = json.loads((ROOT / f"content/sources/4944.{lang}.cards.json").read_text(encoding="utf-8"))
        assert len(rows) == len({row["id"] for row in rows}), "duplicate archive ID"
        archives[lang] = {row["id"]: row for row in rows if row["id"] in IDS}
        assert set(archives[lang]) == set(IDS)
    if args.archive:
        for id in IDS:
            for lang in ("enUS", "zhCN"):
                print(lang, id, json.dumps({key: archives[lang][id].get(key) for key in FIELDS}, ensure_ascii=True))
        return
    EXPECTED = {
        "DS1_175": (1, "MINION", "FREE", "CORE", 1, 1, ["AURA"], "BEAST", True, "Timber Wolf", "Your other Beasts have +1 Attack.", None),
        "NEW1_031": (3, "SPELL", "COMMON", "CORE", None, None, None, None, True, "Animal Companion", "Summon a random Beast Companion.", {"REQ_NUM_MINION_SLOTS": 1}),
        "NEW1_032": (3, "MINION", "COMMON", "CORE", 4, 4, ["TAUNT"], "BEAST", None, "Misha", "<b>Taunt</b>", None),
        "NEW1_033": (3, "MINION", "COMMON", "CORE", 2, 4, None, "BEAST", None, "Leokk", "Other friendly minions have +1 Attack.", None),
        "NEW1_034": (3, "MINION", "COMMON", "CORE", 4, 2, ["CHARGE"], "BEAST", None, "Huffer", "<b>Charge</b>", None),
        "EX1_538": (2, "SPELL", "COMMON", "EXPERT1", None, None, None, None, True, "Unleash the Hounds", "For each enemy minion, summon a 1/1 Hound with <b>Charge</b>.", {"REQ_MINIMUM_ENEMY_MINIONS": 0}),
        "EX1_538t": (1, "MINION", None, "EXPERT1", 1, 1, ["CHARGE"], "BEAST", None, "Hound", "<b>Charge</b>", None),
    }
    ZH = {
        "DS1_175": ("森林狼", "你的其他野兽获得+1攻击力。"),
        "NEW1_031": ("动物伙伴", "随机召唤一个野兽伙伴。"),
        "NEW1_032": ("米莎", "<b>嘲讽</b>"),
        "NEW1_033": ("雷欧克", "其他友方随从获得+1攻击力。"),
        "NEW1_034": ("霍弗", "<b>冲锋</b>"),
        "EX1_538": ("关门放狗", "战场上每有一个敌方随从，便召唤一个1/1并具有<b>冲锋</b>的猎犬。"),
        "EX1_538t": ("猎犬", "<b>冲锋</b>"),
    }
    for id in IDS:
        for lang in ("enUS", "zhCN"):
            row = archives[lang][id]
            actual = tuple(row.get(k) for k in FIELDS)
            expected = EXPECTED[id]
            assert actual[:10] == (*expected[:9], "HUNTER"), f"metadata drift: {lang}/{id}"
            assert actual[10] == (expected[9] if lang == "enUS" else ZH[id][0]), f"name drift: {lang}/{id}"
            assert actual[11] == (expected[10] if lang == "enUS" else ZH[id][1]), f"text drift: {lang}/{id}"
            assert actual[12] == expected[11], f"requirements drift: {lang}/{id}"
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    manifest = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    assert len(cards) == 295 and manifest["card_ids"] == [c["id"] for c in cards]
    assert manifest["ruleset_id"] == "classic-slice-rules-v96"
    assert not set(IDS) & {c["id"] for c in cards}
    def card(id, kind, cost, attack=0, health=0, collectible=True, rarity=None, race=None, keywords=None, effects=None, **extra):
        out = dict(id=id, revision="4944-r1", name=archives["zhCN"][id]["name"],
                   **{"class": "Hunter"}, kind=kind, cost=cost, attack=attack,
                   health=health, durability=0, collectible=collectible,
                   keywords=keywords or [], effects=effects or [])
        if rarity: out["rarity"] = rarity
        if race: out["race"] = race
        out.update(extra)
        return out
    cards.extend([
        card("DS1_175", "Minion", 1, 1, 1, rarity="Free", race="Beast", race_other_attack_aura=1, race_other_friendly_only=True),
        card("NEW1_031", "Spell", 3, rarity="Common", effects=[{"op": "SummonRandomCompanion", "cards": ["NEW1_032", "NEW1_033", "NEW1_034"]}]),
        card("NEW1_032", "Minion", 3, 4, 4, collectible=False, rarity="Common", race="Beast", keywords=["Taunt"]),
        card("NEW1_033", "Minion", 3, 2, 4, collectible=False, rarity="Common", race="Beast", friendly_other_attack_aura=1),
        card("NEW1_034", "Minion", 3, 4, 2, collectible=False, rarity="Common", race="Beast", keywords=["Charge"]),
        card("EX1_538", "Spell", 2, rarity="Common", effects=[{"op": "SummonHoundsForEnemyMinions", "card": "EX1_538t"}]),
        card("EX1_538t", "Minion", 1, 1, 1, collectible=False, race="Beast", keywords=["Charge"]),
    ])
    manifest.update(release_id=NEW, ruleset_id="classic-slice-rules-v97", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v35 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if args.check else "Generated") + " v35: 302 definitions, Hunter 8/25")

if __name__ == "__main__":
    main()
