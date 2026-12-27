import json
from check_auctioneer_sources import check as check_sources
def generate_auctioneer(root,check):
 check_sources(root)
 for prefix,rules in [("classic-4944","classic-slice-rules-v46"),("tgt-9786","tgt-slice-rules-v46")]:
  base=f"{prefix}-group-heal-v1";release=f"{prefix}-auctioneer-v1"
  cards=json.loads((root/f"content/cards/{base}.json").read_text(encoding="utf-8"))
  cards.append(dict(id="EX1_095",revision="4944-r1" if prefix.startswith("classic") else "7234-r1",name="加基森拍卖师",**{"class":"Neutral"},kind="Minion",cost=5 if prefix.startswith("classic") else 6,attack=4,health=4,durability=0,collectible=True,rarity="Rare",keywords=[],effects=[],spell_cast_draw=1))
  manifest=json.loads((root/f"content/releases/{base}.json").read_text(encoding="utf-8"));manifest.update(release_id=release,ruleset_id=rules,card_ids=[c["id"] for c in cards])
  for directory,data in [("cards",cards),("releases",manifest)]:
   path=root/f"content/{directory}/{release}.json";text=json.dumps(data,ensure_ascii=False,indent=2)+"\n"
   if check:assert path.read_text(encoding="utf-8")==text,f"Drift: {path}"
   else:path.write_text(text,encoding="utf-8")
  print(f"{'Checked' if check else 'Generated'} {release}")
