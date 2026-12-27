"""Generate new immutable snapshots; never overwrite prior identities."""
import json
from check_damage_trigger_sources import check as check_sources, CARDS

def generate_damage_triggers(root, check):
    check_sources(root)
    for prefix, rules in [("classic-4944", "classic-slice-rules-v26"), ("tgt-9786", "tgt-slice-rules-v26")]:
        base = f"{prefix}-battle-rage-v1"
        release = f"{prefix}-damage-triggers-v1"
        cards = json.loads((root / f"content/cards/{base}.json").read_text(encoding="utf-8"))
        for id, (name, cost, attack, _, _) in CARDS.items():
            card = dict(id=id, revision="4944-r1", name=name, **{"class": "Warrior"}, kind="Minion", cost=cost, attack=attack, health=4, durability=0, collectible=True, rarity="Rare", keywords=[], effects=[])
            card["friendly_minion_damage_armor" if id == "EX1_402" else "minion_damage_attack"] = 1
            cards.append(card)
        manifest = json.loads((root / f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release, ruleset_id=rules, card_ids=[c["id"] for c in cards])
        for directory, data in [("cards", cards), ("releases", manifest)]:
            path = root / f"content/{directory}/{release}.json"
            text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
            if check: assert path.read_text(encoding="utf-8") == text, f"Drift: {path.name}"
            else: path.write_text(text, encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
