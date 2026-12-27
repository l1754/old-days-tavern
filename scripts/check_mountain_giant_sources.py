import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
EN='Costs (1) less for each other card in your hand.'
ZH='你每有一张其他手牌，该牌的法力值消耗便减少（1）点。'
def check(root=ROOT):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ['enUS','zhCN']:
  c=next(c for c in json.loads(read(f'4944.{locale}.cards.json')) if c['id']=='EX1_105')
  assert (c['cost'],c['attack'],c['health'],c['rarity'],c['type'])==(12,8,8,'EPIC','MINION')
  assert c['name']==('Mountain Giant' if locale=='enUS' else '山岭巨人') and c['text']==(EN if locale=='enUS' else ZH)
  assert c.get('playerClass','NEUTRAL')=='NEUTRAL' and c['collectible'] and not c.get('mechanics') and not c.get('playRequirements')
 for build in ['6284','7234','8416','9786']:
  c=next(c for c in ET.fromstring(read(f'{build}.CardDefs.xml')) if c.get('CardID')=='EX1_105');tags={t.get('name'):t for t in c.findall('Tag')}
  ints={n:int(t.get('value')) for n,t in tags.items() if t.get('type')=='Int'}
  assert ints==dict(HEALTH=8,ATK=8,COST=12,CARD_SET=3,FACTION=3,CARDTYPE=4,RARITY=4,AttackVisualType=6,COLLECTIBLE=1)
  assert tags['CARDTEXT_INHAND'].findtext('enUS')==EN and tags['CARDTEXT_INHAND'].findtext('zhCN')==ZH and not list(c.iter('PlayRequirement'))
 print('Verified Mountain Giant bilingual 4944 and four XML/SHA metadata')
if __name__=='__main__':check()
