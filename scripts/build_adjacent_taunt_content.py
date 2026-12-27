import json
from check_adjacent_taunt_sources import check as check_sources
def generate_adjacent_taunt(root,check):
 check_sources(root)
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-mountain-giant-v1';release=f'{prefix}-adjacent-taunt-v1'
  cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'))
  for id,name,cost,stats in [('EX1_058','日怒保卫者',2,0),('EX1_093','阿古斯防御者',4,1)]:
   cards.append(dict(id=id,revision='4944-r1',name=name,**{'class':'Neutral'},kind='Minion',cost=cost,attack=2,health=3,durability=0,collectible=True,rarity='Rare',keywords=[],effects=[dict(op='GrantAdjacentTaunt',stats=stats)]))
  manifest=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));manifest.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v58',card_ids=[c['id'] for c in cards])
  for directory,data in [('cards',cards),('releases',manifest)]:
   path=root/f'content/{directory}/{release}.json';text=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert path.read_text(encoding='utf-8')==text,f'Drift: {path}'
   else:path.write_text(text,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release}")
