"""Isolated tests for release staging; no formal artifacts or signatures are created."""
import importlib.util
import copy
from contextlib import contextmanager
import os
import stat
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

SCRIPT = Path(__file__).with_name('package_release.py')
spec = importlib.util.spec_from_file_location('package_release', SCRIPT)
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='release-test-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.root.mkdir(exist_ok=True)
        self.root_patch = patch.object(release, 'ROOT', self.root)
        self.root_patch.start()
        self.addCleanup(self.root_patch.stop)
        self.releases_patch = patch.object(release, 'RELEASES', self.root / 'artifacts/releases')
        self.releases_patch.start()
        self.addCleanup(self.releases_patch.stop)
        # Only this exclusive temporary fixture repository may receive Git commands.
        self.assertTrue(self.root.is_absolute())
        self.assertNotEqual(self.root.resolve(), SCRIPT.resolve().parents[1])
        self.assertFalse((self.root / '.git').exists())
        subprocess.run(['git', 'init', '-q', str(self.root)], check=True)
        self.write('apps/desktop/src-tauri/tauri.conf.json', json.dumps({'productName': '旧日炉石', 'version': '0.59.1', 'identifier': 'local.olddays.hearthstone'}))
        self.write('apps/desktop/src-tauri/Cargo.toml', '[package]\nversion = "0.59.1"\n')
        self.write('apps/desktop/package.json', '{"version":"0.59.1"}')
        self.write('apps/desktop/package-lock.json', '{"version":"0.59.1","packages":{"":{"version":"0.59.1"}}}')
        self.write('apps/desktop/src-tauri/Cargo.lock', '[[package]]\nname = "classic-desktop"\nversion = "0.59.1"\n')
        for name in release.REQUIRED:
            if not (self.root / name).exists():
                self.write(name, name)
        for number in range(24, 34):
            for prefix in ('content/cards', 'content/releases'):
                self.write(f'{prefix}/classic-4944-classes-v{number}.json', '{}')
            self.write(f'scripts/build_classic_v{number}.py', '# builder')
        self.write('.gitignore', '/.tools/\n/artifacts/\n/assets/\ntarget/\nnode_modules/\n')
        self.write('.tools/release-builds/0.59.1/target/release/classic-desktop.exe', 'exe')
        self.write('.tools/release-builds/0.59.1/target/release/WebView2Loader.dll', 'dll')
        self.write('.tools/release-builds/0.59.1/target/release/bundle/nsis/旧日炉石_0.59.1_x64-setup.exe', 'installer')
        subprocess.run(['git', '-C', str(self.root), 'add', '--',
                        'apps/desktop/package.json', 'apps/desktop/src-tauri/Cargo.toml'], check=True)
        self.original_index = (self.root / '.git/index').read_bytes()
        self.build_dir = self.root / '.tools/release-builds/0.59.1/target/release'
        self.fingerprint = 'A' * 40

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')

    @staticmethod
    def v33_sources():
        return ('content/cards/classic-4944-classes-v33.json',
                'content/releases/classic-4944-classes-v33.json',
                'scripts/build_classic_v33.py')

    def test_isolated_index_captures_untracked_and_does_not_touch_real_index(self):
        self.write('crates/game-engine/src/classic_v94_tests.rs', 'untracked v31 test')
        self.write('.tools/key.txt', 'excluded')
        self.write('assets/card.png', 'excluded')
        self.write('scripts/qa_new_content.mjs', 'untracked QA')
        names = release.source_paths()
        with patch.object(release, 'signature') as check:
            release.stage('0.59.1', '旧日炉石', names, self.build_dir, self.fingerprint)
            self.assertEqual(check.call_count, 4)  # exe and installer, before and after copy
        staged = release.RELEASES / '.0.59.1-stage'
        source = staged / '旧日炉石_0.59.1-source.zip'
        archive_names = release.check_zip(source, names)
        self.assertIn('crates/game-engine/src/classic_v94_tests.rs', archive_names)
        self.assertIn('scripts/qa_new_content.mjs', archive_names)
        self.assertIn('apps/desktop/package-lock.json', archive_names)
        for required in self.v33_sources():
            self.assertIn(required, archive_names)
        self.assertNotIn('.tools/key.txt', archive_names)
        self.assertEqual((self.root / '.git/index').read_bytes(), self.original_index)
        self.assertFalse((release.RELEASES / '0.59.1').exists())
        with self.assertRaisesRegex(ValueError, 'Unsafe overwrite'):
            release.stage('0.59.1', '旧日炉石', names, self.build_dir, self.fingerprint)

    def test_stale_filename_and_missing_build_fail_without_staging(self):
        installer = self.root / '.tools/release-builds/0.59.1/target/release/bundle/nsis/旧日炉石_0.59.1_x64-setup.exe'
        installer.rename(installer.with_name('旧日酒馆_0.59.1_x64-setup.exe'))
        with self.assertRaisesRegex(ValueError, 'stale installer filename'):
            release.stage('0.59.1', '旧日炉石', release.source_paths(), self.build_dir, self.fingerprint)
        self.assertFalse(release.RELEASES.exists())
        installer.with_name('旧日酒馆_0.59.1_x64-setup.exe').rename(installer)
        (self.root / '.tools/release-builds/0.59.1/target/release/WebView2Loader.dll').unlink()
        with self.assertRaisesRegex(ValueError, 'Missing build file'):
            release.require_build('0.59.1', '旧日炉石', self.build_dir)

    def test_build_dir_required_formal_and_external_rejected(self):
        with self.assertRaisesRegex(ValueError, 'Explicit --build-dir'):
            release.require_build('0.59.1', '旧日炉石', None)
        formal = self.root / 'apps/desktop/src-tauri/target/release'
        formal.mkdir(parents=True)
        with self.assertRaisesRegex(ValueError, 'Unsafe --build-dir'):
            release.require_build('0.59.1', '旧日炉石', formal)
        with self.assertRaisesRegex(ValueError, 'Unsafe --build-dir'):
            release.require_build('0.59.1', '旧日炉石', self.root.parent)
        self.assertEqual(len(release.require_build('0.59.1', '旧日炉石', self.build_dir)), 3)
        with self.assertRaisesRegex(ValueError, 'fingerprint'):
            release.stage('0.59.1', '旧日炉石', release.source_paths(), self.build_dir, None)
        with patch.object(release, 'signature', side_effect=ValueError('Invalid signature')):
            with self.assertRaisesRegex(ValueError, 'Invalid signature'):
                release.stage('0.59.1', '旧日炉石', release.source_paths(), self.build_dir, self.fingerprint)
        self.assertFalse(release.RELEASES.exists())

    def test_cli_requires_build_dir_before_side_effects(self):
        result = subprocess.run([__import__('sys').executable, '-B', str(SCRIPT), 'stage',
                                 '--fingerprint', self.fingerprint], capture_output=True, text=True)
        # CLI targets the real checkout; no attempt to stage without an explicit dir.
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('Explicit --build-dir', result.stderr)

    def test_missing_source_and_secrets_rejected(self):
        (self.root / 'scripts/build_classic_v31.py').unlink()
        with self.assertRaisesRegex(ValueError, 'Missing source inventory'):
            release.source_paths()
        self.write('scripts/build_classic_v31.py', '# recovered')
        self.write('scripts/.env.local', 'do not archive')
        with self.assertRaisesRegex(ValueError, 'Forbidden source path'):
            release.source_paths()

    def test_missing_each_v32_source_rejected_before_stage(self):
        for name in ('content/cards/classic-4944-classes-v32.json',
                     'content/releases/classic-4944-classes-v32.json',
                     'scripts/build_classic_v32.py'):
            with self.subTest(name=name):
                path = self.root / name
                content = path.read_text(encoding='utf-8')
                path.unlink()
                try:
                    with self.assertRaisesRegex(ValueError, 'Missing source inventory.*v32'):
                        release.source_paths()
                    self.assertFalse(release.RELEASES.exists())
                finally:
                    self.write(name, content)

    def test_every_v33_omission_fails_inventory_stage_finalize_and_verify(self):
        names = release.source_paths()
        with patch.object(release, 'signature'):
            for name in self.v33_sources():
                with self.subTest(entry='inventory', name=name):
                    path = self.root / name
                    content = path.read_text(encoding='utf-8')
                    path.unlink()
                    try:
                        with self.assertRaisesRegex(ValueError, 'Missing source inventory.*' + path.name):
                            release.source_paths()
                        self.assertFalse(release.RELEASES.exists())
                    finally:
                        self.write(name, content)
                with self.subTest(entry='stage', name=name):
                    with self.assertRaisesRegex(ValueError, 'Missing source inventory.*' + path.name):
                        release.stage('0.59.1', '旧日炉石',
                                      [entry for entry in names if entry != name],
                                      self.build_dir, self.fingerprint)
                    self.assertFalse(release.RELEASES.exists())

            release.stage('0.59.1', '旧日炉石', names, self.build_dir, self.fingerprint)
            staged = release.RELEASES / '.0.59.1-stage'
            inventory_path = staged / 'source-inventory.json'
            inventory = json.loads(inventory_path.read_text(encoding='utf-8'))
            for name in self.v33_sources():
                with self.subTest(entry='finalize', name=name):
                    inventory_path.write_text(json.dumps([entry for entry in inventory if entry != name]),
                                              encoding='utf-8')
                    with self.assertRaisesRegex(ValueError, 'Missing source inventory.*' + Path(name).name):
                        release.finalize('0.59.1', '旧日炉石', self.fingerprint)
                    self.assertFalse((release.RELEASES / '0.59.1').exists())
                    inventory_path.write_text(json.dumps(inventory), encoding='utf-8')

            release.finalize('0.59.1', '旧日炉石', self.fingerprint)
            final = release.RELEASES / '0.59.1'
            inventory_path = final / 'source-inventory.json'
            manifest_path = final / 'release.json'
            manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
            for name in self.v33_sources():
                with self.subTest(entry='verify', name=name):
                    incomplete = [entry for entry in inventory if entry != name]
                    inventory_path.write_text(json.dumps(incomplete), encoding='utf-8')
                    manifest['sourceMembers'] = incomplete
                    manifest_path.write_text(json.dumps(manifest, ensure_ascii=False), encoding='utf-8')
                    with self.assertRaisesRegex(ValueError, 'Incomplete source inventory'):
                        release.verify_folder(final, '0.59.1', '旧日炉石', self.fingerprint)
            inventory_path.write_text(json.dumps(inventory), encoding='utf-8')
            manifest['sourceMembers'] = inventory
            manifest_path.write_text(json.dumps(manifest, ensure_ascii=False), encoding='utf-8')
            release.verify_folder(final, '0.59.1', '旧日炉石', self.fingerprint)

    def test_verify_rejects_incomplete_v32_inventory(self):
        with patch.object(release, 'signature'):
            release.stage('0.59.1', '旧日炉石', release.source_paths(), self.build_dir, self.fingerprint)
            staged = release.RELEASES / '.0.59.1-stage'
            inventory_path = staged / 'source-inventory.json'
            inventory = json.loads(inventory_path.read_text(encoding='utf-8'))
            inventory.remove('scripts/build_classic_v32.py')
            inventory_path.write_text(json.dumps(inventory), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'Missing source inventory.*build_classic_v32.py'):
                release.finalize('0.59.1', '旧日炉石', self.fingerprint)
            self.assertFalse((release.RELEASES / '0.59.1').exists())

    def use_060_metadata(self):
        self.write('apps/desktop/src-tauri/tauri.conf.json', json.dumps({'productName': '旧日炉石', 'version': '0.60.0', 'identifier': 'local.olddays.hearthstone'}))
        self.write('apps/desktop/src-tauri/Cargo.toml', '[package]\nversion = "0.60.0"\n')
        self.write('apps/desktop/package.json', '{"version":"0.60.0"}')
        self.write('apps/desktop/package-lock.json', '{"version":"0.60.0","packages":{"":{"version":"0.60.0"}}}')

        self.write('apps/desktop/src-tauri/Cargo.lock', '[[package]]\nname = "classic-desktop"\nversion = "0.60.0"\n')

    def test_060_missing_v43_fails_inventory_stage_finalize_and_verify(self):
        self.use_060_metadata()
        for name in release.required_sources('0.60.0'):
            if not (self.root / name).exists():
                self.write(name, '{}')
        build = self.root / '.tools/release-builds/0.60.0/target/release'
        for name in ('classic-desktop.exe', 'WebView2Loader.dll', 'bundle/nsis/旧日炉石_0.60.0_x64-setup.exe'):
            self.write(str((build / name).relative_to(self.root)), 'fixture')
        names = release.source_paths()
        for missing in ('content/cards/classic-4944-classes-v43.json',
                        'content/releases/classic-4944-classes-v43.json', 'scripts/build_classic_v43.py'):
            with self.subTest(missing=missing):
                path = self.root / missing
                original = path.read_bytes()
                path.unlink()
                with self.assertRaisesRegex(ValueError, 'Missing source inventory'):
                    release.source_paths()
                path.write_bytes(original)
                with self.assertRaisesRegex(ValueError, 'Missing source inventory'):
                    release.stage('0.60.0', '旧日炉石', [n for n in names if n != missing], build, self.fingerprint)
        with patch.object(release, 'signature'):
            release.stage('0.60.0', '旧日炉石', names, build, self.fingerprint)
            staged = release.RELEASES / '.0.60.0-stage'
            inventory = staged / 'source-inventory.json'
            inventory.write_text(json.dumps([n for n in names if n != 'scripts/build_classic_v43.py']), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'Missing source inventory'):
                release.finalize('0.60.0', '旧日炉石', self.fingerprint)
            inventory.write_text(json.dumps(names), encoding='utf-8')
            release.finalize('0.60.0', '旧日炉石', self.fingerprint)
            final = release.RELEASES / '0.60.0'
            manifest_path = final / 'release.json'
            manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
            incomplete = [n for n in names if n != 'scripts/build_classic_v43.py']
            manifest['sourceMembers'] = incomplete
            manifest_path.write_text(json.dumps(manifest), encoding='utf-8')
            (final / 'source-inventory.json').write_text(json.dumps(incomplete), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'Incomplete source inventory'):
                release.verify_folder(final, '0.60.0', '旧日炉石', self.fingerprint)

    def test_old_release_verify_under_060_metadata_retains_historical_requirements(self):
        with patch.object(release, 'signature'):
            release.stage('0.59.1', '旧日炉石', release.source_paths(), self.build_dir, self.fingerprint)
            release.finalize('0.59.1', '旧日炉石', self.fingerprint)
            self.use_060_metadata()
            self.assertNotIn('scripts/build_classic_v43.py', release.required_sources('0.59.1'))
            self.assertIn('scripts/build_classic_v43.py', release.required_sources('0.60.0'))
            with patch.object(release.sys, 'argv', ['package_release.py', 'verify', '0.59.1', '--fingerprint', self.fingerprint]):
                release.main()

    def test_signature_rejects_nonvalid_status_and_wrong_thumbprint(self):
        for status, thumbprint in (('NotSigned', self.fingerprint), ('Valid', 'B' * 40)):
            with self.subTest(status=status, thumbprint=thumbprint):
                response = subprocess.CompletedProcess([], 0, json.dumps({
                    'Status': status, 'Thumbprint': thumbprint}), '')
                with patch.object(release.subprocess, 'run', return_value=response):
                    with self.assertRaisesRegex(ValueError, 'Signature must be Valid'):
                        release.signature(self.root / 'candidate.exe', self.fingerprint)

    def test_zip_traversal_duplicate_and_missing_source_rejected(self):
        archive = self.root / 'unsafe.zip'
        with zipfile.ZipFile(archive, 'w') as dest:
            dest.writestr('../escape', 'bad')
        with self.assertRaisesRegex(ValueError, 'Unsafe ZIP member'):
            release.check_zip(archive)
        with zipfile.ZipFile(archive, 'w') as dest:
            dest.writestr('safe.txt', 'one')
            dest.writestr('safe.txt', 'two')
        with self.assertRaisesRegex(ValueError, 'Duplicate'):
            release.check_zip(archive)
        with zipfile.ZipFile(archive, 'w') as dest:
            dest.writestr('README.md', 'incomplete')
        with self.assertRaisesRegex(ValueError, 'inventory mismatch'):
            release.check_zip(archive, release.source_paths())

    def test_version_mismatch_and_explicit_fingerprint(self):
        self.assertEqual(release.metadata(), ('0.59.1', '旧日炉石'))
        self.write('apps/desktop/package-lock.json', '{"version":"0.58.0","packages":{"":{"version":"0.59.1"}}}')
        with self.assertRaisesRegex(ValueError, 'versions disagree'):
            release.metadata()
        with self.assertRaisesRegex(ValueError, 'fingerprint required'):
            release.signature(self.root / 'missing.exe', 'invalid')

    def test_hidden_caches_and_private_key_names_are_excluded(self):
        for prefix in ('.cache', '.pytest_cache', '.venv'):
            self.write('scripts/' + prefix + '/sensitive.txt', 'not source')
        names = release.source_paths()
        self.assertFalse(any('/.cache/' in n or '/.pytest_cache/' in n or '/.venv/' in n for n in names))
        for key in ('scripts/id_rsa', 'scripts/id_ed25519', 'scripts/private.key'):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, 'Forbidden source path'):
                release.safe_name(key)

    def test_valid_crc_portable_payload_tampering_rejected(self):
        with patch.object(release, 'signature'):
            release.stage('0.59.1', '旧日炉石', release.source_paths(), self.build_dir, self.fingerprint)
            release.finalize('0.59.1', '旧日炉石', self.fingerprint)
            folder = release.RELEASES / '0.59.1'
            portable = folder / '旧日炉石_0.59.1_x64-portable.zip'
            with zipfile.ZipFile(portable) as archive:
                entries = {n: archive.read(n) for n in archive.namelist()}
            entries['classic-desktop.exe'] = b'tampered-valid-crc'
            with zipfile.ZipFile(portable, 'w') as archive:
                for name, data in entries.items():
                    archive.writestr(name, data)
            manifest_path = folder / 'release.json'
            manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
            manifest['files'][portable.name] = {'sha256': release.hash_file(portable), 'size': portable.stat().st_size}
            manifest_path.write_text(json.dumps(manifest), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'Portable payload mismatch'):
                release.verify_folder(folder, '0.59.1', '旧日炉石', self.fingerprint)

    def test_identifier_and_independent_cargo_lock_must_match(self):
        self.write('apps/desktop/src-tauri/Cargo.lock', '[[package]]\nname = "classic-desktop"\nversion = "0.58.0"\n')
        with self.assertRaisesRegex(ValueError, 'Cargo.lock version disagrees'):
            release.metadata()
        self.write('apps/desktop/src-tauri/tauri.conf.json', json.dumps({'productName':'旧日炉石', 'version':'0.59.1', 'identifier':'local.classic.tavern'}))
        with self.assertRaisesRegex(ValueError, 'Unexpected desktop identifier'):
            release.metadata()

    def test_finalize_with_mocked_signature_and_verify_hash(self):
        with patch.object(release, 'signature') as signature:
            release.stage('0.59.1', '旧日炉石', release.source_paths(), self.build_dir, self.fingerprint)
            release.finalize('0.59.1', '旧日炉石', 'A' * 40)
            signature.assert_called()
            release.verify_folder(release.RELEASES / '0.59.1', '0.59.1', '旧日炉石', 'A' * 40)
            self.assertEqual(len(json.loads((release.RELEASES / '0.59.1/release.json').read_text(encoding='utf-8'))['files']), 5)
            self.write('artifacts/releases/0.59.1/WebView2Loader.dll', 'tampered')
            with self.assertRaisesRegex(ValueError, 'hash/size mismatch'):
                release.verify_folder(release.RELEASES / '0.59.1', '0.59.1', '旧日炉石', 'A' * 40)


