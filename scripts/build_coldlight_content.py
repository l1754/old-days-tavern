import json
from check_coldlight_sources import check as check_sources
def generate_coldlight(root,check):
 check_sources(root)
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-adjacent-taunt-v1';release=f'{prefix}-coldlight-v1';cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'));cards.append(dict(id='EX1_050',revision='4944-r1',name='寒光智者',**{'class':'Neutral'},kind='Minion',cost=3,attack=2,health=2,durability=0,collectible=True,rarity='Rare',keywords=[],effects=[dict(op='DrawForBothPlayers',count=2)]));manifest=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));manifest.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v59',card_ids=[c['id'] for c in cards])
  for directory,data in [('cards',cards),('releases',manifest)]:
   path=root/f'content/{directory}/{release}.json';text=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert path.read_text(encoding='utf-8')==text,f'Drift: {path}'
   else:path.write_text(text,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release}")
