"""Add Emperor Cobra to new immutable classic/TGT coverage; no runtime XML IO."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from build_tgt_content import SOURCE_SHA


def generate_tgt_poisonous(root, check):
    data = (root/'content/sources/9786.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest() == SOURCE_SHA
    entity = next(e for e in ET.fromstring(data) if e.get('CardID') == 'EX1_170')
    tags = {t.get('name'): t for t in entity.findall('Tag')}
    expected = dict(HEALTH=3, ATK=2, COST=3, CARD_SET=3, CARDRACE=20,
                    FACTION=3, CARDTYPE=4, RARITY=3, AttackVisualType=1,
                    COLLECTIBLE=1, POISONOUS=1)
    assert {k: int(t.get('value')) for k, t in tags.items() if t.get('type') == 'Int'} == expected
    power = entity.find('Power')
    assert power is not None and power.attrib == {'definition': 'b0d3211b-9f61-4c75-88d8-8a267917639a'} and not list(power)
    cobra = next(c for c in json.loads((root/'content/cards/classic-4944-poisonous-v1.json').read_text(encoding='utf-8')) if c['id'] == 'EX1_170')
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()
    for locale in ['enUS', 'zhCN']:
        raw = next(c for c in json.loads((root/f'content/sources/4944.{locale}.cards.json').read_text(encoding='utf-8')) if c['id'] == 'EX1_170')
        assert raw['name'] == tags['CARDNAME'].findtext(locale)
        assert clean(raw['text']) == clean(tags['CARDTEXT_INHAND'].findtext(locale))
        assert raw['mechanics'] == ['POISONOUS'] and raw['rarity'] == 'RARE'
    assert cobra['name'] == tags['CARDNAME'].findtext('zhCN')
    assert (cobra['cost'], cobra['attack'], cobra['health'], cobra['keywords'], cobra['effects']) == (3, 2, 3, ['Poisonous'], [])
    release = 'tgt-9786-poisonous-v1'
    cards = json.loads((root/'content/cards/tgt-9786-battlecry-v1.json').read_text(encoding='utf-8')) + [cobra]
    manifest = json.loads((root/'content/releases/tgt-9786-battlecry-v1.json').read_text(encoding='utf-8'))
    manifest.update(release_id=release, ruleset_id='tgt-slice-rules-v4', card_ids=[c['id'] for c in cards])
    for path, obj in [(root/f'content/cards/{release}.json', cards), (root/f'content/releases/{release}.json', manifest)]:
        text = json.dumps(obj, ensure_ascii=False, indent=2)+'\n'
        if check:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else:
            path.write_text(text, encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT poisonous coverage (80 definitions).')
