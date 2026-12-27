"""Add Harrison Jones (verified battlecry weapon-draw) to new coverage only."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from build_tgt_content import SOURCE_SHA


def generate_tgt_weapon_draw(root, check):
    data = (root/'content/sources/9786.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest() == SOURCE_SHA
    entity = next(e for e in ET.fromstring(data) if e.get('CardID') == 'EX1_558')
    tags = {t.get('name'): t for t in entity.findall('Tag')}
    expected = dict(HEALTH=4, ATK=5, COST=5, ELITE=1, CARD_SET=3, FACTION=3,
                    CARDTYPE=4, RARITY=5, BATTLECRY=1, AttackVisualType=6,
                    COLLECTIBLE=1)
    assert {k: int(t.get('value')) for k, t in tags.items() if t.get('type') == 'Int'} == expected
    power = entity.find('Power')
    assert power is not None and power.attrib == {'definition': '5d39914d-7f77-4fef-8c69-fa08db5ab6ae'} and not list(power)
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()
    for locale in ['enUS', 'zhCN']:
        raw = next(c for c in json.loads((root/f'content/sources/4944.{locale}.cards.json').read_text(encoding='utf-8')) if c['id'] == 'EX1_558')
        assert raw['name'] == tags['CARDNAME'].findtext(locale)
        assert clean(raw['text']) == clean(tags['CARDTEXT_INHAND'].findtext(locale))
        assert (raw['cost'], raw['attack'], raw['health'], raw['mechanics'], raw['rarity'], raw['type']) == (5, 5, 4, ['BATTLECRY'], 'LEGENDARY', 'MINION')
    defs = json.loads((root/'content/cards/classic-4944-weapon-draw-v1.json').read_text(encoding='utf-8'))
    harrison = next(c for c in defs if c['id'] == 'EX1_558')
    assert harrison['effects'] == [{'op': 'DestroyOpposingWeaponAndDraw'}]
    assert harrison['rarity'] == 'Legendary' and harrison['revision'] == '4944-r1'
    assert not harrison.get('keywords') and not harrison.get('targeting') and harrison['cost'] == 5
    cards = json.loads((root/'content/cards/tgt-9786-weapon-break-v1.json').read_text(encoding='utf-8')) + [harrison]
    manifest = json.loads((root/'content/releases/tgt-9786-weapon-break-v1.json').read_text(encoding='utf-8'))
    release = 'tgt-9786-weapon-draw-v1'
    manifest.update(release_id=release, ruleset_id='tgt-slice-rules-v7', card_ids=[c['id'] for c in cards])
    for path, obj in [(root/f'content/cards/{release}.json', cards), (root/f'content/releases/{release}.json', manifest)]:
        text = json.dumps(obj, ensure_ascii=False, indent=2)+'\n'
        if check:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else:
            path.write_text(text, encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT weapon-draw coverage (84 definitions).')
