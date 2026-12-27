"""Two existing-mechanic legendaries, gated by constructed singleton support."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from build_tgt_content import SOURCE_SHA as TGT_SHA
from build_naxx_content import SOURCE_SHA as NAXX_SHA, SOURCE_URL as NAXX_URL


def generate_tgt_legendary(root, check):
    sources = {}
    for build, sha in [('6284', NAXX_SHA), ('9786', TGT_SHA)]:
        data = (root/f'content/sources/{build}.CardDefs.xml').read_bytes()
        assert hashlib.sha256(data).hexdigest() == sha
        sources[build] = {e.get('CardID'): e for e in ET.fromstring(data)}
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()
    expected = {
        'EX1_563': dict(HEALTH=12, ATK=4, COST=9, ELITE=1, CARD_SET=3, SPELLPOWER=5,
                        CARDRACE=24, FACTION=3, CARDTYPE=4, RARITY=5, AttackVisualType=2, COLLECTIBLE=1),
        'FP1_010': dict(HEALTH=8, ATK=2, COST=6, ELITE=1, CARD_SET=12, CARDRACE=20,
                        CARDTYPE=4, RARITY=5, COLLECTIBLE=1, POISONOUS=1),
    }
    powers = {
        'EX1_563': ['dbf200dd-ab0a-438a-85a2-c75d9d28d602', '0511a9c3-bb46-40d0-a6cf-a7ee14195731'],
        'FP1_010': ['92c821c1-e956-4162-b117-a8b8a26ea4db'],
    }
    for id, ints in expected.items():
        for build in ['6284', '9786']:
            e = sources[build][id]
            tags = {t.get('name'): t for t in e.findall('Tag')}
            assert {k: int(t.get('value')) for k, t in tags.items() if t.get('type') == 'Int'} == ints
            ps = e.findall('Power')
            assert [p.attrib for p in ps] == [{'definition': value} for value in powers[id]] and all(not list(p) for p in ps)
        for locale in ['enUS', 'zhCN']:
            for tag in ['CARDNAME', 'CARDTEXT_INHAND']:
                text = lambda build: next(t for t in sources[build][id].findall('Tag') if t.get('name') == tag).findtext(locale)
                assert clean(text('6284')) == clean(text('9786'))
    malygos = next(c for c in json.loads((root/'content/cards/classic-4944-legendary-v1.json').read_text(encoding='utf-8')) if c['id'] == 'EX1_563')
    tags = {t.get('name'): t for t in sources['9786']['EX1_563'].findall('Tag')}
    for locale in ['enUS', 'zhCN']:
        raw = next(c for c in json.loads((root/f'content/sources/4944.{locale}.cards.json').read_text(encoding='utf-8')) if c['id'] == 'EX1_563')
        assert raw['name'] == tags['CARDNAME'].findtext(locale)
        assert clean(raw['text']) == clean(tags['CARDTEXT_INHAND'].findtext(locale))
        assert raw['rarity'] == 'LEGENDARY' and raw['spellDamage'] == 5
    assert (malygos['cost'], malygos['attack'], malygos['health'], malygos['spell_damage'], malygos['rarity']) == (9, 4, 12, 5, 'Legendary')
    e = sources['6284']['FP1_010']; ts = {t.get('name'): t for t in e.findall('Tag')}
    assert ts['CARDTEXT_INHAND'].findtext('enUS') == 'Destroy any minion damaged by this minion.'
    maexxna = dict(id='FP1_010', revision='6284-r1', name=ts['CARDNAME'].findtext('zhCN'),
                   **{'class': 'Neutral'}, kind='Minion', cost=6, attack=2, health=8,
                   durability=0, collectible=True, keywords=['Poisonous'], effects=[], rarity='Legendary')
    cards = json.loads((root/'content/cards/tgt-9786-poisonous-v1.json').read_text(encoding='utf-8')) + [malygos, maexxna]
    manifest = json.loads((root/'content/releases/tgt-9786-poisonous-v1.json').read_text(encoding='utf-8'))
    release = 'tgt-9786-legendary-v1'
    manifest.update(release_id=release, ruleset_id='tgt-slice-rules-v5', card_ids=[c['id'] for c in cards])
    manifest['sources'].extend([NAXX_URL, 'https://github.com/jleclanche/fireplace/blob/a2cc6bcbc9ca7a5c889fc0c6f676e41568beab8c/fireplace/deck.py'])
    for path, obj in [(root/f'content/cards/{release}.json', cards), (root/f'content/releases/{release}.json', manifest)]:
        text = json.dumps(obj, ensure_ascii=False, indent=2)+'\n'
        if check:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else:
            path.write_text(text, encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT legendary coverage (82 definitions).')
