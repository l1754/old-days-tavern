"""Guard structural rule-audit recognition with missing-feature counterexamples."""
import copy
import io
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest.mock import patch
import rule_audit as audit


class RuleAuditTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cards = json.loads((audit.ROOT / "content/cards/classic-4944-classes-v44.json").read_text(encoding="utf-8"))
        cls.by_id = {c["id"]: c for c in cls.cards}
        cls.texts = audit.json_texts("4944")

    def issues(self, id, card=None, by_id=None):
        return audit.audit_card(card or self.by_id[id], self.texts[id], by_id or self.by_id, "classic-4944-classes-v44")

    def test_all_seven_original_flags_have_actual_representation(self):
        for id in ["EX1_155", "EX1_165", "EX1_178", "EX1_158", "EX1_573", "DS1_178"]:
            with self.subTest(id=id):
                self.assertEqual(self.issues(id), [])

    def test_removing_choice_effects_restores_taunt_warning(self):
        for id in ["EX1_155", "EX1_178", "EX1_573"]:
            card = copy.deepcopy(self.by_id[id])
            for choice in card["choices"]:
                choice["effects"] = []
            self.assertTrue(any(i["field"] == "keywords.Taunt" for i in self.issues(id, card)), id)

    def test_unrelated_choice_effects_or_missing_taunt_do_not_pass(self):
        for id in ["EX1_155", "EX1_178", "EX1_573"]:
            card = copy.deepcopy(self.by_id[id])
            for choice in card["choices"]:
                choice["effects"] = [{"op": "Draw", "count": 1}]
            self.assertTrue(any(i["field"] == "keywords.Taunt" for i in self.issues(id, card)), id)
        no_token_taunt = copy.deepcopy(self.by_id)
        no_token_taunt["EX1_573t"]["keywords"] = []
        self.assertTrue(any(i["field"] == "keywords.Taunt" for i in self.issues("EX1_573", by_id=no_token_taunt)))
        no_self_taunt = copy.deepcopy(self.by_id["EX1_178"])
        for branch in no_self_taunt["choices"]:
            for effect in branch["effects"]:
                effect["taunt"] = False
        self.assertTrue(any(i["field"] == "keywords.Taunt" for i in self.issues("EX1_178", no_self_taunt)))

    def test_forms_must_exist_and_actually_carry_keywords(self):
        missing = dict(self.by_id)
        for id in ("EX1_165t1", "EX1_165t2"):
            missing.pop(id)
        flags = self.issues("EX1_165", by_id=missing)
        self.assertEqual({i["field"] for i in flags}, {"keywords.Taunt", "keywords.Charge"})
        stripped = copy.deepcopy(self.by_id)
        stripped["EX1_165t1"]["keywords"] = []
        stripped["EX1_165t2"]["keywords"] = []
        self.assertEqual({i["field"] for i in self.issues("EX1_165", by_id=stripped)}, {"keywords.Taunt", "keywords.Charge"})

    def test_granted_deathrattle_requires_its_specific_effect(self):
        card = copy.deepcopy(self.by_id["EX1_158"])
        card["effects"] = [{"op": "Draw", "count": 1}]
        self.assertTrue(any(i["field"] == "deathrattle" for i in self.issues("EX1_158", card)))

    def test_beast_charge_requires_nonzero_aura(self):
        card = copy.deepcopy(self.by_id["DS1_178"])
        card["friendly_beast_charge_aura"] = False
        self.assertTrue(any(i["field"] == "keywords.Charge" for i in self.issues("DS1_178", card)))

    def test_default_output_and_failure_exit_are_retained(self):
        original = audit.ROOT
        fixtures = audit.ROOT / ".tools/warlock-next/content/rule-audit-tests"
        fixtures.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="rule-audit-", dir=fixtures) as directory:
            root = Path(directory)
            (root/"docs").mkdir()
            for relative in ["content/cards/classic-4944-classes-v44.json", "content/sources/4944.zhCN.cards.json"]:
                target = root/relative
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(original/relative, target)
            with patch.object(audit, "ROOT", root), patch.object(audit, "LATEST", [("classic-4944", "classic-4944-classes-v44", "json")]), patch.object(sys, "argv", ["rule_audit.py"]), redirect_stdout(io.StringIO()):
                self.assertEqual(audit.main(), 0)
                self.assertTrue((root/"docs/RULE_AUDIT.md").exists())
                changed = copy.deepcopy(self.cards)
                next(c for c in changed if c["id"] == "DS1_178")["friendly_beast_charge_aura"] = False
                (root/"content/cards/classic-4944-classes-v44.json").write_text(json.dumps(changed), encoding="utf-8")
                self.assertEqual(audit.main(), 1)
                self.assertIn("DS1_178", (root/"docs/RULE_AUDIT.md").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
