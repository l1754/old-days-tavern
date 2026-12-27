"""Build Hunter v38 from SHA-locked v37 and literal bilingual 4944 records."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v37"
NEW = "classic-4944-classes-v38"
FROZEN = {
    f"content/cards/{OLD}.json": "7ca56514b79e028ec2fb988c70876e5ed084057bdc90f569b497f00d9b4d98d7",
    f"content/releases/{OLD}.json": "7ea2250e810fe7b38bd17ff1287c2acaa1211adf9731a996900b1af303919e84",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")
EXPECTED = {
    "CS2_084": ((0, "SPELL", "COMMON", "CORE", None, None, None, None, True, "HUNTER", "Hunter's Mark", "Change a minion's Health to 1.", {"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0}), ("猎人印记", "使一个随从的生命值变为1。")),
    "EX1_549": ((1, "SPELL", "EPIC", "EXPERT1", None, None, None, None, True, "HUNTER", "Bestial Wrath", "Give a Beast +2 Attack and <b>Immune</b> this turn.", {"REQ_TARGET_TO_PLAY": 0, "REQ_TARGET_WITH_RACE": 20}), ("狂野怒火", "在本回合中，使一只野兽获得+2攻击力并具有<b>免疫</b>。")),
    "DS1_188": ((7, "WEAPON", "EPIC", "EXPERT1", 5, None, None, None, True, "HUNTER", "Gladiator's Longbow", "Your hero is <b>Immune</b> while attacking.", None), ("角斗士的长弓", "你的英雄在攻击时具有<b>免疫</b>。")),
}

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
        assert len(rows) == len({r["id"] for r in rows}), "duplicate archive ID"
        archives[lang] = {r["id"]: r for r in rows if r["id"] in EXPECTED}
        assert set(archives[lang]) == set(EXPECTED)
    for id, (english, chinese) in EXPECTED.items():
        for lang in ("enUS", "zhCN"):
            assert archives[lang][id].get("durability") == (2 if id == "DS1_188" else None), f"archive durability drift: {lang}/{id}"
            actual = tuple(archives[lang][id].get(key) for key in FIELDS)
            required = english if lang == "enUS" else (*english[:10], *chinese, english[12])
            assert actual == required, f"archive field drift: {lang}/{id}: {actual!r}"
            if args.archive:
                print(lang, id, json.dumps(dict(zip(FIELDS, actual)), ensure_ascii=False))
    if args.archive:
        return
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    release = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    assert len(cards) == 308 and release["card_ids"] == [c["id"] for c in cards]
    assert release["ruleset_id"] == "classic-slice-rules-v99"
    assert not set(EXPECTED) & {c["id"] for c in cards}

    cards.extend([
        dict(id="CS2_084", revision="4944-r1", name=archives["zhCN"]["CS2_084"]["name"], **{"class": "Hunter"}, kind="Spell", cost=0, attack=0, health=0, durability=0, collectible=True, rarity="Common", keywords=[], effects=[{"op": "SetMinionHealthOne"}], targeting={"kind": "Minion", "requirement": "Required"}),
        dict(id="EX1_549", revision="4944-r1", name=archives["zhCN"]["EX1_549"]["name"], **{"class": "Hunter"}, kind="Spell", cost=1, attack=0, health=0, durability=0, collectible=True, rarity="Epic", keywords=[], effects=[{"op": "GiveBeastAttackAndImmuneThisTurn", "attack": 2}], targeting={"kind": "Minion", "requirement": "Required"}),
        dict(id="DS1_188", revision="4944-r1", name=archives["zhCN"]["DS1_188"]["name"], **{"class": "Hunter"}, kind="Weapon", cost=7, attack=5, health=0, durability=2, collectible=True, rarity="Epic", keywords=[], effects=[]),
    ])
    release.update(release_id=NEW, ruleset_id="classic-slice-rules-v100", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v38 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if args.check else "Generated") + " v38: 311 definitions, Hunter 17/25")

if __name__ == "__main__":
    main()
