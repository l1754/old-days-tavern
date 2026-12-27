"""Verified deathrattle summons: Harvest Golem, Haunted Creeper, Sludge Belcher."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET
from build_tgt_content import SOURCE_SHA as TGT_SHA
from build_naxx_content import SOURCE_SHA as NAXX_SHA


def generate_tgt_summon(root, check):
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()
    tight = lambda text: re.sub(r'\s+', '', re.sub(r'<[^>]+>', '', text))
    eras = {}
    for build, sha in [('6284', NAXX_SHA), ('9786', TGT_SHA)]:
        data = (root/f'content/sources/{build}.CardDefs.xml').read_bytes()
        assert hashlib.sha256(data).hexdigest() == sha
        eras[build] = {e.get('CardID'): e for e in ET.fromstring(data)}

    def ints(build, cid):
        return {
            t.get('name'): int(t.get('value'))
            for t in eras[build][cid].findall('Tag')
            if t.get('type') == 'Int'
        }

    # Naxx-era cards are stable across both pinned archives; Harvest Golem only
    # gained its mech race tag in the GvG-era archive, which this slice ignores.
    for cid in ['FP1_002', 'FP1_002t', 'FP1_012', 'FP1_012t']:
        assert ints('6284', cid) == ints('9786', cid), cid
    harvest_6284 = ints('6284', 'EX1_556')
    harvest_9786 = ints('9786', 'EX1_556')
    skele_6284 = ints('6284', 'skele21')
    skele_9786 = ints('9786', 'skele21')
    assert {k: v for k, v in harvest_9786.items() if k != 'CARDRACE'} == harvest_6284
    assert {k: v for k, v in skele_9786.items() if k != 'CARDRACE'} == skele_6284
    assert harvest_9786['CARDRACE'] == 17 and 'CARDRACE' not in harvest_6284
    assert skele_9786['CARDRACE'] == 17 and 'CARDRACE' not in skele_6284
    assert harvest_6284 == dict(HEALTH=3, ATK=2, COST=3, CARD_SET=3, FACTION=3,
                                CARDTYPE=4, RARITY=1, DEATHRATTLE=1,
                                AttackVisualType=6, COLLECTIBLE=1)
    assert skele_6284 == dict(HEALTH=1, ATK=2, COST=1, CARD_SET=3, FACTION=3,
                              CARDTYPE=4, RARITY=1, AttackVisualType=6)
    assert ints('6284', 'FP1_002') == dict(HEALTH=2, ATK=1, COST=2, CARD_SET=12,
                                           CARDRACE=20, CARDTYPE=4, RARITY=1,
                                           DEATHRATTLE=1, COLLECTIBLE=1)
    assert ints('6284', 'FP1_002t') == dict(HEALTH=1, ATK=1, COST=1, CARD_SET=12, CARDTYPE=4)
    assert ints('6284', 'FP1_012') == dict(HEALTH=5, ATK=3, COST=5, CARD_SET=12,
                                           TAUNT=1, CARDTYPE=4, RARITY=3,
                                           DEATHRATTLE=1, COLLECTIBLE=1)
    assert ints('6284', 'FP1_012t') == dict(HEALTH=2, ATK=1, COST=1, CARD_SET=12,
                                            TAUNT=1, CARDTYPE=4)
    # Names and texts must not change between the two pinned archives.
    for cid in ['FP1_002', 'FP1_002t', 'FP1_012', 'FP1_012t']:
        for locale in ['enUS', 'zhCN']:
            def tag(build, name):
                found = next(
                    (t for t in eras[build][cid].findall('Tag') if t.get('name') == name),
                    None,
                )
                return None if found is None else clean(found.findtext(locale) or '')
            assert tag('6284', 'CARDNAME') == tag('9786', 'CARDNAME')
            # Only whitespace/newline placement differs between the two pinned
            # archives for Sludge Belcher's Chinese text; compare canonically.
            def text_tag(build, name):
                found = next(
                    (t for t in eras[build][cid].findall('Tag') if t.get('name') == name),
                    None,
                )
                return None if found is None else tight(found.findtext(locale) or '')
            assert text_tag('6284', 'CARDTEXT_INHAND') == text_tag('9786', 'CARDTEXT_INHAND')
    for cid in ['EX1_556', 'skele21']:
        for locale in ['enUS', 'zhCN']:
            raw = next(c for c in json.loads((root/f'content/sources/4944.{locale}.cards.json').read_text(encoding='utf-8')) if c['id'] == cid)
            name = next(t for t in eras['9786'][cid].findall('Tag') if t.get('name') == 'CARDNAME').findtext(locale)
            assert raw['name'] == name, (cid, locale)
    assert clean(next(t for t in eras['9786']['EX1_556'].findall('Tag') if t.get('name') == 'CARDTEXT_INHAND').findtext('enUS')) == 'Deathrattle: Summon a 2/1 Damaged Golem.'
    assert clean(next(t for t in eras['9786']['FP1_002'].findall('Tag') if t.get('name') == 'CARDTEXT_INHAND').findtext('enUS')) == 'Deathrattle: Summon two 1/1 Spectral Spiders.'
    assert clean(next(t for t in eras['9786']['FP1_012'].findall('Tag') if t.get('name') == 'CARDTEXT_INHAND').findtext('enUS')) == 'Taunt. Deathrattle: Summon a 1/2 Slime with Taunt.'

    classic = json.loads((root/'content/cards/classic-4944-summon-v1.json').read_text(encoding='utf-8'))
    harvest = next(c for c in classic if c['id'] == 'EX1_556')
    skele = next(c for c in classic if c['id'] == 'skele21')
    assert harvest['deathrattle'] == [{'op': 'SummonToken', 'card': 'skele21', 'count': 1}]
    assert skele['collectible'] is False and skele['kind'] == 'Minion'
    assert (skele['cost'], skele['attack'], skele['health']) == (1, 2, 1)

    tokens = {}
    for cid, spec in {
        'FP1_002t': dict(cost=1, attack=1, health=1, keywords=[], revision='6284-r1'),
        'FP1_012t': dict(cost=1, attack=1, health=2, keywords=['Taunt'], revision='6284-r1'),
    }.items():
        name = next(t for t in eras['9786'][cid].findall('Tag') if t.get('name') == 'CARDNAME').findtext('zhCN')
        tokens[cid] = dict(
            id=cid, revision=spec['revision'], name=name, **{'class': 'Neutral'},
            kind='Minion', cost=spec['cost'], attack=spec['attack'], health=spec['health'],
            durability=0, collectible=False, keywords=spec['keywords'], effects=[],
        )
    creeper_name = next(t for t in eras['9786']['FP1_002'].findall('Tag') if t.get('name') == 'CARDNAME').findtext('zhCN')
    belcher_name = next(t for t in eras['9786']['FP1_012'].findall('Tag') if t.get('name') == 'CARDNAME').findtext('zhCN')
    creeper = dict(id='FP1_002', revision='6284-r1', name=creeper_name, **{'class': 'Neutral'},
                   kind='Minion', cost=2, attack=1, health=2, durability=0, collectible=True,
                   keywords=[], effects=[],
                   deathrattle=[{'op': 'SummonToken', 'card': 'FP1_002t', 'count': 2}])
    belcher = dict(id='FP1_012', revision='6284-r1', name=belcher_name, **{'class': 'Neutral'},
                   kind='Minion', cost=5, attack=3, health=5, durability=0, collectible=True,
                   keywords=['Taunt'], effects=[],
                   deathrattle=[{'op': 'SummonToken', 'card': 'FP1_012t', 'count': 1}])
    cards = json.loads((root/'content/cards/tgt-9786-deathrattle-v1.json').read_text(encoding='utf-8'))
    cards += [harvest, skele, creeper, tokens['FP1_002t'], belcher, tokens['FP1_012t']]
    manifest = json.loads((root/'content/releases/tgt-9786-deathrattle-v1.json').read_text(encoding='utf-8'))
    release = 'tgt-9786-summon-v1'
    manifest.update(release_id=release, ruleset_id='tgt-slice-rules-v9', card_ids=[c['id'] for c in cards])
    for path, obj in [(root/f'content/cards/{release}.json', cards), (root/f'content/releases/{release}.json', manifest)]:
        text = json.dumps(obj, ensure_ascii=False, indent=2)+'\n'
        if check:
            assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
        else:
            path.write_text(text, encoding='utf-8')
    print(('Checked' if check else 'Generated')+' pinned TGT summon coverage (92 definitions).')
