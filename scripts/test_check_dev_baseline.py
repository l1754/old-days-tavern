"""Synthetic preflight tests. Fixtures are retained under .tools, never user temp.
Run: python scripts/test_check_dev_baseline.py
Only this test runner creates fixtures/evidence; the preflight itself never writes.
"""
from __future__ import annotations
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
import check_dev_baseline as baseline

ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / ".tools/shaman-next/preflight-fix/synthetic-tests"
SCRIPT = ROOT / "scripts/check_dev_baseline.py"
MANIFEST = "content/releases/classic-4944-classes-v8.json"
CARDS = "content/cards/classic-4944-classes-v8.json"
RELEASE = "artifacts/releases/3.7.2/release.json"
RUNS = []


def sha(data):
    return hashlib.sha256(data).hexdigest()


def snapshot(root):
    result = {}
    for path in root.rglob("*"):
        key = path.relative_to(root).as_posix()
        stat = path.lstat()
        if path.is_symlink():
            result[key] = ("link", os.readlink(path), stat.st_mtime_ns)
        elif path.is_file():
            result[key] = ("file", stat.st_size, stat.st_mtime_ns, sha(path.read_bytes()))
        else:
            result[key] = ("dir", stat.st_mtime_ns)
    return result


class BaselineTests(unittest.TestCase):
    def setUp(self):
        EVIDENCE.mkdir(parents=True, exist_ok=True)
        self.root = Path(tempfile.mkdtemp(prefix=self._testMethodName + "-", dir=EVIDENCE))
        self.fixture()

    def write(self, name, value):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(value if isinstance(value, bytes) else value.encode("utf-8"))

    def json(self, name, value):
        self.write(name, json.dumps(value, ensure_ascii=False))

    def load(self, name):
        return json.loads((self.root / name).read_text(encoding="utf-8"))

    def replace(self, name, old, new):
        path = self.root / name
        text = path.read_text(encoding="utf-8")
        self.assertIn(old, text)
        self.write(name, text.replace(old, new))

    def versions(self, version):
        self.json("apps/desktop/package.json", {"version": version})
        self.json("apps/desktop/package-lock.json", {"version": version, "packages": {"": {"version": version}}})
        self.json("apps/desktop/src-tauri/tauri.conf.json", {"version": version, "identifier": baseline.IDENTIFIER})
        self.write("apps/desktop/src-tauri/Cargo.toml", f'[package]\nname = "classic-desktop"\nversion = "{version}"\n\n[dependencies]\n')
        self.write("apps/desktop/src-tauri/Cargo.lock", f'[[package]]\nname = "classic-desktop"\nversion = "{version}"\n')

    def fixture(self):
        self.versions("3.7.2")
        self.write("crates/game-content/src/lib.rs", '''
pub fn classic_classes() -> Result<ContentCatalog, String> { classic_classes_v8() }
pub fn classic_classes_v8() -> Result<ContentCatalog, String> {
    load_json(include_str!("../../../content/releases/classic-4944-classes-v8.json"),
              include_str!("../../../content/cards/classic-4944-classes-v8.json"))
}
pub fn available_catalogs() -> Result<Vec<ContentCatalog>, String> { Ok(vec![classic_classes()?]) }
''')
        self.write("apps/desktop/src-tauri/src/deck_logic.rs", '''
pub(super) const SEEDED_RELEASE: &str = "classic-4944-classes-v8";
pub(super) fn requested_release(id: Option<&str>) -> &str { id.unwrap_or(SEEDED_RELEASE) }
''')
        self.write("apps/desktop/src/App.tsx", 'const [releaseId, setReleaseId] = useState("classic-4944-classes-v8");')
        self.write("crates/game-engine/src/lib.rs", '''
fn rules_profile(rules: &str) -> Option<(u8, &'static str)> {
    Some(match rules { "rules-test-v9" => (12, "engine-test-v9"), _ => return None })
}
''')
        self.json(MANIFEST, {"release_id": "classic-4944-classes-v8", "ruleset_id": "rules-test-v9",
                            "historical_patch": "1.0.0.4944", "card_ids": ["CARD_A"],
                            "sources": [f"https://api.hearthstonejson.com/v1/4944/{lang}/cards.json" for lang in ("enUS", "zhCN")]})
        self.json(CARDS, [{"id": "CARD_A", "name": "测试卡", "kind": "Minion", "class": "Neutral",
                          "cost": 1, "attack": 1, "health": 2, "durability": 0, "rarity": "Common", "collectible": True}])
        archive = [{"id": cid, "name": "测试卡", "type": "MINION", "set": "REWARD",
                    "cost": 1, "attack": 1, "health": 2, "rarity": "COMMON", "collectible": True}
                   for cid in ("CARD_A", "CARD_B")]
        pins = {}
        for lang in ("enUS", "zhCN"):
            name = f"4944.{lang}.cards.json"
            raw = json.dumps(archive, ensure_ascii=False).encode("utf-8")
            self.write("content/sources/" + name, raw)
            pins[name] = sha(raw)
        self.json("content/sources/SHA256.json", pins)
        payload = b"synthetic executable, never executed"
        self.write("artifacts/releases/3.7.2/client.exe", payload)
        summary = {"accepted": True, "published": False, "version": "3.7.2", "candidateSha256": sha(payload),
                   "privatePayload": "DO_NOT_FOLLOW", "primaryReview": {"path": "../../DO_NOT_FOLLOW"}}
        self.json(".tools/public/final-acceptance.json", summary)
        self.json(RELEASE, {"schema": 1, "version": "3.7.2", "published": True, "releasePassed": True,
                           "applicationIdentifier": baseline.IDENTIFIER, "contentRelease": "classic-4944-classes-v8",
                           "ruleset": "rules-test-v9", "engineRevision": "engine-test-v9", "abilityLevel": 12,
                           "content": {"definitions": 1, "collectible": 1, "classicTotal": 2, "missing": 1},
                           "files": [{"file": "client.exe", "bytes": len(payload), "sha256": sha(payload)}],
                           "validation": {"nativeFinalAcceptance": {"path": ".tools/public/final-acceptance.json",
                              "sha256": sha((self.root / ".tools/public/final-acceptance.json").read_bytes())}}})

    def cli(self, *extra, expected=0, contains=None):
        before = snapshot(self.root)
        command = [sys.executable, "-B", str(SCRIPT), "--root", str(self.root), "--json", *extra]
        process = subprocess.run(command, cwd=self.root, capture_output=True, text=True, encoding="utf-8", check=False)
        self.assertEqual(process.returncode, expected, process.stdout + process.stderr)
        self.assertEqual(process.stderr, "")
        report = json.loads(process.stdout)
        self.assertEqual(report["ok"], expected == 0)
        if contains:
            self.assertIn(contains, json.dumps(report["errors"], ensure_ascii=False))
        self.assertEqual(before, snapshot(self.root), "preflight changed fixture files/directories/mtimes")
        RUNS.append({"test": self._testMethodName, "command": command, "exit": process.returncode,
                     "errors": report["errors"], "warnings": report["warnings"],
                     "fixture_unchanged": True, "root": str(self.root)})
        return report

    def portable_fixture(self):
        record = self.load(RELEASE)
        record.pop("validation")
        record.pop("content")
        record["profile"] = "unsigned-portable-v1"
        record["rng"] = "splitmix64-v1"
        record["contentDigest"] = "sha256:" + "1" * 64
        record["sourceMetadata"] = {key: record.pop(key) for key in ("engineRevision", "abilityLevel")}
        record["freezeSha256"] = "2" * 64
        record["sourceFingerprint"] = "3" * 64
        stage = dict(record, published=False, releasePassed=False, acceptanceSha256=None)
        self.json("artifacts/releases/3.7.2/stage-release.json", stage)
        identity = ("schema", "profile", "version", "applicationIdentifier", "contentRelease", "ruleset",
                    "rng", "contentDigest", "freezeSha256", "sourceFingerprint")
        summary = {key: record[key] for key in identity}
        summary.update(passed=True, complete=True, verified=True,
                       stagedManifestSha256=sha((self.root / "artifacts/releases/3.7.2/stage-release.json").read_bytes()),
                       candidateFullfileSHA256={item["file"]: item["sha256"] for item in record["files"]},
                       checks={key: {"passed": True, "complete": True, "verified": True, "exitCode": 0,
                                     "evidence": [{"file": ".tools/private/DO_NOT_FOLLOW.json", "bytes": 1, "sha256": "4" * 64}]}
                               for key in ("releaseProfile", "nativeGui")})
        self.json("artifacts/releases/3.7.2/acceptance.json", summary)
        record["acceptanceSha256"] = sha((self.root / "artifacts/releases/3.7.2/acceptance.json").read_bytes())
        self.json(RELEASE, record)

    def rebind_portable_acceptance(self, summary):
        name = "artifacts/releases/3.7.2/acceptance.json"
        self.json(name, summary)
        record = self.load(RELEASE)
        record["acceptanceSha256"] = sha((self.root / name).read_bytes())
        self.json(RELEASE, record)

    def test_stage_and_final_only_canonical_directory_is_read(self):
        for folder in (".3.7.2-portable-stage", "3.7.2-stage_output", "03.7.2", "3.7.2-01", "3.7.2-rc..1"):
            self.write(f"artifacts/releases/{folder}/release.json", "{")
        report = self.cli("--verify-release")
        self.assertEqual(report["published_release"]["version"], "3.7.2")
        self.assertEqual([name for name in report["files_read"] if name.endswith("/release.json")], [RELEASE])

    def test_stage_does_not_mask_latest_final(self):
        self.json("artifacts/releases/.99.0.0-portable-stage/release.json", {"version": "99.0.0", "published": True})
        record = dict(self.load(RELEASE), version="3.8.0")
        self.json("artifacts/releases/3.8.0/release.json", record)
        self.versions("3.8.0-dev")
        report = self.cli()
        self.assertEqual(report["published_release"]["version"], "3.8.0")
        self.assertFalse(any("stage" in name for name in report["files_read"]))

    def test_canonical_release_directory_malformed_json_is_not_ignored(self):
        self.write("artifacts/releases/3.8.0/release.json", "{")
        self.cli(expected=1)

    def test_canonical_release_directory_invalid_record_types_are_not_ignored(self):
        for record in ([], None, {"version": "3.8.0", "published": "false"}, {"version": 38, "published": False}):
            with self.subTest(record=record):
                self.json("artifacts/releases/3.8.0/release.json", record)
                self.cli(expected=1)

    def test_canonical_unpublished_directory_version_mismatch_is_rejected(self):
        self.json("artifacts/releases/3.8.0/release.json", {"version": "3.7.2", "published": False})
        self.cli(expected=1, contains="directory/version mismatch")

    def test_semver_precedence_numeric_prerelease_and_build_metadata(self):
        for version in ("3.7.2-rc.2", "3.7.2-rc.10", "3.7.2+build.09"):
            self.json(f"artifacts/releases/{version}/release.json", dict(self.load(RELEASE), version=version))
        report = self.cli()
        self.assertIn(report["published_release"]["version"], ("3.7.2", "3.7.2+build.09"))
        self.assertIn("artifacts/releases/3.7.2+build.09/release.json", report["files_read"])
        self.assertGreater(baseline.version_key("3.7.2-rc.10"), baseline.version_key("3.7.2-rc.2"))
        self.assertEqual(baseline.version_key("3.7.2+build.09"), baseline.version_key("3.7.2"))

    def test_portable_profile_identity_and_unavailable_historical_counts(self):
        self.portable_fixture()
        report = self.cli()
        release = report["published_release"]
        self.assertEqual(release["engine_revision"], "engine-test-v9")
        self.assertEqual(release["ability_level"], 12)
        self.assertIsNone(release["content"])
        self.assertEqual(release["content_counts_status"], "unavailable")
        self.assertTrue(any("unavailable" in warning for warning in report["warnings"]))
        self.assertNotIn("artifacts/releases/3.7.2/acceptance.json", report["files_read"])

    def test_portable_profile_verify_real_schema_without_following_evidence(self):
        self.portable_fixture()
        self.write("artifacts/releases/.3.7.2-portable-stage/release.json", "{")
        report = self.cli("--verify-release")
        self.assertTrue(report["published_release"]["native_acceptance_verified"])
        self.assertTrue(report["published_release"]["hashes_verified"])
        self.assertFalse(any("DO_NOT_FOLLOW" in name for name in report["files_read"]))

    def test_portable_profile_source_ahead_is_separate_from_release(self):
        self.portable_fixture()
        record = self.load(RELEASE)
        record["sourceMetadata"].update(engineRevision="engine-historical", abilityLevel=11)
        self.json(RELEASE, record)
        report = self.cli()
        self.assertEqual(report["published_release"]["engine_revision"], "engine-historical")
        self.assertTrue(any("same app version" in warning for warning in report["warnings"]))

    def test_portable_missing_or_invalid_source_metadata_is_rejected(self):
        self.portable_fixture()
        original = self.load(RELEASE)
        for metadata in (None, {}, {"engineRevision": "engine-test-v9", "abilityLevel": True}):
            with self.subTest(metadata=metadata):
                self.json(RELEASE, dict(original, sourceMetadata=metadata))
                self.cli(expected=1, contains="sourceMetadata")

    def test_portable_conflicting_top_level_identity_is_rejected(self):
        self.portable_fixture()
        record = self.load(RELEASE)
        record["engineRevision"] = "wrong-engine"
        self.json(RELEASE, record)
        self.cli(expected=1, contains="conflicting")

    def test_portable_malformed_optional_counts_are_not_treated_as_unavailable(self):
        self.portable_fixture()
        record = self.load(RELEASE)
        record["content"] = {"definitions": 0, "collectible": 0, "classicTotal": 2, "missing": 2}
        self.json(RELEASE, record)
        self.cli(expected=1, contains="published content counts")

    def test_unknown_publication_profile_is_not_legacy(self):
        record = self.load(RELEASE)
        record["profile"] = "unsupported-future-profile"
        self.json(RELEASE, record)
        self.cli(expected=1, contains="unsupported published profile")

    def test_portable_acceptance_hash_and_missing_binding_fail(self):
        self.portable_fixture()
        record = self.load(RELEASE)
        for binding in (None, "bad", "0" * 64):
            with self.subTest(binding=binding):
                self.json(RELEASE, dict(record, acceptanceSha256=binding))
                self.cli("--verify-release", expected=1, contains="acceptance")

    def test_portable_tampered_acceptance_file_is_not_green(self):
        self.portable_fixture()
        self.write("artifacts/releases/3.7.2/acceptance.json", "{}")
        self.cli("--verify-release", expected=1, contains="acceptance SHA256 mismatch")

    def test_portable_acceptance_identity_bindings_rejected_even_with_new_hash(self):
        self.portable_fixture()
        original = self.load("artifacts/releases/3.7.2/acceptance.json")
        for field in ("version", "profile", "applicationIdentifier", "contentRelease", "ruleset", "rng",
                      "contentDigest", "freezeSha256", "sourceFingerprint"):
            with self.subTest(field=field):
                self.rebind_portable_acceptance(dict(original, **{field: "wrong"}))
                self.cli("--verify-release", expected=1, contains="identity binding")

    def test_portable_candidate_fullfile_bindings_rejected_even_with_new_hash(self):
        self.portable_fixture()
        original = self.load("artifacts/releases/3.7.2/acceptance.json")
        for binding in ({}, {"client.exe": "0" * 64}, {"wrong.exe": next(iter(original["candidateFullfileSHA256"].values()))}):
            with self.subTest(binding=binding):
                self.rebind_portable_acceptance(dict(original, candidateFullfileSHA256=binding))
                self.cli("--verify-release", expected=1, contains="candidate SHA256")
        record = self.load(RELEASE)
        record["files"][0]["file"] = "client.zip"
        self.json(RELEASE, record)
        self.cli(expected=1, contains="no executable candidate")

    def test_portable_acceptance_requires_flags_checks_and_native_zero(self):
        self.portable_fixture()
        original = self.load("artifacts/releases/3.7.2/acceptance.json")
        for field in ("passed", "complete", "verified"):
            self.rebind_portable_acceptance(dict(original, **{field: False}))
            self.cli("--verify-release", expected=1, contains="not accepted")
        for mutation in ("missing", "exit", "boolean_exit", "empty_evidence", "native_incomplete"):
            summary = json.loads(json.dumps(original))
            if mutation == "missing":
                del summary["checks"]["nativeGui"]
            elif mutation == "exit":
                summary["checks"]["nativeGui"]["exitCode"] = 1
            elif mutation == "boolean_exit":
                summary["checks"]["nativeGui"]["exitCode"] = False
            elif mutation == "empty_evidence":
                summary["checks"]["nativeGui"]["evidence"] = []
            else:
                summary["checks"]["nativeGui"]["complete"] = False
            self.rebind_portable_acceptance(summary)
            self.cli("--verify-release", expected=1, contains="acceptance check")

    def test_portable_stage_snapshot_hash_and_identity_are_bound(self):
        self.portable_fixture()
        name = "artifacts/releases/3.7.2/stage-release.json"
        original = self.load(name)
        stage = json.loads(json.dumps(original))
        stage["sourceMetadata"]["engineRevision"] = "wrong-engine"
        self.json(name, stage)
        self.cli("--verify-release", expected=1, contains="staged manifest SHA256")
        summary = self.load("artifacts/releases/3.7.2/acceptance.json")
        summary["stagedManifestSha256"] = sha((self.root / name).read_bytes())
        self.rebind_portable_acceptance(summary)
        self.cli("--verify-release", expected=1, contains="staged manifest identity")
        for field, value in (("published", 0), ("schema", True)):
            self.json(name, dict(original, **{field: value}))
            summary["stagedManifestSha256"] = sha((self.root / name).read_bytes())
            self.rebind_portable_acceptance(summary)
            self.cli("--verify-release", expected=1, contains="staged manifest identity")

    def test_portable_artifact_hash_guard_still_applies(self):
        self.portable_fixture()
        self.write("artifacts/releases/3.7.2/client.exe", b"changed")
        self.cli("--verify-release", expected=1, contains="bytes/SHA256 mismatch")

    def v46_fixture(self):
        import build_classic_v46 as v46
        for name in list(v46.FROZEN) + ["content/sources/SHA256.json", f"content/cards/{v46.NEW}.json", f"content/releases/{v46.NEW}.json"]:
            self.write(name, (ROOT / name).read_bytes())
        self.write("crates/game-content/src/lib.rs", '''
pub fn classic_classes() -> Result<ContentCatalog, String> { classic_classes_v46() }
pub fn classic_classes_v46() -> Result<ContentCatalog, String> {
 load_json(include_str!("../../../content/releases/classic-4944-classes-v46.json"),
 include_str!("../../../content/cards/classic-4944-classes-v46.json"))
}
pub fn available_catalogs() -> Result<Vec<ContentCatalog>, String> { Ok(vec![classic_classes()?]) }
''')
        self.write("apps/desktop/src-tauri/src/deck_logic.rs", '''
pub(super) const SEEDED_RELEASE: &str = "classic-4944-classes-v46";
pub(super) fn requested_release(id: Option<&str>) -> &str { id.unwrap_or(SEEDED_RELEASE) }
''')
        self.write("apps/desktop/src/App.tsx", 'const [releaseId, setReleaseId] = useState("classic-4944-classes-v46");')
        self.write("crates/game-engine/src/lib.rs", '''
fn rules_profile(rules: &str) -> Option<(u8, &'static str)> {
 Some(match rules { "classic-slice-rules-v108" => (117, "engine-slice-v108"), _ => return None })
}
''')

    def test_v46_source_bound_hero_and_count_are_accepted_read_only(self):
        self.v46_fixture()
        report = self.cli()
        self.assertEqual(report["default_content"]["definitions"], 405)
        self.assertEqual(report["default_content"]["collectible"], 332)
        self.assertEqual(report["default_content"]["collectible_by_class"]["Warlock"], 25)
        self.assertIn("content/cards/classic-4944-classes-v45.json", report["files_read"])

    def test_v46_wrong_hero_health_is_rejected(self):
        self.v46_fixture()
        name = "content/cards/classic-4944-classes-v46.json"
        cards = self.load(name)
        next(c for c in cards if c["id"] == "EX1_323h")["health"] = 30
        self.json(name, cards)
        self.cli(expected=1, contains="metadata drift")

    def test_v46_wrong_demon_race_and_bane_order_are_rejected(self):
        self.v46_fixture()
        name = "content/cards/classic-4944-classes-v46.json"
        original = self.load(name)
        for cid, field, value in [("EX1_319", "race", "Beast"), ("EX1_320", "effects", [{"op": "DamageAndSummonDemonIfKilled", "amount": 2, "demons": ["CS2_064", "CS2_059", "EX1_301", "EX1_319", "CS2_065", "EX1_306"]}])]:
            cards = json.loads(json.dumps(original))
            next(c for c in cards if c["id"] == cid)[field] = value
            self.json(name, cards)
            self.cli(expected=1, contains="shape drift")

    def test_v46_baseline_hash_is_checked_inside_requested_root(self):
        self.v46_fixture()
        self.write("content/cards/classic-4944-classes-v45.json", b"[]")
        self.cli(expected=1, contains="frozen input drift")

    def test_positive_default_is_read_only(self):
        report = self.cli()
        self.assertEqual(report["default_content"]["classic_total"], 2)
        self.assertFalse(report["published_release"]["hashes_verified"])
        self.assertNotIn(".tools/public/final-acceptance.json", report["files_read"])
        self.assertFalse(any(x.endswith(".exe") for x in report["files_read"]))
        self.assertEqual(report["environment"]["cargo"], "not probed")

    def test_positive_verify_accepts_unpublished_acceptance_snapshot(self):
        report = self.cli("--verify-release")
        self.assertTrue(report["published_release"]["native_acceptance_verified"])
        self.assertFalse(any("DO_NOT_FOLLOW" in x for x in report["files_read"]))

    def test_development_ahead_is_legal(self):
        self.versions("3.8.0-dev")
        report = self.cli("--verify-release")
        self.assertEqual(report["published_release"]["development_relation"], "development_ahead")
        self.assertEqual(report["published_release"]["version"], "3.7.2")

    def test_source_ahead_before_application_version_bump_is_legal(self):
        record = self.load(RELEASE)
        record.update(contentRelease="classic-4944-classes-v7", ruleset="rules-test-v8", engineRevision="engine-test-v8", abilityLevel=11)
        self.json(RELEASE, record)
        report = self.cli("--verify-release")
        self.assertTrue(any("same app version" in x for x in report["warnings"]))

    def test_version_mismatch(self):
        self.json("apps/desktop/package.json", {"version": "3.7.1"})
        self.cli(expected=1, contains="version mismatch")

    def test_old_identifier_rejected(self):
        self.replace("apps/desktop/src-tauri/tauri.conf.json", baseline.IDENTIFIER, "local.classic.tavern")
        self.cli(expected=1, contains="identifier")

    def test_default_manifest_missing(self):
        self.replace("crates/game-content/src/lib.rs", "content/releases/classic-4944-classes-v8.json", "content/releases/not-present.json")
        self.cli(expected=1, contains="missing regular file")

    def test_manifest_card_set_drift(self):
        manifest = self.load(MANIFEST)
        manifest["card_ids"].append("NOT_IMPLEMENTED")
        self.json(MANIFEST, manifest)
        self.cli(expected=1, contains="set drift")

    def test_empty_cards_not_green(self):
        self.json(CARDS, [])
        self.cli(expected=1, contains="empty/non-list")

    def test_malformed_manifest_not_green(self):
        self.write(MANIFEST, "{")
        self.cli(expected=1)

    def test_duplicate_json_keys_not_green(self):
        self.write(MANIFEST, '{"release_id":"a", "release_id":"b"}')
        self.cli(expected=1, contains="duplicate JSON key")

    def test_duplicate_card_ids_not_green(self):
        cards = self.load(CARDS)
        self.json(CARDS, cards + cards)
        self.cli(expected=1, contains="duplicate id")

    def test_registry_missing_default(self):
        self.replace("crates/game-content/src/lib.rs", "Ok(vec![classic_classes()?])", "Ok(vec![])")
        self.cli(expected=1, contains="absent from available_catalogs")

    def test_native_default_drift(self):
        self.replace("apps/desktop/src-tauri/src/deck_logic.rs", '"classic-4944-classes-v8"', '"classic-4944-classes-v7"')
        self.cli(expected=1, contains="native default release drift")

    def test_frontend_default_drift(self):
        self.replace("apps/desktop/src/App.tsx", "classes-v8", "classes-v7")
        self.cli(expected=1, contains="frontend default release drift")

    def test_unknown_rules_rejected(self):
        self.replace("crates/game-engine/src/lib.rs", "rules-test-v9", "rules-test-v8")
        self.cli(expected=1, contains="rules missing")

    def test_archive_hash_drift(self):
        self.write("content/sources/4944.enUS.cards.json", b"[]")
        self.cli(expected=1, contains="archive SHA mismatch")

    def test_archive_metadata_drift(self):
        cards = self.load(CARDS)
        cards[0]["cost"] = 9
        self.json(CARDS, cards)
        self.cli(expected=1, contains="metadata drift")

    def test_release_hash_failure_only_on_opt_in(self):
        self.write("artifacts/releases/3.7.2/client.exe", b"changed")
        self.cli()
        self.cli("--verify-release", expected=1, contains="bytes/SHA256 mismatch")

    def test_missing_release_artifact_on_opt_in(self):
        record = self.load(RELEASE)
        record["files"][0]["file"] = "missing.exe"
        self.json(RELEASE, record)
        self.cli("--verify-release", expected=1, contains="missing regular file")

    def test_release_manifest_paths_rejected_before_io(self):
        for path in ("../outside.exe", "/outside.exe", "C:/outside.exe", "C:outside.exe", "\\\\host\\share\\a.exe", "x:stream", "nested/../../outside.exe"):
            with self.subTest(path=path):
                record = self.load(RELEASE)
                record["files"][0]["file"] = path
                self.json(RELEASE, record)
                report = self.cli("--verify-release", expected=1, contains="unsafe")
                self.assertFalse(any(x.endswith("outside.exe") for x in report["files_read"]))

    def test_native_reference_traversal_rejected(self):
        record = self.load(RELEASE)
        record["validation"]["nativeFinalAcceptance"]["path"] = "../outside.json"
        self.json(RELEASE, record)
        self.cli("--verify-release", expected=1, contains="unsafe relative path")

    def test_private_native_reference_rejected_without_read(self):
        record = self.load(RELEASE)
        record["validation"]["nativeFinalAcceptance"]["path"] = ".tools/private/final-acceptance.json"
        self.json(RELEASE, record)
        self.cli("--verify-release", expected=1, contains="allowed public summary")

    def test_native_summary_hash_failure(self):
        self.write(".tools/public/final-acceptance.json", "{}")
        self.cli("--verify-release", expected=1, contains="acceptance SHA256 mismatch")

    def test_native_candidate_binding_failure(self):
        name = ".tools/public/final-acceptance.json"
        summary = self.load(name)
        summary["candidateSha256"] = "0" * 64
        self.json(name, summary)
        record = self.load(RELEASE)
        record["validation"]["nativeFinalAcceptance"]["sha256"] = sha((self.root / name).read_bytes())
        self.json(RELEASE, record)
        self.cli("--verify-release", expected=1, contains="candidate SHA256")

    def test_zero_publication_data_not_green(self):
        record = self.load(RELEASE)
        record["content"]["definitions"] = 0
        self.json(RELEASE, record)
        self.cli(expected=1, contains="zero published content")

    def test_no_published_record_is_explicit_warning_not_release_verification(self):
        record = self.load(RELEASE)
        record["published"] = False
        self.json(RELEASE, record)
        self.assertEqual(self.cli()["published_release"]["status"], "none")
        self.cli("--verify-release", expected=1, contains="no explicitly published")

    def test_symlink_escape_rejected_without_external_read(self):
        # Target is synthetic and retained beside (not inside) the fixture root.
        outside = Path(tempfile.mkdtemp(prefix="outside-", dir=EVIDENCE))
        target = outside / "artifact.exe"
        target.write_bytes(b"synthetic outside root")
        link = self.root / "artifacts/releases/3.7.2/link.exe"
        try:
            link.symlink_to(target)
        except OSError:
            # Windows without Developer Mode uses a directory junction instead.
            linked_dir = self.root / "artifacts/releases/3.7.2/linked"
            process = subprocess.run(["cmd.exe", "/d", "/c", "mklink", "/J", str(linked_dir), str(outside)], capture_output=True)
            self.assertEqual(process.returncode, 0, process.stdout + process.stderr)
            relative = "linked/artifact.exe"
        else:
            relative = "link.exe"
        record = self.load(RELEASE)
        record["files"][0]["file"] = relative
        self.json(RELEASE, record)
        self.cli("--verify-release", expected=1, contains="escapes root")

    def test_relative_root_is_legal(self):
        self.cli("--root", ".", "--verify-release")

    def test_commented_registry_is_not_registered(self):
        self.replace("crates/game-content/src/lib.rs", "Ok(vec![classic_classes()?])", "/* classic_classes()? */ Ok(vec![])")
        self.cli(expected=1, contains="absent from available_catalogs")

    def test_commented_rules_are_not_registered(self):
        self.replace("crates/game-engine/src/lib.rs", '"rules-test-v9" => (12, "engine-test-v9"),', '/* "rules-test-v9" => (12, "engine-test-v9"), */')
        self.cli(expected=1, contains="rules missing")

    def test_audit_hook_rejects_any_writes_or_subprocess(self):
        code = "\n".join([
            "import os, sys, runpy",
            "def audit(event, args):",
            "    if event == 'open':",
            "        mode, flags = args[1], args[2]",
            "        if (isinstance(mode, str) and any(c in mode for c in 'wax+')) or (isinstance(flags, int) and flags & (os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_TRUNC | os.O_APPEND)):",
            "            raise RuntimeError('WRITE ATTEMPT: ' + repr(args))",
            "    if event in ('os.mkdir', 'os.remove', 'os.rmdir', 'os.rename', 'os.chmod', 'os.utime', 'subprocess.Popen', 'os.system'):",
            "        raise RuntimeError('MUTATION/SUBPROCESS: ' + event)",
            "sys.addaudithook(audit)",
            "sys.argv = [sys.argv[1], '--root', sys.argv[2], '--json', *sys.argv[3:]]",
            "runpy.run_path(sys.argv[0], run_name='__main__')",
        ])
        for portable in (False, True):
            if portable:
                self.portable_fixture()
            before = snapshot(self.root)
            command = [sys.executable, "-B", "-c", code, str(SCRIPT), str(self.root)]
            if portable:
                command.append("--verify-release")
            process = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", check=False)
            self.assertEqual(process.returncode, 0, process.stdout + process.stderr)
            self.assertTrue(json.loads(process.stdout)["ok"])
            self.assertEqual(before, snapshot(self.root))
            RUNS.append({"test": self._testMethodName, "exit": process.returncode, "portable_verify": portable,
                         "write_and_subprocess_audit_guard": True, "fixture_unchanged": True})

    def test_no_write_attempt_no_subprocess_in_default(self):
        with patch("builtins.open", side_effect=AssertionError("unexpected builtins.open")), \
             patch("subprocess.run", side_effect=AssertionError("unexpected subprocess")), \
             patch.object(Path, "write_bytes", side_effect=AssertionError("unexpected write")), \
             patch.object(Path, "write_text", side_effect=AssertionError("unexpected write")):
            report = baseline.check(self.root)
        self.assertTrue(report["ok"], report["errors"])

    def test_cli_contract_help_text_and_exit(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = baseline.main(["--root", str(self.root)])
        self.assertEqual(code, 0)
        self.assertIn(baseline.NOTICE, output.getvalue())
        self.assertIn("WARNING:", output.getvalue())


if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(BaselineTests)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    EVIDENCE.mkdir(parents=True, exist_ok=True)
    output = EVIDENCE / ("synthetic-results-" + str(__import__("time").time_ns()) + ".json")
    output.write_text(json.dumps({"tests_run": result.testsRun, "failures": len(result.failures),
        "errors": len(result.errors), "skipped": len(result.skipped), "cli_runs": RUNS}, ensure_ascii=False, indent=2), encoding="utf-8")
    print("Evidence:", output)
    raise SystemExit(0 if result.wasSuccessful() else 1)
