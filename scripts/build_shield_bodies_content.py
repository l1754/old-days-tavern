import json
from check_shield_bodies_sources import check as check_sources
def generate_shield_bodies(root,check):
 check_sources(root)
 for prefix in ["classic-4944","tgt-9786"]:
  base=f"{prefix}-thalnos-v1";release=f"{prefix}-shield-bodies-v1"
  cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
  for id,name,cost,atk,hp,rarity,keywords in [("EX1_067","银色指挥官",6,4,2,"Rare",["Charge","DivineShield"])]:
   cards.append(dict(id=id,revision="4944-r1",name=name,**{"class":"Neutral"},kind="Minion",cost=cost,attack=atk,health=hp,durability=0,collectible=True,rarity=rarity,keywords=keywords,effects=[]))
  manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,card_ids=[c["id"] for c in cards])
  for directory,data in [("cards",cards),("releases",manifest)]:
   path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
   if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
   else:path.write_text(text,encoding="utf-8")
  print(f"{'Checked' if check else 'Generated'} {release}")
