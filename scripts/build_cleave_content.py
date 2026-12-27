"""Immutable Cleave content following pinned historical validation."""
import json
from check_cleave_sources import check as check_sources


def generate_cleave(root, check):
    check_sources(root)
    for prefix,rules in [("classic-4944","classic-slice-rules-v24"),("tgt-9786","tgt-slice-rules-v24")]:
        base=f"{prefix}-finishers-v1";release=f"{prefix}-cleave-v1"
        cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
        cards.append(dict(id="CS2_114",revision="4944-r1",name="顺劈斩",**{"class":"Warrior"},
                          kind="Spell",cost=2,attack=0,health=0,durability=0,collectible=True,
                          rarity="Common",keywords=[],effects=[{"op":"DamageRandomEnemyMinions","amount":2,"count":2}]))
        manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"))
        manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
        for directory,data in [("cards",cards),("releases",manifest)]:
            path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
            if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path.name}"
            else:path.write_text(text,encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} pinned cleave {release}")
