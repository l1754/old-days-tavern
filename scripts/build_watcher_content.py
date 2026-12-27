import hashlib,json
import xml.etree.ElementTree as ET
def generate_watcher(root,check):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(n):
  b=(source/n).read_bytes();assert hashlib.sha256(b).hexdigest()==hashes[n];return b
 for loc in ['enUS','zhCN']:
  c=next(c for c in json.loads(read(f'4944.{loc}.cards.json')) if c['id']=='EX1_045');assert(c['cost'],c['attack'],c['health'],c['rarity'],c['type'],c['mechanics'])==(2,4,5,'RARE','MINION',['CANT_ATTACK']);assert c['name']==('Ancient Watcher' if loc=='enUS' else '上古看守者');assert c['text']==("Can't Attack." if loc=='enUS' else '无法攻击。');assert c.get('playerClass','NEUTRAL')=='NEUTRAL' and c['collectible'] and not c.get('playRequirements')
 for b in ['6284','7234','8416','9786']:
  c=next(c for c in ET.fromstring(read(f'{b}.CardDefs.xml')) if c.get('CardID')=='EX1_045');assert{t.get('name'):int(t.get('value')) for t in c.findall('Tag') if t.get('type')=='Int'}==dict(HEALTH=5,ATK=4,COST=2,CARD_SET=3,FACTION=2,CARDTYPE=4,RARITY=3,CANT_ATTACK=1,AttackVisualType=6,COLLECTIBLE=1)
 for prefix,kind in [('classic-4944','classic'),('tgt-9786','tgt')]:
  base=f'{prefix}-warden-v1';release=f'{prefix}-watcher-v1';cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'));cards.append(dict(id='EX1_045',revision='4944-r1',name='上古看守者',**{'class':'Neutral'},kind='Minion',cost=2,attack=4,health=5,durability=0,collectible=True,rarity='Rare',keywords=['CantAttack'],effects=[]));m=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));m.update(release_id=release,ruleset_id=f'{kind}-slice-rules-v60',card_ids=[c['id'] for c in cards])
  for folder,data in [('cards',cards),('releases',m)]:
   p=root/f'content/{folder}/{release}.json';s=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert p.read_text(encoding='utf-8')==s,f'Drift:{p}'
   else:p.write_text(s,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release} pinned Can't Attack")
