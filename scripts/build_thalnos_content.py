import json
from check_thalnos_sources import check as check_sources

def generate_thalnos(root,check):
    check_sources(root)
    for prefix,rules in [("classic-4944","classic-slice-rules-v38"),("tgt-9786","tgt-slice-rules-v38")]:
        base=f"{prefix}-shattered-sun-v1";release=f"{prefix}-thalnos-v1"
        cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
        cards.append(dict(id="EX1_012",revision="4944-r1",name="血法师萨尔诺斯",**{"class":"Neutral"},kind="Minion",cost=2,attack=1,health=1,durability=0,collectible=True,rarity="Legendary",keywords=[],effects=[],spell_damage=1,deathrattle=[dict(op="Draw",count=1)]))
        manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
        for directory,data in [("cards",cards),("releases",manifest)]:
            path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
            if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
            else:path.write_text(text,encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
