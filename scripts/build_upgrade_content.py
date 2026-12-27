import hashlib,json
import xml.etree.ElementTree as ET
def generate_upgrade(root,check):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(n):
  b=(source/n).read_bytes();assert hashlib.sha256(b).hexdigest()==hashes[n];return b
 for loc in ['enUS','zhCN']:
  data=json.loads(read(f'4944.{loc}.cards.json'));c=next(c for c in data if c['id']=='EX1_409');t=next(c for c in data if c['id']=='EX1_409t')
  assert(c['cost'],c['playerClass'],c['rarity'],c['type'],c['collectible'])==(1,'WARRIOR','RARE','SPELL',True)
  assert c['name']==('Upgrade!' if loc=='enUS' else '升级！') and c['text']==('If you have a weapon, give it +1/+1.  Otherwise equip a 1/3 weapon.' if loc=='enUS' else '如果你有一把武器，使它获得+1/+1。否则，装备一把1/3的武器。') and not c.get('playRequirements')
  assert(t['cost'],t['attack'],t['durability'],t['playerClass'],t['type'])==(1,1,3,'WARRIOR','WEAPON') and not t.get('collectible') and not t.get('rarity')
 for b in ['6284','7234','8416','9786']:
  data=ET.fromstring(read(f'{b}.CardDefs.xml'))
  for id,expected in [('EX1_409',dict(COST=1,CARD_SET=3,CLASS=10,FACTION=3,CARDTYPE=5,RARITY=3,AttackVisualType=1,COLLECTIBLE=1)),('EX1_409t',dict(ATK=1,COST=1,CARD_SET=3,DURABILITY=3,CLASS=10,CARDTYPE=7))]:
   c=next(c for c in data if c.get('CardID')==id);assert{t.get('name'):int(t.get('value')) for t in c.findall('Tag') if t.get('type')=='Int'}==expected;assert not list(c.iter('PlayRequirement'))
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-heroic-strike-v1';release=f'{prefix}-upgrade-v1';cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'));cards.extend([dict(id='EX1_409',revision='4944-r1',name='升级！',**{'class':'Warrior'},kind='Spell',cost=1,attack=0,health=0,durability=0,collectible=True,rarity='Rare',keywords=[],effects=[dict(op='UpgradeWeapon',card='EX1_409t')]),dict(id='EX1_409t',revision='4944-r1',name='重斧',**{'class':'Warrior'},kind='Weapon',cost=1,attack=1,health=0,durability=3,collectible=False,keywords=[],effects=[])]);m=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));m.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v62',card_ids=[c['id'] for c in cards])
  for folder,data in [('cards',cards),('releases',m)]:
   p=root/f'content/{folder}/{release}.json';s=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert p.read_text(encoding='utf-8')==s,f'Drift:{p}'
   else:p.write_text(s,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release} pinned Upgrade and Heavy Axe")
