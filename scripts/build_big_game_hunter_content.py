import json
from check_big_game_hunter_sources import check as check_sources
def generate_big_game_hunter(root,check):
 check_sources(root)
 for prefix, rules in [("classic-4944","classic-slice-rules-v40"),("tgt-9786","tgt-slice-rules-v40")]:
  base=f"{prefix}-alexstrasza-v1";release=f"{prefix}-big-game-hunter-v1"
  cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
  cards.append(dict(id="EX1_005",revision="4944-r1",name="王牌猎人",**{"class":"Neutral"},kind="Minion",cost=3,attack=4,health=2,durability=0,collectible=True,rarity="Epic",keywords=[],effects=[dict(op="DestroyMinionWithAttackAtLeast",attack=7)],targeting=dict(kind="Minion",requirement="IfAvailable")))
  manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
  for directory,data in [("cards",cards),("releases",manifest)]:
   path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
   if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
   else:path.write_text(text,encoding="utf-8")
  print(f"{'Checked' if check else 'Generated'} {release}")
