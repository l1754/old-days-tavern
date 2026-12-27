"""Small BRM snapshot from pinned CardDefs, retaining verified earlier small pools."""
import hashlib
import json
import xml.etree.ElementTree as ET
from historical_cards import verified_classic_cards

SOURCE_URL = 'https://raw.githubusercontent.com/HearthSim/hsdata/d938de7db34b749a5c723f2ba855ef4a5cf4b6dd/CardDefs.xml'
SOURCE_SHA = '89d5486fd8dcd927b728940de93514bea690b333122502e0a6968f3e6d0d797c'


def generate_brm(root, check):
    data = (root/'content/sources/8416.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest()==SOURCE_SHA, '8416 source mismatch'
    entities = {c.get('CardID'):c for c in ET.fromstring(data)}
    cards = verified_classic_cards(root,entities)
    for release,archive in [('naxx-6284-slice-v1','6284'),('gvg-7234-slice-v1','7234')]:
        before = {c.get('CardID'):c for c in ET.parse(root/f'content/sources/{archive}.CardDefs.xml').getroot()}
        for card in json.loads((root/f'content/cards/{release}.json').read_text(encoding='utf-8')):
            if card['revision']=='4944-r1': continue
            id = card['id']; old = before[id]; new = entities[id]
            ints = lambda c: {t.get('name'):int(t.get('value')) for t in c.findall('Tag') if t.get('type')=='Int'}
            assert ints(old)==ints(new), (id,'new revision required')
            for locale in ['enUS','zhCN']:
                for tag in ['CARDNAME','CARDTEXT_INHAND']:
                    a = old.findtext(f"Tag[@name='{tag}']/{locale}",'')
                    b = new.findtext(f"Tag[@name='{tag}']/{locale}",'')
                    localization_only = (id,tag,locale,a,b)==('NEW1_023','CARDTEXT_INHAND','zhCN','无法成为法术或者英雄技能的目标。','无法成为法术或英雄技能的目标。')
                    assert a==b or localization_only, (id,tag,locale)
            cards.append(card)
    for id,expected,text,power_id in [
        ('BRM_003',dict(COST=5,CARD_SET=14,CLASS=4,CARDTYPE=5,RARITY=1,COLLECTIBLE=1),
         'Deal $4 damage. Costs (1) less for each minion that died this turn.','f3c8fe7e-06f0-489b-9735-610ee2daf6c5'),
        ('BRM_025',dict(COST=6,ATK=6,HEALTH=4,CARD_SET=14,CARDRACE=24,CARDTYPE=4,RARITY=1,COLLECTIBLE=1),
         'Costs (1) less for each minion that died this turn.','7765d650-0a64-42a1-b9e8-64e8b7eee7cd'),
    ]:
        entity = entities[id]; ts = {t.get('name'):t for t in entity.findall('Tag')}
        assert {k:int(t.get('value')) for k,t in ts.items() if t.get('type')=='Int'}==expected,(id,'unknown/changed tags')
        assert ts['CARDTEXT_INHAND'].findtext('enUS')==text
        power = entity.find('Power'); assert power is not None and len(power)==0 and power.attrib=={'definition':power_id}
        spell = id=='BRM_003'
        cards.append(dict(id=id,revision='8416-r1',name=ts['CARDNAME'].findtext('zhCN'),**{'class':'Mage' if spell else 'Neutral'},kind='Spell' if spell else 'Minion',cost=expected['COST'],attack=expected.get('ATK',0),health=expected.get('HEALTH',0),durability=0,collectible=True,keywords=[],effects=[{'op':'Damage','amount':4,'target':'Chosen'}] if spell else [],cost_reduction='MinionsDiedThisTurn'))
    release = 'brm-8416-slice-v1'
    manifest = dict(release_id=release,historical_patch='2.5.0.8416',date='2015-05-01',ruleset_id='brm-slice-rules-v1',rng_version='splitmix64-v1',status='partial-support-experimental-freeze',sources=[SOURCE_URL,
        'https://hearthstone.blizzard.com/en-us/blog/18909120/blackrock-mountain-the-hidden-laboratory-now-open-4-30-2015'],card_ids=[c['id'] for c in cards])
    for path,obj in [(root/f'content/cards/{release}.json',cards),(root/f'content/releases/{release}.json',manifest)]:
        text = json.dumps(obj,ensure_ascii=False,indent=2)+'\n'
        if check: assert path.read_text(encoding='utf-8')==text,f'Drift: {path.name}'
        else: path.write_text(text,encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned BRM 8416 slice (72 definitions).')
