import json
from check_dread_corsair_sources import check as check_sources
def generate_dread_corsair(root,check):
 check_sources(root)
 for prefix,rules in [("classic-4944","classic-slice-rules-v53"),("tgt-9786","tgt-slice-rules-v53")]:
  base=f"{prefix}-corsair-v1";release=f"{prefix}-dread-corsair-v1"
  cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
  cards.append(dict(id="NEW1_022",revision="4944-r1",name="恐怖海盗",**{"class":"Neutral"},kind="Minion",cost=4,attack=3,health=3,durability=0,collectible=True,rarity="Common",keywords=["Taunt"],cost_reduction="WeaponAttack",effects=[]))
  manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
  for directory,data in [("cards",cards),("releases",manifest)]:
   path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
   if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
   else:path.write_text(text,encoding="utf-8")
  print(f"{'Checked' if check else 'Generated'} {release}")
