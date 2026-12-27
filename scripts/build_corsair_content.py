import json
from check_corsair_sources import check as check_sources
def generate_corsair(root,check):
 check_sources(root)
 for prefix,rules in [("classic-4944","classic-slice-rules-v52"),("tgt-9786","tgt-slice-rules-v52")]:
  base=f"{prefix}-deckhand-v1";release=f"{prefix}-corsair-v1"
  cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
  cards.append(dict(id="NEW1_025",revision="4944-r1",name="血帆海盗",**{"class":"Neutral"},kind="Minion",cost=1,attack=1,health=2,durability=0,collectible=True,rarity="Rare",keywords=[],effects=[dict(op="ReduceOpposingWeaponDurability")]))
  manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
  for directory,data in [("cards",cards),("releases",manifest)]:
   path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
   if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
   else:path.write_text(text,encoding="utf-8")
  print(f"{'Checked' if check else 'Generated'} {release}")
