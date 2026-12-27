"""Add a verified automatic weapon-destruction battlecry to new coverage only."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from build_tgt_content import SOURCE_SHA


def generate_tgt_weapon_break(root, check):
    data = (root/'content/sources/9786.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest() == SOURCE_SHA
    entity = next(e for e in ET.fromstring(data) if e.get('CardID') == 'EX1_066')
    tags = {t.get('name'): t for t in entity.findall('Tag')}
    expected = dict(HEALTH=2, ATK=3, COST=2, CARD_SET=2, FACTION=2, CARDTYPE=4,
                    RARITY=1, BATTLECRY=1, AttackVisualType=6, COLLECTIBLE=1)
    assert {k: int(t.get('value')) for k, t in tags.items() if t.get('type') == 'Int'} == expected
    power = entity.find('Power')
    assert power is not None and power.attrib == {'definition': '83fbbb43-283a-41e1-afc4-c471f4fa1fc8'} and not list(power)
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()
    for locale in ['enUS', 'zhCN']:
        raw = next(c for c in json.loads((root/f'content/sources/4944.{locale}.cards.json').read_text(encoding='utf-8')) if c['id'] == 'EX1_066')
        assert raw['name'] == tags['CARDNAME'].findtext(locale)
        if locale == 'zhCN':
            assert clean(raw['text']) == '战吼：摧毁你的对手的武器。'
            assert clean(tags['CARDTEXT_INHAND'].findtext(locale)) == '战吼：摧毁对手的武器。'
        else:
            assert clean(raw['text']) == clean(tags['CARDTEXT_INHAND'].findtext(locale))
        assert (raw['cost'], raw['attack'], raw['health'], raw['mechanics'], raw['rarity']) == (2, 3, 2, ['BATTLECRY'], 'COMMON')
    ooze = next(c for c in json.loads((root/'content/cards/classic-4944-weapon-break-v1.json').read_text(encoding='utf-8')) if c['id'] == 'EX1_066')
    assert ooze['effects'] == [{'op': 'DestroyOpposingWeapon'}] and ooze['rarity'] == 'Common'
    cards = json.loads((root/'content/cards/tgt-9786-legendary-v1.json').read_text(encoding='utf-8')) + [ooze]
    manifest = json.loads((root/'content/releases/tgt-9786-legendary-v1.json').read_text(encoding='utf-8'))
    release = 'tgt-9786-weapon-break-v1'
    manifest.update(release_id=release, ruleset_id='tgt-slice-rules-v6', card_ids=[c['id'] for c in cards])
    for path, obj in [(root/f'content/cards/{release}.json', cards), (root/f'content/releases/{release}.json', manifest)]:
        text = json.dumps(obj, ensure_ascii=False, indent=2)+'\n'
        if check:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else:
            path.write_text(text, encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT weapon-break coverage (83 definitions).')
