"""Verified end-of-turn revival trigger: Kel'Thuzad (FP1_013)."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_resurrect(root, check):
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

    # A minion trigger, not a deathrattle: TRIGGER_VISUAL and no DEATHRATTLE tag.
    expected = dict(
        TRIGGER_VISUAL=1, HEALTH=8, ATK=6, COST=8, ELITE=1, CARD_SET=12, CARDTYPE=4,
        RARITY=5, COLLECTIBLE=1
    )
    for build in ['6284', '9786']:
        assert ints(build, 'FP1_013') == expected, build
        assert text_tag(build, 'FP1_013', 'CARDNAME', 'enUS') == "Kel'Thuzad"
        assert text_tag(build, 'FP1_013', 'CARDNAME', 'zhCN') == '克尔苏加德'
        assert text_tag(build, 'FP1_013', 'CARDTEXT_INHAND', 'enUS') == (
            'At the end of each turn, summon all friendly minions that died this turn.'
        )
        assert text_tag(build, 'FP1_013', 'CARDTEXT_INHAND', 'zhCN') == (
            '在每个回合结束时，召唤所有在本回合中死亡的友方随从。'
        )
    for locale in ['enUS', 'zhCN']:
        for name in ['CARDNAME', 'CARDTEXT_INHAND']:
            assert text_tag('6284', 'FP1_013', name, locale) == text_tag(
                '9786', 'FP1_013', name, locale
            ), (name, locale)

    cards = json.loads(
        (root / 'content/cards/tgt-9786-deathrattle-pair-v1.json').read_text(encoding='utf-8')
    )
    cards += [
        dict(id='FP1_013', revision='6284-r1', name='克尔苏加德', **{'class': 'Neutral'},
             kind='Minion', cost=8, attack=6, health=8, durability=0, collectible=True,
             rarity='Legendary', keywords=[], effects=[],
             end_of_turn=[{'op': 'SummonMinionsDiedThisTurn'}]),
    ]
    manifest = json.loads(
        (root / 'content/releases/tgt-9786-deathrattle-pair-v1.json').read_text(encoding='utf-8')
    )
    release = 'tgt-9786-resurrect-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v18',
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
        + ' pinned TGT end-of-turn revival coverage (113 definitions).'
    )