class PortableTests(unittest.TestCase):
    """Only temporary synthetic bytes, NOT real Go/native/signature acceptance."""
    negative_cases = 0
    positive_cases = 0

    @classmethod
    def tearDownClass(cls):
        print('PORTABLE_CASE_COUNTS ' + json.dumps({
            'positive': cls.positive_cases, 'negative': cls.negative_cases}))

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='portable-test-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for name, value in (('ROOT', self.root),
                            ('RELEASES', self.root / 'artifacts/releases')):
            patcher = patch.object(release, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        # Any accidental invocation from portable code is a test failure.
        for name in ('signature', 'run_git', 'source_zip'):
            patcher = patch.object(release, name, side_effect=AssertionError('Forbidden: ' + name))
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = patch.object(release.subprocess, 'run', side_effect=AssertionError('No portable subprocess'))
        patcher.start()
        self.addCleanup(patcher.stop)
        required = release.required_sources('0.60.8')
        for number in range(44, 47):
            required.update({f'content/cards/classic-4944-classes-v{number}.json',
                             f'content/releases/classic-4944-classes-v{number}.json',
                             f'scripts/build_classic_v{number}.py'})
        for name in required:
            self.write(name, ('synthetic source: ' + name).encode('utf-8'))
        self.build = self.root / '.tools/frozen-build'
        for name in release.PORTABLE_PAYLOAD:
            self.write('.tools/frozen-build/' + name, ('UNSIGNED SYNTHETIC ' + name).encode())
        sources = [release.portable_record(self.root / n, n) for n in sorted(required)]
        self.frozen = {'schema': 1, **release.PORTABLE_IDENTITY,
                       'sourceMetadata': dict(release.PORTABLE_SOURCE_METADATA),
                       'candidateFiles': [release.portable_record(self.build / n) for n in release.PORTABLE_PAYLOAD],
                       'source': {'complete': True, 'files': sources,
                                  'fingerprint': release.portable_source_fingerprint(sources)}}
        self.freeze = self.write_json('.tools/freeze.json', self.frozen)
        self.staged, self.final = release.portable_locations()

    def write(self, name, data):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def write_json(self, name, value):
        return self.write(name, (json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode('utf-8'))

    def stage(self):
        return release.portable_stage(self.freeze, self.build)

    def acceptance(self):
        manifest = release.portable_json(self.staged / 'release.json')
        checks = {}
        for name in ('releaseProfile', 'nativeGui'):
            evidence = self.write('.tools/evidence/' + name + '.json', b'SYNTHETIC TEST EVIDENCE ONLY')
            checks[name] = {'passed': True, 'complete': True, 'verified': True, 'exitCode': 0,
                            'evidence': [release.portable_record(evidence, evidence.relative_to(self.root).as_posix())]}
        return {'schema': 1, **release.PORTABLE_IDENTITY, 'passed': True, 'complete': True,
                'verified': True, 'freezeSha256': release.hash_file(self.freeze),
                'sourceFingerprint': self.frozen['source']['fingerprint'],
                'stagedManifestSha256': release.hash_file(self.staged / 'release.json'),
                'candidateFullfileSHA256': {r['file']: r['sha256'] for r in manifest['files']},
                'checks': checks}

    def accept_file(self):
        return self.write_json('.tools/acceptance.json', self.acceptance())

    @contextmanager
    def rejected(self):
        with self.assertRaises((ValueError, OSError, zipfile.BadZipFile)):
            yield
        type(self).negative_cases += 1

    def positive(self):
        type(self).positive_cases += 1

    def test_unsigned_roundtrip_retains_false_preacceptance(self):
        self.stage()
        original = (self.staged / 'release.json').read_bytes()
        manifest = release.portable_verify(self.staged, self.freeze)
        self.assertFalse(manifest['published'])
        self.assertFalse(manifest['releasePassed'])
        self.assertFalse(manifest['signed'])
        self.assertFalse(manifest['installer'])
        self.assertNotIn('engineRevision', manifest)
        self.assertNotIn('abilityLevel', manifest)
        self.assertEqual(manifest['sourceMetadata'], release.PORTABLE_SOURCE_METADATA)
        self.assertIsInstance(manifest['files'], list)
        self.positive()
        acceptance = self.accept_file()
        release.portable_finalize(self.freeze, acceptance)
        published = release.portable_verify(self.final, self.freeze, acceptance, published=True)
        self.assertTrue(published['published'])
        self.assertTrue(published['releasePassed'])
        self.assertEqual((self.staged / 'release.json').read_bytes(), original)
        self.assertEqual((self.final / 'stage-release.json').read_bytes(), original)
        self.assertEqual((self.final / 'acceptance.json').read_bytes(), acceptance.read_bytes())
        self.assertEqual(set(p.name for p in self.final.iterdir()), set(release.PORTABLE_PAYLOAD) |
                         {release.PORTABLE_ZIP, 'release.json', 'stage-release.json', 'acceptance.json'})
        self.positive()

    def test_cli_independent_positive_flow(self):
        def cli(*args):
            with patch.object(release.sys, 'argv', ['package_release.py', *args]), \
                    patch.object(release, 'metadata', side_effect=AssertionError('No legacy metadata')):
                release.main()
        cli('portable-stage', '--freeze', str(self.freeze), '--build-dir', str(self.build))
        cli('portable-verify', '--freeze', str(self.freeze), '--staged')
        acceptance = self.accept_file()
        cli('portable-finalize', '--freeze', str(self.freeze), '--acceptance', str(acceptance))
        cli('portable-verify', '--freeze', str(self.freeze), '--acceptance', str(acceptance))
        self.positive()

    def test_cli_rejects_ambiguous_or_legacy_override_flags(self):
        variants = [
            ['portable-stage'],
            ['portable-stage', '--freeze', str(self.freeze), '--fingerprint', 'A' * 40],
            ['portable-stage', '0.60.8', '--freeze', str(self.freeze)],
            ['portable-stage', '--freeze', str(self.freeze), '--acceptance', str(self.freeze)],
            ['portable-stage', '--freeze', str(self.freeze), '--staged'],
            ['portable-finalize', '--freeze', str(self.freeze)],
            ['portable-finalize', '--freeze', str(self.freeze), '--acceptance', str(self.freeze), '--staged'],
            ['portable-verify', '--freeze', str(self.freeze), '--build-dir', str(self.build)],
            ['stage', '--freeze', str(self.freeze)],
            ['finalize', '--acceptance', str(self.freeze)],
            ['verify', '--staged'],
        ]
        for argv in variants:
            with self.subTest(argv=argv), patch.object(release.sys, 'argv', ['package_release.py', *argv]), self.rejected():
                release.main()
        self.assertFalse(release.RELEASES.exists())

    def test_missing_and_invalid_acceptance_never_publish(self):
        self.stage()
        original = (self.staged / 'release.json').read_bytes()
        with self.rejected():
            release.portable_finalize(self.freeze, self.root / 'missing.json')
        good = self.acceptance()
        mutations = [('passed', False), ('complete', False), ('verified', False), ('passed', 1),
                     ('version', '0.60.7'), ('contentRelease', 'classic-4944-classes-v45'),
                     ('ruleset', 'classic-slice-rules-v107'), ('rng', 'other'),
                     ('contentDigest', 'sha256:' + '0' * 64), ('profile', 'signed'),
                     ('applicationIdentifier', 'other'), ('freezeSha256', '0' * 64),
                     ('sourceFingerprint', '0' * 64), ('stagedManifestSha256', '0' * 64),
                     ('candidateFullfileSHA256', {'classic-desktop.exe': '0' * 64}),
                     ('checks', {})]
        for key, value in mutations:
            with self.subTest(field=key, value=value):
                bad = copy.deepcopy(good)
                bad[key] = value
                path = self.write_json('.tools/bad-acceptance.json', bad)
                with self.rejected():
                    release.portable_finalize(self.freeze, path)
                self.assertFalse(self.final.exists())
        for name in ('releaseProfile', 'nativeGui'):
            for key, value in [('passed', False), ('complete', False), ('verified', False),
                               ('exitCode', 1), ('exitCode', False), ('evidence', [])]:
                with self.subTest(check=name, field=key):
                    bad = copy.deepcopy(good)
                    bad['checks'][name][key] = value
                    path = self.write_json('.tools/bad-check.json', bad)
                    with self.rejected():
                        release.portable_finalize(self.freeze, path)
        self.assertEqual((self.staged / 'release.json').read_bytes(), original)
        self.assertFalse(self.final.exists())

    def test_missing_dll_and_changed_candidate_fail_before_stage(self):
        dll = self.build / 'WebView2Loader.dll'
        original = dll.read_bytes()
        dll.unlink()
        with self.rejected():
            self.stage()
        dll.write_bytes(original + b'changed')
        with self.rejected():
            self.stage()
        dll.write_bytes(original)
        (self.build / 'classic-desktop.exe').write_bytes(b'changed-exe')
        with self.rejected():
            self.stage()
        self.assertFalse(release.RELEASES.exists())

    def test_wrong_freeze_identity_and_source_closure(self):
        mutations = [('version', '0.60.7'), ('contentRelease', 'classic-4944-classes-v45'),
                     ('ruleset', 'classic-slice-rules-v107'), ('rng', 'wrong'),
                     ('contentDigest', 'sha256:' + '0' * 64), ('profile', 'signed'),
                     ('applicationIdentifier', 'other'), ('schema', True),
                     ('sourceMetadata', {'engineRevision': 'engine-slice-v108', 'abilityLevel': 116}),
                     ('sourceMetadata', {'engineRevision': 'engine-slice-v108', 'abilityLevel': 117.0}),
                     ('candidateFiles', self.frozen['candidateFiles'][:1])]
        for key, value in mutations:
            bad = copy.deepcopy(self.frozen)
            bad[key] = value
            self.write_json('.tools/freeze.json', bad)
            with self.subTest(field=key), self.rejected():
                self.stage()
        for mutation in ('incomplete', 'missing-v46', 'fingerprint', 'changed-source'):
            bad = copy.deepcopy(self.frozen)
            if mutation == 'incomplete':
                bad['source']['complete'] = False
            elif mutation == 'missing-v46':
                bad['source']['files'] = [r for r in bad['source']['files'] if 'build_classic_v46' not in r['file']]
                bad['source']['fingerprint'] = release.portable_source_fingerprint(bad['source']['files'])
            elif mutation == 'fingerprint':
                bad['source']['fingerprint'] = '0' * 64
            else:
                self.write('AGENTS.md', b'changed-source')
            self.write_json('.tools/freeze.json', bad)
            with self.subTest(mutation=mutation), self.rejected():
                self.stage()
        self.assertFalse(release.RELEASES.exists())

    def test_file_inventory_rejects_aliases_bad_types_and_paths(self):
        first = dict(self.frozen['candidateFiles'][0])
        for name in ('../escape', '/absolute', 'a//b', 'a/./b', 'a/../b', 'C:/escape',
                     'a\\b', 'CON.txt', 'NUL', 'com1.exe', 'lpt9', 'trailing.', 'trailing ',
                     'a:stream', 'SHORT~1', 'a\x00b'):
            bad = [{**first, 'file': name}]
            with self.subTest(name=name), self.rejected():
                release.portable_records(bad)
        for records in ([first, {**first, 'file': first['file'].upper()}],
                        [{**first, 'bytes': True}], [{**first, 'bytes': -1}],
                        [{**first, 'sha256': 'A' * 64}], [{**first, 'sha256': 'bad'}],
                        [{**first, 'extra': True}], []):
            with self.subTest(records=records), self.rejected():
                release.portable_records(records)

    def test_json_duplicate_keys_and_nonfinite_rejected(self):
        for data in (b'{"schema":1,"schema":1}', b'{"x":NaN}', b'{"x":Infinity}'):
            path = self.write('.tools/invalid.json', data)
            with self.rejected():
                release.portable_json(path)

    def test_existing_stage_final_and_historical_stage_not_overwritten(self):
        for path in (self.staged, self.final, release.RELEASES / '.0.60.8-stage'):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.mkdir()
            sentinel = path / 'failed-evidence'
            sentinel.write_bytes(b'NEVER OVERWRITE')
            with self.subTest(path=path), self.rejected():
                self.stage()
            self.assertEqual(sentinel.read_bytes(), b'NEVER OVERWRITE')
            # Test-owned fixture cleanup only, not release implementation cleanup.
            sentinel.unlink()
            path.rmdir()
        self.stage()
        acceptance = self.accept_file()
        release.portable_finalize(self.freeze, acceptance)
        original = (self.final / 'release.json').read_bytes()
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)
        self.assertEqual((self.final / 'release.json').read_bytes(), original)

    def test_failed_stage_and_finalize_evidence_retained(self):
        with patch.object(release, 'portable_copy', side_effect=OSError('synthetic failure')):
            with self.rejected():
                self.stage()
        self.assertTrue(self.staged.is_dir())
        with self.rejected():
            self.stage()
        self.staged.rmdir()  # Only an empty test-created failed stage.
        self.stage()
        acceptance = self.accept_file()
        with patch.object(release, 'portable_copy', side_effect=OSError('synthetic final failure')):
            with self.rejected():
                release.portable_finalize(self.freeze, acceptance)
        self.assertTrue(self.final.is_dir())
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)
        self.assertFalse(release.portable_json(self.staged / 'release.json')['published'])

    def test_build_outside_workspace_and_release_input_rejected(self):
        with self.rejected():
            release.portable_stage(self.freeze, None)
        with tempfile.TemporaryDirectory(prefix='portable-outside-') as outside:
            with self.rejected():
                release.portable_stage(self.freeze, Path(outside))
        with self.rejected():
            release.portable_stage(self.freeze, self.build / '..' / 'frozen-build')
        release.RELEASES.mkdir(parents=True)
        with self.rejected():
            release.portable_stage(self.freeze, release.RELEASES)
        with self.rejected():
            release.portable_mkdir(self.root.parent / 'escape-portable-output')

    def test_extraneous_staged_member_and_manifest_changes_rejected(self):
        self.stage()
        unexpected = self.staged / 'extra.exe'
        unexpected.write_bytes(b'EXTRA')
        with self.rejected():
            release.portable_verify(self.staged, self.freeze)
        unexpected.unlink()
        path = self.staged / 'release.json'
        original = path.read_bytes()
        good = release.portable_json(path)
        for key, value in [('published', True), ('signed', True), ('installer', True),
                           ('published', 0), ('signed', 0), ('releasePassed', 0), ('schema', 1.0),
                           ('version', '0.60.7'), ('sourceFingerprint', '0' * 64),
                           ('zipMembers', []), ('files', []), ('abilityLevel', 117)]:
            manifest = copy.deepcopy(good)
            manifest[key] = value
            path.write_text(json.dumps(manifest), encoding='utf-8')
            with self.subTest(field=key), self.rejected():
                release.portable_verify(self.staged, self.freeze)
        path.write_bytes(original)
        (self.staged / 'WebView2Loader.dll').unlink()
        with self.rejected():
            release.portable_verify(self.staged, self.freeze)

    def test_zip_payload_tamper_even_rehashed_manifest_rejected(self):
        self.stage()
        path = self.staged / release.PORTABLE_ZIP
        for member in (*release.PORTABLE_PAYLOAD, 'README.txt'):
            with self.subTest(member=member):
                with zipfile.ZipFile(path, 'w') as archive:
                    for name in release.PORTABLE_PAYLOAD:
                        archive.writestr(name, b'tampered' if member == name else (self.build / name).read_bytes())
                    archive.writestr('README.txt', b'tampered' if member == 'README.txt' else release.PORTABLE_README)
                manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
                (self.staged / 'release.json').write_text(json.dumps(manifest), encoding='utf-8')
                with self.rejected():
                    release.portable_verify(self.staged, self.freeze)

    def test_unsafe_extra_duplicate_and_link_zip_members_rejected(self):
        self.stage()
        path = self.staged / release.PORTABLE_ZIP
        for extra in ('../escape', 'extra.exe', 'README.TXT', 'folder/', 'classic-desktop.exe'):
            with self.subTest(extra=extra):
                with zipfile.ZipFile(path, 'w') as archive:
                    for name in release.PORTABLE_PAYLOAD:
                        archive.writestr(name, (self.build / name).read_bytes())
                    archive.writestr('README.txt', release.PORTABLE_README)
                    archive.writestr(extra, b'extra')
                manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
                (self.staged / 'release.json').write_text(json.dumps(manifest), encoding='utf-8')
                with self.rejected():
                    release.portable_verify(self.staged, self.freeze)
        for mode, dos in ((stat.S_IFLNK, 0), (stat.S_IFDIR, 0), (stat.S_IFIFO, 0), (stat.S_IFREG, 0x400)):
            with zipfile.ZipFile(path, 'w') as archive:
                for name in release.PORTABLE_PAYLOAD:
                    info = zipfile.ZipInfo(name)
                    info.external_attr = ((mode | 0o644) << 16) | dos
                    archive.writestr(info, (self.build / name).read_bytes())
                archive.writestr('README.txt', release.PORTABLE_README)
            manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
            (self.staged / 'release.json').write_text(json.dumps(manifest), encoding='utf-8')
            with self.subTest(mode=mode, dos=dos), self.rejected():
                release.portable_verify(self.staged, self.freeze)

    def add_public_source_fixtures(self):
        names = sorted(release.PORTABLE_PUBLIC_SOURCE_TOOLS) + [
            'apps/desktop/dist/index.html', 'apps/desktop/dist/assets/index-public.js',
            'apps/desktop/dist/assets/index-public.css']
        for name in names:
            path = self.write(name, ('PUBLIC SYNTHETIC HASH-ONLY ' + name).encode('utf-8'))
            self.frozen['source']['files'].append(release.portable_record(path, name))
        self.frozen['source']['fingerprint'] = release.portable_source_fingerprint(self.frozen['source']['files'])
        self.write_json('.tools/freeze.json', self.frozen)
        return names

    def test_source_inventory_public_inputs_are_hash_only(self):
        names = self.add_public_source_fixtures()
        frozen, _ = release.portable_freeze(self.freeze)
        self.assertTrue(set(names).issubset({r['file'] for r in frozen['source']['files']}))
        self.stage()
        release.portable_verify(self.staged, self.freeze)
        with zipfile.ZipFile(self.staged / release.PORTABLE_ZIP) as archive:
            self.assertEqual(set(archive.namelist()), set(release.PORTABLE_PAYLOAD) | {'README.txt'})
        self.assertEqual({p.name for p in self.staged.iterdir()}, set(release.PORTABLE_PAYLOAD) |
                         {release.PORTABLE_ZIP, 'release.json'})
        self.positive()

    def test_source_inventory_private_cache_and_unsafe_paths_rejected(self):
        bad_names = [
            release.PORTABLE_REVIEWED_ROOT + 'native-go-r1/Q/library.json',
            release.PORTABLE_REVIEWED_ROOT + 'native-runtime-r1/privatepayload.json',
            release.PORTABLE_REVIEWED_ROOT + 'native-runtime-r1/REPORT.md',
            release.PORTABLE_REVIEWED_ROOT + 'native-runtime-r1/runner.mjs.bak',
            release.PORTABLE_REVIEWED_ROOT + 'native-runtime/worker.ps1',
            '.tools/unreviewed-helper.mjs', 'apps/desktop/dist/assets/secrets.js',
            'apps/desktop/dist/assets/privatepayload.js', 'apps/desktop/dist/assets/userdata.js',
            'apps/desktop/dist/assets/cache/helper.js', 'apps/desktop/dist/assets/credentials.json',
            'apps/desktop/dist/assets/user-data/profile.json', 'apps/desktop/dist/index.html:stream',
            'apps/desktop/dist/assets/../other.js', 'apps/desktop/dist/assets/./other.js',
            'apps/desktop/dist/assets/CON.js', 'apps/desktop/dist/assets/CON .js',
            'apps/desktop/dist/assets/COM1 .js', 'apps/desktop/DIST/assets/public.js',
            'apps/desktop/dist/assets/SHORT~1.js', 'apps/desktop/dist/assets/secrets.pem',
            'apps/desktop/target/helper.rs', 'apps/desktop/node_modules/pkg/index.js',
            'apps/desktop/src-tauri/gen/schema.json', 'assets/public.png', 'data/library.json',
            'scripts/.env.local', 'scripts/token.json', 'scripts/private.key',
            'scripts/userdata/library.json', 'content/.cache/data.json', 'content/cache/data.json',
            '../escape.rs', 'C:/outside/file.rs', 'crates/game-storage/user_data/library.json']
        for name in bad_names:
            with self.subTest(name=name):
                bad = copy.deepcopy(self.frozen)
                bad['source']['files'].append({'file': name, 'bytes': 1, 'sha256': '0' * 64})
                bad['source']['fingerprint'] = release.portable_source_fingerprint(bad['source']['files'])
                self.write_json('.tools/freeze.json', bad)
                with self.rejected():
                    release.portable_source_name(name)
                with self.rejected():
                    release.portable_freeze(self.freeze)

    def test_source_inventory_alias_hardlink_and_junction_rejected(self):
        self.add_public_source_fixtures()
        src = self.root / (release.PORTABLE_REVIEWED_ROOT + 'native-runtime-r1/runner.mjs')
        original = src.read_bytes()
        alias = self.root / '.tools/hardlink-test'
        os.link(src, alias)
        try:
            with self.rejected():
                release.portable_freeze(self.freeze)
        finally:
            alias.unlink()
        src.write_bytes(original + b'changed')
        with self.rejected():
            release.portable_freeze(self.freeze)
        src.write_bytes(original)
        if os.name == 'nt':
            import _winapi
            assets = self.root / 'apps/desktop/dist/assets'
            real = assets.with_name('public-assets')
            assets.rename(real)
            _winapi.CreateJunction(str(real), str(assets))
            try:
                with self.rejected():
                    release.portable_freeze(self.freeze)
            finally:
                assets.rmdir()
                real.rename(assets)
        bad = copy.deepcopy(self.frozen)
        original_record = next(r for r in bad['source']['files'] if r['file'] == 'AGENTS.md')
        bad['source']['files'].append({**original_record, 'file': 'Agents.md'})
        bad['source']['fingerprint'] = release.portable_source_fingerprint(bad['source']['files'])
        self.write_json('.tools/freeze.json', bad)
        with self.rejected():
            release.portable_freeze(self.freeze)

    def test_legacy_zip_source_policy_still_rejects_public_hash_only_inputs(self):
        for name in self.add_public_source_fixtures():
            with self.subTest(name=name), self.rejected():
                release.safe_name(name)

    def zip_with_local_only_extra(self, path, index):
        data = bytearray(path.read_bytes())
        with zipfile.ZipFile(path) as archive:
            members = archive.infolist()
            start = archive.start_dir
            local = members[index].header_offset
            self.assertTrue(all(info.extra == b'' for info in members))
        self.assertEqual(data[local:local + 4], b'PK\x03\x04')
        name_length = int.from_bytes(data[local + 26:local + 28], 'little')
        self.assertEqual(data[local + 28:local + 30], b'\x00\x00')
        insert = local + 30 + name_length
        extra = b'\x0d\x00\x00\x00'  # Local Unix tag, NOT central metadata.
        data[local + 28:local + 30] = len(extra).to_bytes(2, 'little')
        data[insert:insert] = extra
        cursor = start + len(extra)
        for _ in members:
            self.assertEqual(data[cursor:cursor + 4], b'PK\x01\x02')
            offset = int.from_bytes(data[cursor + 42:cursor + 46], 'little')
            if offset >= insert:
                data[cursor + 42:cursor + 46] = (offset + len(extra)).to_bytes(4, 'little')
            lengths = [int.from_bytes(data[cursor + p:cursor + p + 2], 'little') for p in (28, 30, 32)]
            cursor += 46 + sum(lengths)
        self.assertEqual(data[cursor:cursor + 4], b'PK\x05\x06')
        data[cursor + 16:cursor + 20] = (start + len(extra)).to_bytes(4, 'little')
        path.write_bytes(data)
        return local

    def test_local_only_zip_extra_contract(self):
        self.stage()
        path = self.staged / release.PORTABLE_ZIP
        original = path.read_bytes()
        original_sha = release.hash_file(path)
        accepted_before = self.acceptance()
        release.portable_verify(self.staged, self.freeze)
        self.positive()
        for index in range(3):
            with self.subTest(index=index):
                path.write_bytes(original)
                with zipfile.ZipFile(path) as archive:
                    payloads = {info.filename: archive.read(info) for info in archive.infolist()}
                local = self.zip_with_local_only_extra(path, index)
                with zipfile.ZipFile(path) as archive:
                    self.assertEqual(len(archive.infolist()), 3)
                    self.assertTrue(all(info.extra == b'' for info in archive.infolist()))
                    self.assertEqual({info.filename: archive.read(info) for info in archive.infolist()}, payloads)
                changed_sha = release.hash_file(path)
                self.assertNotEqual(changed_sha, original_sha)
                self.assertEqual(int.from_bytes(path.read_bytes()[local + 28:local + 30], 'little'), 4)
                manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
                (self.staged / 'release.json').write_text(json.dumps(manifest), encoding='utf-8')
                with self.assertRaisesRegex(ValueError, 'Portable ZIP local header extra') as rejected:
                    release.portable_verify(self.staged, self.freeze)
                type(self).negative_cases += 1
                print('LOCAL_EXTRA_REPRO ' + json.dumps({'member': index, 'accepted': False,
                      'error': str(rejected.exception),
                      'centralExtraEmpty': True, 'localExtraBytes': 4, 'payloadsUnchanged': True,
                      'originalZipSha256': original_sha, 'changedZipSha256': changed_sha}))
                stale = copy.deepcopy(accepted_before)
                stale['stagedManifestSha256'] = release.hash_file(self.staged / 'release.json')
                stale_file = self.write_json('.tools/stale-acceptance.json', stale)
                with self.rejected():
                    release.portable_acceptance(stale_file, self.frozen, release.hash_file(self.freeze))

    def test_invalid_local_zip_headers_rejected(self):
        self.stage()
        path = self.staged / release.PORTABLE_ZIP
        original = path.read_bytes()
        with zipfile.ZipFile(path) as archive:
            local = archive.infolist()[0].header_offset
            central = archive.start_dir
        for variant in ('signature', 'truncated-fixed-header', 'truncated-filename',
                        'filename', 'flags', 'compression', 'crc', 'compressed-size', 'file-size'):
            with self.subTest(variant=variant):
                data = bytearray(original)
                if variant == 'signature':
                    data[local:local + 4] = b'BAD!'
                elif variant == 'truncated-fixed-header':
                    data[central + 42:central + 46] = (len(data) - 10).to_bytes(4, 'little')
                elif variant == 'truncated-filename':
                    data[local + 26:local + 28] = (65535).to_bytes(2, 'little')
                elif variant == 'filename':
                    data[local + 30] = ord('x')
                else:
                    field = {'flags': 6, 'compression': 8, 'crc': 14,
                             'compressed-size': 18, 'file-size': 22}[variant]
                    data[local + field] ^= 1
                path.write_bytes(data)
                manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
                (self.staged / 'release.json').write_text(json.dumps(manifest), encoding='utf-8')
                with self.assertRaisesRegex(ValueError, 'Portable ZIP local header') as rejected:
                    release.portable_verify(self.staged, self.freeze)
                type(self).negative_cases += 1
                print('LOCAL_HEADER_REJECTION ' + json.dumps({'variant': variant,
                      'error': str(rejected.exception)}))

    def test_zip_untrusted_extra_metadata_rejected(self):
        self.stage()
        path = self.staged / release.PORTABLE_ZIP
        for variant in ('member-extra', 'member-comment', 'archive-comment', 'dos-directory'):
            with zipfile.ZipFile(path, 'w') as archive:
                for name in release.PORTABLE_PAYLOAD:
                    info = zipfile.ZipInfo(name)
                    if variant == 'member-extra':
                        info.extra = b'\x0d\x00\x00\x00'  # Untrusted Unix link metadata tag.
                    elif variant == 'member-comment':
                        info.comment = b'untrusted metadata'
                    elif variant == 'dos-directory':
                        info.external_attr = (stat.S_IFREG | 0o644) << 16 | 0x10
                    archive.writestr(info, (self.build / name).read_bytes())
                archive.writestr('README.txt', release.PORTABLE_README)
                if variant == 'archive-comment':
                    archive.comment = b'untrusted archive metadata'
            manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
            (self.staged / 'release.json').write_text(json.dumps(manifest), encoding='utf-8')
            with self.subTest(variant=variant), self.rejected():
                release.portable_verify(self.staged, self.freeze)

    def test_changed_acceptance_evidence_and_freeze_rejected(self):
        self.stage()
        acceptance = self.accept_file()
        evidence = self.root / '.tools/evidence/nativeGui.json'
        evidence.write_bytes(b'changed evidence')
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)
        self.assertFalse(self.final.exists())
        acceptance = self.accept_file()
        self.freeze.write_text(self.freeze.read_text(encoding='utf-8') + ' ', encoding='utf-8')
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)
        self.assertFalse(self.final.exists())

    def test_changed_staged_manifest_bytes_and_zip_sha_rejected(self):
        self.stage()
        acceptance = self.accept_file()
        manifest_path = self.staged / 'release.json'
        original = manifest_path.read_bytes()
        manifest_path.write_bytes(original + b' ')
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)
        manifest_path.write_bytes(original)
        # Same payload, different ZIP container: acceptance must bind fullfile SHA.
        with zipfile.ZipFile(self.staged / release.PORTABLE_ZIP, 'w', zipfile.ZIP_STORED) as archive:
            for name in release.PORTABLE_PAYLOAD:
                archive.writestr(name, (self.build / name).read_bytes())
            archive.writestr('README.txt', release.PORTABLE_README)
        manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
        manifest_path.write_text(json.dumps(manifest), encoding='utf-8')
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)
        self.assertFalse(self.final.exists())

    def test_final_tampered_acceptance_or_payload_rejected(self):
        self.stage()
        acceptance = self.accept_file()
        release.portable_finalize(self.freeze, acceptance)
        original = (self.final / 'acceptance.json').read_bytes()
        (self.final / 'acceptance.json').write_bytes(original + b' ')
        with self.rejected():
            release.portable_verify(self.final, self.freeze, acceptance, published=True)
        (self.final / 'acceptance.json').write_bytes(original)
        (self.final / 'classic-desktop.exe').write_bytes(b'changed-final-exe')
        with self.rejected():
            release.portable_verify(self.final, self.freeze, published=True)

    def test_acceptance_cannot_use_stage_as_independent_evidence(self):
        self.stage()
        bad = self.acceptance()
        path = self.staged / 'classic-desktop.exe'
        bad['checks']['nativeGui']['evidence'] = [release.portable_record(path, path.relative_to(self.root).as_posix())]
        acceptance = self.write_json('.tools/acceptance.json', bad)
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)

    def test_hardlink_payload_and_ancestor_reparse_rejected(self):
        target = self.build / 'classic-desktop.exe'
        alias = self.build / 'hardlink-alias'
        try:
            os.link(target, alias)
        except OSError as exc:
            self.skipTest('Native hardlink unavailable: ' + str(exc))
        with self.rejected():
            self.stage()
        alias.unlink()
        real_lstat = Path.lstat
        ancestor = self.build.parent
        def marked(path, *args, **kwargs):
            result = real_lstat(path, *args, **kwargs)
            if path == ancestor:
                class Marked:
                    st_mode = result.st_mode
                    st_file_attributes = 0x400
                return Marked()
            return result
        with patch.object(Path, 'lstat', marked), self.rejected():
            self.stage()

    @unittest.skipUnless(os.name == 'nt', 'Native Windows junction test')
    def test_native_windows_junction_ancestor_rejected(self):
        import _winapi
        alias = self.root / 'junction-alias'
        _winapi.CreateJunction(str(self.build), str(alias))
        try:
            with self.rejected():
                release.portable_stage(self.freeze, alias)
        finally:
            alias.rmdir()

    def test_native_symlink_file_and_directory_rejected(self):
        target = self.build / 'classic-desktop.exe'
        renamed = self.build / 'original-exe'
        target.rename(renamed)
        try:
            target.symlink_to(renamed)
        except OSError as exc:
            renamed.rename(target)
            self.skipTest('Native symlink requires Windows developer mode/privilege: ' + str(exc))
        with self.rejected():
            self.stage()
        target.unlink()
        renamed.rename(target)
        alias = self.root / 'directory-alias'
        alias.symlink_to(self.build, target_is_directory=True)
        with self.rejected():
            release.portable_stage(self.freeze, alias)
        alias.unlink()


