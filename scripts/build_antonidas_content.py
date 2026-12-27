"""Fixed spell generation snapshot; existing Fireball definition stays unchanged."""
import json
from check_antonidas_sources import check as check_sources
def generate_antonidas(root,check):
 check_sources(root)
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-commanding-shout-v1';release=f'{prefix}-antonidas-v1'
  cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'))
  cards.append(dict(id='EX1_559',revision='4944-r1',name='大法师安东尼达斯',**{'class':'Mage'},kind='Minion',cost=7,attack=5,health=7,durability=0,collectible=True,rarity='Legendary',keywords=[],effects=[],spell_cast_add_card='CS2_029'))
  manifest=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));manifest.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v65',card_ids=[c['id'] for c in cards])
  for folder,data in [('cards',cards),('releases',manifest)]:
   p=root/f'content/{folder}/{release}.json';text=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert p.read_text(encoding='utf-8')==text,f'Drift: {p}'
   else:p.write_text(text,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release} pinned Antonidas")
