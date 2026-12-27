"""A small TGT snapshot from pinned original CardDefs; no simulator code imported."""
import hashlib
import json
import xml.etree.ElementTree as ET
from historical_cards import verified_classic_cards

SOURCE_URL = 'https://raw.githubusercontent.com/HearthSim/hsdata/c5edcf97cfb9c177928bc92204f3aa96aaeec186/CardDefs.xml'
SOURCE_SHA = 'c628faa1db1aeba97b7d2f4fed2a296219432a400a3b253fdb6901a91845c454'

def generate_tgt(root, check):
    data = (root/'content/sources/9786.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest() == SOURCE_SHA, '9786 source mismatch'
    entities = {c.get('CardID'): c for c in ET.fromstring(data)}
    tags = {id: {t.get('name'): t for t in c.findall('Tag')} for id,c in entities.items()}
    cards = verified_classic_cards(root, entities, allow_sunwalker_period=True)
    keywords = {'Taunt':'TAUNT','Charge':'CHARGE','DivineShield':'DIVINE_SHIELD','Windfury':'WINDFURY','Stealth':'STEALTH'}
    specs = [
        ('AT_087',3,2,1,['Charge','DivineShield'],{}),
        ('AT_095',3,2,2,['DivineShield','Stealth'],{}),
        ('AT_102',7,5,9,[],{'CARDRACE':20}),
        ('AT_114',4,5,4,['Taunt'],{}),
    ]
    for id,cost,attack,health,abilities,extra in specs:
        ts = tags[id]
        expected = dict(COST=cost,ATK=attack,HEALTH=health,CARD_SET=15,CARDTYPE=4,RARITY=1,COLLECTIBLE=1,**extra)
        expected.update({keywords[k]:1 for k in abilities})
        assert {k:int(t.get('value')) for k,t in ts.items() if t.get('type')=='Int'} == expected, (id,'unknown/changed tags')
        assert not entities[id].findall('./Power/PlayRequirement'), (id,'unmapped requirements')
        cards.append(dict(id=id,revision='9786-r1',name=ts['CARDNAME'].findtext('zhCN'),**{'class':'Neutral'},kind='Minion',cost=cost,attack=attack,health=health,durability=0,collectible=True,keywords=abilities,effects=[]))
    release = 'tgt-9786-slice-v1'
    manifest = dict(release_id=release,historical_patch='3.0.0.9786',date='2015-08-24',ruleset_id='tgt-slice-rules-v1',rng_version='splitmix64-v1',status='partial-support-experimental-freeze',sources=[
        'https://hearthstone.blizzard.com/en-us/news/19843161/hearthstone-patch-notes-3-0-the-grand-tournament-draws-near',
        'https://hearthstone.blizzard.com/en-us/news/19843158/the-grand-tournament',SOURCE_URL],card_ids=[c['id'] for c in cards])
    for path,obj in [(root/f'content/cards/{release}.json',cards),(root/f'content/releases/{release}.json',manifest)]:
        text=json.dumps(obj,ensure_ascii=False,indent=2)+'\n'
        if check: assert path.read_text(encoding='utf-8')==text, f'Drift: {path.name}'
        else: path.write_text(text,encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT 9786 slice (68 definitions).')
