"""Build Hunter v36 from SHA-locked v35 and literal bilingual 4944 records."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v35"
NEW = "classic-4944-classes-v36"
FROZEN = {
    f"content/cards/{OLD}.json": "091dabfab60bb0eb64fa11504ddb5e943afdb67159fd23ebbba3452bfc5aded0",
    f"content/releases/{OLD}.json": "a8cf1853e130c4809cde72da685c571073aa3535163b4e70d054c38cb48c6494",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
FIELDS = ("cost", "type", "rarity", "set", "attack", "health", "mechanics", "race", "collectible", "playerClass", "name", "text", "playRequirements")
EXPECTED = {
    "EX1_539": ((3, "SPELL", "COMMON", "CORE", None, None, None, None, True, "HUNTER", "Kill Command", "Deal $3 damage.  If you have a Beast, deal $5 damage instead.", {"REQ_TARGET_TO_PLAY": 0}), ("杀戮命令", "造成$3点伤害，如果你有任何野兽在场上，则改为造成$5点伤害。")),
    "DS1_070": ((4, "MINION", "FREE", "CORE", 4, 3, ["BATTLECRY"], None, True, "HUNTER", "Houndmaster", "<b>Battlecry:</b> Give a friendly Beast +2/+2 and <b>Taunt</b>.", {"REQ_FRIENDLY_TARGET": 0, "REQ_TARGET_IF_AVAILABLE": 0, "REQ_TARGET_WITH_RACE": 20}), ("驯兽师", "<b>战吼：</b>使一个友方野兽获得+2/+2并获得<b>嘲讽</b>。")),
    "EX1_537": ((5, "SPELL", "RARE", "EXPERT1", None, None, None, None, True, "HUNTER", "Explosive Shot", "Deal $5 damage to a minion and $2 damage to adjacent ones.", {"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0}), ("爆炸射击", "对一个随从造成$5点伤害，并对其相邻的随从造成$2点伤害。")),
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
            actual = tuple(archives[lang][id].get(key) for key in FIELDS)
            required = english if lang == "enUS" else (*english[:10], *chinese, english[12])
            assert actual == required, f"archive field drift: {lang}/{id}: {actual!r}"
            if args.archive:
                print(lang, id, json.dumps(dict(zip(FIELDS, actual)), ensure_ascii=False))
    if args.archive:
        return
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    release = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    assert len(cards) == 302 and release["card_ids"] == [c["id"] for c in cards]
    assert release["ruleset_id"] == "classic-slice-rules-v97"
    assert not set(EXPECTED) & {c["id"] for c in cards}
    def card(id, kind, cost, attack=0, health=0, rarity=None, targeting=None, effects=None):
        result = dict(id=id, revision="4944-r1", name=archives["zhCN"][id]["name"], **{"class": "Hunter"}, kind=kind, cost=cost, attack=attack, health=health, durability=0, collectible=True, keywords=[], effects=effects or [])
        if rarity: result["rarity"] = rarity
        if targeting: result["targeting"] = targeting
        return result
    cards.extend([
        card("EX1_539", "Spell", 3, rarity="Common", targeting={"kind": "Character", "requirement": "Required"}, effects=[{"op": "DamageIfFriendlyBeast", "normal": 3, "with_beast": 5}]),
        card("DS1_070", "Minion", 4, 4, 3, rarity="Free", targeting={"kind": "Minion", "requirement": "IfAvailable"}, effects=[{"op": "BuffFriendlyBeastAndTaunt", "attack": 2, "health": 2}]),
        card("EX1_537", "Spell", 5, rarity="Rare", targeting={"kind": "Minion", "requirement": "Required"}, effects=[{"op": "DamageChosenAndAdjacent", "primary": 5, "adjacent": 2}]),
    ])
    release.update(release_id=NEW, ruleset_id="classic-slice-rules-v98", card_ids=[c["id"] for c in cards])
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if args.check:
            if not path.is_file() or path.read_bytes() != blob:
                raise SystemExit("v36 snapshot drift: " + str(path))
        else:
            path.write_bytes(blob)
    print(("Checked" if args.check else "Generated") + " v36: 305 definitions, Hunter 11/25")

if __name__ == "__main__":
    main()
