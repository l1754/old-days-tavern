"""Install a verified portable Windows GNU Rust toolchain inside .tools only."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import hashlib
import shutil
import tarfile
import tomllib
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
TOOLS = ROOT / '.tools'
MANIFEST = TOOLS / 'channel-rust-stable.toml'
HOST = 'x86_64-pc-windows-gnu'


def install(name):
    manifest = tomllib.loads(MANIFEST.read_text(encoding='utf-8'))
    spec = manifest['pkg'][name]['target'][HOST]
    archive = TOOLS / spec['xz_url'].rsplit('/', 1)[1]
    if not archive.exists():
        with urllib.request.urlopen(spec['xz_url'], timeout=120) as response:
            archive.write_bytes(response.read())
    assert hashlib.sha256(archive.read_bytes()).hexdigest() == spec['xz_hash']
    with tarfile.open(archive) as tar:
        # Archives are verified against the official manifest; still reject escapes.
        for entry in tar:
            parts = Path(entry.name).parts
            if len(parts) < 3 or parts[1] in ('install.sh',):
                continue
            if any(p in ('.', '..') for p in parts) or entry.issym() or entry.islnk():
                raise ValueError('unsafe archive entry')
            relative = Path(*parts[2:])
            if relative.parts[0] not in ('bin', 'lib', 'libexec', 'share', 'etc'):
                continue
            target = TOOLS / 'rust' / relative
            if entry.isfile():
                target.parent.mkdir(parents=True, exist_ok=True)
                with tar.extractfile(entry) as source, target.open('wb') as dest:
                    shutil.copyfileobj(source, dest)
    print('Installed', name, flush=True)


if __name__ == '__main__':
    if not MANIFEST.exists():
        TOOLS.mkdir(parents=True, exist_ok=True)
        # Pin the tested distribution; never silently install a newer compiler.
        with urllib.request.urlopen('https://static.rust-lang.org/dist/2026-10-01/channel-rust-stable.toml', timeout=60) as response:
            MANIFEST.write_bytes(response.read())
    manifest = tomllib.loads(MANIFEST.read_text(encoding='utf-8'))
    if not manifest['pkg']['rust']['version'].startswith('1.99.0 '):
        raise ValueError('Expected the tested Rust 1.99.0 distribution')
    with ThreadPoolExecutor(max_workers=4) as pool:
        list(pool.map(install, ['rustc', 'cargo', 'rust-std', 'rust-mingw',
                               'rustfmt-preview', 'clippy-preview']))
