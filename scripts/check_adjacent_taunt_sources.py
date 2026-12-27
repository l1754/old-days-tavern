import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
CARDS={'EX1_058':(2,'Sunfury Protector','日怒保卫者','<b>Battlecry:</b> Give adjacent minions <b>Taunt</b>.','<b>战吼：</b>使相邻的随从获得<b>嘲讽</b>。'),'EX1_093':(4,'Defender of Argus','阿古斯防御者','<b>Battlecry:</b> Give adjacent minions +1/+1 and <b>Taunt</b>.','<b>战吼：</b>使相邻的随从获得+1/+1和<b>嘲讽</b>。')}
def check(root=ROOT):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name],name;return data
 for locale in ['enUS','zhCN']:
  cards={c['id']:c for c in json.loads(read(f'4944.{locale}.cards.json'))}
  for id,(cost,en,zh,text,zhtext) in CARDS.items():
   c=cards[id];assert (c['cost'],c['attack'],c['health'],c['rarity'],c['type'],c['mechanics'])==(cost,2,3,'RARE','MINION',['BATTLECRY'])
   assert c['name']==(en if locale=='enUS' else zh) and c['text']==(text if locale=='enUS' else zhtext)
   assert c.get('playerClass','NEUTRAL')=='NEUTRAL' and c['collectible'] and not c.get('playRequirements')
  assert cards['EX1_093e']['type']=='ENCHANTMENT'
 for build in ['6284','7234','8416','9786']:
  cards={c.get('CardID'):c for c in ET.fromstring(read(f'{build}.CardDefs.xml'))}
  for id,(cost,en,zh,text,zhtext) in CARDS.items():
   c=cards[id];tags={t.get('name'):t for t in c.findall('Tag')};ints={n:int(t.get('value')) for n,t in tags.items() if t.get('type')=='Int'}
   assert ints==dict(HEALTH=3,ATK=2,COST=cost,CARD_SET=3,FACTION=2,CARDTYPE=4,RARITY=3,BATTLECRY=1,AttackVisualType=6,COLLECTIBLE=1)
   assert tags['CARDTEXT_INHAND'].findtext('enUS')==text and tags['CARDTEXT_INHAND'].findtext('zhCN')==zhtext and not list(c.iter('PlayRequirement'))
  enchant={t.get('name'):t for t in cards['EX1_093e'].findall('Tag')};assert enchant['CARDTEXT_INHAND'].findtext('enUS')=='+1/+1 and <b>Taunt</b>.'
 print('Verified Sunfury/Argus bilingual 4944 and four XML/SHA including Argus enchantment')
if __name__=='__main__':check()
