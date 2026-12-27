"""Immutable conditional damage development snapshots."""
import json
from check_conditional_damage_sources import check as check_sources, CARDS

def generate_conditional_damage(root, check):
    check_sources(root)
    for prefix, rules in [("classic-4944", "classic-slice-rules-v27"), ("tgt-9786", "tgt-slice-rules-v27")]:
        base = f"{prefix}-damage-triggers-v1"
        release = f"{prefix}-conditional-damage-v1"
        cards = json.loads((root / f"content/cards/{base}.json").read_text(encoding="utf-8"))
        for id, (name, cost, rarity, _, _, _) in CARDS.items():
            effect = {"op": "DamageEqualToArmor"} if id == "EX1_410" else {"op": "DamageByHeroHealth", "threshold": 12, "amount": 4, "low_health_amount": 6}
            cards.append(dict(id=id, revision="4944-r1", name=name, **{"class": "Warrior"}, kind="Spell", cost=cost, attack=0, health=0, durability=0, collectible=True, rarity=rarity.title(), keywords=[], effects=[effect], targeting={"kind": "Minion" if id == "EX1_410" else "Character", "requirement": "Required"}))
        manifest = json.loads((root / f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release, ruleset_id=rules, card_ids=[c["id"] for c in cards])
        for directory, data in [("cards", cards), ("releases", manifest)]:
            path = root / f"content/{directory}/{release}.json"
            text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
            if check: assert path.read_text(encoding="utf-8") == text, f"Drift: {path.name}"
            else: path.write_text(text, encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
