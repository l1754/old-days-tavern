"""Build the cumulative Shaman v47 catalog from SHA-pinned v46 and 4944.

Only four basic Totems gain source-proven Totem metadata in the new copy. Historical files
are never regenerated. Resolution, hidden state and RNG belong to engine.
"""
from __future__ import annotations

import argparse
import copy
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v46"
NEW = "classic-4944-classes-v47"
RULESET = "classic-slice-rules-v109"
COLLECTIBLE_IDS = "CS2_037 CS2_038 CS2_039 CS2_041 CS2_042 CS2_045 CS2_046 CS2_053 EX1_238 EX1_241 EX1_243 EX1_244 EX1_245 EX1_246 EX1_247 EX1_248 EX1_250 EX1_251 EX1_258 EX1_259 EX1_565 EX1_567 EX1_575 EX1_587 NEW1_010".split()
TOKEN_IDS = ["hexfrog", "EX1_tk11"]
IDS = COLLECTIBLE_IDS + TOKEN_IDS
TOTEM_CORRECTIONS = ("CS2_050", "CS2_051", "CS2_052", "NEW1_009")
FROZEN = {
    f"content/cards/{OLD}.json": "8265d04ac9cdacf1aaf2930c6db841fa95aee629400bd016cc027d72d08a5d2b",
    f"content/releases/{OLD}.json": "ca06a4dbe109bd8d3347f51619b21d1986b401733152e17f047a330daf886fea",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
KIND = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon", "HERO_POWER": "HeroPower", "HERO": "Hero"}
SOURCE_FIELDS = ("id", "cost", "type", "rarity", "set", "attack", "health", "durability", "mechanics", "race", "collectible", "playerClass", "playRequirements", "entourage", "overload", "spellDamage")


def targeted(kind="Minion"):
    return {"targeting": {"kind": kind, "requirement": "Required"}}


def effect(op, **fields):
    return {"op": op, **fields}


# Exact interface from engine-owned SHAMAN-CONTRACT.md revision 1.
BEHAVIORS = {
    "CS2_037": {
        "targeting": {
            "kind": "Character",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "DamageEnemyCharacterAndFreeze",
                "amount": 1
            }
        ]
    },
    "CS2_038": {
        "targeting": {
            "kind": "Minion",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "AncestralSpirit"
            }
        ]
    },
    "CS2_039": {
        "targeting": {
            "kind": "Minion",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "GrantWindfury",
                "friendly_only": False
            }
        ]
    },
    "CS2_041": {
        "targeting": {
            "kind": "Minion",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "HealFullAndTaunt"
            }
        ]
    },
    "CS2_042": {
        "targeting": {
            "kind": "Character",
            "requirement": "IfAvailable"
        },
        "effects": [
            {
                "op": "Damage",
                "amount": 3,
                "target": "Chosen"
            }
        ]
    },
    "CS2_045": {
        "targeting": {
            "kind": "Character",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "BuffFriendlyCharacterThisTurn",
                "attack": 3
            }
        ]
    },
    "CS2_046": {
        "effects": [
            {
                "op": "BuffFriendlyMinionsThisTurn",
                "attack": 3
            }
        ]
    },
    "CS2_053": {
        "effects": [
            {
                "op": "DrawWithCostReduction",
                "amount": 3
            }
        ]
    },
    "EX1_238": {
        "targeting": {
            "kind": "Character",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "Damage",
                "amount": 3,
                "target": "Chosen"
            }
        ],
        "overload": 1
    },
    "EX1_241": {
        "targeting": {
            "kind": "Character",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "Damage",
                "amount": 5,
                "target": "Chosen"
            }
        ],
        "overload": 2
    },
    "EX1_243": {
        "keywords": [
            "Windfury"
        ],
        "overload": 2
    },
    "EX1_244": {
        "effects": [
            {
                "op": "BuffFriendlyTotemsHealth",
                "health": 2
            }
        ]
    },
    "EX1_245": {
        "targeting": {
            "kind": "Minion",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "SilenceThenDamage",
                "amount": 1
            }
        ]
    },
    "EX1_246": {
        "targeting": {
            "kind": "Minion",
            "requirement": "Required"
        },
        "effects": [
            {
                "op": "Transform",
                "into": "hexfrog"
            }
        ]
    },
    "EX1_247": {
        "overload": 1
    },
    "EX1_248": {
        "effects": [
            {
                "op": "SummonToken",
                "card": "EX1_tk11",
                "count": 2
            }
        ],
        "overload": 2
    },
    "EX1_250": {
        "keywords": [
            "Taunt"
        ],
        "overload": 3
    },
    "EX1_251": {
        "effects": [
            {
                "op": "DamageRandomEnemyMinions",
                "amount": 2,
                "count": 2
            }
        ],
        "overload": 2
    },
    "EX1_258": {
        "overload_play_stats": 1
    },
    "EX1_259": {
        "effects": [
            {
                "op": "DamageRandomRangeEnemyMinions",
                "min": 2,
                "max": 3
            }
        ],
        "overload": 2
    },
    "EX1_565": {
        "adjacent_attack_aura": 2
    },
    "EX1_567": {
        "keywords": [
            "Windfury"
        ],
        "overload": 2
    },
    "EX1_575": {
        "end_of_turn": [
            {
                "op": "Draw",
                "count": 1
            }
        ]
    },
    "EX1_587": {
        "targeting": {
            "kind": "Minion",
            "requirement": "IfAvailable"
        },
        "effects": [
            {
                "op": "GrantWindfury",
                "friendly_only": True
            }
        ]
    },
    "NEW1_010": {
        "keywords": [
            "Windfury",
            "Charge",
            "DivineShield",
            "Taunt"
        ]
    },
    "hexfrog": {
        "keywords": [
            "Taunt"
        ]
    },
    "EX1_tk11": {
        "keywords": [
            "Taunt"
        ]
    }
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def load(relative):
    return json.loads((ROOT / relative).read_text(encoding="utf-8"))


