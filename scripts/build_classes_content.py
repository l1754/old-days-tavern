"""Build the nine-class Classic development catalog.

Base: classic-4944-ice-barrier-v1 (the latest hand-curated Classic slice).
This script only adds the remaining Mage cards, the basic hero powers, and the
tokens needed by those powers. It is deterministic and can be rerun.
"""
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = "classic-4944-ice-barrier-v1"
RELEASE = "classic-4944-classes-v1"


def card(
    cid: str,
    name: str,
    cls: str,
    kind: str,
    cost: int,
    attack: int = 0,
    health: int = 0,
    durability: int = 0,
    collectible: bool = False,
    rarity: str | None = None,
    effects: list | None = None,
    keywords: list | None = None,
    targeting: dict | None = None,
    secret: dict | None = None,
    deathrattle: list | None = None,
    end_of_turn: list | None = None,
    spell_damage: int = 0,
    friendly_other_attack_aura: int = 0,
    friendly_other_health_aura: int = 0,
    adjacent_attack_aura: int = 0,
    summon_damage_random_enemy: int = 0,
) -> dict:
    c = {
        "id": cid,
        "revision": "4944-r1",
        "name": name,
        "class": cls,
        "kind": kind,
        "cost": cost,
        "attack": attack,
        "health": health,
        "durability": durability,
        "collectible": collectible,
        "keywords": keywords or [],
        "effects": effects or [],
    }
    if rarity:
        c["rarity"] = rarity
    if targeting:
        c["targeting"] = targeting
    if secret:
        c["secret"] = secret
    if deathrattle:
        c["deathrattle"] = deathrattle
    if end_of_turn:
        c["end_of_turn"] = end_of_turn
    if spell_damage:
        c["spell_damage"] = spell_damage
    if friendly_other_attack_aura:
        c["friendly_other_attack_aura"] = friendly_other_attack_aura
    if friendly_other_health_aura:
        c["friendly_other_health_aura"] = friendly_other_health_aura
    if adjacent_attack_aura:
        c["adjacent_attack_aura"] = adjacent_attack_aura
    if summon_damage_random_enemy:
        c["summon_damage_random_enemy"] = summon_damage_random_enemy
    return c


def hero_power(cid: str, name: str, cls: str, effects: list, targeting: dict | None = None) -> dict:
    return card(cid, name, cls, "HeroPower", 2, effects=effects, targeting=targeting)


