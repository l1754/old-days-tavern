"""Pinned 2014/TGT metadata; combat timing is documented separately."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
def check(root=ROOT):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(n):
  b=(source/n).read_bytes();assert hashlib.sha256(b).hexdigest()==hashes[n];return b
 en='Whenever you summon a minion with 3 or less Attack, give it <b>Charge</b>.'
 zh='每当你召唤一个攻击力小于或等于3的随从，使该随从获得<b>冲锋</b>。'
 for loc in ['enUS','zhCN']:
  c=next(c for c in json.loads(read(f'4944.{loc}.cards.json')) if c['id']=='EX1_084')
  assert(c['cost'],c['attack'],c['health'],c['playerClass'],c['rarity'],c['type'],c['collectible'])==(3,2,3,'WARRIOR','FREE','MINION',True)
  assert c['name']==('Warsong Commander' if loc=='enUS' else '战歌指挥官') and c['text']==(en if loc=='enUS' else zh)
  assert not c.get('playRequirements') and not c.get('mechanics')
 for b in ['6284','7234','8416','9786']:
  c=next(c for c in ET.fromstring(read(f'{b}.CardDefs.xml')) if c.get('CardID')=='EX1_084');tags={t.get('name'):t for t in c.findall('Tag')}
  assert {n:int(t.get('value')) for n,t in tags.items() if t.get('type')=='Int'}==dict(TRIGGER_VISUAL=1,HEALTH=3,ATK=2,COST=3,CARD_SET=2,CLASS=10,FACTION=3,CARDTYPE=4,RARITY=2,AttackVisualType=6,DevState=2,COLLECTIBLE=1)
  expected_zh=zh if b!='9786' else '每当你召唤一个攻击力小于或等于3的随从，使其获得<b>冲锋</b>。'
  assert tags['CARDTEXT_INHAND'].findtext('enUS')==en and tags['CARDTEXT_INHAND'].findtext('zhCN')==expected_zh
  assert not list(c.iter('PlayRequirement'))
 print('Verified Warsong Commander 3 mana2/3 Free bilingual and four XML/SHA')
if __name__=='__main__':check()
