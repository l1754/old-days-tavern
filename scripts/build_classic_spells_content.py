"""Immutable Mirror Image / Execute catalogs, after historical source validation."""
import json
from check_classic_spell_sources import check as check_sources


def generate_classic_spells(root, check):
    check_sources(root)
    for prefix, rules in [("classic-4944", "classic-slice-rules-v20"),
                          ("tgt-9786", "tgt-slice-rules-v20")]:
        base = f"{prefix}-equip-v1"
        release = f"{prefix}-class-spells-v1"
        cards = json.loads((root / f"content/cards/{base}.json").read_text(encoding="utf-8"))
        def card(cid, name, cls, kind, rarity, collectible=True, **extra):
            return dict(id=cid, revision="4944-r1", name=name, **{"class": cls}, kind=kind,
                        cost=0, attack=0, health=0, durability=0, rarity=rarity,
                        collectible=collectible, keywords=[], effects=[], **extra)
        mirror = card("CS2_027", "镜像", "Mage", "Spell", "Common")
        mirror.update(cost=1, effects=[dict(op="SummonToken", card="CS2_mirror", count=2)])
        token = card("CS2_mirror", "镜像", "Mage", "Minion", "Common", False)
        token.update(health=2, keywords=["Taunt"])
        execute = card("CS2_108", "斩杀", "Warrior", "Spell", "Free")
        execute.update(cost=1, effects=[dict(op="DestroyDamagedEnemyMinion")],
                       targeting=dict(kind="Minion", requirement="Required"))
        cards.extend([mirror, token, execute])
        manifest = json.loads((root / f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release, ruleset_id=rules, card_ids=[c["id"] for c in cards])
        for directory, data in [("cards", cards), ("releases", manifest)]:
            path = root / f"content/{directory}/{release}.json"
            text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
            if check:
                assert path.read_text(encoding="utf-8") == text, f"Drift: {path.name}"
            else:
                path.write_text(text, encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} pinned class spells {release}")
