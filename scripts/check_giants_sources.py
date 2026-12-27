"""Pinned 4944 bilingual identities and four historical XML snapshots."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
IDS={'EX1_620':(20,'Molten Giant','熔核巨人','Costs (1) less for each damage your hero has taken.','你的英雄每受到1点伤害，这张牌的法力值消耗便减少（1）点。'), 'EX1_586':(10,'Sea Giant','海巨人','Costs (1) less for each other minion on the battlefield.','战场上每有一个其他随从，该牌的法力值消耗便减少（1）点。')}
def check(root=ROOT):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ['enUS','zhCN']:
  cards={c['id']:c for c in json.loads(read(f'4944.{locale}.cards.json'))}
  for id,(cost,en,zh,text,zhtext) in IDS.items():
   c=cards[id];assert (c['cost'],c['attack'],c['health'],c['rarity'],c['type'])==(cost,8,8,'EPIC','MINION')
   assert c['name']==(en if locale=='enUS' else zh) and c['text']==(text if locale=='enUS' else zhtext)
   assert c.get('playerClass','NEUTRAL')=='NEUTRAL' and c['collectible'] and not c.get('mechanics') and not c.get('playRequirements')
 for build in ['6284','7234','8416','9786']:
  cards={c.get('CardID'):c for c in ET.fromstring(read(f'{build}.CardDefs.xml'))}
  for id,(cost,en,zh,text,zhtext) in IDS.items():
   c=cards[id];tags={t.get('name'):t for t in c.findall('Tag')};ints={n:int(t.get('value')) for n,t in tags.items() if t.get('type')=='Int'}
   assert {k:ints[k] for k in ['COST','ATK','HEALTH','RARITY','CARDTYPE','COLLECTIBLE']}==dict(COST=cost,ATK=8,HEALTH=8,RARITY=4,CARDTYPE=4,COLLECTIBLE=1)
   assert not set(ints)&{'TAUNT','CHARGE','BATTLECRY','DEATHRATTLE','AURA'}
   assert tags['CARDTEXT_INHAND'].findtext('enUS')==text and tags['CARDTEXT_INHAND'].findtext('zhCN')==zhtext
   assert not list(c.iter('PlayRequirement'))
 print('Verified Molten/Sea Giant bilingual 4944 and four XML/SHA metadata')
if __name__=='__main__':check()
