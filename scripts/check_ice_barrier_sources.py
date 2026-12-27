"""Metadata gate for the first secret; zone/timing evidence is documented separately."""
import json,hashlib
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
def check(root=ROOT):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(n):
  data=(source/n).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[n];return data
 en='<b>Secret:</b> As soon as your hero is attacked, gain 8 Armor.'
 zh='<b>奥秘：</b>当你的英雄受到攻击时，获得8点护甲值。'
 for loc in ['enUS','zhCN']:
  c=next(c for c in json.loads(read(f'4944.{loc}.cards.json')) if c['id']=='EX1_289')
  assert(c['cost'],c['rarity'],c['playerClass'],c['type'],c['collectible'],c['mechanics'])==(3,'COMMON','MAGE','SPELL',True,['SECRET'])
  assert c['name']==('Ice Barrier' if loc=='enUS' else '寒冰护体') and c['text']==(en if loc=='enUS' else zh)
  assert not c.get('playRequirements')
 for b in ['6284','7234','8416','9786']:
  c=next(c for c in ET.fromstring(read(f'{b}.CardDefs.xml')) if c.get('CardID')=='EX1_289');tags={t.get('name'):t for t in c.findall('Tag')}
  assert {n:int(t.get('value')) for n,t in tags.items() if t.get('type')=='Int'}==dict(COST=3,CARD_SET=3,CLASS=4,FACTION=3,CARDTYPE=5,RARITY=1,SECRET=1,AttackVisualType=1,COLLECTIBLE=1)
  assert tags['CARDTEXT_INHAND'].findtext('enUS')==en.replace('As soon as','When') and tags['CARDTEXT_INHAND'].findtext('zhCN')==zh
  assert not list(c.iter('PlayRequirement'))
 print('Verified Ice Barrier3mana Common Secret/8Armor bilingual/four XML/SHA')
if __name__=='__main__':check()
