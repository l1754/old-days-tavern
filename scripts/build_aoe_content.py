"""Verified deathrattle sweeps: Unstable Ghoul and Explosive Sheep."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_gvg_content import SOURCE_SHA as GVG_SHA
from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_aoe(root, check):
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()

    eras = {}
    for build, sha in [('6284', NAXX_SHA), ('7234', GVG_SHA), ('9786', TGT_SHA)]:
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

    # Both cards are stable across their release archive and the TGT archive.
    for cid, first in [('FP1_024', '6284'), ('GVG_076', '7234')]:
        assert ints(first, cid) == {
            k: v for k, v in ints('9786', cid).items()
        }, cid
        for locale in ['enUS', 'zhCN']:
            for name in ['CARDNAME', 'CARDTEXT_INHAND']:
                assert text_tag(first, cid, name, locale) == text_tag('9786', cid, name, locale)
    assert ints('6284', 'FP1_024') == dict(
        HEALTH=3, ATK=1, COST=2, CARD_SET=12, TAUNT=1, CARDTYPE=4, RARITY=1,
        DEATHRATTLE=1, COLLECTIBLE=1
    )
    assert ints('7234', 'GVG_076') == dict(
        HEALTH=1, ATK=1, COST=2, CARD_SET=13, CARDRACE=17, CARDTYPE=4, RARITY=1,
        DEATHRATTLE=1, COLLECTIBLE=1
    )
    assert text_tag('6284', 'FP1_024', 'CARDNAME', 'zhCN') == '蹒跚的食尸鬼'
    assert text_tag('7234', 'GVG_076', 'CARDNAME', 'zhCN') == '自爆绵羊'
    assert text_tag('9786', 'FP1_024', 'CARDTEXT_INHAND', 'enUS') == (
        'Taunt. Deathrattle: Deal 1 damage to all minions.'
    )
    assert text_tag('9786', 'GVG_076', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: Deal 2 damage to all minions.'
    )

    cards = json.loads((root / 'content/cards/tgt-9786-summon-v2.json').read_text(encoding='utf-8'))
    cards += [
        dict(id='FP1_024', revision='6284-r1', name=text_tag('6284', 'FP1_024', 'CARDNAME', 'zhCN'),
             **{'class': 'Neutral'}, kind='Minion', cost=2, attack=1, health=3, durability=0,
             collectible=True, rarity='Common', keywords=['Taunt'], effects=[],
             deathrattle=[{'op': 'DamageMinions', 'amount': 1, 'scope': 'All'}]),
        dict(id='GVG_076', revision='7234-r1', name=text_tag('7234', 'GVG_076', 'CARDNAME', 'zhCN'),
             **{'class': 'Neutral'}, kind='Minion', cost=2, attack=1, health=1, durability=0,
             collectible=True, rarity='Common', keywords=[], effects=[],
             deathrattle=[{'op': 'DamageMinions', 'amount': 2, 'scope': 'All'}]),
    ]
    manifest = json.loads((root / 'content/releases/tgt-9786-summon-v2.json').read_text(encoding='utf-8'))
    release = 'tgt-9786-deathrattle-aoe-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v10',
        status='partial-support-experimental-freeze',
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
    print(('Checked' if check else 'Generated') + ' pinned TGT deathrattle sweep coverage (98 definitions).')
