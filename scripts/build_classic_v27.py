"""Generate archive-locked Classic v27 Choose One cards without modifying v26."""
import argparse
import hashlib
import json
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v26"
NEW = "classic-4944-classes-v27"
RULES = "classic-slice-rules-v90"
FROZEN = {
    f"content/cards/{OLD}.json": "d16f915a25c01cc17fa2ba7f30b2a76f17ea80cbec6af0b01c5f4dfd7b15e6af",
    f"content/releases/{OLD}.json": "c1a792d0512e6888b2dcc5531a8b2459f0ff3bb82c605b71f9b14dff588f960d",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
WORDS = {
    "enUS": {
        "NEW1_007": ("Starfall", "<b>Choose One -</b> Deal $5 damage to a minion; or $2 damage to all enemy minions."),
        "NEW1_007a": ("Starfall", "Deal $2 damage to all enemy minions."),
        "NEW1_007b": ("Starfall", "Deal $5 damage to a minion."),
        "EX1_166": ("Keeper of the Grove", "<b>Choose One</b> - Deal 2 damage; or <b>Silence</b> a minion."),
        "EX1_166a": ("Moonfire", "Deal 2 damage."),
        "EX1_166b": ("Dispel", "<b>Silence</b> a minion."),
    },
    "zhCN": {
        "NEW1_007": ("星辰坠落", "<b>抉择</b>：对一个随从造成$5点伤害；或者对所有敌方随从造成$2点伤害。"),
        "NEW1_007a": ("星辰坠落", "对所有敌方随从造成$2点伤害。"),
        "NEW1_007b": ("星辰坠落", "对一个随从造成$5点伤害。"),
        "EX1_166": ("丛林守护者", "<b>抉择</b>：造成2点伤害；或者<b>沉默</b>一个随从。"),
        "EX1_166a": ("月火术", "造成2点伤害。"),
        "EX1_166b": ("禁魔", "<b>沉默</b>一个随从。"),
    },
}
# Archive shape, verified field by field. Branch order deliberately follows the
# archived ids, which is NOT the wording order: NEW1_007a is the second clause.
SHAPE = {
    "NEW1_007": dict(cost=5, type="SPELL", rarity="RARE", collectible=True, playRequirements=None, attack=None, health=None),
    "NEW1_007a": dict(cost=0, type="SPELL", rarity=None, collectible=None, playRequirements=None, attack=None, health=None),
    "NEW1_007b": dict(cost=0, type="SPELL", rarity=None, collectible=None, playRequirements={"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0}, attack=None, health=None),
    "EX1_166": dict(cost=4, type="MINION", rarity="RARE", collectible=True, playRequirements=None, attack=2, health=4),
    "EX1_166a": dict(cost=0, type="SPELL", rarity=None, collectible=None, playRequirements={"REQ_TARGET_TO_PLAY": 0}, attack=None, health=None),
    "EX1_166b": dict(cost=0, type="SPELL", rarity=None, collectible=None, playRequirements={"REQ_TARGET_TO_PLAY": 0, "REQ_MINION_TARGET": 0}, attack=None, health=None),
}
MINION = {"kind": "Minion", "requirement": "Required"}
CHARACTER = {"kind": "Character", "requirement": "Required"}
BRANCHES = {
    # NEW1_007a is "2 damage to all enemy minions" (text clause 2);
    # NEW1_007b is "5 damage to a minion" (text clause 1).
    "NEW1_007": [
        {"id": "NEW1_007a", "effects": [{"op": "DamageMinions", "amount": 2, "scope": "Enemy"}]},
        {"id": "NEW1_007b", "targeting": MINION, "effects": [{"op": "Damage", "amount": 5, "target": "Chosen"}]},
    ],
    # EX1_166a deals 2 damage to any character; EX1_166b silences a minion.
    "EX1_166": [
        {"id": "EX1_166a", "targeting": CHARACTER, "effects": [{"op": "Damage", "amount": 2, "target": "Chosen"}]},
        {"id": "EX1_166b", "targeting": MINION, "effects": [{"op": "Silence"}]},
    ],
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    for path, digest in FROZEN.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise SystemExit(f"Frozen input drift: {path}")
    archives = {}
    for language, words in WORDS.items():
        archive = json.loads((ROOT / f"content/sources/4944.{language}.cards.json").read_text(encoding="utf-8"))
        if len({c["id"] for c in archive}) != len(archive):
            raise SystemExit(f"Duplicate archive ID: {language}")
        selected = {c["id"]: c for c in archive if c["id"] in words}
        if set(selected) != set(words):
            raise SystemExit(f"Missing archive branch: {language}")
        for id, source in selected.items():
            if (source.get("name"), source.get("text")) != words[id]:
                raise SystemExit(f"Archive wording drift: {language}/{id}")
            for key, value in SHAPE[id].items():
                if source.get(key) != value:
                    raise SystemExit(f"Archive drift: {language}/{id}/{key}")
            if source.get("set") != "EXPERT1" or source.get("playerClass") != "DRUID":
                raise SystemExit(f"Archive class/set drift: {language}/{id}")
            if source.get("mechanics") != (["SILENCE"] if id == "EX1_166b" else None):
                raise SystemExit(f"Archive mechanics drift: {language}/{id}")
        archives[language] = selected
    cards = json.loads((ROOT / f"content/cards/{OLD}.json").read_text(encoding="utf-8"))
    if len(cards) != 273 or any(c["id"] in WORDS["enUS"] for c in cards):
        raise SystemExit("v26 catalog drift")
    for id in ("NEW1_007", "EX1_166"):
        src = archives["zhCN"][id]
        parent = SHAPE[id]
        cards.append(
            dict(
                id=id,
                revision="4944-r1",
                name=src["name"],
                **{"class": "Druid"},
                kind="Spell" if parent["type"] == "SPELL" else "Minion",
                cost=src["cost"],
                attack=parent["attack"] or 0,
                health=parent["health"] or 0,
                durability=0,
                collectible=True,
                rarity="Rare",
                keywords=[],
                effects=[],
                choices=BRANCHES[id],
            )
        )
    manifest = json.loads((ROOT / f"content/releases/{OLD}.json").read_text(encoding="utf-8"))
    manifest.update(release_id=NEW, ruleset_id=RULES, card_ids=[card["id"] for card in cards])
    if len(cards) != 275 or len(set(manifest["card_ids"])) != 275:
        raise SystemExit("v27 card count drift")
    branch_ids = {branch["id"] for branches in BRANCHES.values() for branch in branches}
    if branch_ids & {card["id"] for card in cards}:
        raise SystemExit("branch id leaked into the catalog")
    for folder, value in (("cards", cards), ("releases", manifest)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        data = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != data:
                raise SystemExit(f"v27 catalog drift: {path.name}")
        else:
            path.write_bytes(data)
    print(f"{'Checked' if check else 'Generated'} {NEW}: {len(cards)} definitions, v26 and both 4944 archives frozen")


if __name__ == "__main__":
    main()
