"""Verified random summon: Piloted Shredder."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_gvg_content import SOURCE_SHA as GVG_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_random_summon(root, check):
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

    # The shredder is identical in its own era archive and the TGT archive.
    assert ints('7234', 'GVG_096') == ints('9786', 'GVG_096')
    assert ints('7234', 'GVG_096') == dict(
        HEALTH=3, ATK=4, COST=4, CARD_SET=13, CARDRACE=17, CARDTYPE=4, RARITY=1,
        DEATHRATTLE=1, COLLECTIBLE=1
    )
    for locale in ['enUS', 'zhCN']:
        for name in ['CARDNAME', 'CARDTEXT_INHAND']:
            assert text_tag('7234', 'GVG_096', name, locale) == text_tag(
                '9786', 'GVG_096', name, locale
            ), (name, locale)
    assert text_tag('7234', 'GVG_096', 'CARDNAME', 'zhCN') == '载人收割机'
    assert text_tag('9786', 'GVG_096', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: Summon a random 2-Cost minion.'
    )
    assert text_tag('9786', 'GVG_096', 'CARDTEXT_INHAND', 'zhCN') == (
        '亡语： 随机召唤一个法力值消耗为（2）点的随从。'
    )

    cards = json.loads(
        (root / 'content/cards/tgt-9786-polymorph-v1.json').read_text(encoding='utf-8')
    )
    cards += [
        dict(id='GVG_096', revision='7234-r1', name='载人收割机', **{'class': 'Neutral'},
             kind='Minion', cost=4, attack=4, health=3, durability=0, collectible=True,
             rarity='Common', keywords=[], effects=[],
             deathrattle=[{'op': 'SummonRandomMinion', 'cost': 2}]),
    ]
    manifest = json.loads(
        (root / 'content/releases/tgt-9786-polymorph-v1.json').read_text(encoding='utf-8')
    )
    release = 'tgt-9786-random-summon-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v13',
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
    print(('Checked' if check else 'Generated') + ' pinned TGT random summon coverage (102 definitions).')
