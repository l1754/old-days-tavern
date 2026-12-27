"""New immutable development snapshots for survival-conditional draw."""
import json
from check_slam_sources import check as check_sources

def generate_slam(root, check):
    check_sources(root)
    for prefix, rules in [("classic-4944", "classic-slice-rules-v28"), ("tgt-9786", "tgt-slice-rules-v28")]:
        base = f"{prefix}-conditional-damage-v1"
        release = f"{prefix}-slam-v1"
        cards = json.loads((root / f"content/cards/{base}.json").read_text(encoding="utf-8"))
        cards.append(dict(id="EX1_391", revision="4944-r1", name="猛击", **{"class": "Warrior"}, kind="Spell", cost=2, attack=0, health=0, durability=0, collectible=True, rarity="Common", keywords=[], effects=[{"op": "DamageAndDrawIfSurvives", "amount": 2}], targeting={"kind": "Minion", "requirement": "Required"}))
        manifest = json.loads((root / f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release, ruleset_id=rules, card_ids=[c["id"] for c in cards])
        for directory, data in [("cards", cards), ("releases", manifest)]:
            path = root / f"content/{directory}/{release}.json"
            text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
            if check: assert path.read_text(encoding="utf-8") == text, f"Drift: {path.name}"
            else: path.write_text(text, encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
