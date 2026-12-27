import hashlib,json
import xml.etree.ElementTree as ET
def generate_heroic_strike(root,check):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(n):
  b=(source/n).read_bytes();assert hashlib.sha256(b).hexdigest()==hashes[n];return b
 for loc in ['enUS','zhCN']:
  c=next(c for c in json.loads(read(f'4944.{loc}.cards.json')) if c['id']=='CS2_105')
  assert(c['cost'],c['playerClass'],c['rarity'],c['type'],c['collectible'])==(2,'WARRIOR','FREE','SPELL',True)
  assert c['name']==('Heroic Strike' if loc=='enUS' else '英勇打击') and c['text']==('Give your hero +4 Attack this turn.' if loc=='enUS' else '在本回合中，使你的英雄获得+4攻击力。') and not c.get('playRequirements')
 for b in ['6284','7234','8416','9786']:
  c=next(c for c in ET.fromstring(read(f'{b}.CardDefs.xml')) if c.get('CardID')=='CS2_105');tags={t.get('name'):t for t in c.findall('Tag')}
  assert {k:int(t.get('value')) for k,t in tags.items() if t.get('type')=='Int'}==dict(COST=2,CARD_SET=2,CLASS=10,FACTION=3,CARDTYPE=5,RARITY=2,AttackVisualType=1,DevState=2,COLLECTIBLE=1)
  assert not list(c.iter('PlayRequirement'))
  assert tags['CARDTEXT_INHAND'].findtext('enUS')=='Give your hero +4 Attack this turn.'
  assert tags['CARDTEXT_INHAND'].findtext('zhCN')=='在本回合中，使你的英雄获得+4攻击力。'
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-watcher-v1';release=f'{prefix}-heroic-strike-v1';cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'));cards.append(dict(id='CS2_105',revision='4944-r1',name='英勇打击',**{'class':'Warrior'},kind='Spell',cost=2,attack=0,health=0,durability=0,collectible=True,rarity='Free',keywords=[],effects=[dict(op='GainHeroAttackThisTurn',amount=4)]));m=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));m.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v61',card_ids=[c['id'] for c in cards])
  for folder,data in [('cards',cards),('releases',m)]:
   p=root/f'content/{folder}/{release}.json';s=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert p.read_text(encoding='utf-8')==s,f'Drift:{p}'
   else:p.write_text(s,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release} pinned Heroic Strike")
