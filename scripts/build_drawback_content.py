"""Verified drawback deathrattles: Zombie Chow, Deathlord, Dancing Swords, Abomination."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_drawback(root, check):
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
        'FP1_001': dict(
            HEALTH=3, ATK=2, COST=1, CARD_SET=12, CARDTYPE=4, RARITY=1, DEATHRATTLE=1,
            COLLECTIBLE=1
        ),
        'FP1_009': dict(
            HEALTH=8, ATK=2, COST=3, CARD_SET=12, TAUNT=1, CARDTYPE=4, RARITY=3,
            DEATHRATTLE=1, COLLECTIBLE=1
        ),
        'FP1_029': dict(
            HEALTH=4, ATK=4, COST=3, CARD_SET=12, CARDTYPE=4, RARITY=1, DEATHRATTLE=1,
            COLLECTIBLE=1
        ),
        'EX1_097': dict(
            HEALTH=4, ATK=4, COST=5, CARD_SET=3, TAUNT=1, FACTION=3, CARDTYPE=4, RARITY=3,
            DEATHRATTLE=1, AttackVisualType=6, COLLECTIBLE=1
        ),
    }
    for cid, stats in expected.items():
        assert ints('6284', cid) == ints('9786', cid), cid
        assert ints('6284', cid) == stats, cid
        for locale in ['enUS', 'zhCN']:
            for name in ['CARDNAME', 'CARDTEXT_INHAND']:
                assert text_tag('6284', cid, name, locale) == text_tag(
                    '9786', cid, name, locale
                ), (cid, name, locale)
    assert text_tag('6284', 'FP1_001', 'CARDNAME', 'zhCN') == '肉用僵尸'
    assert text_tag('6284', 'FP1_009', 'CARDNAME', 'zhCN') == '死亡领主'
    assert text_tag('6284', 'FP1_029', 'CARDNAME', 'zhCN') == '舞动之剑'
    assert text_tag('9786', 'EX1_097', 'CARDNAME', 'zhCN') == '憎恶'
    assert text_tag('9786', 'FP1_001', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: Restore 5 Health to the enemy hero.'
    )
    assert text_tag('9786', 'FP1_009', 'CARDTEXT_INHAND', 'enUS') == (
        'Taunt. Deathrattle: Your opponent puts a minion from their deck into the battlefield.'
    )
    assert text_tag('9786', 'FP1_029', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: Your opponent draws a card.'
    )
    assert text_tag('9786', 'EX1_097', 'CARDTEXT_INHAND', 'enUS') == (
        'Taunt. Deathrattle: Deal 2 damage to ALL characters.'
    )
    # Abomination is a classic card, so the 4944 JSON must agree with the archive.
    en = {c['id']: c for c in json.loads((root / 'content/sources/4944.enUS.cards.json').read_text(encoding='utf-8'))}
    abomination = en['EX1_097']
    assert (abomination['cost'], abomination['attack'], abomination['health']) == (5, 4, 4)
    assert abomination['rarity'] == 'RARE'
    assert set(abomination['mechanics']) == {'DEATHRATTLE', 'TAUNT'}
    assert abomination.get('playerClass') is None

    cards = json.loads(
        (root / 'content/cards/tgt-9786-random-summon2-v1.json').read_text(encoding='utf-8')
    )
    cards += [
        dict(id='FP1_001', revision='6284-r1', name='肉用僵尸', **{'class': 'Neutral'},
             kind='Minion', cost=1, attack=2, health=3, durability=0, collectible=True,
             rarity='Common', keywords=[], effects=[],
             deathrattle=[{'op': 'Heal', 'amount': 5, 'target': 'OpposingHero'}]),
        dict(id='FP1_009', revision='6284-r1', name='死亡领主', **{'class': 'Neutral'},
             kind='Minion', cost=3, attack=2, health=8, durability=0, collectible=True,
             rarity='Rare', keywords=['Taunt'], effects=[],
             deathrattle=[{'op': 'OpponentSummonsFromDeck'}]),
        dict(id='FP1_029', revision='6284-r1', name='舞动之剑', **{'class': 'Neutral'},
             kind='Minion', cost=3, attack=4, health=4, durability=0, collectible=True,
             rarity='Common', keywords=[], effects=[],
             deathrattle=[{'op': 'OpponentDraws', 'count': 1}]),
        dict(id='EX1_097', revision='4944-r1', name='憎恶', **{'class': 'Neutral'},
             kind='Minion', cost=5, attack=4, health=4, durability=0, collectible=True,
             rarity='Rare', keywords=['Taunt'], effects=[],
             deathrattle=[
                 {'op': 'DamageMinions', 'amount': 2, 'scope': 'All'},
                 {'op': 'Damage', 'amount': 2, 'target': 'OpposingHero'},
                 {'op': 'Damage', 'amount': 2, 'target': 'ActingHero'},
             ]),
    ]
    manifest = json.loads(
        (root / 'content/releases/tgt-9786-random-summon2-v1.json').read_text(encoding='utf-8')
    )
    release = 'tgt-9786-deathrattle-drawback-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v15',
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
        + ' pinned TGT drawback deathrattle coverage (108 definitions).'
    )
