"""Verified weapon deathrattle: Death's Bite (Warrior)."""
import hashlib
import json
import re
import xml.etree.ElementTree as ET

from build_brm_content import SOURCE_SHA as BRM_SHA
from build_gvg_content import SOURCE_SHA as GVG_SHA
from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_tgt_weapon_deathrattle(root, check):
    clean = lambda text: re.sub(r'\s+', ' ', re.sub(r'<[^>]+>', '', text)).strip()

    eras = {}
    for build, sha in [
        ('6284', NAXX_SHA),
        ('7234', GVG_SHA),
        ('8416', BRM_SHA),
        ('9786', TGT_SHA),
    ]:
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

    # The Naxx weapon is unchanged across every pinned archive that contains it.
    for build in ['7234', '8416', '9786']:
        assert ints('6284', 'FP1_021') == ints(build, 'FP1_021'), build
        for locale in ['enUS', 'zhCN']:
            for name in ['CARDNAME', 'CARDTEXT_INHAND']:
                assert text_tag('6284', 'FP1_021', name, locale) == text_tag(
                    build, 'FP1_021', name, locale
                ), (build, name, locale)
    assert ints('6284', 'FP1_021') == dict(
        ATK=4, COST=4, CARD_SET=12, DURABILITY=2, CLASS=10, CARDTYPE=7, RARITY=1,
        DEATHRATTLE=1, COLLECTIBLE=1
    )
    assert text_tag('6284', 'FP1_021', 'CARDNAME', 'zhCN') == '死亡之咬'
    assert text_tag('6284', 'FP1_021', 'CARDTEXT_INHAND', 'enUS') == (
        'Deathrattle: Deal 1 damage to all minions.'
    )
    assert text_tag('6284', 'FP1_021', 'CARDTEXT_INHAND', 'zhCN') == '亡语：对所有随从造成1点伤害。'

    cards = json.loads(
        (root / 'content/cards/tgt-9786-deathrattle-aoe-v1.json').read_text(encoding='utf-8')
    )
    cards += [
        dict(id='FP1_021', revision='6284-r1', name='死亡之咬', **{'class': 'Warrior'},
             kind='Weapon', cost=4, attack=4, health=0, durability=2, collectible=True,
             rarity='Common', keywords=[], effects=[],
             deathrattle=[{'op': 'DamageMinions', 'amount': 1, 'scope': 'All'}]),
    ]
    manifest = json.loads(
        (root / 'content/releases/tgt-9786-deathrattle-aoe-v1.json').read_text(encoding='utf-8')
    )
    release = 'tgt-9786-weapon-deathrattle-v1'
    manifest.update(
        release_id=release,
        ruleset_id='tgt-slice-rules-v11',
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
        + ' pinned TGT weapon deathrattle coverage (99 definitions).'
    )
