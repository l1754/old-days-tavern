"""Positive and failure-path tests for the shared development entry. Never write project content."""
import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import card_batch as batch
import workflow_guard as guard
import build_classic_v47 as fixture


def registered(n):
    return batch.load_spec(f"classic-4944-classes-v{n}")


def declarative():
    # Exercise the new authoring path against an independently frozen expected result.
    spec = registered(47)
    del spec["legacy"]
    spec["release"] = "classic-4944-test-only"
    spec["changes"] = [dict(id=k, behavior=copy.deepcopy(fixture.BEHAVIORS[k]),
                            kind="reuse", tests=["fixture_match"]) for k in fixture.IDS]
    return spec


class BatchTests(unittest.TestCase):
    def test_cumulative_xml_uses_reviewed_removals_stats_and_text(self):
        spec = batch.load_spec("gvg-7234-classes-v1")
        result = batch.run(spec, "check")
        self.assertEqual((result["collectible"], result["pool"]), (535, 535))
        for field in ("corrections", "text_review", "removals"):
            with self.subTest(field=field):
                invalid = copy.deepcopy(spec)
                invalid[field].clear()
                with self.assertRaises((ValueError, AssertionError)):
                    batch.build(invalid)

    def test_preview_decks_are_legal_and_distinct(self):
        data = batch.read(batch.CONTENT / "decks/gvg-7234-preview.json")
        archive = batch.xml_archive("7234")
        def verify(candidate):
            return batch.check_deck_preview(candidate, "7234", archive)
        stats = verify(data)
        self.assertEqual(len(stats["classes"]), 9)
        self.assertGreaterEqual(min(stats["classes"].values()), 3)
        for problem in ("duplicates", "copy", "class", "cost", "short"):
            altered = copy.deepcopy(data)
            a, b = altered["decks"][:2]
            if problem == "duplicates":
                a["cards"] = list(reversed(b["cards"]))
            elif problem == "copy":
                a["cards"][:3] = [a["cards"][0]] * 3
            elif problem == "class":
                a["class"] = "Mage" if a["class"] != "Mage" else "Druid"
            elif problem == "cost":
                altered["cards"][a["cards"][0]]["cost"] += 1
            else:
                a["cards"].pop()
            with self.subTest(problem=problem), self.assertRaises(ValueError):
                verify(altered)

    def test_expansion_complete(self):
        spec = batch.load_spec("naxx-6284-classes-v2")
        out, count, pool = batch.build(spec)
        cards = batch.unique(json.loads(out["cards"]))
        self.assertEqual((len(cards), count, pool), (495, 413, 413))
        self.assertFalse(cards["CS2_013t"]["collectible"])
        self.assertEqual(cards["CS2_013t"]["name"], "法力过剩")
        meta = json.loads(out["releases"])
        self.assertEqual(meta["status"], "cumulative")
        self.assertIn("FP1_030", meta["battlecry_ids"])
        self.assertNotIn("FP1_031", meta["battlecry_ids"])
        self.assertEqual(batch.run(spec, "check")["classes"], 9)

    def test_expansion_snapshot_and_transition(self):
        spec = batch.load_spec("naxx-6284-classes-v1")
        out, count, pool = batch.build(spec)
        cards = batch.unique(json.loads(out["cards"]))
        self.assertEqual((len(cards), count, pool), (468,389,413))
        self.assertEqual(cards["EX1_538"]["cost"], 3)
        self.assertEqual(cards["FP1_010"]["rarity"], "Legendary")
        self.assertEqual(cards["FP1_002"]["race"], "Beast")
        self.assertFalse(cards["FP1_002t"]["collectible"])
        self.assertEqual(batch.run(spec,"check")["classes"],9)
        tampered = copy.deepcopy(spec)
        poison = next(row for row in tampered["changes"] if row["id"] == "FP1_010")
        poison["behavior"]["keywords"] = ["Taunt"]
        with self.assertRaisesRegex(ValueError, "XML keyword drift"):
            batch.build(tampered)
        for field, value in [("text_review",{}),("corrections",[]),("matrix",spec["matrix"][:-1]),
                             ("changes",spec["changes"][:1]),("ruleset","classic-slice-rules-v110")]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                batch.build(dict(spec,**{field:value}))

    def test_granted_deathrattle_needs_a_real_effect(self):
        from rule_audit import audit_card
        card = {"id":"fixture","name":"fixture","effects":[{"op":"AncestralSpirit"}]}
        self.assertFalse(audit_card(card,"亡语",{},"fixture"))
        self.assertTrue(audit_card(dict(card,effects=[]),"亡语",{},"fixture"))

    def test_six_files_and_rosters(self):
        for version, count, matches in [(45, 307, 1050), (46, 332, 1400), (47, 357, 1800)]:
            with self.subTest(version=version):
                result = batch.run(registered(version), "check")
                self.assertEqual((result["collectible"], result["planned_matrix"]), (count, matches))
                self.assertEqual(result["runtime_gates"], "NOT_RUN")

    def test_shared_declarative_path_and_exclusive_output(self):
        spec = declarative()
        expected, _, _ = batch.build(registered(47))
        data, _, _ = batch.build(spec)
        self.assertEqual(data["cards"], expected["cards"])
        self.assertEqual(json.loads(data["releases"]), dict(json.loads(expected["releases"]),
                                                              release_id=spec["release"]))
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "content"
            root.mkdir()
            for name in ("cards", "releases", "sources"):
                (root / name).mkdir()
            for name in ("SHA256.json", "4944.enUS.cards.json", "4944.zhCN.cards.json"):
                (root / "sources" / name).write_bytes((batch.CONTENT / "sources" / name).read_bytes())
            for key in data:
                old = Path(key, spec["parent"] + ".json")
                (root / old).write_bytes((batch.CONTENT / old).read_bytes())
            with patch.object(batch, "CONTENT", root), patch.object(batch.coverage, "ROOT", root.parent):
                batch.run(spec, "generate")
                batch.run(spec, "check")
                with self.assertRaises(ValueError):
                    batch.run(spec, "generate")
                target = root / "cards" / (spec["release"] + ".json")
                target.write_bytes(data["cards"] + b" ")
                with self.assertRaises(ValueError):
                    batch.run(spec, "check")
                self.assertEqual(target.read_bytes(), data["cards"] + b" ")

    def test_malformed_rejected(self):
        for key, bad in [
            ("matrix", []), ("checkpoints", []), ("parent", "../escape"), ("schema", 77),
            ("patch", "6284"), ("release", "../private"), ("sha256", {}), ("unknown", 1),
        ]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                batch.build(dict(registered(47), **{key: bad}))

    def test_change_contract(self):
        for change in ({"behavior": {}}, {"behavior": {"cost": 1}}, {"tests": []},
                       {"behavior": {"effects": [{"op": "Transform", "into": "unresolved"}]}},
                       {"behavior": {"unknown": True}}, {"behavior": {"effects": [{"op": "Unknown"}]}},
                       {"kind": "plain", "behavior": {}}, {"id": fixture.IDS[1]}):
            spec = declarative()
            spec["changes"][0].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                batch.build(spec)

    def test_parent_drift(self):
        spec = registered(47)
        spec["sha256"]["cards"] = "0"*64
        with self.assertRaises(ValueError):
            batch.build(spec)

    def test_roster_and_corrections(self):
        for change in ("missing", "duplicate", "changed_race", "unknown_extra"):
            spec = registered(47)
            if change == "missing":
                spec["matrix"].pop()
            elif change == "duplicate":
                spec["matrix"].append(spec["matrix"][0])
            elif change == "changed_race":
                spec["corrections"][0]["after"] = "Other"
            else:
                spec["matrix"][-1]["extras"][0] = "unknown"
            with self.subTest(change=change), self.assertRaises(ValueError):
                batch.build(spec)

    def test_coverage_error_and_nonzero_exit(self):
        with self.assertRaises(ValueError):
            batch.check_coverage({"error": "broken"}, "id", 1, 2)
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / "existing.md"
            output.write_bytes(b"keep")
            for flag in (["--json"], ["--output", str(output)]):
                run = subprocess.run([sys.executable, "-B", str(batch.ROOT / "scripts/coverage_matrix.py"),
                                      "--release", "classic-4944-nonexistent-diagnostic", *flag],
                                     capture_output=True, check=False)
                self.assertEqual(run.returncode, 1)
                if flag == ["--json"]:
                    self.assertIn("error", json.loads(run.stdout)[0])
                self.assertEqual(output.read_bytes(), b"keep")

    def test_archive_boundaries(self):
        reports = batch.diff()
        self.assertEqual([r["pool"] for r in reports], [383, 413, 535, 566, 698])
        self.assertEqual([len(r["cost_changes"]) for r in reports], [0, 1, 5, 0, 0])
        self.assertEqual(reports[2]["absent_review_required"], ["NEW1_006"])

    def test_explicit_audit_keeps_previous_release(self):
        rid = registered(45)["release"]
        with tempfile.TemporaryDirectory() as tmp:
            report = Path(tmp) / "rules.md"
            proc = subprocess.run([sys.executable, "-B", str(batch.ROOT / "scripts/rule_audit.py"),
                                   "--release", rid, "--output", str(report)], capture_output=True)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertIn(rid, report.read_text(encoding="utf-8"))
            self.assertNotIn(fixture.NEW, report.read_text(encoding="utf-8"))


