"""Build Priest v45 from immutable v44 and SHA-pinned bilingual 4944 archives.

The 347 inherited definitions are copied exactly. Rule operations follow the
approved priest-next contract (v107); old snapshots are never regenerated.
"""
from __future__ import annotations

import argparse
import copy
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v44"
NEW = "classic-4944-classes-v45"
RULESET = "classic-slice-rules-v107"
COLLECTIBLE_IDS = "CS1_112 CS1_113 CS1_129 CS1_130 CS2_003 CS2_004 CS2_234 CS2_235 CS2_236 DS1_233 EX1_091 EX1_332 EX1_334 EX1_335 EX1_339 EX1_341 EX1_345 EX1_350 EX1_591 EX1_621 EX1_622 EX1_623 EX1_624 EX1_625 EX1_626".split()
TOKEN_IDS = ["EX1_345t", "EX1_625t", "EX1_625t2"]
IDS = COLLECTIBLE_IDS + TOKEN_IDS
FROZEN = {
    f"content/cards/{OLD}.json": "7d1770b546f45247aa961da679203abb9c8ef56ebd299357a90cbff5a08731cc",
    f"content/releases/{OLD}.json": "39aa8baf8e9c4aaf545f344e01fc54bab123bc9a99100c2908c3c44817ca8b53",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
KIND = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon", "HERO_POWER": "HeroPower"}


def targeted(kind="Minion", requirement="Required"):
    return {"targeting": {"kind": kind, "requirement": requirement}}


def effect(op, **fields):
    return {"op": op, **fields}


# These are declarative shapes only; all resolution and hidden RNG stay in engine.
BEHAVIORS = {
    "CS1_112": {"effects": [effect("HolyNova", damage=2, healing=2)]},
    "CS1_113": {**targeted(), "effects": [effect("ControlChosenEnemyMinion", max_attack=None, temporary=False)]},
    "CS1_129": {**targeted(), "effects": [effect("SetAttackToCurrentHealth")]},
    "CS1_130": {**targeted("Character"), "effects": [effect("Damage", amount=2, target="Chosen")]},
    "CS2_003": {"effects": [effect("CopyRandomEnemyHandCard")]},
    "CS2_004": {**targeted(), "effects": [effect("BuffMinionStats", attack=0, health=2), effect("Draw", count=1)]},
    "CS2_234": {**targeted(), "effects": [effect("DestroyMinionWithAttackAtMost", attack=3)]},
    "CS2_235": {"healed_minion_draw": 1},
    "CS2_236": {**targeted(), "effects": [effect("DoubleCurrentHealth")]},
    "DS1_233": {"effects": [effect("Damage", amount=5, target="OpposingHero")]},
    "EX1_091": {**targeted(requirement="IfAvailable"), "effects": [effect("ControlChosenEnemyMinion", max_attack=2, temporary=False)]},
    "EX1_332": {**targeted(), "effects": [effect("Silence")]},
    "EX1_334": {**targeted(), "effects": [effect("ControlChosenEnemyMinion", max_attack=3, temporary=True)]},
    "EX1_335": {"attack_equals_health": True},
    "EX1_339": {"effects": [effect("CopyEnemyDeckCards", count=2)]},
    "EX1_341": {"start_of_turn": [effect("HealRandomDamagedFriendlyCharacter", amount=3)]},
    "EX1_345": {"effects": [effect("SummonCopyEnemyDeckMinion", fallback="EX1_345t")]},
    "EX1_350": {"spell_and_power_double": True},
    "EX1_591": {"healing_to_damage": True},
    "EX1_621": {"effects": [effect("HealAllMinions", amount=4)]},
    "EX1_622": {**targeted(), "effects": [effect("DestroyMinionWithAttackAtLeast", attack=5)]},
    "EX1_623": {**targeted(requirement="IfAvailable"), "effects": [effect("BuffFriendlyMinion", attack=0, health=3)]},
    "EX1_624": {**targeted("Character"), "effects": [effect("HolyFire", damage=5, healing=5)]},
    "EX1_625": {"effects": [effect("UpgradeShadowform")]},
    "EX1_626": {"effects": [effect("SilenceEnemyMinions"), effect("Draw", count=1)]},
    "EX1_345t": {},
    "EX1_625t": {**targeted("Character"), "effects": [effect("Damage", amount=2, target="Chosen")]},
    "EX1_625t2": {**targeted("Character"), "effects": [effect("Damage", amount=3, target="Chosen")]},
}


def load(relative):
    return json.loads((ROOT / relative).read_text(encoding="utf-8"))


def archives():
    for path, digest in FROZEN.items():
        if hashlib.sha256((ROOT / path).read_bytes()).hexdigest() != digest:
            raise ValueError("Frozen input drift: " + path)
    result = {}
    for lang in ("enUS", "zhCN"):
        rows = load(f"content/sources/4944.{lang}.cards.json")
        assert len(rows) == len({r["id"] for r in rows}), "duplicate archive ID"
        result[lang] = {r["id"]: r for r in rows}
        selected = {r["id"] for r in rows if r.get("collectible") and r.get("playerClass") == "PRIEST" and r.get("set") in ("CORE", "EXPERT1") and r.get("type") in ("MINION", "SPELL", "WEAPON")}
        assert selected == set(COLLECTIBLE_IDS), (lang, selected)
        assert all(cid in result[lang] for cid in IDS)
    for cid in IDS:
        a, b = result["enUS"][cid], result["zhCN"][cid]
        for field in ("id", "cost", "type", "rarity", "set", "attack", "health", "durability", "mechanics", "race", "collectible", "playerClass", "playRequirements"):
            assert a.get(field) == b.get(field), (cid, field)
        assert bool(a.get("collectible")) == (cid in COLLECTIBLE_IDS)
    return result


def metadata(raw, chinese):
    fields = dict(name=chinese["name"], **{"class": raw.get("playerClass", "NEUTRAL").title()}, kind=KIND[raw["type"]], collectible=raw.get("collectible", False))
    fields.update({k: raw.get(k, 0) for k in ("cost", "attack", "health", "durability")})
    if "rarity" in raw:
        fields["rarity"] = raw["rarity"].title()
    return fields


def build():
    source = archives()
    old = load(f"content/cards/{OLD}.json")
    release = load(f"content/releases/{OLD}.json")
    assert len(old) == 347 and release["card_ids"] == [c["id"] for c in old]
    assert release["ruleset_id"] == "classic-slice-rules-v106"
    assert len(IDS) == len(set(IDS)) == 28
    assert not set(IDS) & {c["id"] for c in old}
    assert set(BEHAVIORS) == set(IDS)
    cards = copy.deepcopy(old)
    for cid in IDS:
        card = dict(id=cid, revision="4944-r1", **metadata(source["enUS"][cid], source["zhCN"][cid]))
        card.update(copy.deepcopy(BEHAVIORS[cid]))
        card.setdefault("keywords", [])
        card.setdefault("effects", [])
        cards.append(card)
    assert cards[:347] == old, "inherited definition drift"
    assert len(cards) == len({c["id"] for c in cards}) == 375
    assert sum(c["collectible"] for c in cards) == 307
    assert sum(c["collectible"] and c["class"] == "Priest" for c in cards) == 25
    # Recheck all inherited and new metadata without ever repairing old fields.
    for card in cards:
        expected = metadata(source["enUS"][card["id"]], source["zhCN"][card["id"]])
        for field, value in expected.items():
            assert card.get(field) == value, (card["id"], field, card.get(field), value)
    release.update(release_id=NEW, ruleset_id=RULESET, card_ids=[c["id"] for c in cards])
    return cards, release


def generate(check=False):
    cards, release = build()
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != blob:
                raise ValueError("v45 snapshot drift: " + str(path))
        else:
            with path.open("xb") as output:
                output.write(blob)
    print(f"{'Checked' if check else 'Generated'} v45: 375 definitions, 307/383 collectible, Priest 25/25; 347 inherited definitions unchanged")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    generate(check=parser.parse_args().check)


if __name__ == "__main__":
    main()
