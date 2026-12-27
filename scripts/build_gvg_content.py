"""Small GvG snapshot from pinned original data; no simulator code imported."""
import hashlib
import json
import xml.etree.ElementTree as ET
from historical_cards import verified_classic_cards

SOURCE_URL = 'https://raw.githubusercontent.com/HearthSim/hsdata/d97f562658740c21a9791a9d282a624408110af5/CardDefs.xml'
SOURCE_SHA = '9949f05a758cae21f829249dedd28774f39dc0487562e6af4fd9e51bdf2fd647'


def generate_gvg(root, check):
    data = (root/'content/sources/7234.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest() == SOURCE_SHA, '7234 source mismatch'
    entities = {c.get('CardID'): c for c in ET.fromstring(data)}
    tags = {id: {t.get('name'): t for t in c.findall('Tag')} for id,c in entities.items()}
    cards = verified_classic_cards(root, entities)
    keywords = {'Taunt':'TAUNT','Charge':'CHARGE','DivineShield':'DIVINE_SHIELD','Windfury':'WINDFURY','Stealth':'STEALTH'}
    clean = lambda s: ' '.join(s.replace('<b>','').replace('</b>','').split())
    specs = [
        ('GVG_044',3,3,4,[],{'CARDRACE':17}),
        ('GVG_070',5,7,4,[],{'CARDRACE':23}),
        ('GVG_071',4,5,4,[],{'CARDRACE':20}),
        ('GVG_081',2,2,3,['Stealth'],{}),
    ]
    for id,cost,attack,health,abilities,extra in specs:
        ts = tags[id]
        expected = dict(COST=cost,ATK=attack,HEALTH=health,CARD_SET=13,CARDTYPE=4,RARITY=1,COLLECTIBLE=1,**extra)
        expected.update({keywords[k]:1 for k in abilities})
        assert {k:int(t.get('value')) for k,t in ts.items() if t.get('type')=='Int'} == expected, (id,'unknown/changed tags')
        power = entities[id].find('Power')
        if id == 'GVG_081':
            # Archived Stealth has an opaque asset reference, no playable requirements.
            assert power is not None and len(power) == 0
            assert power.attrib == {'definition':'8b606c9c-b33d-44ea-bb1d-8fdf237fc203'}
        else:
            assert power is None, (id,'unmapped power')
        text = clean(ts['CARDTEXT_INHAND'].findtext('enUS','')) if 'CARDTEXT_INHAND' in ts else ''
        assert text == ('Stealth' if abilities else ''), (id,'unmapped text')
        cards.append(dict(id=id,revision='7234-r1',name=ts['CARDNAME'].findtext('zhCN'),**{'class':'Neutral'},kind='Minion',cost=cost,attack=attack,health=health,durability=0,collectible=True,keywords=abilities,effects=[]))
    release = 'gvg-7234-slice-v1'
    manifest = dict(release_id=release,historical_patch='2.0.0.7234',date='2014-12-08',ruleset_id='gvg-slice-rules-v1',rng_version='splitmix64-v1',status='partial-support-experimental-freeze',sources=[
        'https://hearthstone.blizzard.com/en-us/news/17076855',
        'https://hearthstone.blizzard.com/en-us/news/16960836/goblins-vs-gnomes-whirs-into-life-beginning-december-9-03-12-2014',SOURCE_URL],card_ids=[c['id'] for c in cards])
    for path,obj in [(root/f'content/cards/{release}.json',cards),(root/f'content/releases/{release}.json',manifest)]:
        text = json.dumps(obj,ensure_ascii=False,indent=2)+'\n'
        if check: assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else: path.write_text(text,encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned GvG 7234 slice (68 definitions).')
