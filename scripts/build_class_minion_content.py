"""Pinned first class minion: Kor'kron Elite, reusing Charge semantics."""
import hashlib
import json
import xml.etree.ElementTree as ET

from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_gvg_content import SOURCE_SHA as GVG_SHA
from build_brm_content import SOURCE_SHA as BRM_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_class_minion(root, check):
    expected = dict(HEALTH=3, ATK=4, COST=4, CARD_SET=2, CHARGE=1,
                    CLASS=10, CARDTYPE=4, RARITY=1, COLLECTIBLE=1)
    for build, sha in [('6284', NAXX_SHA), ('7234', GVG_SHA),
                       ('8416', BRM_SHA), ('9786', TGT_SHA)]:
        data = (root/f'content/sources/{build}.CardDefs.xml').read_bytes()
        assert hashlib.sha256(data).hexdigest() == sha
        card = next(e for e in ET.fromstring(data) if e.get('CardID') == 'NEW1_011')
        ints = {t.get('name'): int(t.get('value')) for t in card.findall('Tag')
                if t.get('type') == 'Int'}
        assert ints == expected, build
        tags = {t.get('name'): t for t in card.findall('Tag')}
        assert tags['CARDNAME'].findtext('enUS') == "Kor'kron Elite"
        assert tags['CARDNAME'].findtext('zhCN') == '库卡隆精英卫士'
        assert tags['CARDTEXT_INHAND'].findtext('enUS') == '<b>Charge</b>'
        assert tags['CARDTEXT_INHAND'].findtext('zhCN') == '<b>冲锋</b>'
    for locale in ['enUS', 'zhCN']:
        cards = json.loads((root/f'content/sources/4944.{locale}.cards.json').read_text(encoding='utf-8'))
        card = next(c for c in cards if c['id'] == 'NEW1_011')
        assert (card['cost'], card['attack'], card['health']) == (4, 4, 3)
        assert card['playerClass'] == 'WARRIOR' and card['mechanics'] == ['CHARGE']
        assert card['collectible'] and card['type'] == 'MINION'
        # Both sources agree: RARITY=1 means Common. The v1 snapshots below
        # intentionally preserve the published 0.39 Free metadata bug for
        # replay compatibility. Corrected v2 snapshots are generated separately.
        assert card['rarity'] == 'COMMON'

    # Frozen compatibility definition, not the current interpretation of XML.
    definition = dict(id='NEW1_011', revision='4944-r1', name='库卡隆精英卫士',
                      **{'class': 'Warrior'}, kind='Minion', cost=4, attack=4,
                      health=3, durability=0, collectible=True, rarity='Free',
                      keywords=['Charge'], effects=[])
    for base, release in [
        ('classic-4944-control-v1', 'classic-4944-class-minion-v1'),
        ('tgt-9786-resurrect-v1', 'tgt-9786-class-minion-v1'),
    ]:
        cards = json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'))
        assert all(c['id'] != definition['id'] for c in cards)
        cards.append(definition)
        manifest = json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'))
        manifest.update(release_id=release, card_ids=[c['id'] for c in cards])
        evidence = 'https://raw.githubusercontent.com/HearthSim/hsdata/6d8dc7d3234b86cacf9cb13ec2b61b51d967756c/CardDefs.xml'
        if evidence not in manifest['sources']:
            manifest['sources'].append(evidence)
        for directory, value in [('cards', cards), ('releases', manifest)]:
            path = root/f'content/{directory}/{release}.json'
            text = json.dumps(value, ensure_ascii=False, indent=2)+'\n'
            if check:
                assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
            else:
                path.write_text(text, encoding='utf-8')
        print(('Checked' if check else 'Generated')+f' pinned class-minion coverage {release} ({len(cards)} definitions).')