class WorkflowTests(unittest.TestCase):
    def test_active_docs_and_status(self):
        baseline = batch.baseline.check(batch.ROOT)
        self.assertTrue(baseline["ok"], baseline["errors"])
        guard.check(batch.ROOT, baseline)
        old = (batch.ROOT / "docs/STATUS.md").read_text(encoding="utf-8")
        for value in (baseline["default_content"]["release"], baseline["published_release"]["version"]):
            with self.assertRaises(ValueError):
                guard.check_status(old.replace(value, "stale"), baseline)

    def test_old_instructions_and_missing_gates(self):
        name = "docs/DEVELOPMENT_WORKFLOW.md"
        text = (batch.ROOT / name).read_text(encoding="utf-8")
        for bad in (text + "\nmatrix-priest", text + "\nbuild_classic_v48.py",
                    text.replace("soak-batch", "soak"), text.replace(guard.VERIFY, "")):
            with self.assertRaises(ValueError):
                guard.check_guide(name, bad)

    def test_original_snapshots(self):
        root = batch.ROOT / "docs/archive/2026-12-12-workflow"
        pins = batch.read(root / "SHA256.json")
        self.assertEqual(len(pins), 10)
        for name, pin in pins.items():
            self.assertEqual(batch.digest((root / name).read_bytes()), pin, name)


if __name__ == "__main__":
    unittest.main()
