"""Build the pinned Warsong snapshot under its typed after-summon capability."""
import json
from check_warsong_sources import check as check_warsong
def generate_warsong(root,check):
 check_warsong(root)
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-upgrade-v1';release=f'{prefix}-warsong-v1'
  cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'))
  cards.append(dict(id='EX1_084',revision='4944-r1',name='战歌指挥官',**{'class':'Warrior'},kind='Minion',cost=3,attack=2,health=3,durability=0,collectible=True,rarity='Free',keywords=[],effects=[],friendly_summon_charge_max_attack=3))
  manifest=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));manifest.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v63',card_ids=[c['id'] for c in cards])
  for folder,data in [('cards',cards),('releases',manifest)]:
   p=root/f'content/{folder}/{release}.json';text=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert p.read_text(encoding='utf-8')==text,f'Drift: {p}'
   else:p.write_text(text,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release} pinned Warsong Commander")
