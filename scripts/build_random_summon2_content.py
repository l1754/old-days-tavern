"""Verified random summons II: Piloted Sky Golem and Sneed's Old Shredder."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_gvg_content import SOURCE_SHA as GVG_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_random_summon2(root, check):
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()

    eras = {}
    for build, sha in [('7234', GVG_SHA), ('9786', TGT_SHA)]:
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
        'GVG_105': dict(
            HEALTH=4, ATK=6, COST=6, CARD_SET=13, CARDRACE=17, CARDTYPE=4, RARITY=4,
            DEATHRATTLE=1, COLLECTIBLE=1
        ),
        'GVG_114': dict(
            HEALTH=7, ATK=5, COST=8, ELITE=1, CARD_SET=13, CARDRACE=17, CARDTYPE=4,
            RARITY=5, DEATHRATTLE=1, COLLECTIBLE=1
        ),
    }
    for cid, stats in expected.items():
        assert ints('7234', cid) == ints('9786', cid), cid
        assert ints('7234', cid) == stats, cid
        for locale in ['enUS', 'zhCN']:
            for name in ['CARDNAME', 'CARDTEXT_INHAND']:
                assert text_tag('7234', cid, name, locale) == text_tag(
                    '9786', cid, name, locale
                ), (cid, name, locale)
    assert text_tag('7234', 'GVG_105', 'CARDNAME', 'zhCN') == '载人飞天魔像'
    assert text_tag('7234', 'GVG_114', 'CARDNAME', 'zhCN') == '斯尼德的伐木机'
    assert text_tag('9786', 'GVG_105', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: Summon a random 4-Cost minion.'
    )
    assert text_tag('9786', 'GVG_114', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: Summon a random legendary minion.'
    )
    assert text_tag('9786', 'GVG_114', 'CARDTEXT_INHAND', 'zhCN') == '亡语：随机召唤一个传说随从。'

    cards = json.loads(
        (root / 'content/cards/tgt-9786-random-summon-v1.json').read_text(encoding='utf-8')
    )
    cards += [
        dict(id='GVG_105', revision='7234-r1', name='载人飞天魔像', **{'class': 'Neutral'},
             kind='Minion', cost=6, attack=6, health=4, durability=0, collectible=True,
             rarity='Epic', keywords=[], effects=[],
             deathrattle=[{'op': 'SummonRandomMinion', 'cost': 4}]),
        dict(id='GVG_114', revision='7234-r1', name='斯尼德的伐木机', **{'class': 'Neutral'},
             kind='Minion', cost=8, attack=5, health=7, durability=0, collectible=True,
             rarity='Legendary', keywords=[], effects=[],
             deathrattle=[{'op': 'SummonRandomMinion', 'rarity': 'Legendary'}]),
    ]
    manifest = json.loads(
        (root / 'content/releases/tgt-9786-random-summon-v1.json').read_text(encoding='utf-8')
    )
    release = 'tgt-9786-random-summon2-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v14',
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
        + ' pinned TGT random summon II coverage (104 definitions).'
    )
