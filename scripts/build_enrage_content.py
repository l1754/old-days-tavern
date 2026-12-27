"""Immutable damage-conditioned attack development snapshots."""
import json
from check_enrage_sources import check as check_sources, CARDS

def generate_enrage(root, check):
    check_sources(root)
    for prefix, rules in [("classic-4944", "classic-slice-rules-v30"), ("tgt-9786", "tgt-slice-rules-v30")]:
        base = f"{prefix}-rage-buff-v1"
        release = f"{prefix}-enrage-v1"
        cards = json.loads((root / f"content/cards/{base}.json").read_text(encoding="utf-8"))
        for id, (name, cls, cost, attack, health, rarity, _, bonus, _, _) in CARDS.items():
            cards.append(dict(id=id, revision="4944-r1", name=name, **{"class": cls.title()}, kind="Minion", cost=cost, attack=attack, health=health, durability=0, collectible=True, rarity=rarity.title(), keywords=["Charge"] if id == "EX1_414" else [], effects=[], damaged_attack=bonus))
        manifest = json.loads((root / f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release, ruleset_id=rules, card_ids=[c["id"] for c in cards])
        for directory, data in [("cards", cards), ("releases", manifest)]:
            path = root / f"content/{directory}/{release}.json"
            text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
            if check: assert path.read_text(encoding="utf-8") == text, f"Drift: {path.name}"
            else: path.write_text(text, encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