class Portable0609Tests(unittest.TestCase):
    """Temporary fake-root bytes ONLY; never real QA, GO, GUI or publication."""
    negative_cases = 0
    write = PortableTests.write
    write_json = PortableTests.write_json
    rejected = PortableTests.rejected

    def setUp(self):
        PortableTests.setUp(self)
        self.cfg = release.portable_config('0.60.9')
        self.old_frozen = copy.deepcopy(self.frozen)
        self.write_metadata('0.60.9')
        required = release.portable_required_sources(self.cfg)
        for name in required:
            if not (self.root / name).exists():
                self.write(name, ('SYNTHETIC 0609 PUBLIC SOURCE ONLY: ' + name).encode())
        self.frozen = {'schema': 1, **self.cfg['identity'],
                       'sourceMetadata': dict(self.cfg['sourceMetadata']),
                       'candidateFiles': [release.portable_record(self.build / n)
                                          for n in release.PORTABLE_PAYLOAD],
                       'source': {'complete': True, 'files': [
                           release.portable_record(self.root / n, n) for n in sorted(required)]}}
        self.refresh(self.frozen)
        self.freeze = self.write_json('.tools/synthetic-0609-freeze.json', self.frozen)
        self.staged, self.final = release.portable_locations(self.cfg)
        self.refresh(self.old_frozen, rehash=True)
        self.old_freeze = self.write_json('.tools/synthetic-0608-freeze.json', self.old_frozen)

    def write_metadata(self, version):
        self.write_json('apps/desktop/src-tauri/tauri.conf.json', {
            'version': version, 'productName': '旧日炉石',
            'identifier': 'local.olddays.hearthstone'})
        self.write_json('apps/desktop/package.json', {'version': version})
        self.write_json('apps/desktop/package-lock.json', {
            'version': version, 'packages': {'': {'version': version}}})
        self.write('apps/desktop/src-tauri/Cargo.toml',
                   ('[package]\nversion = "' + version + '"\n').encode())
        self.write('apps/desktop/src-tauri/Cargo.lock',
                   ('[[package]]\nname = "classic-desktop"\nversion = "' + version + '"\n').encode())

    def refresh(self, frozen, rehash=False):
        source = frozen['source']
        if rehash:
            source['files'] = [release.portable_record(self.root / r['file'], r['file'])
                               for r in source['files']]
        source['fingerprint'] = release.portable_source_fingerprint(source['files'])
        return frozen

    def stage(self):
        return release.portable_stage(self.freeze, self.build)

    def acceptance_for(self, cfg, frozen, freeze, staged):
        checks = {}
        for name in ('releaseProfile', 'nativeGui'):
            evidence = self.write('.tools/evidence/' + cfg['identity']['version'] + '-' + name,
                                  b'SYNTHETIC TEST ONLY; NO REAL NATIVE ACCEPTANCE')
            checks[name] = {'passed': True, 'complete': True, 'verified': True, 'exitCode': 0,
                            'evidence': [release.portable_record(
                                evidence, evidence.relative_to(self.root).as_posix())]}
        manifest = release.portable_json(staged / 'release.json')
        return {'schema': 1, **cfg['identity'], 'passed': True, 'complete': True,
                'verified': True, 'freezeSha256': release.hash_file(freeze),
                'sourceFingerprint': frozen['source']['fingerprint'],
                'stagedManifestSha256': release.hash_file(staged / 'release.json'),
                'candidateFullfileSHA256': {r['file']: r['sha256'] for r in manifest['files']},
                'checks': checks}

    def accept_file(self):
        return self.write_json('.tools/synthetic-0609-acceptance.json', self.acceptance_for(
            self.cfg, self.frozen, self.freeze, self.staged))

    def test_0609_synthetic_unsigned_roundtrip_and_readme(self):
        self.stage()
        original = (self.staged / 'release.json').read_bytes()
        manifest = release.portable_verify(self.staged, self.freeze)
        self.assertEqual(manifest['version'], '0.60.9')
        self.assertEqual(manifest['sourceMetadata'], dict(self.cfg['sourceMetadata']))
        self.assertFalse(manifest['published'])
        self.assertFalse(manifest['signed'])
        self.assertFalse(manifest['installer'])
        with zipfile.ZipFile(self.staged / self.cfg['zip']) as archive:
            self.assertEqual(set(archive.namelist()), set(release.PORTABLE_PAYLOAD) | {'README.txt'})
            self.assertEqual(archive.read('README.txt'), self.cfg['readme'])
            for name in release.PORTABLE_PAYLOAD:
                self.assertEqual(archive.read(name), (self.build / name).read_bytes())
        acceptance = self.accept_file()
        release.portable_finalize(self.freeze, acceptance)
        final = release.portable_verify(self.final, self.freeze, acceptance, published=True)
        self.assertTrue(final['published'])  # Synthetic contract result, NOT actual publication.
        self.assertEqual((self.staged / 'release.json').read_bytes(), original)
        self.assertEqual((self.final / 'stage-release.json').read_bytes(), original)
        self.assertEqual((self.final / 'acceptance.json').read_bytes(), acceptance.read_bytes())

    def test_0609_cli_routes_all_three_actions(self):
        def cli(*args):
            with patch.object(release.sys, 'argv', ['package_release.py', *args]):
                release.main()
        cli('portable-stage', '--freeze', str(self.freeze), '--build-dir', str(self.build))
        cli('portable-verify', '--freeze', str(self.freeze), '--staged')
        acceptance = self.accept_file()
        cli('portable-finalize', '--freeze', str(self.freeze), '--acceptance', str(acceptance))
        cli('portable-verify', '--freeze', str(self.freeze), '--acceptance', str(acceptance))
        self.assertFalse(release.portable_locations()[0].exists())

    def test_0609_each_of_16_public_inputs_is_required(self):
        expected = {release.PORTABLE_0609_REVIEWED_ROOT + 'native-runtime-r1/' + n
                    for n in (*release.PORTABLE_RUNTIME_FILES, 'MANIFEST.json')}
        expected.add(release.PORTABLE_0609_REVIEWED_ROOT + 'native-go-r1/CANDIDATE-BINDING.json')
        self.assertEqual(len(release.PORTABLE_RUNTIME_FILES), 14)
        self.assertEqual(len(expected), 16)
        self.assertEqual(self.cfg['publicSourceTools'], expected)
        self.assertEqual(self.cfg['requiredPublicInputs'], expected)
        for name in sorted(expected):
            bad = copy.deepcopy(self.frozen)
            bad['source']['files'] = [r for r in bad['source']['files'] if r['file'] != name]
            self.write_json(str(self.freeze.relative_to(self.root)), self.refresh(bad))
            with self.subTest(missing=name), self.assertRaisesRegex(ValueError, 'Incomplete portable source inventory'):
                self.stage()
        self.assertFalse(release.RELEASES.exists())

    def test_0609_each_cumulative_source_and_identity_file_is_required(self):
        names = ['content/cards/classic-4944-classes-v48.json',
                 'content/releases/classic-4944-classes-v48.json',
                 'content/batches/classic-4944-classes-v48.json', 'scripts/card_batch.py',
                 'scripts/native_portable.py', 'scripts/native_portable.ps1',
                 'content/cards/classic-4944-classes-v47.json',
                 'content/releases/classic-4944-classes-v47.json', 'scripts/build_classic_v47.py',
                 'apps/desktop/package.json', 'apps/desktop/package-lock.json',
                 'apps/desktop/src-tauri/tauri.conf.json', 'apps/desktop/src-tauri/Cargo.toml',
                 'apps/desktop/src-tauri/Cargo.lock']
        for name in names:
            bad = copy.deepcopy(self.frozen)
            bad['source']['files'] = [r for r in bad['source']['files'] if r['file'] != name]
            self.write_json(str(self.freeze.relative_to(self.root)), self.refresh(bad))
            with self.subTest(missing=name), self.rejected():
                self.stage()
        self.assertFalse(release.RELEASES.exists())

    def test_0609_five_metadata_files_six_versions_and_identifier_must_match(self):
        cases = [('apps/desktop/package.json', 'version'),
                 ('apps/desktop/package-lock.json', 'version'),
                 ('apps/desktop/package-lock.json', 'root'),
                 ('apps/desktop/src-tauri/tauri.conf.json', 'version'),
                 ('apps/desktop/src-tauri/tauri.conf.json', 'identifier'),
                 ('apps/desktop/src-tauri/Cargo.toml', 'cargo'),
                 ('apps/desktop/src-tauri/Cargo.lock', 'cargo')]
        for name, kind in cases:
            original = (self.root / name).read_bytes()
            if kind == 'cargo':
                changed = original.replace(b'0.60.9', b'0.60.8')
            else:
                data = json.loads(original)
                if kind == 'root':
                    data['packages']['']['version'] = '0.60.8'
                else:
                    data[kind] = 'wrong.identifier' if kind == 'identifier' else '0.60.8'
                changed = json.dumps(data).encode()
            self.write(name, changed)
            bad = self.refresh(copy.deepcopy(self.frozen), rehash=True)
            self.write_json(str(self.freeze.relative_to(self.root)), bad)
            with self.subTest(file=name, field=kind), self.rejected():
                self.stage()
            self.write(name, original)
        self.assertFalse(release.RELEASES.exists())

    def test_0609_current_0608_metadata_stays_failclosed_even_with_rehashed_source(self):
        self.write_metadata('0.60.8')
        bad = self.refresh(copy.deepcopy(self.frozen), rehash=True)
        self.write_json(str(self.freeze.relative_to(self.root)), bad)
        with self.assertRaisesRegex(ValueError, 'Portable desktop metadata/version mismatch'):
            self.stage()
        self.assertFalse(release.RELEASES.exists())

    def test_0609_strict_identity_schema_and_source_metadata(self):
        mutations = [('version', '0.60.8'), ('version', '0.60.7'), ('version', '0.61.0'),
                     ('version', []), ('version', None), ('schema', True), ('schema', 1.0),
                     ('contentRelease', 'classic-4944-classes-v46'),
                     ('ruleset', 'classic-slice-rules-v108'), ('rng', 'other'),
                     ('contentDigest', release.PORTABLE_IDENTITY['contentDigest']),
                     ('profile', 'other'), ('applicationIdentifier', 'other'),
                     ('sourceMetadata', {'engineRevision': 'engine-slice-v108', 'abilityLevel': 117}),
                     ('sourceMetadata', {'engineRevision': 'engine-slice-v110', 'abilityLevel': 119.0}),
                     ('sourceMetadata', {'engineRevision': 'engine-slice-v110', 'abilityLevel': True}),
                     ('sourceMetadata', {'engineRevision': 'engine-slice-v110', 'abilityLevel': 119,
                                         'unapproved': True})]
        for key, value in mutations:
            bad = copy.deepcopy(self.frozen)
            bad[key] = value
            self.write_json(str(self.freeze.relative_to(self.root)), bad)
            with self.subTest(field=key, value=value), self.rejected():
                self.stage()
        self.assertFalse(release.RELEASES.exists())

    def test_0609_source_private_unknown_helpers_and_old_root_are_rejected(self):
        forbidden = [release.PORTABLE_0609_REVIEWED_ROOT + 'native-runtime-r1/privatepayload.json',
                     release.PORTABLE_0609_REVIEWED_ROOT + 'native-runtime-r1/runner.mjs.bak',
                     release.PORTABLE_0609_REVIEWED_ROOT + 'source-manifest.json',
                     release.PORTABLE_0609_REVIEWED_ROOT + 'native/loader-diagnostic/inspect-manifest.mjs',
                     release.PORTABLE_REVIEWED_ROOT + 'native-runtime-r1/runner.mjs',
                     'apps/desktop/dist/assets/privatepayload.js', '../outside', 'a:stream']
        for name in forbidden:
            bad = copy.deepcopy(self.frozen)
            bad['source']['files'].append({'file': name, 'bytes': 1, 'sha256': '0' * 64})
            self.write_json(str(self.freeze.relative_to(self.root)), self.refresh(bad))
            with self.subTest(path=name), self.rejected():
                self.stage()
        new_name = next(iter(self.cfg['publicSourceTools']))
        with self.rejected():
            release.portable_source_name(new_name)  # Default 0608 must NOT gain a global union.
        for name in release.PORTABLE_PUBLIC_SOURCE_TOOLS:
            with self.subTest(old_public=name), self.rejected():
                release.portable_source_name(name, self.cfg)
        self.assertFalse(release.RELEASES.exists())

    def test_0609_changed_source_candidate_incomplete_and_bad_fingerprint_rejected(self):
        cases = ('changed-source', 'changed-exe', 'missing-dll', 'incomplete', 'fingerprint')
        for kind in cases:
            bad = copy.deepcopy(self.frozen)
            changed = None
            if kind in ('changed-source', 'changed-exe', 'missing-dll'):
                name = {'changed-source': 'AGENTS.md', 'changed-exe': '.tools/frozen-build/classic-desktop.exe',
                        'missing-dll': '.tools/frozen-build/WebView2Loader.dll'}[kind]
                changed = (name, (self.root / name).read_bytes())
                if kind == 'missing-dll':
                    (self.root / name).unlink()  # Test-owned synthetic fixture only.
                else:
                    self.write(name, b'CHANGED SYNTHETIC BYTES')
            elif kind == 'incomplete':
                bad['source']['complete'] = False
            else:
                bad['source']['fingerprint'] = '0' * 64
            self.write_json(str(self.freeze.relative_to(self.root)), bad)
            with self.subTest(case=kind), self.rejected():
                self.stage()
            if changed:
                self.write(*changed)
        self.assertFalse(release.RELEASES.exists())

    def test_0609_acceptance_exact_binding_and_true_native_zero_required(self):
        self.stage()
        good = self.acceptance_for(self.cfg, self.frozen, self.freeze, self.staged)
        mutations = [('version', '0.60.8'), ('contentDigest', 'sha256:' + '0' * 64),
                     ('passed', 1), ('complete', False), ('verified', False),
                     ('schema', True), ('freezeSha256', '0' * 64),
                     ('sourceFingerprint', '0' * 64), ('stagedManifestSha256', '0' * 64),
                     ('candidateFullfileSHA256', {n: r for n, r in good['candidateFullfileSHA256'].items()
                                                 if n != self.cfg['zip']}), ('checks', {})]
        for key, value in mutations:
            bad = copy.deepcopy(good)
            bad[key] = value
            p = self.write_json('.tools/synthetic-bad-acceptance.json', bad)
            with self.subTest(field=key), self.rejected():
                release.portable_finalize(self.freeze, p)
        for key, value in [('exitCode', False), ('exitCode', 1), ('evidence', []), ('complete', False)]:
            bad = copy.deepcopy(good)
            bad['checks']['nativeGui'][key] = value
            p = self.write_json('.tools/synthetic-bad-check.json', bad)
            with self.subTest(check=key), self.rejected():
                release.portable_finalize(self.freeze, p)
        self.assertFalse(self.final.exists())

    def test_0609_zip_each_payload_and_readme_rejected_even_rehashed_manifest(self):
        self.stage()
        for changed in (*release.PORTABLE_PAYLOAD, 'README.txt'):
            with zipfile.ZipFile(self.staged / self.cfg['zip'], 'w', zipfile.ZIP_DEFLATED) as archive:
                for name in release.PORTABLE_PAYLOAD:
                    archive.writestr(name, b'TAMPERED' if name == changed else (self.build / name).read_bytes())
                archive.writestr('README.txt', b'TAMPERED' if changed == 'README.txt' else self.cfg['readme'])
            manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
            self.write_json(str((self.staged / 'release.json').relative_to(self.root)), manifest)
            with self.subTest(member=changed), self.rejected():
                release.portable_verify(self.staged, self.freeze)

    def test_0609_full_zip_sha_and_staged_manifest_bytes_bind_acceptance(self):
        self.stage()
        acceptance = self.accept_file()
        original = (self.staged / 'release.json').read_bytes()
        self.write(str((self.staged / 'release.json').relative_to(self.root)), original + b' ')
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)
        self.write(str((self.staged / 'release.json').relative_to(self.root)), original)
        with zipfile.ZipFile(self.staged / self.cfg['zip'], 'w', zipfile.ZIP_STORED) as archive:
            for name in release.PORTABLE_PAYLOAD:
                archive.writestr(name, (self.build / name).read_bytes())
            archive.writestr('README.txt', self.cfg['readme'])
        manifest = release.portable_manifest(self.frozen, release.hash_file(self.freeze), self.staged)
        self.write_json(str((self.staged / 'release.json').relative_to(self.root)), manifest)
        release.portable_verify(self.staged, self.freeze)
        with self.rejected():
            release.portable_finalize(self.freeze, acceptance)
        self.assertFalse(self.final.exists())

    def test_0609_evidence_drift_and_stage_owned_evidence_rejected(self):
        self.stage()
        good = self.acceptance_for(self.cfg, self.frozen, self.freeze, self.staged)
        evidence = good['checks']['nativeGui']['evidence'][0]['file']
        self.write(evidence, b'CHANGED SYNTHETIC EVIDENCE')
        p = self.write_json('.tools/synthetic-evidence-drift.json', good)
        with self.rejected():
            release.portable_finalize(self.freeze, p)
        good = self.acceptance_for(self.cfg, self.frozen, self.freeze, self.staged)
        name = str((self.staged / 'release.json').relative_to(self.root).as_posix())
        good['checks']['nativeGui']['evidence'] = [release.portable_record(self.root / name, name)]
        p = self.write_json('.tools/synthetic-stage-evidence.json', good)
        with self.rejected():
            release.portable_finalize(self.freeze, p)
        self.assertFalse(self.final.exists())

    def test_0609_existing_outputs_and_failed_stage_are_retained(self):
        for folder in (self.staged, self.final, release.RELEASES / '.0.60.9-stage'):
            folder.mkdir(parents=True)
            sentinel = folder / 'SYNTHETIC-DO-NOT-OVERWRITE'
            sentinel.write_bytes(b'KEEP')
            with self.subTest(folder=str(folder)), self.rejected():
                self.stage()
            self.assertEqual(sentinel.read_bytes(), b'KEEP')
            sentinel.unlink()  # Test-owned fixture cleanup, never real release artifacts.
            folder.rmdir()
        with patch.object(release, 'portable_copy', side_effect=OSError('synthetic 0609 copy failure')):
            with self.rejected():
                self.stage()
        self.assertTrue(self.staged.exists())
        with self.rejected():
            self.stage()

    def test_0608_0609_alternation_keeps_configs_paths_and_contracts_separate(self):
        old_cfg = release.portable_config()
        self.assertEqual(set(release.PORTABLE_CONFIGS), {'0.60.8', '0.60.9', '0.60.10', '0.60.11', '0.60.12', '0.60.13', '0.60.14', '0.60.15', '0.60.16', '0.60.17', '0.60.18', '0.60.19', '0.60.20', '0.60.21', '0.60.22', '0.60.23', '0.60.24', '0.60.25', '0.60.26','0.60.27','0.60.28','0.60.29'})
        for version in ('0.60.24', '0.60.25', '0.60.26','0.60.27','0.60.28','0.60.29'):
            tavern = release.portable_config(version)
            self.assertTrue(tavern['zip'].startswith('旧日酒馆_'))
            self.assertIn('旧日酒馆'.encode(), tavern['readme'])
            self.assertNotIn('apps/desktop/src/DeckReference.tsx', release.portable_required_sources(tavern))
        current = release.portable_config('0.60.10')
        self.assertEqual(current['identity']['ruleset'], 'classic-slice-rules-v110')
        self.assertIn(b'0.60.10', current['readme'])
        self.assertNotEqual(current['zip'], self.cfg['zip'])
        self.assertEqual(old_cfg['zip'], release.PORTABLE_ZIP)
        self.assertEqual(old_cfg['readme'], release.PORTABLE_README)
        self.assertEqual(dict(old_cfg['identity']), release.PORTABLE_IDENTITY)
        self.assertEqual(old_cfg['requiredPublicInputs'], frozenset())
        self.assertEqual(len(old_cfg['publicSourceTools']), 19)
        with self.rejected():
            release.portable_stage(self.freeze, self.build, cfg=old_cfg)
        self.stage()
        old_staged, old_final = release.portable_locations()
        release.portable_stage(self.old_freeze, self.build)
        for cfg, frozen, freeze, staged, final in (
                (self.cfg, self.frozen, self.freeze, self.staged, self.final),
                (old_cfg, self.old_frozen, self.old_freeze, old_staged, old_final)):
            manifest = release.portable_verify(staged, freeze)
            self.assertEqual(manifest['version'], cfg['identity']['version'])
            self.assertTrue((staged / cfg['zip']).exists())
            acceptance = self.write_json('.tools/synthetic-' + cfg['identity']['version'] + '-accepted.json',
                                         self.acceptance_for(cfg, frozen, freeze, staged))
            release.portable_finalize(freeze, acceptance)
            self.assertEqual(release.portable_verify(final, freeze, published=True)['version'],
                             cfg['identity']['version'])
        release.portable_verify(self.final, self.freeze, published=True)
        release.portable_verify(old_final, self.old_freeze, published=True)
        self.assertIs(release.portable_config(), old_cfg)
        with self.assertRaises(TypeError):
            self.cfg['identity']['version'] = '0.61.0'


