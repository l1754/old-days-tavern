"""Immutable attack-enchantment-plus-damage development snapshots."""
import json
from check_rage_buff_sources import check as check_sources, CARDS

def generate_rage_buff(root, check):
    check_sources(root)
    for prefix, rules in [("classic-4944", "classic-slice-rules-v29"), ("tgt-9786", "tgt-slice-rules-v29")]:
        base = f"{prefix}-slam-v1"
        release = f"{prefix}-rage-buff-v1"
        cards = json.loads((root / f"content/cards/{base}.json").read_text(encoding="utf-8"))
        for id, (name, cost, kind, _, _) in CARDS.items():
            cards.append(dict(id=id, revision="4944-r1", name=name, **{"class": "Warrior"}, kind=kind, cost=cost, attack=2 if kind == "Minion" else 0, health=2 if kind == "Minion" else 0, durability=0, collectible=True, rarity="Common", keywords=[], effects=[{"op": "GainAttackAndDamage", "attack": 2, "damage": 1}], targeting={"kind": "Minion", "requirement": "Required" if kind == "Spell" else "IfAvailable"}))
        manifest = json.loads((root / f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release, ruleset_id=rules, card_ids=[c["id"] for c in cards])
        for directory, data in [("cards", cards), ("releases", manifest)]:
            path = root / f"content/{directory}/{release}.json"
            text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
            if check: assert path.read_text(encoding="utf-8") == text, f"Drift: {path.name}"
            else: path.write_text(text, encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