ADD = [
    # Remaining Classic Mage collectibles.
    card(
        "EX1_274",
        "虚灵奥术师",
        "Mage",
        "Minion",
        4,
        3,
        3,
        collectible=True,
        rarity="Rare",
        end_of_turn=[{"op": "BuffSelfIfSecret", "attack": 2, "health": 2}],
    ),
    card(
        "EX1_287",
        "法术反制",
        "Mage",
        "Spell",
        3,
        collectible=True,
        rarity="Rare",
        secret={"trigger": "CounterSpell"},
    ),
    card(
        "EX1_294",
        "镜像实体",
        "Mage",
        "Spell",
        3,
        collectible=True,
        rarity="Common",
        secret={"trigger": "SummonCopyOfPlayedMinion"},
    ),
    card(
        "EX1_295",
        "寒冰屏障",
        "Mage",
        "Spell",
        3,
        collectible=True,
        rarity="Epic",
        secret={"trigger": "PreventFatalDamage"},
    ),
    card(
        "EX1_594",
        "蒸发",
        "Mage",
        "Spell",
        3,
        collectible=True,
        rarity="Rare",
        secret={"trigger": "DestroyAttackingMinion"},
    ),
    card(
        "EX1_612",
        "肯瑞托法师",
        "Mage",
        "Minion",
        3,
        4,
        3,
        collectible=True,
        rarity="Rare",
        effects=[{"op": "NextSecretCostsZero"}],
    ),
    card(
        "tt_010",
        "扰咒术",
        "Mage",
        "Spell",
        3,
        collectible=True,
        rarity="Epic",
        secret={"trigger": "RedirectSpellToToken", "token": "tt_010a"},
    ),
    card(
        "EX1_043",
        "暮光幼龙",
        "Neutral",
        "Minion",
        4,
        4,
        1,
        collectible=True,
        rarity="Rare",
        effects=[{"op": "BuffSelfHealthPerHand", "amount": 1}],
    ),
    card(
        "NEW1_024",
        "绿皮船长",
        "Neutral",
        "Minion",
        5,
        5,
        4,
        collectible=True,
        rarity="Legendary",
        effects=[{"op": "BuffWeapon", "attack": 1, "durability": 1}],
    ),
    card(
        "NEW1_040",
        "霍格",
        "Neutral",
        "Minion",
        6,
        4,
        4,
        collectible=True,
        rarity="Legendary",
        end_of_turn=[{"op": "SummonToken", "card": "NEW1_040t", "count": 1}],
    ),
    card(
        "EX1_597",
        "小鬼召唤师",
        "Neutral",
        "Minion",
        3,
        1,
        5,
        collectible=True,
        rarity="Rare",
        end_of_turn=[
            {"op": "DamageSelf", "amount": 1},
            {"op": "SummonToken", "card": "EX1_598", "count": 1},
        ],
    ),
    card(
        "NEW1_038",
        "格鲁尔",
        "Neutral",
        "Minion",
        8,
        7,
        7,
        collectible=True,
        rarity="Legendary",
        end_of_turn=[{"op": "BuffSelf", "attack": 1, "health": 1}],
    ),
    card(
        "EX1_004",
        "年轻的女祭司",
        "Neutral",
        "Minion",
        1,
        2,
        1,
        collectible=True,
        rarity="Rare",
        end_of_turn=[{"op": "BuffRandomFriendlyMinion", "attack": 0, "health": 1}],
    ),
    card(
        "NEW1_037",
        "铸剑师",
        "Neutral",
        "Minion",
        2,
        1,
        3,
        collectible=True,
        rarity="Rare",
        end_of_turn=[{"op": "BuffRandomFriendlyMinion", "attack": 1, "health": 0}],
    ),
    card(
        "EX1_116",
        "火车王里诺艾",
        "Neutral",
        "Minion",
        4,
        6,
        2,
        collectible=True,
        rarity="Legendary",
        keywords=["Charge"],
        effects=[{"op": "SummonTokenForOpponent", "card": "EX1_116t", "count": 2}],
    ),
    card(
        "EX1_577",
        "比斯巨兽",
        "Neutral",
        "Minion",
        6,
        9,
        7,
        collectible=True,
        rarity="Legendary",
        deathrattle=[{"op": "SummonTokenForOpponent", "card": "EX1_finkle", "count": 1}],
    ),
    card(
        "NEW1_019",
        "飞刀杂耍者",
        "Neutral",
        "Minion",
        2,
        3,
        2,
        collectible=True,
        rarity="Rare",
        summon_damage_random_enemy=1,
    ),
    card(
        "CS2_122",
        "团队领袖",
        "Neutral",
        "Minion",
        3,
        2,
        2,
        collectible=True,
        rarity="Free",
        friendly_other_attack_aura=1,
    ),
    card(
        "EX1_162",
        "恐狼前锋",
        "Neutral",
        "Minion",
        2,
        2,
        2,
        collectible=True,
        rarity="Common",
        adjacent_attack_aura=1,
    ),
    card(
        "CS2_222",
        "暴风城勇士",
        "Neutral",
        "Minion",
        7,
        6,
        6,
        collectible=True,
        rarity="Common",
        friendly_other_attack_aura=1,
        friendly_other_health_aura=1,
    ),
    card(
        "CS2_188",
        "叫嚣的中士",
        "Neutral",
        "Minion",
        1,
        2,
        1,
        collectible=True,
        rarity="Common",
        targeting={"kind": "Minion", "requirement": "IfAvailable"},
        effects=[{"op": "BuffAttackThisTurn", "attack": 2}],
    ),
    card(
        "EX1_046",
        "黑铁矮人",
        "Neutral",
        "Minion",
        4,
        4,
        4,
        collectible=True,
        rarity="Common",
        targeting={"kind": "Minion", "requirement": "IfAvailable"},
        effects=[{"op": "BuffAttackThisTurn", "attack": 2}],
    ),
    card(
        "EX1_249",
        "迦顿男爵",
        "Neutral",
        "Minion",
        7,
        7,
        5,
        collectible=True,
        rarity="Legendary",
        end_of_turn=[{"op": "DamageAllOtherCharacters", "amount": 2}],
    ),
    card(
        "EX1_562",
        "奥妮克希亚",
        "Neutral",
        "Minion",
        9,
        8,
        8,
        collectible=True,
        rarity="Legendary",
        effects=[{"op": "FillBoardWithToken", "card": "ds1_whelptoken"}],
    ),
    card("NEW1_040t", "豺狼人", "Neutral", "Minion", 2, 2, 2, keywords=["Taunt"]),
    card("EX1_598", "小鬼", "Neutral", "Minion", 1, 1, 1),
    card("EX1_116t", "雏龙", "Neutral", "Minion", 1, 1, 1),
    card("ds1_whelptoken", "雏龙", "Neutral", "Minion", 1, 1, 1),
    card("EX1_finkle", "芬克·恩霍尔", "Neutral", "Minion", 2, 3, 3),
    # Basic hero powers for the other seven classes.
    hero_power(
        "CS2_017",
        "变形",
        "Druid",
        [
            {"op": "GainHeroAttackThisTurn", "amount": 1},
            {"op": "Armor", "amount": 1},
        ],
    ),
    hero_power(
        "DS1h_292",
        "稳固射击",
        "Hunter",
        [{"op": "Damage", "amount": 2, "target": "OpposingHero"}],
    ),
    hero_power(
        "CS2_101",
        "援军",
        "Paladin",
        [{"op": "SummonToken", "card": "CS2_101t", "count": 1}],
    ),
    hero_power(
        "CS1h_001",
        "次级治疗术",
        "Priest",
        [{"op": "Heal", "amount": 2, "target": "Chosen"}],
        targeting={"kind": "Character", "requirement": "Required"},
    ),
    hero_power(
        "CS2_083b",
        "匕首精通",
        "Rogue",
        [{"op": "EquipWeapon", "card": "CS2_082"}],
    ),
    hero_power(
        "CS2_049",
        "图腾召唤",
        "Shaman",
        [{"op": "SummonRandomTotem"}],
    ),
    hero_power(
        "CS2_056",
        "生命分流",
        "Warlock",
        [
            {"op": "Damage", "amount": 2, "target": "ActingHero"},
            {"op": "Draw", "count": 1},
        ],
    ),
    # Tokens and weapons referenced by the hero powers.
    card("CS2_101t", "白银之手新兵", "Paladin", "Minion", 1, 1, 1),
    card("CS2_050", "灼热图腾", "Shaman", "Minion", 1, 1, 1),
    card("CS2_051", "石爪图腾", "Shaman", "Minion", 1, 0, 2, keywords=["Taunt"]),
    card("CS2_052", "空气之怒图腾", "Shaman", "Minion", 1, 0, 2, spell_damage=1),
    card(
        "NEW1_009",
        "治疗图腾",
        "Shaman",
        "Minion",
        1,
        0,
        2,
        end_of_turn=[{"op": "HealFriendlyMinionsAtOwnTurnEnd", "amount": 1}],
    ),
    card("CS2_082", "邪恶短刀", "Rogue", "Weapon", 1, 1, 0, durability=2),
    card("tt_010a", "扰咒师", "Mage", "Minion", 0, 1, 3),
]


