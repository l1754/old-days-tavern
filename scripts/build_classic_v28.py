"""Build archive-locked Classic Druid v28 from immutable v27."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v27"
NEW = "classic-4944-classes-v28"
FROZEN = {
    f"content/cards/{OLD}.json": "8fb3a53e514e23084454837f338c3d3972e5a4a8465b90796e1838225c3303aa",
    f"content/releases/{OLD}.json": "de1cf1c57976bdd6ec7c648c4144ae8295a2721a3c5ab5eeaaa7945004d6d895",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
WORDS = {
    "EX1_160": ("Power of the Wild", "<b>Choose One</b> - Give your minions +1/+1; or Summon a 3/2 Panther."),
    "EX1_160a": ("Summon a Panther", "Summon a 3/2 Panther."),
    "EX1_160b": ("Leader of the Pack", "Give your minions +1/+1."),
    "EX1_160t": ("Panther", None),
    "EX1_155": ("Mark of Nature", "<b>Choose One</b> - Give a minion +4 Attack; or +4 Health and <b>Taunt</b>."),
    "EX1_155a": ("Mark of Nature", "+4 Attack."),
    "EX1_155b": ("Mark of Nature", "+4 Health and <b>Taunt</b>."),
    "NEW1_008": ("Ancient of Lore", "<b>Choose One -</b> Draw 2 cards; or Restore 5 Health."),
    "NEW1_008a": ("Ancient Teachings", "Draw 2 cards."),
    "NEW1_008b": ("Ancient Secrets", "Restore 5 Health."),
}
ZH_WORDS = {
    "EX1_160": ("野性之力", "<b>抉择</b>：使你的随从获得+1/+1；或者召唤一个3/2的猎豹。"),
    "EX1_160a": ("召唤猎豹", "召唤一个3/2的猎豹。"),
    "EX1_160b": ("兽群领袖", "使你所有的随从获得+1/+1。"),
    "EX1_160t": ("猎豹", None),
    "EX1_155": ("自然印记", "<b>抉择</b>：使一个随从获得+4攻击力；或者+4生命值并具有<b>嘲讽</b>。"),
    "EX1_155a": ("自然印记", "+4攻击力。"),
    "EX1_155b": ("自然印记", "+4生命值并具有<b>嘲讽</b>。"),
    "NEW1_008": ("知识古树", "<b>抉择</b>：抽两张牌；或者恢复5点生命值。"),
    "NEW1_008a": ("古老的教诲", "抽两张牌。"),
    "NEW1_008b": ("古老的秘密", "恢复5点生命值。"),
}
TARGET_MINION = {"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0}
SHAPES = {
    "EX1_160": (2,"SPELL","COMMON",True,None,None,None,None),
    "EX1_160a": (0,"SPELL",None,None,None,None,None,None),
    "EX1_160b": (0,"SPELL",None,None,None,None,None,None),
    "EX1_160t": (2,"MINION","COMMON",None,3,2,"BEAST",None),
    "EX1_155": (3,"SPELL","COMMON",True,None,None,None,None),
    "EX1_155a": (0,"SPELL",None,None,None,None,None,TARGET_MINION),
    "EX1_155b": (0,"SPELL",None,None,None,None,None,TARGET_MINION),
    "NEW1_008": (7,"MINION","EPIC",True,5,5,None,None),
    "NEW1_008a": (0,"SPELL",None,None,None,None,None,None),
    "NEW1_008b": (0,"SPELL",None,None,None,None,None,{"REQ_TARGET_TO_PLAY": 0}),
}
MINION = {"kind": "Minion", "requirement": "Required"}
CHARACTER = {"kind": "Character", "requirement": "Required"}
BRANCHES = {
    "EX1_160": [
        {"id": "EX1_160a", "effects": [{"op": "SummonToken", "card": "EX1_160t", "count": 1}]},
        {"id": "EX1_160b", "effects": [{"op": "BuffFriendlyMinions", "attack": 1, "health": 1}]},
    ],
    "EX1_155": [
        {"id": "EX1_155a", "targeting": MINION, "effects": [{"op": "BuffAnyMinion", "attack": 4, "health": 0}]},
        {"id": "EX1_155b", "targeting": MINION, "effects": [{"op": "BuffChosenMinionAndTaunt", "attack": 0, "health": 4}]},
    ],
    "NEW1_008": [
        {"id": "NEW1_008a", "effects": [{"op": "Draw", "count": 2}]},
        {"id": "NEW1_008b", "targeting": CHARACTER, "effects": [{"op": "Heal", "amount": 5, "target": "Chosen"}]},
    ],
}

def main():
    check = argparse.ArgumentParser(description=__doc__)
    check.add_argument("--check", action="store_true")
    checked = check.parse_args().check
    for name, digest in FROZEN.items():
        if hashlib.sha256((ROOT / name).read_bytes()).hexdigest() != digest:
            raise SystemExit(f"Frozen input drift: {name}")
    archives = {}
    for lang in ("enUS", "zhCN"):
        records = json.loads((ROOT / f"content/sources/4944.{lang}.cards.json").read_text(encoding="utf-8"))
        if len({c["id"] for c in records}) != len(records):
            raise SystemExit(f"Duplicate archive ID: {lang}")
        selected = {c["id"]: c for c in records if c["id"] in WORDS}
        if set(selected) != set(WORDS):
            raise SystemExit(f"Missing archive IDs: {lang}")
        for id, row in selected.items():
            keys = ("cost","type","rarity","collectible","attack","health","race","playRequirements")
            if tuple(row.get(k) for k in keys) != SHAPES[id]:
                raise SystemExit(f"Archive shape drift: {lang}/{id}")
            if row.get("playerClass") != "DRUID" or row.get("set") != "EXPERT1" or row.get("mechanics") is not None:
                raise SystemExit(f"Archive class/set/mechanics drift: {lang}/{id}")
            if (row.get("name"), row.get("text")) != (WORDS if lang == "enUS" else ZH_WORDS)[id]:
                raise SystemExit(f"Archive wording drift: {lang}/{id}")
        archives[lang] = selected
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    if len(cards) != 275 or set(WORDS) & {card["id"] for card in cards}:
        raise SystemExit("v27 catalog drift")
    for id in ("EX1_160", "EX1_155", "NEW1_008", "EX1_160t"):
        row = archives["zhCN"][id]
        card = dict(id=id, revision="4944-r1", name=row["name"], **{"class":"Druid"},
                    kind="Minion" if row["type"] == "MINION" else "Spell", cost=row["cost"],
                    attack=row.get("attack",0), health=row.get("health",0), durability=0,
                    collectible=id != "EX1_160t", rarity="Epic" if id == "NEW1_008" else "Common",
                    keywords=[], effects=[])
        if id == "EX1_160t":
            card["race"] = "Beast"
        else:
            card["choices"] = BRANCHES[id]
        cards.append(card)
    manifest = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=NEW, ruleset_id="classic-slice-rules-v91", card_ids=[card["id"] for card in cards])
    if len(cards) != 279 or len(set(manifest["card_ids"])) != 279:
        raise SystemExit("v28 card count drift")
    assert {b["id"] for bs in BRANCHES.values() for b in bs}.isdisjoint(manifest["card_ids"])
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        output = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if checked:
            if not path.is_file() or path.read_bytes() != output:
                raise SystemExit(f"v28 snapshot drift: {path}")
        else:
            path.write_bytes(output)
    print(f"{'Checked' if checked else 'Generated'} {NEW}: {len(cards)} definitions, v27 and both 4944 archives frozen")

if __name__ == "__main__":
    main()
