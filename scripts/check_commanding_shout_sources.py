"""Check the spell and both distinct temporary enchantments in pinned archives."""
import hashlib,json
from pathlib import Path
import xml.etree.ElementTree as ET
ROOT=Path(__file__).resolve().parents[1]

def check(root=ROOT):
 source=root/'content/sources';hashes=json.loads((source/'SHA256.json').read_text(encoding='utf-8'))
 def read(name):
  data=(source/name).read_bytes();assert hashlib.sha256(data).hexdigest()==hashes[name];return data
 en=["Your minions can't be reduced below 1 Health this turn.  Draw a card.","Can't be reduced below 1 Health this turn.","Your minions can't be reduced below 1 Health this turn."]
 zh=['在本回合中，你的随从的生命值无法被降到1点以下。抽一张牌。','在本回合中，生命值无法被降到1点以下。','在本回合中，你的随从的生命值无法被降到1点以下。']
 ids=['NEW1_036','NEW1_036e','NEW1_036e2']
 for loc,texts in [('enUS',en),('zhCN',zh)]:
  cards={c['id']:c for c in json.loads(read(f'4944.{loc}.cards.json'))}
  for i,id in enumerate(ids):
   c=cards[id];assert c['text']==texts[i] and c['playerClass']=='WARRIOR'
   assert c['name']==('Commanding Shout' if loc=='enUS' else '命令怒吼')
   if i==0:
    assert(c['cost'],c['type'],c['rarity'],c['collectible'])==(2,'SPELL','RARE',True)
    assert not c.get('mechanics') and not c.get('playRequirements')
   else:assert c['type']=='ENCHANTMENT' and c['mechanics']==['TAG_ONE_TURN_EFFECT'] and not c.get('collectible')
 for b in ['6284','7234','8416','9786']:
  cards={c.get('CardID'):c for c in ET.fromstring(read(f'{b}.CardDefs.xml'))}
  for i,id in enumerate(ids):
   c=cards[id];tags={t.get('name'):t for t in c.findall('Tag')}
   ints={n:int(t.get('value')) for n,t in tags.items() if t.get('type')=='Int'}
   assert ints==(dict(COST=2,CARD_SET=3,CLASS=10,CARDTYPE=5,RARITY=3,COLLECTIBLE=1) if i==0 else dict(CARD_SET=3,CLASS=10,CARDTYPE=6,TAG_ONE_TURN_EFFECT=1))
   expected_en=en[i].replace('  Draw',' Draw') if i==0 and b!='6284' else en[i]
   assert tags['CARDTEXT_INHAND'].findtext('enUS')==expected_en and tags['CARDTEXT_INHAND'].findtext('zhCN')==zh[i]
   assert not list(c.iter('PlayRequirement'))
 print('Verified Commanding Shout 2 mana Rare and distinct one-turn body/player enchantments: bilingual/four XML/SHA')
if __name__=='__main__':check()
