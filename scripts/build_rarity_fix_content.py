"""Correct the 0.39 enum interpretation in new immutable content snapshots."""
import json
from audit_rarity import mapping


def generate_rarity_fix(root, check):
    rarities = mapping(root)
    assert rarities[1] == 'Common' and rarities[2] == 'Free'
    for prefix in ['classic-4944', 'tgt-9786']:
        base = f'{prefix}-class-minion-v1'
        release = f'{prefix}-class-minion-v2'
        cards = json.loads((root/f'content/cards/{base}.json').read_text(encoding='utf-8'))
        card = next(card for card in cards if card['id'] == 'NEW1_011')
        assert card['rarity'] == 'Free' and card['revision'] == '4944-r1'
        card.update(rarity=rarities[1], revision='4944-r2')
        manifest = json.loads((root/f'content/releases/{base}.json').read_text(encoding='utf-8'))
        manifest['release_id'] = release
        manifest['sources'].append(json.loads(
            (root/'content/sources/rarity-enum-reference.json').read_text(encoding='utf-8')
        )['source_url'])
        for directory, value in [('cards', cards), ('releases', manifest)]:
            path = root/f'content/{directory}/{release}.json'
            text = json.dumps(value, ensure_ascii=False, indent=2)+'\n'
            if check:
                assert path.read_text(encoding='utf-8') == text, f'Drift: {path.name}'
            else:
                path.write_text(text, encoding='utf-8')
        print(('Checked' if check else 'Generated')+f' corrected rarity snapshot {release}.')
