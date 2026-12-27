"""Content-only v47 regression checks; not Rust/engine acceptance."""
import copy
from contextlib import redirect_stdout
import io
import sys
import hashlib
import json
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

import build_classic_v47 as v47
import card_audit
import check_classes_sources
import coverage_matrix
import rule_audit


class ClassicV47SourceTests(unittest.TestCase):
    def test_explicit_v47_audits_all_432_definitions(self):
        output = io.StringIO()
        with patch.object(sys, "argv", ["check_classes_sources.py", "--catalog", "content/cards/"+v47.NEW+".json"]), redirect_stdout(output):
            self.assertEqual(check_classes_sources.main(), 0)
        self.assertIn("checked 432 definitions in classic-4944-classes-v47.json", output.getvalue())

    def test_exact_bilingual_source_selection_and_entity_tokens(self):
        source = v47.archives()
        self.assertEqual(len(v47.COLLECTIBLE_IDS), 25)
        self.assertEqual(len(set(v47.IDS)), 27)
        self.assertEqual(v47.TOKEN_IDS, ["hexfrog", "EX1_tk11"])
        self.assertEqual(source["enUS"]["hexfrog"]["race"], "BEAST")
        self.assertNotIn("race", source["enUS"]["EX1_tk11"])
        for lang in source:
            self.assertTrue(all(source[lang][cid]["type"] != "ENCHANTMENT" for cid in v47.IDS))

    def test_all_four_frozen_input_hashes(self):
        for relative, digest in v47.FROZEN.items():
            self.assertEqual(hashlib.sha256((v47.ROOT / relative).read_bytes()).hexdigest(), digest)

    def test_bilingual_numeric_rarity_race_requirements_and_overload_drift_fail(self):
        for cid, field, value in [("EX1_238", "overload", 2), ("EX1_251", "playRequirements", {}), ("EX1_tk11", "race", "BEAST"), ("CS2_050", "race", "BEAST"), ("CS2_042", "mechanics", []), ("EX1_567", "rarity", "RARE")]:
            source = copy.deepcopy(v47.archives())
            source["enUS"][cid][field] = value
            with self.subTest(id=cid, field=field), self.assertRaises(ValueError):
                v47.validate_sources(source)


