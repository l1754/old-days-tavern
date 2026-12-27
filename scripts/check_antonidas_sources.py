"""Pinned Antonidas and Fireball bilingual metadata, complete XML integer tags."""
import json,hashlib
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]
def check(root=ROOT):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(n):
  data=(source/n).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[n];return data
 en="Whenever you cast a spell, put a 'Fireball' spell into your hand."
 zh='每当你施放一个法术时，将一张“火球术”法术牌置入你的手牌。'
 for loc in ['enUS','zhCN']:
  cards={c['id']:c for c in json.loads(read(f'4944.{loc}.cards.json'))};a=cards['EX1_559'];f=cards['CS2_029']
  assert(a['cost'],a['attack'],a['health'],a['rarity'],a['playerClass'],a['type'],a['collectible'])==(7,5,7,'LEGENDARY','MAGE','MINION',True)
  assert a['text']==(en if loc=='enUS' else zh) and not a.get('mechanics') and not a.get('playRequirements')
  assert a['name']==('Archmage Antonidas' if loc=='enUS' else '大法师安东尼达斯')
  assert(f['cost'],f['rarity'],f['playerClass'],f['type'],f['collectible'])==(4,'FREE','MAGE','SPELL',True)
  assert f['playRequirements']=={'REQ_TARGET_TO_PLAY':0} and f['text']==('Deal $6 damage.' if loc=='enUS' else '造成$6点伤害。')
 for b in ['6284','7234','8416','9786']:
  cards={c.get('CardID'):c for c in ET.fromstring(read(f'{b}.CardDefs.xml'))}
  for id in ['EX1_559','CS2_029']:
   c=cards[id];tags={t.get('name'):t for t in c.findall('Tag')};ints={n:int(t.get('value')) for n,t in tags.items() if t.get('type')=='Int'}
   if id=='EX1_559':
    assert ints==dict(TRIGGER_VISUAL=1,HEALTH=7,ATK=5,COST=7,ELITE=1,CARD_SET=3,CLASS=4,FACTION=3,CARDTYPE=4,RARITY=5,AttackVisualType=3,COLLECTIBLE=1)
    assert tags['CARDTEXT_INHAND'].findtext('enUS')==en.replace('put','add').replace('into your','to your')
    assert tags['CARDTEXT_INHAND'].findtext('zhCN')==(zh if b=='6284' else zh.replace('法术时','法术'))
    assert not list(c.iter('PlayRequirement'))
   else:
    assert ints==dict(COST=4,CARD_SET=2,CLASS=4,FACTION=3,CARDTYPE=5,RARITY=2,AttackVisualType=3,DevState=2,COLLECTIBLE=1)
    assert tags['CARDTEXT_INHAND'].findtext('enUS')=='Deal $6 damage.' and tags['CARDTEXT_INHAND'].findtext('zhCN')=='造成$6点伤害。'
 print('Verified Antonidas7mana5/7 Legendary and generated Fireball4mana6damage Free: bilingual/four XML/SHA')
if __name__=='__main__':check()
