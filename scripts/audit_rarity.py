"""Audit explicit rarity against target archives; never execute reference code."""
from pathlib import Path
import ast
import hashlib
import json
import xml.etree.ElementTree as ET

ENUM_SHA = 'bf4635e89d633727a9b2ed1d289cd00e1161ae50d6d30d36dd11c424fa5b9374'
KNOWN_FROZEN_ERRORS = {
    ('classic-4944-class-minion-v1', 'NEW1_011', '4944-r1', 'Free', 'Common'),
    ('tgt-9786-class-minion-v1', 'NEW1_011', '4944-r1', 'Free', 'Common'),
}


def mapping(root):
    source = root/'content/sources'
    reference = json.loads((source/'rarity-enum-reference.json').read_text(encoding='utf-8'))
    data = (source/'hearthstone-enums-20161221.py').read_bytes()
    if reference['sha256'] != ENUM_SHA or hashlib.sha256(data).hexdigest() != ENUM_SHA:
        raise ValueError('Rarity enum reference checksum mismatch')
    license_data = (source/'python-hearthstone-LICENSE.md').read_bytes()
    if hashlib.sha256(license_data).hexdigest() != reference['license_sha256']:
        raise ValueError('Rarity reference license checksum mismatch')
    # Parse only constant assignments; imports, methods and other external code
    # are never imported or evaluated by the build or by the game.
    tree = ast.parse(data.decode('utf-8'))
    enum = next(node for node in tree.body if isinstance(node, ast.ClassDef) and node.name == 'Rarity')
    expected = dict(INVALID=0, COMMON=1, FREE=2, RARE=3, EPIC=4, LEGENDARY=5)
    values = {node.targets[0].id: node.value.value for node in enum.body
              if isinstance(node, ast.Assign) and len(node.targets) == 1
              and isinstance(node.targets[0], ast.Name) and isinstance(node.value, ast.Constant)
              and isinstance(node.value.value, int) and node.targets[0].id in expected}
    if values != expected or reference['rarity_enum'] != expected:
        raise ValueError('Unsupported rarity enum mapping')
    return {value: name.title() for name, value in values.items() if name != 'INVALID'}


def audit(root):
    rarities = mapping(root)
    source = root/'content/sources'
    en = {c['id']: c for c in json.loads((source/'4944.enUS.cards.json').read_text(encoding='utf-8'))}
    zh = {c['id']: c for c in json.loads((source/'4944.zhCN.cards.json').read_text(encoding='utf-8'))}
    xml = {build: {e.get('CardID'): e for e in ET.parse(source/f'{build}.CardDefs.xml').getroot()}
           for build in ['6284', '7234', '8416', '9786']}
    mismatches = set()
    compared = unspecified = 0
    for path in sorted((root/'content/releases').glob('*.json')):
        manifest = json.loads(path.read_text(encoding='utf-8'))
        build = manifest['historical_patch'].split('.')[-1]
        cards = json.loads((root/'content/cards'/path.name).read_text(encoding='utf-8'))
        for card in cards:
            actual = card.get('rarity')
            if actual is None:
                unspecified += 1
                continue  # Old None does not assert Common or any other rarity.
            if build == '4944':
                raw = en.get(card['id'], {}).get('rarity')
                if raw != zh.get(card['id'], {}).get('rarity'):
                    raise ValueError(f'Historical locale rarity mismatch: {card["id"]}')
                expected = raw.title() if raw else None
            else:
                entity = xml[build].get(card['id'])
                raw = next((int(tag.get('value')) for tag in entity.findall('Tag')
                            if tag.get('name') == 'RARITY'), None) if entity is not None else None
                expected = rarities.get(raw)
            if expected is None:
                raise ValueError(f'No target-era rarity evidence: {manifest["release_id"]} {card["id"]}')
            compared += 1
            if actual != expected:
                mismatches.add((manifest['release_id'], card['id'], card['revision'], actual, expected))
    if mismatches != KNOWN_FROZEN_ERRORS:
        unexpected = sorted(mismatches - KNOWN_FROZEN_ERRORS)
        removed = sorted(KNOWN_FROZEN_ERRORS - mismatches)
        raise ValueError(f'Rarity audit failed: unexpected={unexpected}; rewritten frozen errors={removed}')
    return {'compared': compared, 'unspecified': unspecified,
            'known_frozen_errors': [dict(release=r, card=c, revision=v, actual=a, expected=e)
                                    for r, c, v, a, e in sorted(mismatches)]}


if __name__ == '__main__':
    print(json.dumps(audit(Path(__file__).resolve().parents[1]), ensure_ascii=False, indent=2))
