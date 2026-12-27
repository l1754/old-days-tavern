"""Build cumulative Paladin v44 from frozen v43 and bilingual build 4944 archives.

Old snapshots and their replay semantics are never rewritten. Missing archived
rarity metadata is explicitly restored only in the new snapshot.
"""
from __future__ import annotations
import argparse
import copy
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OLD = "classic-4944-classes-v43"
NEW = "classic-4944-classes-v44"
RULESET = "classic-slice-rules-v106"
COLLECTIBLE_IDS = "CS2_087 CS2_088 CS2_089 CS2_091 CS2_092 CS2_093 CS2_094 CS2_097 EX1_130 EX1_132 EX1_136 EX1_349 EX1_354 EX1_355 EX1_360 EX1_362 EX1_363 EX1_365 EX1_366 EX1_371 EX1_379 EX1_382 EX1_383 EX1_384 EX1_619".split()
TOKEN_IDS = ["EX1_130a", "EX1_383t"]
IDS = COLLECTIBLE_IDS + TOKEN_IDS
FROZEN = {
    f"content/cards/{OLD}.json": "61ddd11616895b1353d9fe7fb9ffabb37658d684d2afd78871d6029ce4c36ad5",
    f"content/releases/{OLD}.json": "4f483339b4bef43281e59a0495c168fcddd8329e7dacd8d855a9b8cf691fa854",
    "content/sources/4944.enUS.cards.json": "0d76e12573d987fa7db5b78a102500352d18836894d8a7bdc947958a3a5c1e84",
    "content/sources/4944.zhCN.cards.json": "80e1961d3a60ddc26191d57000d682a7c7f525ac178e18d54dddf5533eec9705",
}
# Confirmed core contract, .tools/paladin-next/CONTRACT.md (single v106).
BEHAVIORS = json.loads(r'''{
  "CS2_087": {
    "effects": [
      {
        "op": "BuffMinionStats",
        "attack": 3,
        "health": 0
      }
    ],
    "targeting": {
      "kind": "Minion",
      "requirement": "Required"
    },
    "keywords": []
  },
  "CS2_088": {
    "effects": [
      {
        "op": "Heal",
        "amount": 6,
        "target": "ActingHero"
      }
    ],
    "keywords": []
  },
  "CS2_089": {
    "effects": [
      {
        "op": "Heal",
        "amount": 6,
        "target": "Chosen"
      }
    ],
    "targeting": {
      "kind": "Character",
      "requirement": "Required"
    },
    "keywords": []
  },
  "CS2_091": {
    "effects": [],
    "keywords": []
  },
  "CS2_092": {
    "effects": [
      {
        "op": "BuffMinionStats",
        "attack": 4,
        "health": 4
      }
    ],
    "targeting": {
      "kind": "Minion",
      "requirement": "Required"
    },
    "keywords": []
  },
  "CS2_093": {
    "effects": [
      {
        "op": "DamageAllEnemies",
        "amount": 2
      }
    ],
    "keywords": []
  },
  "CS2_094": {
    "effects": [
      {
        "op": "DamageChosenAndDraw",
        "amount": 3,
        "count": 1
      }
    ],
    "targeting": {
      "kind": "Character",
      "requirement": "Required"
    },
    "keywords": []
  },
  "CS2_097": {
    "hero_attack_heal": 2,
    "effects": [],
    "keywords": []
  },
  "EX1_130": {
    "secret": {
      "trigger": "SummonDefenderAndRedirect",
      "token": "EX1_130a"
    },
    "effects": [],
    "keywords": []
  },
  "EX1_132": {
    "secret": {
      "trigger": "ReflectHeroDamage"
    },
    "effects": [],
    "keywords": []
  },
  "EX1_136": {
    "secret": {
      "trigger": "ReviveFriendlyMinionWithOneHealth"
    },
    "effects": [],
    "keywords": []
  },
  "EX1_349": {
    "effects": [
      {
        "op": "DrawToOpponentHandSize"
      }
    ],
    "keywords": []
  },
  "EX1_354": {
    "effects": [
      {
        "op": "Heal",
        "amount": 8,
        "target": "Chosen"
      },
      {
        "op": "Draw",
        "count": 3
      }
    ],
    "targeting": {
      "kind": "Character",
      "requirement": "Required"
    },
    "keywords": []
  },
  "EX1_355": {
    "effects": [
      {
        "op": "DoubleMinionAttack"
      }
    ],
    "targeting": {
      "kind": "Minion",
      "requirement": "Required"
    },
    "keywords": []
  },
  "EX1_360": {
    "effects": [
      {
        "op": "SetMinionAttack",
        "attack": 1,
        "enemy_only": false
      }
    ],
    "targeting": {
      "kind": "Minion",
      "requirement": "Required"
    },
    "keywords": []
  },
  "EX1_362": {
    "effects": [
      {
        "op": "GiveDivineShield",
        "friendly_only": true
      }
    ],
    "targeting": {
      "kind": "Minion",
      "requirement": "IfAvailable"
    },
    "keywords": []
  },
  "EX1_363": {
    "effects": [
      {
        "op": "BlessingOfWisdom"
      }
    ],
    "targeting": {
      "kind": "Minion",
      "requirement": "Required"
    },
    "keywords": []
  },
  "EX1_365": {
    "effects": [
      {
        "op": "DrawAndDamageByCost"
      }
    ],
    "targeting": {
      "kind": "Character",
      "requirement": "Required"
    },
    "keywords": []
  },
  "EX1_366": {
    "friendly_summon_stats": 1,
    "effects": [],
    "keywords": []
  },
  "EX1_371": {
    "effects": [
      {
        "op": "GiveDivineShield",
        "friendly_only": false
      }
    ],
    "targeting": {
      "kind": "Minion",
      "requirement": "Required"
    },
    "keywords": []
  },
  "EX1_379": {
    "secret": {
      "trigger": "SetPlayedMinionHealthOne"
    },
    "effects": [],
    "keywords": []
  },
  "EX1_382": {
    "effects": [
      {
        "op": "SetMinionAttack",
        "attack": 1,
        "enemy_only": true
      }
    ],
    "targeting": {
      "kind": "Minion",
      "requirement": "IfAvailable"
    },
    "keywords": []
  },
  "EX1_383": {
    "keywords": [
      "DivineShield",
      "Taunt"
    ],
    "deathrattle": [
      {
        "op": "EquipWeapon",
        "card": "EX1_383t"
      }
    ],
    "effects": []
  },
  "EX1_384": {
    "effects": [
      {
        "op": "DamageRandomMissiles",
        "count": 8
      }
    ],
    "keywords": []
  },
  "EX1_619": {
    "effects": [
      {
        "op": "SetAllMinionHealthOne"
      }
    ],
    "keywords": []
  },
  "EX1_130a": {
    "collectible": false,
    "effects": [],
    "keywords": []
  },
  "EX1_383t": {
    "collectible": false,
    "effects": [],
    "keywords": []
  }
}''')
KIND = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon", "HERO_POWER": "HeroPower"}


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
        selected = {r["id"] for r in rows if r.get("collectible") and r.get("playerClass") == "PALADIN" and r.get("set") in ("CORE", "EXPERT1") and r.get("type") in KIND}
        assert selected == set(COLLECTIBLE_IDS), (lang, selected)
        assert all(id in result[lang] for id in IDS)
    for id in IDS:
        a, b = result["enUS"][id], result["zhCN"][id]
        for field in ("id", "cost", "type", "rarity", "set", "attack", "health", "durability", "mechanics", "race", "collectible", "playerClass", "playRequirements"):
            assert a.get(field) == b.get(field), (id, field)
        assert bool(a.get("collectible")) == (id in COLLECTIBLE_IDS)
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
    assert len(old) == 320 and release["card_ids"] == [c["id"] for c in old]
    assert release["ruleset_id"] == "classic-slice-rules-v105"
    assert not set(IDS) & {c["id"] for c in old}
    cards = copy.deepcopy(old)
    corrections = []
    for card in cards:
        for field, value in metadata(source["enUS"][card["id"]], source["zhCN"][card["id"]]).items():
            if card.get(field) != value:
                corrections.append(dict(id=card["id"], field=field, old=card.get(field), new=value))
                card[field] = value
    assert {row["field"] for row in corrections} == {"rarity"}, corrections
    assert set(BEHAVIORS) == set(IDS)
    for id in IDS:
        card = dict(id=id, revision="4944-r1", **metadata(source["enUS"][id], source["zhCN"][id]))
        card.update(copy.deepcopy(BEHAVIORS[id]))
        card.setdefault("keywords", [])
        card.setdefault("effects", [])
        cards.append(card)
    assert len(cards) == 347 and sum(c["collectible"] for c in cards) == 282
    release.update(release_id=NEW, ruleset_id=RULESET, card_ids=[c["id"] for c in cards])
    return cards, release, corrections


def generate(check=False):
    cards, release, corrections = build()
    for folder, value in (("cards", cards), ("releases", release)):
        path = ROOT / f"content/{folder}/{NEW}.json"
        blob = (json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
        if check:
            if not path.is_file() or path.read_bytes() != blob:
                raise ValueError("v44 snapshot drift: " + str(path))
        else:
            with path.open("xb") as output:
                output.write(blob)
    print(f"{'Checked' if check else 'Generated'} v44: 347 definitions, 282/383 collectible, Paladin 25/25; {len(corrections)} explicit inherited rarity restorations")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--archive", action="store_true")
    args = parser.parse_args()
    if args.archive:
        source = archives()
        print(json.dumps({lang: {id: rows[id] for id in IDS} for lang, rows in source.items()}, ensure_ascii=False, indent=2))
    else:
        generate(args.check)


if __name__ == "__main__":
    main()
