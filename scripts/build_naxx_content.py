"""Two supported target-protection minions from a pinned Naxx-era archive."""
import hashlib
import json
import xml.etree.ElementTree as ET
from historical_cards import verified_classic_cards

SOURCE_URL = 'https://raw.githubusercontent.com/HearthSim/hsdata/6d8dc7d3234b86cacf9cb13ec2b61b51d967756c/CardDefs.xml'
SOURCE_SHA = '8bb32de741432fc70991cefdd7aebef0409bf9833527c0b1d4195aa6b65e7a45'


def generate_naxx(root, check):
    data = (root/'content/sources/6284.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest() == SOURCE_SHA, '6284 source mismatch'
    entities = {c.get('CardID'):c for c in ET.fromstring(data)}
    cards = verified_classic_cards(root, entities)
    for id,cost,attack,health,card_set,extra,power_id in [
        ('NEW1_023',2,3,2,3,{'CARDRACE':24},'166840a7-9b69-4faa-a373-2de5275f65e8'),
        ('FP1_008',5,4,6,12,{},'043a0ebc-4626-43cc-a2ad-49a2953af429'),
    ]:
        entity = entities[id]; ts = {t.get('name'):t for t in entity.findall('Tag')}
        expected = dict(COST=cost,ATK=attack,HEALTH=health,CARD_SET=card_set,CARDTYPE=4,RARITY=1,COLLECTIBLE=1,CANT_BE_TARGETED_BY_SPELLS=1,CANT_BE_TARGETED_BY_HERO_POWERS=1,**extra)
        assert {k:int(t.get('value')) for k,t in ts.items() if t.get('type')=='Int'} == expected, (id,'unknown/changed tags')
        assert ts['CARDTEXT_INHAND'].findtext('enUS') == "Can't be targeted by spells or Hero Powers."
        power = entity.find('Power')
        assert power is not None and len(power)==0 and power.attrib=={'definition':power_id}
        cards.append(dict(id=id,revision='6284-r1',name=ts['CARDNAME'].findtext('zhCN'),**{'class':'Neutral'},kind='Minion',cost=cost,attack=attack,health=health,durability=0,collectible=True,keywords=['Elusive'],effects=[]))
    release = 'naxx-6284-slice-v1'
    manifest = dict(release_id=release,historical_patch='1.1.0.6284',date='2014-08-20',ruleset_id='naxx-slice-rules-v1',rng_version='splitmix64-v1',status='partial-support-experimental-freeze',sources=[
        SOURCE_URL,
        'https://hearthstone.blizzard.com/en-us/news/14933076/curse-of-naxxramas-the-military-quarter-now-open-8-6-2014',
        'https://hearthstone.blizzard.com/en-gb/news/15233528/curse-of-naxxramas-frostwyrm-lair-now-open-8-20-2014'],card_ids=[c['id'] for c in cards])
    for path,obj in [(root/f'content/cards/{release}.json',cards),(root/f'content/releases/{release}.json',manifest)]:
        text = json.dumps(obj,ensure_ascii=False,indent=2)+'\n'
        if check: assert path.read_text(encoding='utf-8')==text, f'Drift: {path.name}'
        else: path.write_text(text,encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned Naxx 6284 slice (66 definitions).')
