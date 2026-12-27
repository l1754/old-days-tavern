"""Pinned Arathi Weaponsmith and its non-collectible Battle Axe."""
import hashlib
import json
import xml.etree.ElementTree as ET
from audit_rarity import mapping
from build_naxx_content import SOURCE_SHA as NAXX_SHA
from build_gvg_content import SOURCE_SHA as GVG_SHA
from build_brm_content import SOURCE_SHA as BRM_SHA
from build_tgt_content import SOURCE_SHA as TGT_SHA


def generate_equip(root, check):
    expected = {
        'EX1_398': dict(HEALTH=3, ATK=3, COST=4, CARD_SET=3, CLASS=10, FACTION=3,
                        CARDTYPE=4, RARITY=1, BATTLECRY=1, AttackVisualType=1, COLLECTIBLE=1),
        'EX1_398t': dict(ATK=2, COST=1, CARD_SET=3, DURABILITY=2, CLASS=10, CARDTYPE=7),
    }
    for build, sha in [('6284', NAXX_SHA), ('7234', GVG_SHA), ('8416', BRM_SHA), ('9786', TGT_SHA)]:
        data = (root/f'content/sources/{build}.CardDefs.xml').read_bytes()
        assert hashlib.sha256(data).hexdigest() == sha
        cards = {e.get('CardID'): e for e in ET.fromstring(data)}
        for cid, values in expected.items():
            tags = {t.get('name'): t for t in cards[cid].findall('Tag')}
            assert {name: int(t.get('value')) for name, t in tags.items() if t.get('type') == 'Int'} == values
            assert tags['CARDNAME'].findtext('zhCN') == ('阿拉希武器匠' if cid == 'EX1_398' else '战斧')
        assert cards['EX1_398'].find("Tag[@name='CARDTEXT_INHAND']/enUS").text == '<b>Battlecry:</b> Equip a 2/2 weapon.'
    for locale in ['enUS', 'zhCN']:
        raw = {c['id']: c for c in json.loads((root/f'content/sources/4944.{locale}.cards.json').read_text(encoding='utf-8'))}
        body, axe = raw['EX1_398'], raw['EX1_398t']
        assert (body['cost'], body['attack'], body['health'], body['rarity']) == (4, 3, 3, 'COMMON')
        assert body['playerClass'] == 'WARRIOR' and body['mechanics'] == ['BATTLECRY']
        assert (axe['cost'], axe['attack'], axe['durability']) == (1, 2, 2)
        assert axe['type'] == 'WEAPON' and axe['playerClass'] == 'WARRIOR' and not axe.get('collectible')
    rarity = mapping(root)[1]
    for prefix, rules in [('classic-4944', 'classic-slice-rules-v19'), ('tgt-9786', 'tgt-slice-rules-v19')]:
        base = f'{prefix}-class-minion-v2';release = f'{prefix}-equip-v1'
        cards = json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'))
        cards.extend([
            dict(id='EX1_398', revision='4944-r1', name='阿拉希武器匠', **{'class':'Warrior'},
                 kind='Minion', cost=4, attack=3, health=3, durability=0, collectible=True,
                 rarity=rarity, keywords=[], effects=[dict(op='EquipWeapon', card='EX1_398t')]),
            dict(id='EX1_398t', revision='4944-r1', name='战斧', **{'class':'Warrior'},
                 kind='Weapon', cost=1, attack=2, health=0, durability=2, collectible=False,
                 keywords=[], effects=[]),
        ])
        manifest = json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'))
        manifest.update(release_id=release, ruleset_id=rules, card_ids=[c['id'] for c in cards])
        for directory, value in [('cards', cards), ('releases', manifest)]:
            path=root/f'content/{directory}/{release}.json';text=json.dumps(value,ensure_ascii=False,indent=2)+'\n'
            if check: assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
            else: path.write_text(text,encoding='utf-8')
        print(('Checked' if check else 'Generated')+f' pinned equip battlecry {release}.')
