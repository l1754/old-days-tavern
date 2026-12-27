"""Build the cumulative Warlock v46 catalog from SHA-pinned v45 and 4944.

Only EX1_598/EX1_614 gain Demon metadata in the new copy. Historical files
are never regenerated. Resolution, hidden state and RNG belong to engine.
"""
from __future__ import annotations

import argparse
import copy
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v45"
NEW = "classic-4944-classes-v46"
RULESET = "classic-slice-rules-v108"
COLLECTIBLE_IDS = "CS2_057 CS2_059 CS2_061 CS2_062 CS2_063 CS2_064 CS2_065 EX1_301 EX1_302 EX1_303 EX1_304 EX1_306 EX1_308 EX1_309 EX1_310 EX1_312 EX1_313 EX1_315 EX1_316 EX1_317 EX1_319 EX1_320 EX1_323 EX1_596 NEW1_003".split()
TOKEN_IDS = ["EX1_317t", "EX1_tk34", "EX1_tk33", "EX1_323w", "EX1_323h"]
IDS = COLLECTIBLE_IDS + TOKEN_IDS
DEMON_CORRECTIONS = ("EX1_598", "EX1_614")
BANE_DEMONS = ["EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064"]
FROZEN = {
    f"content/cards/{OLD}.json": "0c70654a5013eac64dbd87cac1e5b78f7fa3f61dc97ca9abe91cc1f4b2a1766a",
    f"content/releases/{OLD}.json": "814c354d7249939b046ffac728b3f260ab0494880b111051ea59e5bbd3a1af17",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
KIND = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon", "HERO_POWER": "HeroPower", "HERO": "Hero"}
SOURCE_FIELDS = ("id", "cost", "type", "rarity", "set", "attack", "health", "durability", "mechanics", "race", "collectible", "playerClass", "playRequirements", "entourage")


def targeted(kind="Minion"):
    return {"targeting": {"kind": kind, "requirement": "Required"}}


def effect(op, **fields):
    return {"op": op, **fields}


BEHAVIORS = {
    "CS2_057": {**targeted(), "effects": [effect("Damage", amount=4, target="Chosen")]},
    "CS2_059": {"keywords": ["Stealth"], "end_of_turn": [effect("BuffRandomFriendlyMinion", attack=0, health=1)]},
    "CS2_061": {**targeted("Character"), "effects": [effect("DamageAndHealActingHero", damage=2, healing=2)]},
    "CS2_062": {"effects": [effect("DamageAllCharacters", amount=3, except_source=False)]},
    "CS2_063": {**targeted(), "effects": [effect("CorruptEnemyMinion")]},
    "CS2_064": {"effects": [effect("DamageAllCharacters", amount=1, except_source=True)]},
    "CS2_065": {"keywords": ["Taunt"]},
    "EX1_301": {"keywords": ["Taunt"], "effects": [effect("DestroyManaCrystal", amount=1)]},
    "EX1_302": {**targeted(), "effects": [effect("DamageAndDrawIfKilled", amount=1)]},
    "EX1_303": {**targeted(), "effects": [effect("Shadowflame")]},
    "EX1_304": {"effects": [effect("ConsumeAdjacentMinions")]},
    "EX1_306": {"effects": [effect("DiscardRandomHand", count=1)]},
    "EX1_308": {**targeted("Character"), "effects": [effect("DamageAndDiscard", damage=4, discard=1)]},
    "EX1_309": {**targeted(), "effects": [effect("DestroyMinionAndHealActingHero", healing=3)]},
    "EX1_310": {"keywords": ["Charge"], "effects": [effect("DiscardRandomHand", count=2)]},
    "EX1_312": {"effects": [effect("DestroyAllMinions")]},
    "EX1_313": {"effects": [effect("Damage", amount=5, target="ActingHero")]},
    "EX1_315": {"friendly_minion_cost_discount": 2},
    "EX1_316": {**targeted(), "effects": [effect("PowerOverwhelming", attack=4, health=4)]},
    "EX1_317": {"effects": [effect("DrawDemonsOrCreateImps", count=2, fallback="EX1_317t")]},
    "EX1_319": {"effects": [effect("Damage", amount=3, target="ActingHero")]},
    "EX1_320": {**targeted("Character"), "effects": [effect("DamageAndSummonDemonIfKilled", amount=2, demons=BANE_DEMONS)]},
    "EX1_323": {"effects": [effect("ReplaceHero", hero="EX1_323h", hero_power="EX1_tk33", weapon="EX1_323w")]},
    "EX1_596": {**targeted(), "effects": [effect("Demonfire", damage=2, attack=2, health=2)]},
    "NEW1_003": {**targeted("DemonCharacter"), "effects": [effect("SacrificialPact", healing=5)]},
    "EX1_317t": {},
    "EX1_tk34": {},
    "EX1_tk33": {"effects": [effect("SummonToken", card="EX1_tk34", count=1)]},
    "EX1_323w": {},
    "EX1_323h": {},
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def load(relative):
    return json.loads((ROOT / relative).read_text(encoding="utf-8"))


def validate_sources(source):
    for lang in ("enUS", "zhCN"):
        selected = {cid for cid, raw in source[lang].items() if raw.get("collectible") and raw.get("playerClass") == "WARLOCK" and raw.get("set") in ("CORE", "EXPERT1") and raw.get("type") in ("MINION", "SPELL", "WEAPON")}
        require(selected == set(COLLECTIBLE_IDS), f"{lang}: Warlock source selection drift")
        require(source[lang]["EX1_320"].get("entourage") == BANE_DEMONS, f"{lang}: exact ordered Bane entourage drift")
        require(all(source[lang][cid].get("race") == "DEMON" for cid in DEMON_CORRECTIONS), f"{lang}: inherited Demon source drift")
    for cid in IDS + list(DEMON_CORRECTIONS):
        a, b = source["enUS"][cid], source["zhCN"][cid]
        for field in SOURCE_FIELDS:
            require((field in a) == (field in b) and a.get(field) == b.get(field), f"bilingual drift: {cid}.{field}")
        if cid in IDS:
            require(bool(a.get("collectible")) == (cid in COLLECTIBLE_IDS), f"collectible source drift: {cid}")
    require(source["enUS"]["EX1_323h"]["type"] == "HERO", "Jaraxxus hero source type")
    require("rarity" not in source["enUS"]["EX1_tk33"] and "rarity" not in source["enUS"]["EX1_323w"], "unspecified derivative rarity must stay unspecified")


def archives():
    for path, digest in FROZEN.items():
        require(hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == digest, "Frozen input drift: " + path)
    source = {}
    for lang in ("enUS", "zhCN"):
        rows = load(f"content/sources/4944.{lang}.cards.json")
        require(len(rows) == len({r["id"] for r in rows}) == 713, "duplicate/missing archive ID")
        source[lang] = {r["id"]: r for r in rows}
    validate_sources(source)
    return source


def metadata(raw, chinese):
    # Required CardDef fields use structural defaults, not invented source keys.
    result = dict(name=chinese["name"], **{"class": raw.get("playerClass", "NEUTRAL").title()}, kind=KIND[raw["type"]], collectible=raw.get("collectible", False))
    result.update({key: raw.get(key, 0) for key in ("cost", "attack", "health", "durability")})
    for key in ("rarity", "race"):
        if key in raw:
            result[key] = raw[key].title()
    return result


def new_definition(cid, source):
    card = dict(id=cid, revision="4944-r1", **metadata(source["enUS"][cid], source["zhCN"][cid]))
    card.update(copy.deepcopy(BEHAVIORS[cid]))
    card.setdefault("keywords", [])
    card.setdefault("effects", [])
    return card


def validate_cards(cards, release, source=None, old=None):
    source = archives() if source is None else source
    old = load(f"content/cards/{OLD}.json") if old is None else old
    require(len(cards) == len({c["id"] for c in cards}) == 405, "405 unique definitions required")
    require(release["release_id"] == NEW and release["ruleset_id"] == RULESET, "v46 release/rules identity")
    require(release["card_ids"] == [c["id"] for c in cards], "manifest/card order drift")
    require(len(old) == 375, "375 inherited definitions required")
    expected_inherited = copy.deepcopy(old)
    for card in expected_inherited:
        if card["id"] in DEMON_CORRECTIONS:
            require("race" not in card, "unexpected inherited race correction baseline")
            card["race"] = "Demon"
    require(cards[:375] == expected_inherited, "inherited drift beyond two exact Demon corrections")
    require(cards[375:] == [new_definition(cid, source) for cid in IDS], "v46 exact source/behavior shape drift")
    require(sum(c["collectible"] for c in cards) == 332, "332 collectible required")
    require(sum(c["collectible"] and c["class"] == "Warlock" for c in cards) == 25, "25 collectible Warlock required")
    require([c["id"] for c in cards if c["kind"] == "Hero"] == ["EX1_323h"], "only exact noncollectible Jaraxxus Hero allowed")
    for card in cards:
        expected = metadata(source["enUS"][card["id"]], source["zhCN"][card["id"]])
        for field, value in expected.items():
            # Other inherited optional race metadata is deliberately immutable.
            if field == "race" and card["id"] not in IDS + list(DEMON_CORRECTIONS) and "race" not in card:
                continue
            require(card.get(field) == value, f"metadata drift: {card['id']}.{field}")


def build():
    source = archives()
    old = load(f"content/cards/{OLD}.json")
    release = load(f"content/releases/{OLD}.json")
    require(release["card_ids"] == [c["id"] for c in old] and release["ruleset_id"] == "classic-slice-rules-v107", "v45 input identity")
    require(len(IDS) == len(set(IDS)) == 30 and set(BEHAVIORS) == set(IDS), "exact new ID/behavior set")
    require(not set(IDS) & {c["id"] for c in old}, "new ID already inherited")
    cards = copy.deepcopy(old)
    for card in cards:
        if card["id"] in DEMON_CORRECTIONS:
            card["race"] = "Demon"
    cards.extend(new_definition(cid, source) for cid in IDS)
    release.update(release_id=NEW, ruleset_id=RULESET, card_ids=[c["id"] for c in cards])
    validate_cards(cards, release, source, old)
    return cards, release


def generate(check=False):
    cards, release = build()
    outputs = []
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        outputs.append((path, blob))
    if not check:
        require(not any(path.exists() for path, _ in outputs), "v46 already exists; use --check, never overwrite")
    for path, blob in outputs:
        if check:
            require(path.is_file() and path.read_bytes() == blob, "v46 snapshot drift: " + str(path))
        else:
            with path.open("xb") as output:
                output.write(blob)
    print(f"{'Checked' if check else 'Generated'} v46: 405 definitions, 332/383 collectible, Warlock 25/25; 373 inherited identical, 2 Demon-only corrections")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    generate(check=parser.parse_args().check)


if __name__ == "__main__":
    main()
