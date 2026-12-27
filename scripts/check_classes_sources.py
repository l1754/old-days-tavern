"""Check the nine-class dev catalog against the pinned 4944 archive."""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATALOG = ROOT / "content/cards/classic-4944-classes-v48.json"
ARCHIVE = ROOT / "content/sources/4944.zhCN.cards.json"
ENGLISH_ARCHIVE = ROOT / "content/sources/4944.enUS.cards.json"

CLASS = {
    "DREAM": "Dream",
    "DRUID": "Druid",
    "HUNTER": "Hunter",
    "MAGE": "Mage",
    "PALADIN": "Paladin",
    "PRIEST": "Priest",
    "ROGUE": "Rogue",
    "SHAMAN": "Shaman",
    "WARLOCK": "Warlock",
    "WARRIOR": "Warrior",
}
KIND = {"MINION": "Minion", "SPELL": "Spell", "WEAPON": "Weapon", "HERO_POWER": "HeroPower", "HERO": "Hero"}
RARITY = {"FREE": "Free", "COMMON": "Common", "RARE": "Rare", "EPIC": "Epic", "LEGENDARY": "Legendary"}

TARGETS = [
    "EX1_274",
    "EX1_287",
    "EX1_294",
    "EX1_295",
    "EX1_594",
    "EX1_612",
    "tt_010",
    "CS2_017",
    "DS1h_292",
    "CS2_101",
    "CS1h_001",
    "CS2_083b",
    "CS2_049",
    "CS2_056",
    "CS2_101t",
    "CS2_050",
    "CS2_051",
    "CS2_052",
    "NEW1_009",
    "CS2_082",
    "tt_010a",
    "NEW1_023",
    "EX1_097",
    "EX1_043",
    "NEW1_024",
    "NEW1_040",
    "EX1_597",
    "NEW1_038",
    "NEW1_040t",
    "EX1_598",
    "EX1_004",
    "NEW1_037",
    "EX1_116",
    "EX1_577",
    "EX1_116t",
    "EX1_finkle",
    "EX1_562",
    "ds1_whelptoken",
    "EX1_249",
    "CS2_188",
    "EX1_046",
    "CS2_122",
    "EX1_162",
    "CS2_222",
    "NEW1_019",
]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", type=Path, default=CATALOG, help="Explicit catalog JSON; default is current cumulative v48")
    parser.add_argument("--legacy-targets", action="store_true", help="Only inspect historical v2 target subset")
    args = parser.parse_args()
    path = args.catalog if args.catalog.is_absolute() else ROOT / args.catalog
    rows = json.loads(path.read_text(encoding="utf-8"))
    cards = {c["id"]: c for c in rows}
    if len(rows) != len(cards):
        print("duplicate catalog IDs")
        return 1
    targets = TARGETS if args.legacy_targets else list(cards)
    if path.name.startswith(("naxx-6284-", "gvg-7234-classes-")):
        import card_batch
        from card_audit import XML_DETAILS
        patch = path.name.split("-")[1]
        archive = card_batch.xml_archive(patch)
        if not cards or args.legacy_targets:
            parser.error("expected a nonempty expansion catalog")
        for cid, card in cards.items():
            for key, value in archive[cid].items():
                if key not in XML_DETAILS and card.get(key) != value:
                    parser.error(f"{cid}.{key}: archive mismatch")
        print(f"checked {len(cards)} definitions in {path.name} against pinned {patch} XML")
        return 0
    archive = {c["id"]: c for c in json.loads(ARCHIVE.read_text(encoding="utf-8"))}
    english = {c["id"]: c for c in json.loads(ENGLISH_ARCHIVE.read_text(encoding="utf-8"))}
    errors = []
    if path.name == "classic-4944-classes-v47.json":
        from build_classic_v47 import archives as locked_v47_archives, validate_cards
        locked = locked_v47_archives()
        release = json.loads((ROOT / "content/releases/classic-4944-classes-v47.json").read_text(encoding="utf-8"))
        try:
            validate_cards(rows, release, locked)
        except ValueError as error:
            errors.append(str(error))
    elif path.name == "classic-4944-classes-v46.json":
        from build_classic_v46 import archives as locked_v46_archives, validate_cards
        locked = locked_v46_archives()  # Both texts, requirements, mechanics, race and entourage.
        release = json.loads((ROOT / "content/releases/classic-4944-classes-v46.json").read_text(encoding="utf-8"))
        try:
            validate_cards(rows, release, locked)
        except ValueError as error:
            errors.append(str(error))
    elif path.name == "classic-4944-classes-v45.json":
        from build_classic_v45 import archives as locked_archives
        locked_archives()  # SHA-locks every original field, including both texts.
    elif path.name == "classic-4944-classes-v44.json":
        from build_classic_v44 import archives as locked_v44_archives
        locked_v44_archives()
    for cid in ("EX1_274", "NEW1_040", "EX1_597", "EX1_004", "NEW1_037", "EX1_249", "NEW1_009"):
        text = english[cid].get("text", "").lower()
        if "end of your turn" not in text or not cards[cid].get("end_of_turn"):
            errors.append(f"{cid}: expected archived owner-turn-end trigger")
    if "end of each turn" not in english["NEW1_038"].get("text", "").lower():
        errors.append("NEW1_038: expected archived each-turn trigger")
    for cid in targets:
        if cid not in cards or cid not in archive:
            errors.append(f"{cid}: missing from catalog/archive")
            continue
        got, src = cards[cid], archive[cid]
        for field in ("cost", "attack", "health", "durability", "rarity", "type", "playerClass", "collectible"):
            if src.get(field) != english[cid].get(field):
                errors.append(f"{cid}.{field}: bilingual archive disagreement")
        expected = {
            "name": src.get("name"),
            "class": CLASS.get(src.get("playerClass"), "Neutral"),
            "kind": KIND[src["type"]],
            "cost": src.get("cost") or 0,
            "attack": src.get("attack") or 0,
            "health": src.get("health") or 0,
            "durability": src.get("durability") or 0,
            "collectible": src.get("collectible", False),
        }
        if src.get("rarity"):
            expected["rarity"] = RARITY[src["rarity"]]
        for key, value in expected.items():
            if got.get(key) != value:
                errors.append(f"{cid}.{key}: {got.get(key)!r} != {value!r}")
    totem_text = "在你的回合结束时，为所有友方随从恢复1点生命值。"
    if archive["NEW1_009"].get("text") != totem_text:
        errors.append("NEW1_009: pinned 4944 text changed")
    if cards["NEW1_009"].get("end_of_turn") != [
        {"op": "HealFriendlyMinionsAtOwnTurnEnd", "amount": 1}
    ]:
        errors.append("NEW1_009: healing must affect friendly minions on owner's turn only")
    if errors:
        print("\n".join(errors))
        return 1
    print(f"checked {len(targets)} definitions in {path.name} against fixed bilingual 4944 archives (rarity includes noncollectibles)")
    return 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    raise SystemExit(main())
