"""Immutable first secret snapshots, using pinned historical metadata."""
import json
from check_ice_barrier_sources import check as check_sources

def generate_ice_barrier(root, check):
 check_sources(root)
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-antonidas-v1'; release=f'{prefix}-ice-barrier-v1'
  cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'))
  cards.append(dict(id='EX1_289',revision='4944-r1',name='寒冰护体',**{'class':'Mage'},kind='Spell',cost=3,attack=0,health=0,durability=0,collectible=True,rarity='Common',keywords=[],effects=[],secret=dict(trigger='HeroAttackedArmor',amount=8)))
  manifest=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'))
  manifest.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v66',card_ids=[c['id'] for c in cards])
  for folder,data in [('cards',cards),('releases',manifest)]:
   p=root/f'content/{folder}/{release}.json'; text=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check: assert p.read_text(encoding='utf-8')==text,f'Drift: {p}'
   else:p.write_text(text,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release}")
