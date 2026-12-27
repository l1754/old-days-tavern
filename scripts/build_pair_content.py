"""Verified conditional deathrattle pair: Stalagg and Feugen summon Thaddius."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_pair(root, check):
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

    expected = {
        'FP1_014': dict(
            HEALTH=4, ATK=7, COST=5, ELITE=1, CARD_SET=12, CARDTYPE=4, RARITY=5,
            DEATHRATTLE=1, COLLECTIBLE=1
        ),
        'FP1_015': dict(
            HEALTH=7, ATK=4, COST=5, ELITE=1, CARD_SET=12, CARDTYPE=4, RARITY=5,
            DEATHRATTLE=1, COLLECTIBLE=1
        ),
        # The token is a legendary body without card text and never collectible.
        'FP1_014t': dict(
            HEALTH=11, ATK=11, COST=10, ELITE=1, CARD_SET=12, CARDTYPE=4, RARITY=5
        ),
    }
    for cid, stats in expected.items():
        for build in ['6284', '9786']:
            assert ints(build, cid) == stats, (build, cid)
        for locale in ['enUS', 'zhCN']:
            for name in ['CARDNAME', 'CARDTEXT_INHAND']:
                assert text_tag('6284', cid, name, locale) == text_tag(
                    '9786', cid, name, locale
                ), (cid, name, locale)
    assert text_tag('9786', 'FP1_014', 'CARDNAME', 'enUS') == 'Stalagg'
    assert text_tag('9786', 'FP1_014', 'CARDNAME', 'zhCN') == '斯塔拉格'
    assert text_tag('9786', 'FP1_015', 'CARDNAME', 'zhCN') == '费尔根'
    assert text_tag('9786', 'FP1_014t', 'CARDNAME', 'zhCN') == '塔迪乌斯'
    assert text_tag('9786', 'FP1_014', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: If Feugen also died this game, summon Thaddius.'
    )
    assert text_tag('9786', 'FP1_015', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: If Stalagg also died this game, summon Thaddius.'
    )
    assert text_tag('9786', 'FP1_014', 'CARDTEXT_INHAND', 'zhCN') == (
        '亡语：如果费尔根也在本局对战中死亡，召唤塔迪乌斯。'
    )
    assert text_tag('9786', 'FP1_015', 'CARDTEXT_INHAND', 'zhCN') == (
        '亡语：如果斯塔拉格也在本局对战中死亡，召唤塔迪乌斯。'
    )
    assert text_tag('9786', 'FP1_014t', 'CARDTEXT_INHAND', 'enUS') is None

    cards = json.loads(
        (root / 'content/cards/tgt-9786-control-v1.json').read_text(encoding='utf-8')
    )
    cards += [
        dict(id='FP1_014', revision='6284-r1', name='斯塔拉格', **{'class': 'Neutral'},
             kind='Minion', cost=5, attack=7, health=4, durability=0, collectible=True,
             rarity='Legendary', keywords=[], effects=[],
             deathrattle=[{'op': 'SummonTokenIfDied', 'card': 'FP1_014t', 'count': 1,
                           'requires': 'FP1_015'}]),
        dict(id='FP1_015', revision='6284-r1', name='费尔根', **{'class': 'Neutral'},
             kind='Minion', cost=5, attack=4, health=7, durability=0, collectible=True,
             rarity='Legendary', keywords=[], effects=[],
             deathrattle=[{'op': 'SummonTokenIfDied', 'card': 'FP1_014t', 'count': 1,
                           'requires': 'FP1_014'}]),
        dict(id='FP1_014t', revision='6284-r1', name='塔迪乌斯', **{'class': 'Neutral'},
             kind='Minion', cost=10, attack=11, health=11, durability=0, collectible=False,
             rarity='Legendary', keywords=[], effects=[]),
    ]
    manifest = json.loads(
        (root / 'content/releases/tgt-9786-control-v1.json').read_text(encoding='utf-8')
    )
    release = 'tgt-9786-deathrattle-pair-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v17',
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
    print(
        ('Checked' if check else 'Generated')
        + ' pinned TGT conditional deathrattle pair coverage (112 definitions).'
    )
