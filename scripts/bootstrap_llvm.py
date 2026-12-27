"""Project-local Windows resource compiler; no system installation or PATH edits."""
from pathlib import Path
import hashlib,urllib.request,zipfile
ROOT=Path(__file__).resolve().parents[1]/'.tools'
NAME='llvm-mingw-20261006-ucrt-x86_64'
EXPECTED='317492c456aa27ee607a5919f1d2d38dcdc1112516a24d0bf4b00d078f52d17a'
ROOT.mkdir(exist_ok=True)
p=ROOT/(NAME+'.zip')
if not p.exists():
    req=urllib.request.Request('https://github.com/mstorsjo/llvm-mingw/releases/download/20261006/'+NAME+'.zip',headers={'User-Agent':'classic-solo-dev'})
    with urllib.request.urlopen(req,timeout=180)as r,p.open('wb')as f:
        import shutil
        shutil.copyfileobj(r,f)
assert hashlib.sha256(p.read_bytes()).hexdigest()==EXPECTED,'LLVM archive hash mismatch'
with zipfile.ZipFile(p)as z:
    for info in z.infolist():
        target=(ROOT/info.filename).resolve()
        assert target.is_relative_to(ROOT.resolve()),'Unsafe archive entry'
    z.extractall(ROOT)
print(ROOT/NAME/'bin')
