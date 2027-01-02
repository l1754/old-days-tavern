"""Fail-closed desktop release packaging. Never builds, signs or runs acceptance.

Historical signed/NSIS: preflight | inventory | stage | finalize | verify VERSION
(unchanged explicit --fingerprint gate). Independent bounded unsigned profile:
portable-stage --freeze JSON --build-dir DIR; portable-finalize --freeze JSON
--acceptance JSON; portable-verify --freeze JSON [--staged] [--acceptance JSON].
Unsigned stage is published=false; only bound, verified acceptance permits final.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import stat
import sys
import tempfile
from types import MappingProxyType
import zipfile

ROOT = Path(__file__).resolve().parents[1]
RELEASES = ROOT / 'artifacts' / 'releases'
VERSION_RE = re.compile(r'^[0-9]+\.[0-9]+\.[0-9]+$')
FINGERPRINT_RE = re.compile(r'^[0-9A-Fa-f]{40}$')
ROOT_FILES = ('AGENTS.md', 'README.md', '.gitignore', 'Cargo.toml',
              'Cargo.lock', 'rust-toolchain.toml')
ROOT_DIRS = ('apps', 'crates', 'content', 'docs', 'scripts')
REQUIRED = set(ROOT_FILES) | {
    'apps/desktop/package.json', 'apps/desktop/package-lock.json',
    'apps/desktop/src-tauri/Cargo.toml', 'apps/desktop/src-tauri/Cargo.lock',
    'apps/desktop/src-tauri/tauri.conf.json', 'scripts/package_release.py',
    'scripts/test_package_release.py', 'scripts/qa_classic_druid_desktop.mjs',
    'docs/RELEASE_059.md', 'docs/RELEASE_0591.md',
}
def required_sources(version=None):
    version = metadata()[0] if version is None else version
    if not VERSION_RE.fullmatch(version):
        fail('Invalid inventory version')
    hunter_complete = tuple(map(int, version.split('.'))) >= (0, 60, 0)
    required = set(REQUIRED)
    if hunter_complete:
        required.update(('docs/BATCH_CLASSIC_V43.md', 'docs/RELEASE_060.md',
                         'scripts/run_release060_qa.ps1', 'scripts/qa_release060_desktop.mjs'))
    for number in range(24, 44 if hunter_complete else 34):
        for prefix in ('content/cards', 'content/releases'):
            required.add(f'{prefix}/classic-4944-classes-v{number}.json')
        required.add(f'scripts/build_classic_v{number}.py')
    return required


DENIED_PARTS = {'.git', '.tools', 'artifacts', 'assets', 'node_modules', 'target',
                'dist', 'gen', '__pycache__', '.cache', '.pytest_cache', '.venv', '.aws', '.codex', 'saves', 'userdata'}
DENIED_NAMES = re.compile(r'(^\.env($|\.)|\.(pem|key|pfx|p12|sqlite|db)$|'
                          r'^(secrets?|credentials?|private.?key|token|password)(\.[^.]+)?$|'
                          r'^id_(rsa|dsa|ecdsa|ed25519)(\..*)?$)', re.I)


def fail(message):
    raise ValueError(message)


def run_git(*args, env=None):
    result = subprocess.run(['git', '-C', str(ROOT), *args], env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode:
        fail('git ' + ' '.join(args[:2]) + ': ' + result.stderr.decode('utf-8', 'replace'))
    return result.stdout


def safe_name(name):
    if not isinstance(name, str) or not name or '\\' in name or '\x00' in name:
        fail('Unsafe ZIP member: ' + repr(name))
    path = PurePosixPath(name)
    if path.is_absolute() or any(p in ('', '.', '..') for p in name.split('/')) or ':' in name:
        fail('Unsafe ZIP member: ' + repr(name))
    if any(p.lower() in DENIED_PARTS for p in path.parts) or any(DENIED_NAMES.search(p) for p in path.parts):
        fail('Forbidden source path: ' + name)
    return name


def source_paths(version=None):
    # Collect tracked, modified and untracked non-ignored files without altering the user's index.
    args = ['ls-files', '-co', '--exclude-standard', '-z', '--', *ROOT_FILES, *ROOT_DIRS]
    candidates = set(run_git(*args).decode('utf-8', 'surrogateescape').split('\x00')) - {''}
    # Generated/cache trees may be tracked; omit them rather than aborting the audit.
    names = sorted(name for name in candidates
                   if not any(part.lower() in DENIED_PARTS for part in PurePosixPath(name).parts))
    for name in names:
        safe_name(name)
        path = ROOT / name
        if path.is_symlink() or not path.is_file() or not path.resolve().is_relative_to(ROOT.resolve()):
            fail('Non-regular or escaping source: ' + name)
    missing = required_sources(version) - set(names)
    if missing:
        fail('Missing source inventory: ' + ', '.join(sorted(missing)))
    return names


def metadata():
    conf = json.loads((ROOT / 'apps/desktop/src-tauri/tauri.conf.json').read_text(encoding='utf-8'))
    version, product = conf['version'], conf['productName']
    if not VERSION_RE.fullmatch(version) or product not in ('旧日炉石','旧日酒馆'):
        fail('Unexpected Tauri productName or version')
    package = json.loads((ROOT / 'apps/desktop/package.json').read_text(encoding='utf-8'))
    lock = json.loads((ROOT / 'apps/desktop/package-lock.json').read_text(encoding='utf-8'))
    cargo = (ROOT / 'apps/desktop/src-tauri/Cargo.toml').read_text(encoding='utf-8')
    cargo_version = re.search(r'^version\s*=\s*"([^"]+)"', cargo, re.M)
    if (not cargo_version or {cargo_version.group(1), package['version'], lock['version'],
                              lock['packages']['']['version']} != {version}):
        fail('Desktop versions disagree')
    if conf.get('identifier') != 'local.olddays.hearthstone':
        fail('Unexpected desktop identifier')
    cargo_lock = (ROOT / 'apps/desktop/src-tauri/Cargo.lock').read_text(encoding='utf-8')
    locked = re.search(r'name = "classic-desktop"\s+version = "([^"]+)"', cargo_lock)
    if not locked or locked.group(1) != version:
        fail('Desktop Cargo.lock version disagrees')
    return version, product


def names_for(version, product):
    base = f'{product}_{version}_x64'
    return ('classic-desktop.exe', 'WebView2Loader.dll', f'{base}-setup.exe',
            f'{base}-portable.zip', f'{product}_{version}-source.zip')


def hash_file(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def check_zip(path, expected=None):
    with zipfile.ZipFile(path) as archive:
        members = archive.infolist()
        names = []
        seen = set()
        for info in members:
            name = safe_name(info.filename[:-1] if info.is_dir() else info.filename)
            if info.filename in seen or (info.external_attr >> 16) & 0o170000 == 0o120000:
                fail('Duplicate or symlink ZIP member')
            seen.add(info.filename)
            if not info.is_dir():
                names.append(name)
        if expected is not None and set(names) != set(expected):
            fail('ZIP source inventory mismatch: ' + str(sorted(set(expected) - set(names))[:12]))
        if archive.testzip() is not None:
            fail('Corrupt ZIP member')
        return names


def source_zip(target, names):
    # Git creates blobs/tree from a temporary index, capturing the working source
    # including untracked v24-v33. Neither HEAD nor the real index is changed.
    with tempfile.TemporaryDirectory(prefix='release-index-') as temp:
        env = os.environ.copy()
        env['GIT_INDEX_FILE'] = str(Path(temp) / 'index')
        run_git('read-tree', '--empty', env=env)
        for start in range(0, len(names), 100):
            run_git('add', '--force', '--', *names[start:start + 100], env=env)
        staged = run_git('ls-files', '-z', env=env).decode('utf-8', 'surrogateescape').split('\x00')
        if set(staged) - {''} != set(names):
            fail('Isolated Git index differs from audited source list')
        tree = run_git('write-tree', env=env).decode('ascii').strip()
        run_git('archive', '--format=zip', '--output=' + str(target), tree, env=env)
    check_zip(target, names)


def require_build(version, product, build_dir):
    if build_dir is None:
        fail('Explicit --build-dir is required; never use the formal target/release')
    # One reviewed, version-scoped CARGO_TARGET_DIR under this workspace only.
    # Resolve before comparison to reject aliases, symlinks and the formal target.
    expected = ROOT.resolve() / '.tools' / 'release-builds' / version / 'target' / 'release'
    source = Path(build_dir).resolve(strict=True)
    if source != expected:
        fail('Unsafe --build-dir: use isolated .tools/release-builds/VERSION/target/release')
    exe, dll, installer, _, _ = names_for(version, product)
    paths = [source / exe, source / dll, source / 'bundle/nsis' / installer]
    for path in paths:
        if not path.is_file() or path.is_symlink() or path.stat().st_size == 0:
            fail('Missing build file (or stale installer filename): ' + str(path))
    return paths


def signature(path, fingerprint):
    if not FINGERPRINT_RE.fullmatch(fingerprint):
        fail('Explicit 40-character SHA1 certificate fingerprint required')
    if os.name != 'nt':
        fail('Authenticode validation requires Windows PowerShell')
    literal = str(path).replace(chr(39), chr(39) * 2)
    command = ("$s=Get-AuthenticodeSignature -LiteralPath '" + literal + "'; "
               'if (-not $s.SignerCertificate) { throw "Missing signature" }; '
               '@{Status=[string]$s.Status;Thumbprint=$s.SignerCertificate.Thumbprint} | ConvertTo-Json -Compress')
    result = subprocess.run(['powershell.exe', '-NoProfile', '-NonInteractive', '-Command', command],
                            capture_output=True, text=True)
    if result.returncode:
        fail('Signature validation failed: ' + result.stderr)
    info = json.loads(result.stdout)
    if info['Status'] != 'Valid' or info['Thumbprint'].upper() != fingerprint.upper():
        fail('Signature must be Valid with expected fingerprint: ' + path.name)


def stage(version, product, names, build_dir, fingerprint):
    missing = required_sources(version) - set(names)
    if missing:
        fail('Missing source inventory: ' + ', '.join(sorted(missing)))
    if not fingerprint or not FINGERPRINT_RE.fullmatch(fingerprint):
        fail('Explicit --fingerprint with 40 hex digits required for stage')
    exe, dll, installer, _, source = names_for(version, product)
    built = require_build(version, product, build_dir)
    staged = RELEASES / f'.{version}-stage'
    final = RELEASES / version
    if staged.exists() or final.exists():
        fail('Unsafe overwrite: staging or final release already exists')
    for path in (built[0], built[2]):
        signature(path, fingerprint)
    RELEASES.mkdir(parents=True, exist_ok=True)
    # Exclusive create; clean up only a directory created by this invocation.
    staged.mkdir(exist_ok=False)
    try:
        for src in built:
            destination = staged / src.name
            with src.open('rb') as reader, destination.open('xb') as writer:
                import shutil
                shutil.copyfileobj(reader, writer)
        for name in (exe, installer):
            signature(staged / name, fingerprint)
        source_zip(staged / source, names)
        (staged / 'source-inventory.json').write_text(json.dumps(names, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    except BaseException:
        import shutil
        shutil.rmtree(staged)
        raise
    print(f'Staged {version}: {len(names)} source files at {staged}')


def finalize(version, product, fingerprint):
    exe, dll, installer, portable, source = names_for(version, product)
    staged, final = RELEASES / f'.{version}-stage', RELEASES / version
    if not staged.is_dir() or staged.is_symlink() or final.exists():
        fail('Unsafe overwrite or missing staging directory')
    inventory = json.loads((staged / 'source-inventory.json').read_text(encoding='utf-8'))
    if not isinstance(inventory, list) or len(inventory) != len(set(inventory)):
        fail('Invalid source inventory')
    missing = required_sources(version) - set(inventory)
    if missing:
        fail('Missing source inventory: ' + ', '.join(sorted(missing)))
    check_zip(staged / source, inventory)
    for name in (exe, dll, installer):
        if not (staged / name).is_file():
            fail('Missing staged artifact: ' + name)
    for name in (exe, installer):
        signature(staged / name, fingerprint)
    if (staged / portable).exists() or (staged / 'release.json').exists():
        fail('Unsafe overwrite in staging directory')
    with zipfile.ZipFile(staged / portable, 'x', zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name in (exe, dll):
            archive.write(staged / name, name)
        archive.writestr('README.txt', f'{product} {version}\r\n完整解压后运行 classic-desktop.exe；需要 Windows x64 和 Microsoft Edge WebView2。\r\n')
    check_zip(staged / portable, (exe, dll, 'README.txt'))
    files = {name: {'sha256': hash_file(staged / name), 'size': (staged / name).stat().st_size}
             for name in (exe, dll, installer, portable, source)}
    manifest = {'productName': product, 'version': version, 'signerThumbprint': fingerprint.upper(),
                'files': files, 'sourceMembers': inventory}
    (staged / 'release.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    verify_folder(staged, version, product, fingerprint)
    # Rename is atomic on the same filesystem. Existing destination is rejected by
    # Windows; hard-link style races are avoided by exclusive creation below.
    final.mkdir(exist_ok=False)
    final.rmdir()
    staged.rename(final)
    print(f'Finalized {version} at {final}')


def verify_folder(folder, version, product, fingerprint):
    manifest = json.loads((folder / 'release.json').read_text(encoding='utf-8'))
    exe, dll, installer, portable, source = names_for(version, product)
    expected = (exe, dll, installer, portable, source)
    if manifest['version'] != version or manifest['productName'] != product or set(manifest['files']) != set(expected):
        fail('Stale release manifest or filename')
    if manifest['signerThumbprint'] != fingerprint.upper():
        fail('Wrong signer fingerprint in release manifest')
    if set(p.name for p in folder.iterdir()) != set(expected) | {'release.json', 'source-inventory.json'}:
        fail('Unexpected or missing release file')
    for name in expected:
        info = manifest['files'][name]
        if not (folder / name).is_file() or hash_file(folder / name) != info['sha256'] or (folder / name).stat().st_size != info['size']:
            fail('Artifact hash/size mismatch: ' + name)
    inventory = manifest['sourceMembers']
    if inventory != json.loads((folder / 'source-inventory.json').read_text(encoding='utf-8')) or not required_sources(version).issubset(set(inventory)):
        fail('Incomplete source inventory')
    check_zip(folder / source, inventory)
    check_zip(folder / portable, (exe, dll, 'README.txt'))
    with zipfile.ZipFile(folder / portable) as archive:
        for name in (exe, dll):
            if hashlib.sha256(archive.read(name)).hexdigest() != hash_file(folder / name):
                fail('Portable payload mismatch: ' + name)
    for name in (exe, installer):
        signature(folder / name, fingerprint)
    print(f'Verified {version}: five artifacts, {len(inventory)} source files, Valid signatures')


# Independent, deliberately bounded unsigned profile. The historical signed entry
# points above remain unchanged; this profile never calls Git or signature().
PORTABLE_PROFILE = 'unsigned-portable-v1'
PORTABLE_IDENTITY = {
    'profile': PORTABLE_PROFILE, 'version': '0.60.8',
    'applicationIdentifier': 'local.olddays.hearthstone',
    'contentRelease': 'classic-4944-classes-v46',
    'ruleset': 'classic-slice-rules-v108', 'rng': 'splitmix64-v1',
    'contentDigest': 'sha256:bc31542b91e4e7f7548a34656e28f8e38dd70c2f3416fdc8299aa0d94e4e7240',
}
PORTABLE_SOURCE_METADATA = {'engineRevision': 'engine-slice-v108', 'abilityLevel': 117}
PORTABLE_PAYLOAD = ('classic-desktop.exe', 'WebView2Loader.dll')
PORTABLE_ZIP = '旧日炉石_0.60.8_x64-portable.zip'
PORTABLE_README = ('旧日炉石 0.60.8\r\n完整解压后运行 classic-desktop.exe；'
                   'WebView2Loader.dll 必须与 EXE 同目录。需要 Windows x64 与 '
                   'Microsoft Edge WebView2 Runtime。未签名，可能有 Windows 安全提示。\r\n').encode('utf-8')
SHA256_RE = re.compile(r'^[0-9a-f]{64}$')
# Hash-only public inputs reviewed for this bounded release, never ZIP sources.
PORTABLE_REVIEWED_ROOT = '.tools/warlock-next/release-0608-1794834098115/'
PORTABLE_PUBLIC_SOURCE_TOOLS = {
    '.tools/warlock-next/acceptance/native-postlink-1794654210776/verify-manifest-v2.mjs',
    '.tools/warlock-next/native/loader-diagnostic/inspect-manifest.mjs',
    '.tools/warlock-next/source-manifest.json',
    PORTABLE_REVIEWED_ROOT + 'native-go-r1/CANDIDATE-BINDING.json',
    *(PORTABLE_REVIEWED_ROOT + 'native-runtime-r1/' + name for name in (
        'factory.mjs', 'runner.mjs', 'controllers.mjs', 'worker.ps1',
        'native-host.ps1', 'uia-common.mjs', 'uia-rules.mjs', 'bounds.ps1',
        'owned-readonly.ps1', 'public-contract.mjs', 'transport.mjs', 'ordinary-ui.mjs',
        'approved-schema.json', 'visible-binding-contract.json', 'MANIFEST.json')),
}


# Only reviewed releases are routable. No CLI-provided roots or identities.
PORTABLE_RUNTIME_FILES = (
    'factory.mjs', 'runner.mjs', 'controllers.mjs', 'worker.ps1',
    'native-host.ps1', 'uia-common.mjs', 'uia-rules.mjs', 'bounds.ps1',
    'owned-readonly.ps1', 'public-contract.mjs', 'transport.mjs', 'ordinary-ui.mjs',
    'approved-schema.json', 'visible-binding-contract.json',
)
# Rebound QA runtime for the current signed PowerShell component and isolated desktop.
# The previous attempt and its exact pins remain immutable in their original directory.
PORTABLE_0609_REVIEWED_ROOT = '.tools/shaman-next/release-0609-platform6/'
PORTABLE_0609_PUBLIC_INPUTS = frozenset({
    *(PORTABLE_0609_REVIEWED_ROOT + 'native-runtime-r1/' + name
      for name in (*PORTABLE_RUNTIME_FILES, 'MANIFEST.json')),
    PORTABLE_0609_REVIEWED_ROOT + 'native-go-r1/CANDIDATE-BINDING.json',
})
def classic48_portable(version, ruleset, inputs):
    revised = ruleset == 'classic-slice-rules-v111'
    title = '旧日酒馆' if tuple(map(int, version.split('.'))) >= (0, 60, 24) else '旧日炉石'
    return MappingProxyType({
        'identity': MappingProxyType({
            **PORTABLE_IDENTITY, 'version': version,
            'contentRelease': 'classic-4944-classes-v48',
            'ruleset': ruleset,
            'contentDigest': 'sha256:809d204511b05381b76f5444b636080f8be78b5fd928c52739a68b935ae85506' if revised else 'sha256:a6c200ced9646bd1392cca5296dc751d30275926f0ddcc4da59a3228bee0e653',
        }),
        'sourceMetadata': MappingProxyType({
            'engineRevision': 'engine-slice-v111' if revised else 'engine-slice-v110', 'abilityLevel': 119,
        }),
        'product': title,
        'zip': PORTABLE_ZIP.replace('旧日炉石', title).replace('0.60.8', version),
        'readme': PORTABLE_README.replace('旧日炉石'.encode(),title.encode()).replace(b'0.60.8', version.encode('ascii'), 1),
        'contentMax': 48, 'publicSourceTools': inputs,
        'requiredPublicInputs': inputs, 'checkMetadata': True,
    })


PORTABLE_CONFIGS = MappingProxyType({
    '0.60.8': MappingProxyType({
        'identity': MappingProxyType(dict(PORTABLE_IDENTITY)),
        'sourceMetadata': MappingProxyType(dict(PORTABLE_SOURCE_METADATA)),
        'zip': PORTABLE_ZIP, 'readme': PORTABLE_README, 'contentMax': 46,
        'publicSourceTools': frozenset(PORTABLE_PUBLIC_SOURCE_TOOLS),
        'requiredPublicInputs': frozenset(), 'checkMetadata': False,
    }),
    # Keep the historical manifest intact. Current native QA runs from scripts/.
    '0.60.9': classic48_portable('0.60.9', 'classic-slice-rules-v109', PORTABLE_0609_PUBLIC_INPUTS),
    '0.60.10': classic48_portable('0.60.10', 'classic-slice-rules-v110', frozenset()),
    '0.60.11': classic48_portable('0.60.11', 'classic-slice-rules-v110', frozenset()),
    '0.60.12': classic48_portable('0.60.12', 'classic-slice-rules-v110', frozenset()),
    '0.60.13': classic48_portable('0.60.13', 'classic-slice-rules-v110', frozenset()),
    '0.60.14': classic48_portable('0.60.14', 'classic-slice-rules-v110', frozenset()),
    '0.60.15': classic48_portable('0.60.15', 'classic-slice-rules-v110', frozenset()),
    '0.60.16': classic48_portable('0.60.16', 'classic-slice-rules-v110', frozenset()),
    '0.60.17': classic48_portable('0.60.17', 'classic-slice-rules-v110', frozenset()),
    '0.60.18': classic48_portable('0.60.18', 'classic-slice-rules-v110', frozenset()),
    '0.60.19': classic48_portable('0.60.19', 'classic-slice-rules-v111', frozenset()),
    '0.60.20': classic48_portable('0.60.20', 'classic-slice-rules-v111', frozenset()),
    '0.60.21': classic48_portable('0.60.21', 'classic-slice-rules-v111', frozenset()),
    '0.60.22': classic48_portable('0.60.22', 'classic-slice-rules-v111', frozenset()),
    '0.60.23': classic48_portable('0.60.23', 'classic-slice-rules-v111', frozenset()),
    '0.60.24': classic48_portable('0.60.24', 'classic-slice-rules-v111', frozenset()),
    '0.60.25': classic48_portable('0.60.25', 'classic-slice-rules-v111', frozenset()),
    '0.60.26': classic48_portable('0.60.26', 'classic-slice-rules-v111', frozenset()),
    '0.60.27': classic48_portable('0.60.27', 'classic-slice-rules-v111', frozenset()),
    '0.60.28': classic48_portable('0.60.28', 'classic-slice-rules-v111', frozenset()),
    '0.60.29': classic48_portable('0.60.29', 'classic-slice-rules-v111', frozenset()),
})


def portable_config(version='0.60.8'):
    if not isinstance(version, str) or version not in PORTABLE_CONFIGS:
        fail('Unsupported bounded portable version')
    return PORTABLE_CONFIGS[version]


def portable_frozen_config(frozen, cfg=None):
    if not isinstance(frozen, dict):
        fail('Wrong portable freeze/version/content identity')
    selected = portable_config(frozen.get('version'))
    if cfg is not None and cfg is not selected:
        fail('Portable configuration/version mismatch')
    return selected


def portable_required_sources(cfg):
    if cfg['identity']['version'] in ('0.60.24','0.60.25','0.60.26','0.60.27','0.60.28','0.60.29'):
        required = portable_required_sources(portable_config('0.60.23'))
        required.difference_update({'apps/desktop/src/DeckReference.tsx', 'apps/desktop/src/deck-reference.css'})
        return required | {'apps/desktop/src/MatchRecordsPanel.tsx', 'apps/desktop/src/matchRecords.ts',
                           'apps/desktop/src/matchRecords.test.ts', 'apps/desktop/src/reasoningProfiles.json',
                           'apps/desktop/src-tauri/src/battle_ai_tests.rs'}
    required = required_sources(cfg['identity']['version'])
    if cfg['identity']['version'] in ('0.60.22','0.60.23'):
        required.update({'apps/desktop/src/BattleHistory.tsx','apps/desktop/src/modelMemory.ts',
                         'apps/desktop/src/modelMemory.test.ts','apps/desktop/src/gameInput.ts',
                         'apps/desktop/src-tauri/src/vault.rs','apps/desktop/src-tauri/capabilities/default.json',
                         'crates/game-ai/src/tempo.rs','crates/game-ai/src/search/tactical_tests.rs'})
    if cfg['identity']['version'] in ('0.60.21','0.60.22','0.60.23'):
        required.update({'apps/desktop/src/ModelSettings.tsx', 'apps/desktop/src/BattleModels.tsx',
                         'apps/desktop/src-tauri/src/battle_ai.rs','apps/desktop/src-tauri/src/battle_ai_tests.rs',
                         'apps/desktop/src-tauri/src/model_api.rs','apps/desktop/src-tauri/src/chatgpt.rs',
                         'apps/desktop/src-tauri/src/chatgpt_tests.rs'})
    if cfg['identity']['version'] in ('0.60.20','0.60.21','0.60.22','0.60.23'):
        required.update({'apps/desktop/src/DeckAssistant.tsx', 'apps/desktop/src/deckChat.ts',
                         'apps/desktop/src/deckChat.test.ts', 'apps/desktop/src-tauri/src/deck_reader.rs',
                         'apps/desktop/src-tauri/src/local_advisor.rs', 'crates/game-ai/src/search/tactical_tests.rs'})
    if cfg['identity']['version'] in ('0.60.19','0.60.20', '0.60.21','0.60.22','0.60.23'):
        required.add('content/decks/naxx-2014-imports.json')
        required.update(f'content/history/0.60.18/{folder}/{release}.json'
                        for release in ('classic-4944-classes-v48','naxx-6284-classes-v2','gvg-7234-classes-v1')
                        for folder in ('batches','cards','releases'))
    if cfg['identity']['version'] in ('0.60.18', '0.60.19', '0.60.20', '0.60.21','0.60.22','0.60.23'):
        required.update({'apps/desktop/src/battleDrag.tsx', 'apps/desktop/src/playPreferences.ts',
                         'crates/game-engine/src/mechanism_regression_tests.rs'})
    if cfg['identity']['version'] in ('0.60.17', '0.60.18', '0.60.19', '0.60.20', '0.60.21','0.60.22','0.60.23'):
        required.add('content/decks/cn-ladder.json')
    if cfg['identity']['version'] in ('0.60.16', '0.60.17', '0.60.18', '0.60.19', '0.60.20', '0.60.21','0.60.22','0.60.23'):
        required.update({'apps/desktop/src/CardTip.tsx','apps/desktop/src/classIcons.ts'})
    if cfg['identity']['version'] in ('0.60.15', '0.60.16', '0.60.17', '0.60.18', '0.60.19', '0.60.20', '0.60.21','0.60.22','0.60.23'):
        required.update({'content/sources/tavern-music.json', 'scripts/import_tavern_music.py',
                         'apps/desktop/vite.config.ts', 'apps/desktop/src/battleSound.ts'})
    if cfg['identity']['version'] in ('0.60.14', '0.60.15', '0.60.16', '0.60.17', '0.60.18', '0.60.19', '0.60.20', '0.60.21','0.60.22','0.60.23'):
        required.update(f'content/{folder}/gvg-7234-classes-v1.json'
                        for folder in ('batches', 'cards', 'releases'))
        required.update({'content/decks/gvg-7234-preview.json', 'content/sources/7234.CardDefs.xml',
                         'apps/desktop/src/text7234.json', 'crates/game-engine/src/workshop.rs',
                         'apps/desktop/src/DeckReference.tsx', 'apps/desktop/src/deck-reference.css'})
    if cfg['identity']['version'] in ('0.60.12', '0.60.13', '0.60.14', '0.60.15', '0.60.16', '0.60.17', '0.60.18', '0.60.19', '0.60.20', '0.60.21','0.60.22','0.60.23'):
        required.update({'content/decks/naxx-6284-presets.json', 'apps/desktop/src/DeckBrowser.tsx',
                         'apps/desktop/src/DeckSummary.tsx', 'apps/desktop/src/DeckLibraryPanel.tsx',
                         'apps/desktop/src/deck-library.css', 'apps/desktop/src-tauri/src/deck_logic.rs'})
    if cfg['identity']['version'] in ('0.60.11', '0.60.12', '0.60.13', '0.60.14', '0.60.15', '0.60.16', '0.60.17', '0.60.18', '0.60.19', '0.60.20', '0.60.21','0.60.22','0.60.23'):
        required.update(f'content/{folder}/naxx-6284-classes-v{n}.json'
                        for folder in ('batches', 'cards', 'releases') for n in (1, 2))
        required.update({'crates/game-engine/src/expansion.rs', 'crates/game-model/src/expansion.rs',
                         'apps/desktop/src/text6284.ts', 'content/sources/6284.CardDefs.xml'})
    for number in range(44, cfg['contentMax'] + 1):
        required.update({f'content/cards/classic-4944-classes-v{number}.json',
                         f'content/releases/classic-4944-classes-v{number}.json',
                        })
        if number <= 47:
            required.add(f'scripts/build_classic_v{number}.py')
        else:
            required.update({'scripts/card_batch.py', f'content/batches/classic-4944-classes-v{number}.json',
                             'scripts/native_qa_desktop.py', 'scripts/native_qa_window.cs',
                             'scripts/native_portable.py', 'scripts/native_portable.ps1',
                             'scripts/fix_release_integrity.ps1'})
    return required | set(cfg['requiredPublicInputs'])


def portable_name(name):
    """Reject POSIX traversal AND Windows ADS, device, trimming and 8.3 aliases."""
    if not isinstance(name, str) or not name or '\\' in name:
        fail('Unsafe portable path')
    for part in name.split('/'):
        stem = part.split('.')[0].upper()
        if (part in ('', '.', '..') or part[-1:] in (' ', '.') or
                any(ord(c) < 32 or c in ':*?"<>|~' for c in part) or
                stem in {'CON', 'PRN', 'AUX', 'NUL', 'CONIN$', 'CONOUT$'} or
                re.fullmatch(r'(COM|LPT)[0-9¹²³]', stem)):
            fail('Unsafe portable path: ' + repr(name))
    return name


def portable_source_name(name, cfg=None):
    """Bound public provenance by hash; do not reuse the source-ZIP copy policy."""
    portable_name(name)
    parts = PurePosixPath(name).parts
    cfg = portable_config() if cfg is None else cfg
    public_tool = name in cfg['publicSourceTools']
    public_dist = (name == 'apps/desktop/dist/index.html' or
                   (name.startswith('apps/desktop/dist/assets/') and len(parts) == 5 and
                    PurePosixPath(name).suffix in ('.js', '.css')))
    if not (public_tool or name in ROOT_FILES or parts[0] in ROOT_DIRS):
        fail('Unreviewed portable source root: ' + name)
    for part in parts:
        stem = part.split('.')[0]
        if (stem.endswith(' ') or DENIED_NAMES.search(part) or
                re.fullmatch(r'(private[-_]?payload|user[-_]?data|appdata|localstorage|indexeddb|ebwebview)'
                             r'([-_].*)?', stem, re.I)):
            fail('Private or unsafe portable source path: ' + name)
    denied = DENIED_PARTS | {'cache', '.mypy_cache', '.ruff_cache', '.pnpm-store', '.cargo', 'coverage'}
    if public_dist:
        denied = denied - {'dist', 'assets'}
    if public_tool:
        denied = denied - {'.tools'}
    if any(part.lower() in denied for part in parts):
        fail('Forbidden portable source path: ' + name)
    return name


def portable_path(path, kind=None):
    """No resolving through links: inspect every lexical ancestor with lstat."""
    path = Path(path)
    if '..' in path.parts:
        fail('Portable path traversal')
    path = path.absolute()
    for part in path.parts[1:]:
        portable_name(part)
    for item in (*reversed(path.parents), path):
        info = item.lstat()
        if stat.S_ISLNK(info.st_mode) or getattr(info, 'st_file_attributes', 0) & 0x400:
            fail('Portable symlink/reparse path: ' + str(item))
        if item != path and not stat.S_ISDIR(info.st_mode):
            fail('Non-directory portable ancestor')
    info = path.lstat()
    if kind == 'file' and (not stat.S_ISREG(info.st_mode) or info.st_nlink != 1):
        fail('Portable file must be regular and single-link: ' + str(path))
    if kind == 'dir' and not stat.S_ISDIR(info.st_mode):
        fail('Portable directory required')
    return path


def portable_under_root(path, kind=None):
    path = portable_path(path, kind)
    root = portable_path(ROOT, 'dir')
    if not path.is_relative_to(root):
        fail('Portable path outside workspace')
    return path


def portable_mkdir(path):
    path = Path(path).absolute()
    if '..' in path.parts or not path.is_relative_to(portable_path(ROOT, 'dir')):
        fail('Portable output outside workspace')
    if not path.parent.exists():
        portable_mkdir(path.parent)
    portable_path(path.parent, 'dir')
    path.mkdir(exist_ok=False)
    portable_path(path, 'dir')


def portable_json(path):
    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                fail('Duplicate portable JSON key: ' + key)
            result[key] = value
        return result
    return json.loads(portable_under_root(path, 'file').read_text(encoding='utf-8'),
                      object_pairs_hook=unique,
                      parse_constant=lambda value: fail('Non-finite JSON value'))


def portable_same_json(left, right):
    # Python equality conflates false/0 and integer/float; manifests must not.
    left_json = json.dumps(left, sort_keys=True, ensure_ascii=False, separators=(',', ':'))
    right_json = json.dumps(right, sort_keys=True, ensure_ascii=False, separators=(',', ':'))
    return left_json == right_json


def portable_records(records, expected=None, allow_empty=False):
    if not isinstance(records, list) or (not records and not allow_empty):
        fail('Missing portable file inventory')
    names = set()
    for item in records:
        if not isinstance(item, dict) or set(item) != {'file', 'bytes', 'sha256'}:
            fail('Invalid portable file record')
        name = portable_name(item['file'])
        if name.casefold() in names:
            fail('Duplicate portable file alias')
        names.add(name.casefold())
        if (type(item['bytes']) is not int or item['bytes'] < 0 or
                not isinstance(item['sha256'], str) or not SHA256_RE.fullmatch(item['sha256'])):
            fail('Invalid portable hash/size')
    if expected is not None and {r['file'] for r in records} != set(expected):
        fail('Portable file inventory mismatch')
    return records


def portable_record(path, name=None):
    path = portable_under_root(path, 'file')
    return {'file': name or path.name, 'bytes': path.stat().st_size, 'sha256': hash_file(path)}


def portable_match(base, records):
    for item in portable_records(records):
        if portable_record(base / item['file'], item['file']) != item:
            fail('Portable hash/size mismatch: ' + item['file'])


def portable_source_fingerprint(records):
    data = json.dumps(sorted(records, key=lambda r: r['file']), ensure_ascii=False,
                      sort_keys=True, separators=(',', ':')).encode('utf-8')
    return hashlib.sha256(data).hexdigest()


def portable_freeze(path, cfg=None):
    frozen = portable_json(path)
    cfg = portable_frozen_config(frozen, cfg)
    expected = set(cfg['identity']) | {'schema', 'candidateFiles', 'source', 'sourceMetadata'}
    if (not isinstance(frozen, dict) or set(frozen) != expected or
            type(frozen['schema']) is not int or frozen['schema'] != 1 or
            any(frozen.get(k) != v for k, v in cfg['identity'].items()) or
            not portable_same_json(frozen['sourceMetadata'], dict(cfg['sourceMetadata']))):
        fail('Wrong portable freeze/version/content identity')
    portable_records(frozen['candidateFiles'], PORTABLE_PAYLOAD)
    if any(r['bytes'] == 0 for r in frozen['candidateFiles']):
        fail('Empty portable candidate')
    source = frozen['source']
    if not isinstance(source, dict) or set(source) != {'complete', 'fingerprint', 'files'} or source['complete'] is not True:
        fail('Incomplete portable source closure')
    portable_records(source['files'])
    required = portable_required_sources(cfg)
    if not required.issubset({r['file'] for r in source['files']}):
        fail('Incomplete portable source inventory')
    for record in source['files']:
        portable_source_name(record['file'], cfg)
    if source['fingerprint'] != portable_source_fingerprint(source['files']):
        fail('Portable sourceFingerprint mismatch')
    portable_match(ROOT, source['files'])
    if cfg['checkMetadata'] and metadata()[0] != cfg['identity']['version']:
        fail('Portable desktop metadata/version mismatch')
    return frozen, hash_file(portable_under_root(path, 'file'))


def portable_locations(cfg=None):
    cfg = portable_config() if cfg is None else cfg
    version = cfg['identity']['version']
    return RELEASES / f'.{version}-portable-stage', RELEASES / version


def portable_acceptance(path, frozen, freeze_sha, folder=None, stage_manifest=None, cfg=None):
    cfg = portable_frozen_config(frozen, cfg)
    folder = portable_locations(cfg)[0] if folder is None else folder
    stage_manifest = folder / 'release.json' if stage_manifest is None else stage_manifest
    preaccepted = portable_manifest(frozen, freeze_sha, folder, cfg=cfg)
    if not portable_same_json(portable_json(stage_manifest), preaccepted):
        fail('Changed portable preacceptance manifest')
    acceptance = portable_json(path)
    keys = set(cfg['identity']) | {'schema', 'passed', 'complete', 'verified',
            'freezeSha256', 'sourceFingerprint', 'candidateFullfileSHA256',
            'stagedManifestSha256', 'checks'}
    if (not isinstance(acceptance, dict) or set(acceptance) != keys or
            type(acceptance['schema']) is not int or acceptance['schema'] != 1 or
            any(acceptance.get(k) != v for k, v in cfg['identity'].items()) or
            any(acceptance.get(k) is not True for k in ('passed', 'complete', 'verified')) or
            acceptance['freezeSha256'] != freeze_sha or
            acceptance['sourceFingerprint'] != frozen['source']['fingerprint'] or
            acceptance['stagedManifestSha256'] != hash_file(portable_under_root(stage_manifest, 'file')) or
            acceptance['candidateFullfileSHA256'] != {r['file']: r['sha256'] for r in preaccepted['files']}):
        fail('Unverified/partial/failed or mismatched portable acceptance')
    checks = acceptance['checks']
    if not isinstance(checks, dict) or set(checks) != {'releaseProfile', 'nativeGui'}:
        fail('Missing portable acceptance checks')
    for check in checks.values():
        if (not isinstance(check, dict) or set(check) != {'passed', 'complete', 'verified', 'exitCode', 'evidence'} or
                any(check.get(k) is not True for k in ('passed', 'complete', 'verified')) or
                type(check['exitCode']) is not int or check['exitCode'] != 0):
            fail('Portable acceptance check did not pass')
        portable_records(check['evidence'])
        staged, final = portable_locations(cfg)
        for record in check['evidence']:
            evidence = portable_under_root(ROOT / record['file'], 'file')
            if evidence.is_relative_to(staged.absolute()) or evidence.is_relative_to(final.absolute()):
                fail('Acceptance evidence must be independent of release outputs')
        portable_match(ROOT, check['evidence'])
    return hash_file(portable_under_root(path, 'file'))


def portable_manifest(frozen, freeze_sha, folder, accepted=None, cfg=None):
    cfg = portable_frozen_config(frozen, cfg)
    return {'schema': 1, **cfg['identity'], 'productName': cfg.get('product', '旧日炉石'),
            'platform': 'windows-x86_64', 'buildTarget': 'x86_64-pc-windows-gnu',
            'published': accepted is not None, 'releasePassed': accepted is not None,
            'portable': True, 'signed': False, 'installer': False,
            'webview2RuntimeRequired': True, 'sourceMetadata': frozen['sourceMetadata'],
            'sourceFingerprint': frozen['source']['fingerprint'], 'freezeSha256': freeze_sha,
            'files': [portable_record(folder / n) for n in (*PORTABLE_PAYLOAD, cfg['zip'])],
            'zipMembers': [*frozen['candidateFiles'],
                {'file': 'README.txt', 'bytes': len(cfg['readme']),
                 'sha256': hashlib.sha256(cfg['readme']).hexdigest()}],
            'acceptanceSha256': accepted,
            'requirements': {'integrity': 'Medium', 'dllMustRemainBesideExe': True,
                             'unsignedWindowsPromptPossible': True}}


def portable_write_json(path, value):
    portable_path(path.parent, 'dir')
    with path.open('x', encoding='utf-8', newline='\n') as stream:
        stream.write(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def portable_copy(src, dst):
    import shutil
    portable_under_root(src, 'file')
    portable_path(dst.parent, 'dir')
    with src.open('rb') as reader, dst.open('xb') as writer:
        shutil.copyfileobj(reader, writer)
    portable_under_root(dst, 'file')


def portable_verify(folder, freeze_path, acceptance_path=None, published=False, cfg=None):
    frozen, freeze_sha = portable_freeze(freeze_path, cfg)
    cfg = portable_frozen_config(frozen, cfg)
    staged, final = portable_locations(cfg)
    expected_folder = final if published else staged
    if Path(folder).absolute() != expected_folder.absolute():
        fail('Unexpected portable verification directory')
    folder = portable_under_root(folder, 'dir')
    names = set(PORTABLE_PAYLOAD) | {cfg['zip'], 'release.json'}
    accepted = None
    if published:
        names.update(('acceptance.json', 'stage-release.json'))
        accepted = portable_acceptance(folder / 'acceptance.json', frozen, freeze_sha,
                                       folder, folder / 'stage-release.json', cfg=cfg)
        if acceptance_path is not None and portable_acceptance(
                acceptance_path, frozen, freeze_sha, folder, folder / 'stage-release.json', cfg=cfg) != accepted:
            fail('Changed portable acceptance')
    elif acceptance_path is not None:
        fail('Staged portable manifest cannot claim acceptance')
    if {p.name for p in folder.iterdir()} != names:
        fail('Unexpected or missing portable release member')
    for name in names:
        portable_under_root(folder / name, 'file')
    manifest = portable_json(folder / 'release.json')
    if not portable_same_json(manifest, portable_manifest(frozen, freeze_sha, folder, accepted, cfg)):
        fail('Portable manifest mismatch')
    portable_match(folder, frozen['candidateFiles'])
    portable_records(manifest['zipMembers'], (*PORTABLE_PAYLOAD, 'README.txt'))
    with zipfile.ZipFile(folder / cfg['zip']) as archive:
        members = archive.infolist()
        if archive.comment:
            fail('Unexpected portable ZIP archive comment')
        if len(members) != 3 or {m.filename for m in members} != set(PORTABLE_PAYLOAD) | {'README.txt'}:
            fail('Unexpected or duplicate portable ZIP members')
        for info in members:
            portable_name(info.filename)
            mode = (info.external_attr >> 16) & 0o170000
            if (info.is_dir() or mode not in (0, stat.S_IFREG) or info.flag_bits & 1 or
                    info.external_attr & (0x400 | 0x10) or info.extra or info.comment or
                    info.compress_type not in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED)):
                fail('Non-regular portable ZIP member')
            # ZipInfo.extra only describes the central directory, not this header.
            archive.fp.seek(info.header_offset)
            header = archive.fp.read(30)
            if len(header) != 30 or header[:4] != b'PK\x03\x04':
                fail('Portable ZIP local header is invalid or truncated')
            name_size = int.from_bytes(header[26:28], 'little')
            if int.from_bytes(header[28:30], 'little'):
                fail('Portable ZIP local header extra is forbidden')
            local_name = archive.fp.read(name_size)
            encoding = 'utf-8' if info.flag_bits & 0x800 else 'cp437'
            if len(local_name) != name_size or local_name != info.filename.encode(encoding):
                fail('Portable ZIP local header filename is invalid or truncated')
            if (int.from_bytes(header[6:8], 'little') != info.flag_bits or
                    int.from_bytes(header[8:10], 'little') != info.compress_type):
                fail('Portable ZIP local header flags/compression mismatch')
            if not info.flag_bits & 8:  # Non-descriptor headers must agree with the directory.
                local_sizes = tuple(int.from_bytes(header[p:p + 4], 'little') for p in (14, 18, 22))
                if local_sizes != (info.CRC, info.compress_size, info.file_size):
                    fail('Portable ZIP local header CRC/size mismatch')
            record = next(r for r in manifest['zipMembers'] if r['file'] == info.filename)
            if info.file_size != record['bytes']:
                fail('Portable ZIP size mismatch')
            with archive.open(info) as stream:
                digest = hashlib.file_digest(stream, 'sha256').hexdigest()
            if digest != record['sha256']:
                fail('Portable ZIP payload hash mismatch')
    return manifest


def portable_stage(freeze_path, build_dir, cfg=None):
    frozen, freeze_sha = portable_freeze(freeze_path, cfg)
    cfg = portable_frozen_config(frozen, cfg)
    if build_dir is None:
        fail('Explicit --build-dir required for portable stage')
    build_dir = portable_under_root(build_dir, 'dir')
    if build_dir.is_relative_to(RELEASES.absolute()):
        fail('Portable build input cannot be a release directory')
    portable_match(build_dir, frozen['candidateFiles'])
    staged, final = portable_locations(cfg)
    historical = RELEASES / ('.' + cfg['identity']['version'] + '-stage')
    if any(os.path.lexists(p) for p in (staged, final, historical)):
        fail('Unsafe overwrite: portable staging/final or historical stage exists')
    if not RELEASES.exists():
        portable_mkdir(RELEASES)
    portable_under_root(RELEASES, 'dir')
    portable_mkdir(staged)
    # Never remove a failed stage: it is evidence, and blocks accidental retries.
    for name in PORTABLE_PAYLOAD:
        portable_copy(build_dir / name, staged / name)
    portable_match(staged, frozen['candidateFiles'])
    with zipfile.ZipFile(staged / cfg['zip'], 'x', zipfile.ZIP_DEFLATED) as archive:
        for name in PORTABLE_PAYLOAD:
            archive.write(staged / name, name)
        archive.writestr('README.txt', cfg['readme'])
    portable_write_json(staged / 'release.json', portable_manifest(frozen, freeze_sha, staged, cfg=cfg))
    portable_verify(staged, freeze_path, cfg=cfg)
    return staged


def portable_finalize(freeze_path, acceptance_path, cfg=None):
    frozen, freeze_sha = portable_freeze(freeze_path, cfg)
    cfg = portable_frozen_config(frozen, cfg)
    staged, final = portable_locations(cfg)
    if os.path.lexists(final):
        fail('Unsafe overwrite: final portable release exists')
    portable_verify(staged, freeze_path, cfg=cfg)
    accepted = portable_acceptance(acceptance_path, frozen, freeze_sha, cfg=cfg)
    portable_mkdir(final)
    # Preserve stage published=false. Exclusive final directory and file creation;
    # any interrupted/failed final is retained, never silently replaced or cleaned.
    for name in (*PORTABLE_PAYLOAD, cfg['zip']):
        portable_copy(staged / name, final / name)
    portable_copy(staged / 'release.json', final / 'stage-release.json')
    portable_copy(Path(acceptance_path), final / 'acceptance.json')
    if portable_acceptance(final / 'acceptance.json', frozen, freeze_sha,
                           final, final / 'stage-release.json', cfg=cfg) != accepted:
        fail('Changed portable acceptance during copy')
    portable_write_json(final / 'release.json', portable_manifest(frozen, freeze_sha, final, accepted, cfg))
    portable_verify(final, freeze_path, acceptance_path, published=True, cfg=cfg)
    return final


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('preflight', 'inventory', 'stage', 'finalize', 'verify',
                                            'portable-stage', 'portable-finalize', 'portable-verify'))
    parser.add_argument('version', nargs='?')
    parser.add_argument('--fingerprint')
    parser.add_argument('--build-dir', type=Path)
    parser.add_argument('--freeze', type=Path)
    parser.add_argument('--acceptance', type=Path)
    parser.add_argument('--staged', action='store_true')
    args = parser.parse_args()
    if args.action.startswith('portable-'):
        if not args.freeze or args.fingerprint is not None or args.version is not None:
            fail('Portable commands require --freeze, no fingerprint/positional version')
        if args.action == 'portable-stage':
            if args.acceptance or args.staged:
                fail('Portable stage does not accept acceptance/--staged')
            print(portable_stage(args.freeze, args.build_dir))
        elif args.action == 'portable-finalize':
            if not args.acceptance or args.build_dir or args.staged:
                fail('Portable finalize requires --acceptance, no --build-dir/--staged')
            print(portable_finalize(args.freeze, args.acceptance))
        else:
            if args.build_dir:
                fail('Portable verify does not accept --build-dir')
            frozen, _ = portable_freeze(args.freeze)
            cfg = portable_frozen_config(frozen)
            folder = portable_locations(cfg)[0 if args.staged else 1]
            portable_verify(folder, args.freeze, args.acceptance, published=not args.staged, cfg=cfg)
            print('Verified portable ' + cfg['identity']['version'] + ': published=' + str(not args.staged).lower())
        return
    if args.freeze or args.acceptance or args.staged:
        fail('Portable options cannot modify historical signed commands')
    version, product = metadata()
    if args.action == 'verify' and args.version is not None:
        if not VERSION_RE.fullmatch(args.version):
            fail('Invalid requested version')
        version = args.version
    elif args.version is not None and args.version != version:
        fail('Requested version differs from current Tauri version')
    if args.action in ('preflight', 'inventory', 'stage'):
        if args.action != 'inventory' and args.build_dir is None:
            fail('Explicit --build-dir is required; never use the formal target/release')
        names = source_paths(version)
        if args.action == 'inventory':
            print('\n'.join(names))
        elif args.action == 'preflight':
            require_build(version, product, args.build_dir)
            if (RELEASES / version).exists() or (RELEASES / f'.{version}-stage').exists():
                fail('Unsafe overwrite: release or staging directory already exists')
            print(f'Preflight {product} {version}: {len(names)} source files, three build files')
        else:
            stage(version, product, names, args.build_dir, args.fingerprint)
    else:
        if not args.fingerprint or not FINGERPRINT_RE.fullmatch(args.fingerprint):
            fail('Explicit --fingerprint with 40 hex digits required')
        if args.action == 'finalize':
            finalize(version, product, args.fingerprint)
        else:
            verify_folder(RELEASES / version, version, product, args.fingerprint)


if __name__ == '__main__':
    try:
        main()
    except (ValueError, OSError, KeyError, TypeError, zipfile.BadZipFile) as exc:
        print(f'Release error: {exc}', file=sys.stderr)
        raise SystemExit(1) from None