def validate_sources(source):
    for lang in ("enUS", "zhCN"):
        selected = {cid for cid, raw in source[lang].items() if raw.get("collectible") and raw.get("playerClass") == "SHAMAN" and raw.get("set") in ("CORE", "EXPERT1") and raw.get("type") in ("MINION", "SPELL", "WEAPON")}
        require(selected == set(COLLECTIBLE_IDS), f"{lang}: Shaman source selection drift")
        require(all(source[lang][cid].get("race") == "TOTEM" for cid in TOTEM_CORRECTIONS), f"{lang}: inherited Totem source drift")
    for cid in IDS + list(TOTEM_CORRECTIONS):
        a, b = source["enUS"][cid], source["zhCN"][cid]
        for field in SOURCE_FIELDS:
            require((field in a) == (field in b) and a.get(field) == b.get(field), f"bilingual drift: {cid}.{field}")
        if cid in IDS:
            require(bool(a.get("collectible")) == (cid in COLLECTIBLE_IDS), f"collectible source drift: {cid}")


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
    require(cid in IDS and cid in BEHAVIORS, "unmapped new card behavior: " + cid)
    card = dict(id=cid, revision="4944-r1", **metadata(source["enUS"][cid], source["zhCN"][cid]))
    card.update(copy.deepcopy(BEHAVIORS[cid]))
    card.setdefault("keywords", [])
    card.setdefault("effects", [])
    return card


def validate_cards(cards, release, source=None, old=None):
    source = archives() if source is None else source
    old = load(f"content/cards/{OLD}.json") if old is None else old
    require(len(cards) == len({c["id"] for c in cards}) == 432, "432 unique definitions required")
    require(release["release_id"] == NEW and release["ruleset_id"] == RULESET, "v47 release/rules identity")
    expected_release = load(f"content/releases/{OLD}.json")
    expected_release.update(release_id=NEW, ruleset_id=RULESET, card_ids=[c["id"] for c in cards])
    require(release == expected_release, "exact manifest/source/rng/card order drift")
    require(len(old) == 405, "405 inherited definitions required")
    expected_inherited = copy.deepcopy(old)
    for card in expected_inherited:
        if card["id"] in TOTEM_CORRECTIONS:
            require("race" not in card, "unexpected inherited race correction baseline")
            card["race"] = "Totem"
    require(cards[:405] == expected_inherited, "inherited drift beyond four exact Totem corrections")
    require(cards[405:] == [new_definition(cid, source) for cid in IDS], "v47 exact source/behavior shape drift")
    require(sum(c["collectible"] for c in cards) == 357, "357 collectible required")
    require(sum(c["collectible"] and c["class"] == "Shaman" for c in cards) == 25, "25 collectible Shaman required")
    require([c["id"] for c in cards if c["kind"] == "Hero"] == ["EX1_323h"], "only exact noncollectible Jaraxxus Hero allowed")
    for card in cards:
        expected = metadata(source["enUS"][card["id"]], source["zhCN"][card["id"]])
        for field, value in expected.items():
            # Other inherited optional race metadata is deliberately immutable.
            if field == "race" and card["id"] not in IDS + list(TOTEM_CORRECTIONS) and "race" not in card:
                continue
            require(card.get(field) == value, f"metadata drift: {card['id']}.{field}")


def build():
    source = archives()
    old = load(f"content/cards/{OLD}.json")
    release = load(f"content/releases/{OLD}.json")
    require(release["card_ids"] == [c["id"] for c in old] and release["ruleset_id"] == "classic-slice-rules-v108", "v46 input identity")
    require(len(IDS) == len(set(IDS)) == 27 and set(BEHAVIORS) == set(IDS), "exact new ID/behavior set")
    require(not set(IDS) & {c["id"] for c in old}, "new ID already inherited")
    cards = copy.deepcopy(old)
    for card in cards:
        if card["id"] in TOTEM_CORRECTIONS:
            card["race"] = "Totem"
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
        require(not any(path.exists() for path, _ in outputs), "v47 already exists; use --check, never overwrite")
    for path, blob in outputs:
        if check:
            require(path.is_file() and path.read_bytes() == blob, "v47 snapshot drift: " + str(path))
        else:
            with path.open("xb") as output:
                output.write(blob)
    print(f"{'Checked' if check else 'Generated'} v47: 432 definitions, 357/383 collectible, Shaman 25/25; 401 inherited identical, 4 Totem-only corrections")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    generate(check=parser.parse_args().check)


if __name__ == "__main__":
    main()