class FrozenSourceCatalogTests(unittest.TestCase):
    """Names only: read the two parent-public metadata JSONs, never their payloads."""
    def test_frozen_source_catalog_policy(self):
        root = SCRIPT.resolve().parents[1]
        reviewed = root / '.tools/warlock-next/release-0608-1794834098115'
        catalog = reviewed / 'native-release-2/INPUT-PATHS.json'
        manifest = reviewed / 'native-runtime-r1/MANIFEST.json'
        if not catalog.is_file() or not manifest.is_file():
            self.skipTest('Optional parent-frozen public path catalog not present')
        absolute = json.loads(catalog.read_text(encoding='utf-8'))
        runtime = json.loads(manifest.read_text(encoding='utf-8'))['runtimeFiles']
        self.assertEqual(len(absolute), 775)
        self.assertEqual(len(runtime), 14)
        names = []
        for item in absolute:
            path = Path(item)
            self.assertTrue(path.is_absolute())
            self.assertTrue(path.is_relative_to(root))
            names.append(path.relative_to(root).as_posix())
        prefix = '.tools/warlock-next/release-0608-1794834098115/'
        extras = [prefix + 'native-runtime-r1/' + name for name in runtime]
        extras += [prefix + 'native-runtime-r1/MANIFEST.json',
                   prefix + 'native-go-r1/CANDIDATE-BINDING.json']
        rejected = []
        rejected_extras = []
        policy = release.portable_source_name
        for target, entries in ((rejected, names), (rejected_extras, extras)):
            for name in entries:
                try:
                    policy(name)
                except ValueError:
                    target.append(name)
        self.assertEqual(rejected, [])
        self.assertEqual(rejected_extras, [])
        self.assertEqual({name for name in names + extras if name.startswith('.tools/')},
                         release.PORTABLE_PUBLIC_SOURCE_TOOLS)
        print('SOURCE_CATALOG_POLICY ' + json.dumps({'phase': 'after',
              'catalog': len(names), 'accepted': len(names) - len(rejected),
              'rejected': rejected, 'publicRuntimeAndBinding': len(extras),
              'publicRuntimeAndBindingRejected': rejected_extras,
              'uniqueBindingNames': len(set(names + extras)), 'payloadFilesRead': 0}, indent=2))


if __name__ == '__main__':
    unittest.main()
