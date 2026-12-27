import json
from check_arcane_missiles_sources import check as check_sources

def generate_arcane_missiles(root,check):
    check_sources(root)
    for prefix,rules in [("classic-4944","classic-slice-rules-v32"),("tgt-9786","tgt-slice-rules-v32")]:
        base=f"{prefix}-ice-lance-v1";release=f"{prefix}-arcane-missiles-v1"
        cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
        cards.append(dict(id="EX1_277",revision="4944-r1",name="奥术飞弹",**{"class":"Mage"},kind="Spell",cost=1,attack=0,health=0,durability=0,collectible=True,rarity="Free",keywords=[],effects=[dict(op="DamageRandomMissiles",count=3)]))
        manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
        for directory,data in [("cards",cards),("releases",manifest)]:
            path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
            if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
            else:path.write_text(text,encoding="utf-8")
        print(f"{'Checked' if check else 'Generated'} {release}")
