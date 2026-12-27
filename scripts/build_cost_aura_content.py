"""Immutable Apprentice content following pinned historical validation."""
import json
from check_apprentice_sources import check as check_sources


def generate_cost_aura(root, check):
    check_sources(root)
    for prefix,rules in [("classic-4944","classic-slice-rules-v22"),("tgt-9786","tgt-slice-rules-v22")]:
        base=f"{prefix}-spell-trigger-v1";release=f"{prefix}-cost-aura-v1"
        cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
        cards.append(dict(id="EX1_608",revision="4944-r1",name="巫师学徒",**{"class":"Mage"},
                          kind="Minion",cost=2,attack=3,health=2,durability=0,collectible=True,
                          rarity="Common",keywords=[],effects=[],spell_cost_discount=1))
        manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
        for directory,data in [("cards",cards),("releases",manifest)]:
            path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
            if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path.name}"
            else:path.write_text(text,encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} pinned cost aura {release}")
