"""Verified in-place transformation: Polymorph and its Sheep token."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_polymorph(root, check):
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()

    eras = {}
    for build, sha in [('6284', NAXX_SHA), ('9786', TGT_SHA)]:
        data = (root / f'content/sources/{build}.CardDefs.xml').read_bytes()
        assert hashlib.sha256(data).hexdigest() == sha
        eras[build] = {e.get('CardID'): e for e in ET.fromstring(data)}

    def ints(build, cid):
        return {
            t.get('name'): int(t.get('value'))
            for t in eras[build][cid].findall('Tag')
            if t.get('type') == 'Int'
        }

    def text_tag(build, cid, name, locale):
        found = next(
            (t for t in eras[build][cid].findall('Tag') if t.get('name') == name), None
        )
        return None if found is None else clean(found.findtext(locale) or '')

    # The spell and its sheep are identical in both pinned archives: the later
    # "Sheep with Taunt" wording is a post-TGT patch and must not appear here.
    for cid in ['CS2_022', 'CS2_tk1']:
        assert ints('6284', cid) == ints('9786', cid), cid
        for locale in ['enUS', 'zhCN']:
            for name in ['CARDNAME', 'CARDTEXT_INHAND']:
                assert text_tag('6284', cid, name, locale) == text_tag('9786', cid, name, locale)
    assert ints('9786', 'CS2_022') == dict(
        COST=4, CARD_SET=2, CLASS=4, FACTION=3, CARDTYPE=5, RARITY=2,
        AttackVisualType=1, DevState=2, COLLECTIBLE=1
    )
    assert ints('9786', 'CS2_tk1') == dict(
        HEALTH=1, ATK=1, CARD_SET=2, CARDRACE=20, FACTION=3, CARDTYPE=4, RARITY=1,
        AttackVisualType=6
    )
    assert text_tag('9786', 'CS2_022', 'CARDNAME', 'zhCN') == '变形术'
    assert text_tag('9786', 'CS2_tk1', 'CARDNAME', 'zhCN') == '绵羊'
    assert text_tag('9786', 'CS2_022', 'CARDTEXT_INHAND', 'enUS') == (
        'Transform a minion into a 1/1 Sheep.'
    )
    assert text_tag('9786', 'CS2_022', 'CARDTEXT_INHAND', 'zhCN') == '使一个随从变形成为1/1的绵羊。'

    # The pinned 4944 JSON must agree with the archives on both cards.
    en = {c['id']: c for c in json.loads((root / 'content/sources/4944.enUS.cards.json').read_text(encoding='utf-8'))}
    spell = en['CS2_022']
    assert (spell['type'], spell['cost'], spell['playerClass']) == ('SPELL', 4, 'MAGE')
    assert set(spell['playRequirements']) == {'REQ_TARGET_TO_PLAY', 'REQ_MINION_TARGET'}
    sheep = en['CS2_tk1']
    assert (sheep['type'], sheep.get('cost'), sheep['attack'], sheep['health']) == (
        'MINION', 0, 1, 1
    )
    assert not sheep.get('collectible', False)

    cards = json.loads(
        (root / 'content/cards/tgt-9786-weapon-deathrattle-v1.json').read_text(encoding='utf-8')
    )
    cards += [
        dict(id='CS2_022', revision='4944-r1', name='变形术', **{'class': 'Mage'},
             kind='Spell', cost=4, attack=0, health=0, durability=0, collectible=True,
             keywords=[], effects=[{'op': 'Transform', 'into': 'CS2_tk1'}],
             targeting={'kind': 'Minion', 'requirement': 'Required'}),
        dict(id='CS2_tk1', revision='4944-r1', name='绵羊', **{'class': 'Neutral'},
             kind='Minion', cost=0, attack=1, health=1, durability=0, collectible=False,
             rarity='Common', keywords=[], effects=[]),
    ]
    manifest = json.loads(
        (root / 'content/releases/tgt-9786-weapon-deathrattle-v1.json').read_text(encoding='utf-8')
    )
    release = 'tgt-9786-polymorph-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v12',
        card_ids=[c['id'] for c in cards],
    )
    for path, obj in [
        (root / f'content/cards/{release}.json', cards),
        (root / f'content/releases/{release}.json', manifest),
    ]:
        text = json.dumps(obj, ensure_ascii=False, indent=2) + '\n'
        if check:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else:
            path.write_text(text, encoding='utf-8')
    print(('Checked' if check else 'Generated') + ' pinned TGT polymorph coverage (101 definitions).')