def main() -> None:
    cards = json.loads((ROOT / f"content/cards/{BASE}.json").read_text(encoding="utf-8"))
    manifest = json.loads((ROOT / f"content/releases/{BASE}.json").read_text(encoding="utf-8"))
    # Two Classic neutrals already implemented in the TGT catalog. Reuse their
    # validated definitions, but keep the Classic revision identity.
    tgt = {
        c["id"]: c
        for c in json.loads(
            (ROOT / "content/cards/tgt-9786-ice-barrier-v1.json").read_text(encoding="utf-8")
        )
    }
    by_id = {c["id"]: c for c in cards}
    source = {
        c["id"]: c
        for c in json.loads(
            (ROOT / "content/sources/4944.zhCN.cards.json").read_text(encoding="utf-8")
        )
    }
    for cid in ("NEW1_023", "EX1_097"):
        copied = dict(tgt[cid])
        copied["revision"] = "4944-r1"
        if source.get(cid, {}).get("rarity") and source[cid].get("collectible"):
            copied["rarity"] = source[cid]["rarity"].title()
        by_id[cid] = copied
    for c in ADD:
        by_id[c["id"]] = c
    merged = sorted(by_id.values(), key=lambda c: c["id"])
    manifest["release_id"] = RELEASE
    manifest["status"] = "classes-framework-dev"
    manifest["card_ids"] = [c["id"] for c in merged]
    (ROOT / f"content/cards/{RELEASE}.json").write_text(
        json.dumps(merged, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    (ROOT / f"content/releases/{RELEASE}.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"wrote {RELEASE}: {len(merged)} cards ({len(merged) - len(cards)} added)")


if __name__ == "__main__":
    main()
