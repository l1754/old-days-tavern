import json
from check_black_knight_sources import check as check_sources
def generate_black_knight(root,check):
 check_sources(root)
 for prefix, rules in [("classic-4944","classic-slice-rules-v41"),("tgt-9786","tgt-slice-rules-v41")]:
  base=f"{prefix}-big-game-hunter-v1";release=f"{prefix}-black-knight-v1"
  cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
  cards.append(dict(id="EX1_002",revision="4944-r1",name="黑骑士",**{"class":"Neutral"},kind="Minion",cost=6,attack=4,health=5,durability=0,collectible=True,rarity="Legendary",keywords=[],effects=[dict(op="DestroyEnemyTauntMinion")],targeting=dict(kind="Minion",requirement="IfAvailable")))
  manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
  for directory,data in [("cards",cards),("releases",manifest)]:
   path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
   if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
   else:path.write_text(text,encoding="utf-8")
  print(f"{'Checked' if check else 'Generated'} {release}")
