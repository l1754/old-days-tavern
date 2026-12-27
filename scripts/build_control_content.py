"""Verified control-transfer deathrattle: Sylvanas Windrunner (EX1_016)."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_control(root, check):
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

    expected = dict(
        HEALTH=5, ATK=5, COST=6, ELITE=1, CARD_SET=3, CARDTYPE=4, RARITY=5,
        DEATHRATTLE=1, COLLECTIBLE=1
    )
    for build in ['6284', '9786']:
        assert ints(build, 'EX1_016') == expected, build
        assert text_tag(build, 'EX1_016', 'CARDNAME', 'enUS') == 'Sylvanas Windrunner'
        assert text_tag(build, 'EX1_016', 'CARDNAME', 'zhCN') == '希尔瓦娜斯·风行者'
        assert text_tag(build, 'EX1_016', 'CARDTEXT_INHAND', 'enUS') == (
            'Deathrattle: Take control of a random enemy minion.'
        )
    # The two archives word the Chinese deathrattle differently; both are kept
    # as era evidence instead of silently picking one wording.
    assert text_tag('6284', 'EX1_016', 'CARDTEXT_INHAND', 'zhCN') == (
        '亡语：控制一个随机敌方随从。'
    )
    assert text_tag('9786', 'EX1_016', 'CARDTEXT_INHAND', 'zhCN') == (
        '亡语：随机获得一个敌方随从的控制权。'
    )
    # Sylvanas is a classic card, so the 4944 JSON must agree with the archives.
    en = {c['id']: c for c in json.loads((root / 'content/sources/4944.enUS.cards.json').read_text(encoding='utf-8'))}
    zh = {c['id']: c for c in json.loads((root / 'content/sources/4944.zhCN.cards.json').read_text(encoding='utf-8'))}
    sylvanas = en['EX1_016']
    assert (sylvanas['cost'], sylvanas['attack'], sylvanas['health']) == (6, 5, 5)
    assert sylvanas['rarity'] == 'LEGENDARY'
    assert set(sylvanas['mechanics']) == {'DEATHRATTLE'}
    assert sylvanas.get('playerClass') is None
    assert zh['EX1_016']['name'] == '希尔瓦娜斯·风行者'
    assert zh['EX1_016']['text'] == '<b>亡语：</b>控制一个随机敌方随从。'

    cards = json.loads(
        (root / 'content/cards/tgt-9786-deathrattle-drawback-v1.json').read_text(encoding='utf-8')
    )
    cards += [
        dict(id='EX1_016', revision='4944-r1', name='希尔瓦娜斯·风行者',
             **{'class': 'Neutral'}, kind='Minion', cost=6, attack=5, health=5,
             durability=0, collectible=True, rarity='Legendary', keywords=[],
             effects=[], deathrattle=[{'op': 'TakeControl'}]),
    ]
    manifest = json.loads(
        (root / 'content/releases/tgt-9786-deathrattle-drawback-v1.json').read_text(encoding='utf-8')
    )
    release = 'tgt-9786-control-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v16',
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
        + ' pinned TGT control-transfer coverage (109 definitions).'
    )
