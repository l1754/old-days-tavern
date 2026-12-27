import json
from check_ice_lance_sources import check as check_sources

def generate_ice_lance(root,check):
    check_sources(root)
    for prefix,rules in [("classic-4944","classic-slice-rules-v31"),("tgt-9786","tgt-slice-rules-v31")]:
        base=f"{prefix}-enrage-v1";release=f"{prefix}-ice-lance-v1"
        cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
        cards.append(dict(id="CS2_031",revision="4944-r1",name="冰枪术",**{"class":"Mage"},kind="Spell",cost=1,attack=0,health=0,durability=0,collectible=True,rarity="Common",keywords=[],effects=[dict(op="FreezeOrDamageIfFrozen",amount=4)],targeting=dict(kind="Character",requirement="Required")))
        manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
        for directory,data in [("cards",cards),("releases",manifest)]:
            path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
            if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
            else:path.write_text(text,encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
