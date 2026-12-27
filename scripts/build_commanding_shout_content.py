"""Build isolated Commanding Shout snapshots; preserve all parent definitions."""
import json
from check_commanding_shout_sources import check as check_sources
def generate_commanding_shout(root,check):
 check_sources(root)
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-warsong-v1';release=f'{prefix}-commanding-shout-v1'
  cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'))
  cards.append(dict(id='NEW1_036',revision='4944-r1',name='命令怒吼',**{'class':'Warrior'},kind='Spell',cost=2,attack=0,health=0,durability=0,collectible=True,rarity='Rare',keywords=[],effects=[dict(op='CommandingShout')]))
  manifest=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));manifest.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v64',card_ids=[c['id'] for c in cards])
  for folder,data in [('cards',cards),('releases',manifest)]:
   p=root/f'content/{folder}/{release}.json';text=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert p.read_text(encoding='utf-8')==text,f'Drift: {p}'
   else:p.write_text(text,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release} pinned Commanding Shout")
