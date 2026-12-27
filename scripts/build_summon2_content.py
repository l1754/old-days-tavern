"""Verified deathrattle summons II: Cairne Bloodhoof and Nerubian Egg."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_summon2(root, check):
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

    # Nerubian Egg is stable across both pinned archives; Cairne only gained his
    # mech-era set tag in the TGT archive, which this slice does not read.
    for cid in ['FP1_007', 'FP1_007t']:
        assert ints('6284', cid) == ints('9786', cid), cid
    assert ints('6284', 'FP1_007') == dict(
        HEALTH=2, COST=2, CARD_SET=12, CARDTYPE=4, RARITY=3, DEATHRATTLE=1, COLLECTIBLE=1
    )
    assert ints('6284', 'FP1_007t') == dict(
        HEALTH=4, ATK=4, COST=3, CARD_SET=12, CARDTYPE=4, RARITY=3
    )
    assert ints('9786', 'EX1_110') == dict(
        HEALTH=5, ATK=4, COST=6, ELITE=1, CARD_SET=3, FACTION=2, CARDTYPE=4, RARITY=5,
        DEATHRATTLE=1, AttackVisualType=6, COLLECTIBLE=1
    )
    assert ints('9786', 'EX1_110t') == dict(
        HEALTH=5, ATK=4, COST=4, ELITE=1, CARD_SET=3, CARDTYPE=4, RARITY=5,
        ENCHANTMENT_BIRTH_VISUAL=1
    )
    for cid, zh_name in [('FP1_007', '蛛魔之卵'), ('FP1_007t', '蛛魔')]:
        for locale in ['enUS', 'zhCN']:
            for name in ['CARDNAME', 'CARDTEXT_INHAND']:
                assert text_tag('6284', cid, name, locale) == text_tag('9786', cid, name, locale)
        assert text_tag('6284', cid, 'CARDNAME', 'zhCN') == zh_name
    assert text_tag('9786', 'FP1_007', 'CARDTEXT_INHAND', 'enUS') == 'Deathrattle: Summon a 4/4 Nerubian.'
    assert text_tag('9786', 'EX1_110', 'CARDTEXT_INHAND', 'enUS') == 'Deathrattle: Summon a 4/5 Baine Bloodhoof.'

    # Cairne comes from the pinned 4944 JSON; the TGT archive must agree with it.
    en = {c['id']: c for c in json.loads((root / 'content/sources/4944.enUS.cards.json').read_text(encoding='utf-8'))}
    zh = {c['id']: c for c in json.loads((root / 'content/sources/4944.zhCN.cards.json').read_text(encoding='utf-8'))}
    cairne = en['EX1_110']
    assert (cairne['cost'], cairne['attack'], cairne['health'], cairne['rarity']) == (6, 4, 5, 'LEGENDARY')
    assert cairne['mechanics'] == ['DEATHRATTLE'] and cairne['type'] == 'MINION'
    token = en['EX1_110t']
    assert (token['cost'], token['attack'], token['health']) == (4, 4, 5)
    assert not token.get('collectible', False)
    assert zh['EX1_110']['name'] == text_tag('9786', 'EX1_110', 'CARDNAME', 'zhCN')
    assert zh['EX1_110t']['name'] == text_tag('9786', 'EX1_110t', 'CARDNAME', 'zhCN')

    cards = json.loads((root / 'content/cards/tgt-9786-summon-v1.json').read_text(encoding='utf-8'))
    cards += [
        dict(id='EX1_110', revision='4944-r1', name=zh['EX1_110']['name'], **{'class': 'Neutral'},
             kind='Minion', cost=6, attack=4, health=5, durability=0, collectible=True,
             rarity='Legendary', keywords=[], effects=[],
             deathrattle=[{'op': 'SummonToken', 'card': 'EX1_110t', 'count': 1}]),
        dict(id='EX1_110t', revision='4944-r1', name=zh['EX1_110t']['name'], **{'class': 'Neutral'},
             kind='Minion', cost=4, attack=4, health=5, durability=0, collectible=False,
             rarity='Legendary', keywords=[], effects=[]),
        dict(id='FP1_007', revision='6284-r1', name=text_tag('6284', 'FP1_007', 'CARDNAME', 'zhCN'),
             **{'class': 'Neutral'}, kind='Minion', cost=2, attack=0, health=2, durability=0,
             collectible=True, rarity='Rare', keywords=[], effects=[],
             deathrattle=[{'op': 'SummonToken', 'card': 'FP1_007t', 'count': 1}]),
        dict(id='FP1_007t', revision='6284-r1', name=text_tag('6284', 'FP1_007t', 'CARDNAME', 'zhCN'),
             **{'class': 'Neutral'}, kind='Minion', cost=3, attack=4, health=4, durability=0,
             collectible=False, rarity='Rare', keywords=[], effects=[]),
    ]
    manifest = json.loads((root / 'content/releases/tgt-9786-summon-v1.json').read_text(encoding='utf-8'))
    release = 'tgt-9786-summon-v2'
    manifest.update(release_id=release, card_ids=[c['id'] for c in cards])
    for path, obj in [
        (root / f'content/cards/{release}.json', cards),
        (root / f'content/releases/{release}.json', manifest),
    ]:
        text = json.dumps(obj, ensure_ascii=False, indent=2) + '\n'
        if check:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else:
            path.write_text(text, encoding='utf-8')
    print(('Checked' if check else 'Generated') + ' pinned TGT summon II coverage (96 definitions).')
