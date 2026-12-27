"""Two verified classic-era deathrattle commons for the new coverage lists."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from build_tgt_content import SOURCE_SHA


def generate_tgt_deathrattle(root, check):
    data = (root/'content/sources/9786.CardDefs.xml').read_bytes()
    assert hashlib.sha256(data).hexdigest() == SOURCE_SHA
    entities = {e.get('CardID'): e for e in ET.fromstring(data)}
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()
    expected = {
        'EX1_029': (dict(HEALTH=1, ATK=2, COST=1, CARD_SET=3, FACTION=3, CARDTYPE=4,
                         RARITY=1, DEATHRATTLE=1, AttackVisualType=6, COLLECTIBLE=1),
                    '35c3329b-ffac-4188-86d3-18e0f0636816'),
        'EX1_096': (dict(HEALTH=1, ATK=2, COST=2, CARD_SET=3, FACTION=3, CARDTYPE=4,
                         RARITY=1, DEATHRATTLE=1, AttackVisualType=6, COLLECTIBLE=1),
                    '13036f05-7149-47ec-a65e-f81175560bb5'),
    }
    for cid, (ints, power_id) in expected.items():
        entity = entities[cid]
        tags = {t.get('name'): t for t in entity.findall('Tag')}
        assert {k: int(t.get('value')) for k, t in tags.items() if t.get('type') == 'Int'} == ints
        power = entity.find('Power')
        assert power is not None and power.attrib == {'definition': power_id} and not list(power)
        for locale in ['enUS', 'zhCN']:
            raw = next(c for c in json.loads((root/f'content/sources/4944.{locale}.cards.json').read_text(encoding='utf-8')) if c['id'] == cid)
            assert raw['name'] == tags['CARDNAME'].findtext(locale)
            assert clean(raw['text']) == clean(tags['CARDTEXT_INHAND'].findtext(locale))
            assert raw['mechanics'] == ['DEATHRATTLE'] and raw['rarity'] == 'COMMON'
    defs = json.loads((root/'content/cards/classic-4944-deathrattle-v1.json').read_text(encoding='utf-8'))
    gnome = next(c for c in defs if c['id'] == 'EX1_029')
    hoarder = next(c for c in defs if c['id'] == 'EX1_096')
    assert gnome['deathrattle'] == [{'op': 'Damage', 'amount': 2, 'target': 'OpposingHero'}]
    assert hoarder['deathrattle'] == [{'op': 'Draw', 'count': 1}]
    for card in [gnome, hoarder]:
        assert card['revision'] == '4944-r1' and card['rarity'] == 'Common'
        assert not card.get('keywords') and not card.get('targeting') and not card.get('effects')
    cards = json.loads((root/'content/cards/tgt-9786-weapon-draw-v1.json').read_text(encoding='utf-8')) + [gnome, hoarder]
    manifest = json.loads((root/'content/releases/tgt-9786-weapon-draw-v1.json').read_text(encoding='utf-8'))
    release = 'tgt-9786-deathrattle-v1'
    manifest.update(release_id=release, ruleset_id='tgt-slice-rules-v8', card_ids=[c['id'] for c in cards])
    for path, obj in [(root/f'content/cards/{release}.json', cards), (root/f'content/releases/{release}.json', manifest)]:
        text = json.dumps(obj, ensure_ascii=False, indent=2)+'\n'
        if check:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else:
            path.write_text(text, encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT deathrattle coverage (86 definitions).')
