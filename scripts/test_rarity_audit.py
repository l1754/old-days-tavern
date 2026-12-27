"""Small isolated archives exercise strict audit failures and frozen exceptions."""
from pathlib import Path
import json
import shutil
import tempfile
import unittest
from audit_rarity import audit, mapping


class RarityAuditTests(unittest.TestCase):
    def setUp(self):
        project = Path(__file__).resolve().parents[1]
        temporary_root = project/'.tools/rarity-audit-tests'
        temporary_root.mkdir(parents=True, exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(prefix='case-', dir=temporary_root)
        self.root = Path(self.temporary.name).resolve()
        assert self.root.is_relative_to(temporary_root.resolve())
        self.addCleanup(self.temporary.cleanup)
        for name in ['rarity-enum-reference.json', 'hearthstone-enums-20161221.py',
                     'python-hearthstone-LICENSE.md']:
            target = self.root/'content/sources'/name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(project/'content/sources'/name, target)
        for locale in ['enUS', 'zhCN']:
            self.write(f'content/sources/4944.{locale}.cards.json',
                       [{'id': 'NEW1_011', 'rarity': 'COMMON'}])
        for build in ['6284', '7234', '8416', '9786']:
            (self.root/f'content/sources/{build}.CardDefs.xml').write_text(
                '<CardDefs><Entity CardID="NEW1_011"><Tag name="RARITY" value="1" /></Entity></CardDefs>',
                encoding='utf-8')
        for release, patch, rarity, revision in [
            ('classic-4944-class-minion-v1', '1.0.0.4944', 'Free', '4944-r1'),
            ('tgt-9786-class-minion-v1', '3.0.0.9786', 'Free', '4944-r1'),
            ('tgt-9786-class-minion-v2', '3.0.0.9786', 'Common', '4944-r2'),
        ]:
            self.write(f'content/releases/{release}.json',
                       {'release_id': release, 'historical_patch': patch})
            self.write(f'content/cards/{release}.json',
                       [{'id': 'NEW1_011', 'revision': revision, 'rarity': rarity}])

    def write(self, name, value):
        target = self.root/name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(json.dumps(value), encoding='utf-8')

    def test_target_archives_and_frozen_exceptions_are_both_explicit(self):
        result = audit(self.root)
        self.assertEqual(result['compared'], 3)
        self.assertEqual(len(result['known_frozen_errors']), 2)
        self.assertEqual(mapping(self.root)[1], 'Common')
        self.assertEqual(mapping(self.root)[2], 'Free')

    def test_new_mistake_cannot_use_the_frozen_exception(self):
        self.write('content/cards/tgt-9786-class-minion-v2.json',
                   [{'id': 'NEW1_011', 'revision': '4944-r2', 'rarity': 'Free'}])
        with self.assertRaisesRegex(ValueError, 'unexpected='):
            audit(self.root)

    def test_rewriting_the_old_definition_is_rejected(self):
        self.write('content/cards/tgt-9786-class-minion-v1.json',
                   [{'id': 'NEW1_011', 'revision': '4944-r1', 'rarity': 'Common'}])
        with self.assertRaisesRegex(ValueError, 'rewritten frozen errors='):
            audit(self.root)

    def test_missing_target_xml_rarity_is_not_silently_assumed(self):
        (self.root/'content/sources/9786.CardDefs.xml').write_text(
            '<CardDefs><Entity CardID="NEW1_011" /></CardDefs>', encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'No target-era rarity evidence'):
            audit(self.root)

    def test_tampered_reference_is_not_executed_or_accepted(self):
        path = self.root/'content/sources/hearthstone-enums-20161221.py'
        path.write_text('raise RuntimeError("must not execute")', encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'reference checksum mismatch'):
            audit(self.root)

    def test_unspecified_rarity_remains_unspecified(self):
        self.write('content/cards/tgt-9786-class-minion-v2.json',
                   [{'id': 'NEW1_011', 'revision': '4944-r2'}])
        result = audit(self.root)
        self.assertEqual(result['unspecified'], 1)
        self.assertEqual(result['compared'], 2)


if __name__ == '__main__':
    unittest.main()
