"""Content-only v46 regression checks; these do not replace Rust/engine gates."""
import copy
from contextlib import redirect_stdout
import io
import sys
import hashlib
import json
from pathlib import Path
import unittest
from unittest.mock import patch

import build_classic_v46 as v46
import card_audit
import check_classes_sources
import rule_audit


class ClassicV46Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.source = v46.archives()
        cls.old = v46.load(f"content/cards/{v46.OLD}.json")
        cls.cards, cls.release = v46.build()
        cls.by_id = {c["id"]: c for c in cls.cards}

    def rejected(self, cards, release=None):
        with self.assertRaises(ValueError):
            v46.validate_cards(cards, self.release if release is None else release, self.source, self.old)

    def changed(self, cid, field, value):
        cards = copy.deepcopy(self.cards)
        next(c for c in cards if c["id"] == cid)[field] = value
        return cards

    def test_snapshot_is_exact_reproducible_current_content(self):
        self.assertEqual(self.cards, v46.load(f"content/cards/{v46.NEW}.json"))
        self.assertEqual(self.release, v46.load(f"content/releases/{v46.NEW}.json"))
        self.assertEqual(len(self.cards), 405)
        self.assertEqual(len(self.by_id), 405)
        self.assertEqual(sum(c["collectible"] for c in self.cards), 332)
        self.assertEqual(sum(c["collectible"] and c["class"] == "Warlock" for c in self.cards), 25)
        self.assertEqual(self.release["card_ids"], [c["id"] for c in self.cards])
        self.assertEqual(self.release["ruleset_id"], "classic-slice-rules-v108")

    def test_four_frozen_inputs_and_exact_inherited_exceptions(self):
        for relative, digest in v46.FROZEN.items():
            self.assertEqual(hashlib.sha256((v46.ROOT / relative).read_bytes()).hexdigest(), digest)
        changed = []
        for before, after in zip(self.old, self.cards[:375]):
            if before != after:
                changed.append(before["id"])
                self.assertNotIn("race", before)
                self.assertEqual(after, dict(before, race="Demon"))
        self.assertEqual(changed, [c["id"] for c in self.old if c["id"] in v46.DEMON_CORRECTIONS])
        self.assertEqual(len(changed), 2)
        self.rejected(self.changed("EX1_598", "cost", 2))
        self.rejected(self.changed("EX1_614", "race", "Beast"))
        self.rejected(self.changed("CS1_042", "health", 3))

    def test_each_new_definition_matches_exact_bilingual_metadata(self):
        for cid in v46.IDS:
            with self.subTest(id=cid):
                raw, chinese = self.source["enUS"][cid], self.source["zhCN"][cid]
                card = self.by_id[cid]
                self.assertEqual(card["name"], chinese["name"])
                self.assertEqual(card["class"], raw["playerClass"].title())
                self.assertEqual(card["kind"], v46.KIND[raw["type"]])
                for key in ("cost", "attack", "health", "durability"):
                    self.assertEqual(card[key], raw.get(key, 0))
                for key in ("race", "rarity"):
                    self.assertEqual(key in card, key in raw)
                    if key in raw:
                        self.assertEqual(card[key], raw[key].title())
                self.assertEqual(card["collectible"], cid in v46.COLLECTIBLE_IDS)
                self.assertEqual(card.get("revision"), "4944-r1")

    def test_all_new_cost_kind_rarity_race_mutations_are_rejected(self):
        for cid in v46.IDS:
            for key, value in (("cost", self.by_id[cid]["cost"] + 1), ("kind", "Spell" if self.by_id[cid]["kind"] != "Spell" else "Minion"), ("rarity", "Legendary" if self.by_id[cid].get("rarity") != "Legendary" else "Common"), ("race", "Beast")):
                with self.subTest(id=cid, field=key):
                    self.rejected(self.changed(cid, key, value))

    def test_op_keyword_target_and_extra_field_counterexamples(self):
        changes = [
            ("CS2_057", "targeting", {"kind": "Character", "requirement": "Required"}),
            ("NEW1_003", "targeting", {"kind": "Minion", "requirement": "Required"}),
            ("EX1_303", "effects", [{"op": "DestroyAllMinions"}]),
            ("EX1_306", "effects", [{"op": "DiscardRandomHand", "count": 2}]),
            ("EX1_310", "keywords", []),
            ("CS2_065", "keywords", []),
            ("CS2_059", "end_of_turn", [{"op": "BuffRandomFriendlyMinion", "attack": 1, "health": 1}]),
            ("CS2_064", "effects", [{"op": "DamageAllCharacters", "amount": 1, "except_source": False}]),
            ("EX1_315", "friendly_minion_cost_discount", 1),
            ("EX1_315", "race", "Demon"),
            ("EX1_323", "effects", [{"op": "ReplaceHero", "hero": "HERO_07", "hero_power": "EX1_tk33", "weapon": "EX1_323w"}]),
            ("EX1_323h", "collectible", True),
            ("EX1_323h", "health", 30),
            ("EX1_323h", "effects", [{"op": "Draw", "count": 1}]),
            ("EX1_tk33", "rarity", "Common"),
            ("EX1_323w", "rarity", "Common"),
            ("EX1_317t", "effects", [{"op": "Draw", "count": 1}]),
        ]
        for cid, field, value in changes:
            with self.subTest(id=cid, field=field):
                self.rejected(self.changed(cid, field, value))
        self.rejected(self.cards[:-1])
        self.rejected(self.cards + [self.cards[-1]])
        release = copy.deepcopy(self.release)
        release["card_ids"] = list(reversed(release["card_ids"]))
        self.rejected(self.cards, release)

    def test_bane_pool_is_source_bound_in_exact_order(self):
        expected = ["EX1_306", "CS2_065", "EX1_319", "EX1_301", "CS2_059", "CS2_064"]
        self.assertEqual(v46.BANE_DEMONS, expected)
        self.assertEqual(self.by_id["EX1_320"]["effects"][0]["demons"], expected)
        for lang in ("enUS", "zhCN"):
            self.assertEqual(self.source[lang]["EX1_320"]["entourage"], expected)
        for pool in (list(reversed(expected)), expected[:-1], expected + ["EX1_310"], ["EX1_310"] + expected[1:], [expected[0]] * 6):
            cards = copy.deepcopy(self.cards)
            next(c for c in cards if c["id"] == "EX1_320")["effects"][0]["demons"] = pool
            self.rejected(cards)
            source = copy.deepcopy(self.source)
            source["enUS"]["EX1_320"]["entourage"] = pool
            with self.assertRaises(ValueError):
                v46.validate_sources(source)

    def test_source_requirements_mechanics_race_and_presence_disagreement_fail(self):
        for cid, key, value in (("NEW1_003", "playRequirements", {"REQ_MINION_TARGET": 0}), ("CS2_065", "mechanics", []), ("EX1_319", "race", "BEAST"), ("EX1_323w", "rarity", "COMMON")):
            source = copy.deepcopy(self.source)
            source["enUS"][cid][key] = value
            with self.subTest(id=cid, field=key), self.assertRaises(ValueError):
                v46.validate_sources(source)

    def test_unique_nonplayable_hero_and_five_derivatives(self):
        hero = self.by_id["EX1_323h"]
        self.assertEqual([c["id"] for c in self.cards if c["kind"] == "Hero"], ["EX1_323h"])
        self.assertFalse(hero["collectible"])
        self.assertEqual((hero["cost"], hero["attack"], hero["health"], hero["durability"]), (0, 0, 15, 0))
        self.assertEqual(hero["effects"], [])
        self.assertEqual(len(v46.TOKEN_IDS), 5)
        self.assertTrue(all(not self.by_id[cid]["collectible"] for cid in v46.TOKEN_IDS))
        self.assertNotIn("rarity", self.by_id["EX1_tk33"])
        self.assertNotIn("rarity", self.by_id["EX1_323w"])

    def test_rule_audit_exact_shapes_include_noncollectible_hero(self):
        texts = rule_audit.json_texts("4944")
        for cid in v46.IDS:
            self.assertEqual(rule_audit.audit_card(self.by_id[cid], texts.get(cid, ""), self.by_id, v46.NEW), [], cid)
        for cid, field, value in (("EX1_303", "effects", [{"op": "Draw", "count": 1}]), ("EX1_315", "friendly_minion_cost_discount", 0), ("EX1_323h", "kind", "Minion"), ("EX1_310", "keywords", []), ("EX1_598", "race", None)):
            card = dict(self.by_id[cid], **{field: value})
            self.assertTrue(rule_audit.audit_card(card, texts.get(cid, ""), self.by_id, v46.NEW), (cid, field))

    def test_legacy_source_and_archive_audit_explicit_v46_support_hero_and_demon(self):
        output = io.StringIO()
        with patch.object(sys, "argv", ["check_classes_sources.py", "--catalog", f"content/cards/{v46.NEW}.json"]), redirect_stdout(output):
            self.assertEqual(check_classes_sources.main(), 0)
        self.assertIn("checked 405 definitions in classic-4944-classes-v46.json", output.getvalue())
        self.assertEqual(check_classes_sources.KIND["HERO"], "Hero")
        archive = card_audit.load_4944()
        self.assertEqual(archive["EX1_323h"]["kind"], "Hero")
        self.assertEqual(archive["EX1_598"]["race"], "Demon")
        self.assertIsNone(archive["EX1_323w"]["rarity"])

    def test_standard_check_explicitly_validates_current_snapshot(self):
        text = (v46.ROOT / "scripts/build_content.py").read_text(encoding="utf-8")
        self.assertIn("from build_classic_v46 import generate as check_classic_v46", text)
        self.assertIn("check_classic_v46(check=True)", text)


if __name__ == "__main__":
    unittest.main()