class ClassicV47Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.source = v47.archives()
        cls.old = v47.load(f"content/cards/{v47.OLD}.json")
        cls.cards, cls.release = v47.build()
        cls.by_id = {c["id"]: c for c in cls.cards}

    def rejected(self, cards, release=None):
        with self.assertRaises(ValueError):
            v47.validate_cards(cards, self.release if release is None else release, self.source, self.old)

    def changed(self, cid, field, value):
        cards = copy.deepcopy(self.cards)
        next(c for c in cards if c["id"] == cid)[field] = value
        return cards

    def test_snapshot_exact_bytes_and_counts(self):
        for folder, value in (("cards", self.cards), ("releases", self.release)):
            self.assertEqual((v47.ROOT / f"content/{folder}/{v47.NEW}.json").read_bytes(), (json.dumps(value, ensure_ascii=False, indent=2)+"\n").encode("utf-8"))
        self.assertEqual(len(self.cards), 432)
        self.assertEqual(len(self.by_id), 432)
        self.assertEqual(sum(c["collectible"] for c in self.cards), 357)
        self.assertEqual(sum(c["collectible"] and c["class"] == "Shaman" for c in self.cards), 25)
        self.assertEqual(self.release["ruleset_id"], "classic-slice-rules-v109")
        self.assertEqual(self.release["rng_version"], "splitmix64-v1")

    def test_401_inherited_identical_and_four_totem_only_corrections(self):
        changed = []
        for before, after in zip(self.old, self.cards[:405]):
            if before != after:
                changed.append(before["id"])
                self.assertNotIn("race", before)
                self.assertEqual(after, dict(before, race="Totem"))
        self.assertEqual(changed, list(v47.TOTEM_CORRECTIONS))
        self.rejected(self.changed("CS1_042", "health", 3))
        self.rejected(self.changed("CS2_050", "race", "Beast"))

    def test_all_new_metadata_matches_bilingual_archive(self):
        for cid in v47.IDS:
            raw, chinese = self.source["enUS"][cid], self.source["zhCN"][cid]
            card = self.by_id[cid]
            self.assertEqual(card["name"], chinese["name"])
            self.assertEqual(card["class"], raw.get("playerClass", "NEUTRAL").title())
            self.assertEqual(card["kind"], v47.KIND[raw["type"]])
            for field in ("cost", "attack", "health", "durability"):
                self.assertEqual(card[field], raw.get(field, 0), (cid, field))
            for field in ("race", "rarity"):
                self.assertEqual(field in card, field in raw)
                if field in raw: self.assertEqual(card[field], raw[field].title())
            self.assertEqual(card["collectible"], cid in v47.COLLECTIBLE_IDS)
            self.assertEqual(card["revision"], "4944-r1")

    def test_every_new_metadata_and_unknown_field_mutation_rejected(self):
        for cid in v47.IDS:
            for field, value in [("cost", self.by_id[cid]["cost"]+1), ("rarity", "Legendary" if self.by_id[cid].get("rarity") != "Legendary" else "Common"), ("unknown_behavior", True)]:
                with self.subTest(id=cid, field=field): self.rejected(self.changed(cid, field, value))

    def test_missing_duplicate_and_manifest_identity_rejected(self):
        self.rejected(self.cards[:-1])
        self.rejected(self.cards+[self.cards[-1]])
        for field, value in [("card_ids", list(reversed(self.release["card_ids"]))), ("ruleset_id", "classic-slice-rules-v108"), ("release_id", v47.OLD)]:
            release = dict(self.release, **{field:value})
            self.rejected(self.cards, release)

    def test_every_behavior_field_and_unknown_op_mutation_rejected(self):
        for cid in v47.IDS:
            for field, value in v47.BEHAVIORS[cid].items():
                changed = [] if isinstance(value, list) else (0 if isinstance(value, int) else {})
                if changed == value: changed = ["unknown"]
                with self.subTest(id=cid, field=field): self.rejected(self.changed(cid, field, changed))
            self.rejected(self.changed(cid, "effects", [{"op":"UnknownShamanOp"}]))

    def test_tokens_are_noncollectible_and_reachable(self):
        refs = {effect.get(key) for c in self.cards for effect in c.get("effects", []) for key in ("card", "into")}
        self.assertTrue(set(v47.TOKEN_IDS) <= refs)
        self.assertTrue(all(not self.by_id[cid]["collectible"] for cid in v47.TOKEN_IDS))

    def test_coverage_exact_and_no_regression(self):
        pool = {c["id"] for c in coverage_matrix.load_4944()}
        old = {c["id"] for c in self.old if c["collectible"]}
        new = {c["id"] for c in self.cards if c["collectible"]}
        self.assertEqual(len(pool), 383)
        self.assertTrue(old <= new <= pool)
        self.assertEqual(new-old, set(v47.COLLECTIBLE_IDS))
        self.assertEqual(len(pool-new), 26)

    def test_rule_audit_exact_shapes_and_counterexamples(self):
        texts = rule_audit.json_texts("4944")
        for cid in v47.IDS + list(v47.TOTEM_CORRECTIONS):
            self.assertEqual(rule_audit.audit_card(self.by_id[cid], texts.get(cid,""), self.by_id, v47.NEW), [], cid)
        for cid in v47.IDS:
            bad = dict(self.by_id[cid], effects=[{"op":"UnknownShamanOp"}])
            self.assertTrue(rule_audit.audit_card(bad, texts.get(cid,""), self.by_id, v47.NEW), cid)

    def test_check_rejects_byte_only_drift_and_missing_outputs(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for folder, value in (("cards", self.cards), ("releases", self.release)):
                target = root / f"content/{folder}/{v47.NEW}.json"
                target.parent.mkdir(parents=True)
                target.write_bytes((json.dumps(value, ensure_ascii=False, indent=2)+"\n").encode("utf-8"))
            with patch.object(v47, "ROOT", root), patch.object(v47, "build", return_value=(self.cards,self.release)):
                v47.generate(check=True)
                target = root / f"content/cards/{v47.NEW}.json"
                target.write_bytes(target.read_bytes()+b" ")
                with self.assertRaises(ValueError): v47.generate(check=True)
                target.unlink()
                with self.assertRaises(ValueError): v47.generate(check=True)

    def test_manifest_unknown_fields_rng_and_source_drift_rejected(self):
        for field, value in [("rng_version", "unknown"), ("unknown", True), ("sources", [])]:
            self.rejected(self.cards, dict(self.release, **{field:value}))
        with self.assertRaises(ValueError): v47.new_definition("unknown_shaman", self.source)

    def test_generate_never_overwrites_existing_snapshot(self):
        with self.assertRaises(ValueError): v47.generate(check=False)
        v47.generate(check=True)


if __name__ == "__main__":
    unittest.main()
