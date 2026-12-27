import hashlib,json
import xml.etree.ElementTree as ET
def generate_warden(root,check):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name];return data
 for loc in ['enUS','zhCN']:
  c=next(c for c in json.loads(read(f'4944.{loc}.cards.json')) if c['id']=='EX1_396');assert (c['cost'],c['attack'],c['health'],c['rarity'],c['mechanics'])==(4,1,7,'COMMON',['TAUNT']);assert c['name']==("Mogu'shan Warden" if loc=='enUS' else '魔古山守望者');assert c['text']==('<b>Taunt</b>' if loc=='enUS' else '<b>嘲讽</b>');assert c.get('playerClass','NEUTRAL')=='NEUTRAL' and c['collectible'] and not c.get('playRequirements')
 for b in ['6284','7234','8416','9786']:
  c=next(c for c in ET.fromstring(read(f'{b}.CardDefs.xml')) if c.get('CardID')=='EX1_396');assert {t.get('name'):int(t.get('value')) for t in c.findall('Tag') if t.get('type')=='Int'}==dict(HEALTH=7,ATK=1,COST=4,CARD_SET=3,TAUNT=1,FACTION=3,CARDTYPE=4,RARITY=1,AttackVisualType=6,COLLECTIBLE=1)
 for prefix in ['classic-4944','tgt-9786']:
  base=f'{prefix}-coldlight-v1';release=f'{prefix}-warden-v1';cards=json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'));cards.append(dict(id='EX1_396',revision='4944-r1',name='魔古山守望者',**{'class':'Neutral'},kind='Minion',cost=4,attack=1,health=7,durability=0,collectible=True,rarity='Common',keywords=['Taunt'],effects=[]));m=json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'));m.update(release_id=release,card_ids=[c['id'] for c in cards])
  for folder,data in [('cards',cards),('releases',m)]:
   p=root/f'content/{folder}/{release}.json';s=json.dumps(data,ensure_ascii=False,indent=2)+'\n'
   if check:assert p.read_text(encoding='utf-8')==s,f'Drift: {p}'
   else:p.write_text(s,encoding='utf-8')
  print(f"{'Checked' if check else 'Generated'} {release} with pinned bilingual/XML/SHA taunt data")
