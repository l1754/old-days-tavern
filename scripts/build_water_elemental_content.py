"""Immutable Water Elemental content following pinned historical validation."""
import json
from check_water_elemental_sources import check as check_sources


def generate_water_elemental(root, check):
    check_sources(root)
    for prefix,rules in [("classic-4944","classic-slice-rules-v23"),("tgt-9786","tgt-slice-rules-v23")]:
        base=f"{prefix}-cost-aura-v1";release=f"{prefix}-water-elemental-v1"
        cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
        cards.append(dict(id="CS2_033",revision="4944-r1",name="水元素",**{"class":"Mage"},
                          kind="Minion",cost=4,attack=3,health=6,durability=0,collectible=True,
                          rarity="Common",keywords=["FreezeOnDamage"],effects=[]))
        manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
        for directory,data in [("cards",cards),("releases",manifest)]:
            path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
            if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path.name}"
            else:path.write_text(text,encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} pinned water elemental {release}")
