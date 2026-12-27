import json
from check_group_heal_sources import check as check_sources
def generate_group_heal(root,check):
 check_sources(root)
 for prefix,rules in [("classic-4944","classic-slice-rules-v45"),("tgt-9786","tgt-slice-rules-v45")]:
  base=f"{prefix}-enrage-bodies-v1";release=f"{prefix}-group-heal-v1"
  cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
  cards.append(dict(id="DS1_055",revision="4944-r1",name="暗鳞治愈者",**{"class":"Neutral"},kind="Minion",cost=5,attack=4,health=5,durability=0,collectible=True,rarity="Common",keywords=[],effects=[dict(op="HealFriendlyCharacters",amount=2)]))
  manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
  for directory,data in [("cards",cards),("releases",manifest)]:
   path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
   if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
   else:path.write_text(text,encoding="utf-8")
  print(f"{'Checked' if check else 'Generated'} {release}")
