"""Run a portable candidate on a verified inactive desktop with synthetic data only."""
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import time

from native_qa_desktop import BackgroundDesktop, active
import package_release as pkg


def run(candidate, evidence, hero, release):
    candidate = pkg.portable_under_root(candidate, 'dir')
    evidence = pkg.portable_under_root(evidence, 'dir')
    nonce = secrets.token_hex(16)
    root = Path('C:/Users/Public') / ('OldDaysNative-' + nonce)
    case = evidence / ('native-' + nonce)
    case.mkdir()
    root.mkdir()
    print(case, flush=True)
    env = {k: os.environ[k] for k in ('SystemRoot', 'SystemDrive', 'WINDIR', 'COMSPEC',
                                       'ProgramFiles', 'ProgramFiles(x86)', 'ProgramW6432')}
    for k, directory in {'APPDATA': 'roaming', 'LOCALAPPDATA': 'local',
                         'WEBVIEW2_USER_DATA_FOLDER': 'state', 'OLDAYS_DATA_DIR': 'state',
                         'USERPROFILE': 'profile', 'TEMP': 'temp', 'TMP': 'temp'}.items():
        (root / directory).mkdir(exist_ok=True)
        env[k] = str(root / directory)
    scripts = Path(__file__).resolve().parent
    node = shutil.which('node.exe')
    shell = Path(env['SystemRoot']) / 'System32/WindowsPowerShell/v1.0/powershell.exe'
    with (case / 'integrity.log').open('xb') as log:
        subprocess.run([str(shell.parents[2] / 'icacls.exe'), str(root),
                        '/setintegritylevel', '(OI)(CI)M'],
                       check=True, stdout=log, stderr=subprocess.STDOUT,
                       creationflags=subprocess.CREATE_NO_WINDOW)
    helper = scripts / 'native_portable.ps1'
    payload = [pkg.portable_record(candidate / f, f) for f in pkg.PORTABLE_PAYLOAD]
    env.update(QA_NONCE=nonce, QA_HERO=hero, QA_RELEASE=release, QA_CASE=str(case),
               QA_CLASS={'潜行者':'Rogue', '萨满祭司':'Shaman'}[hero],
               QA_BINARY=str(candidate / pkg.PORTABLE_PAYLOAD[0]))
    command = [node, '-e', "const s=require('node:child_process').spawnSync(process.argv[1],"
               "['-NoProfile','-NonInteractive','-File',process.argv[2]],"
               "{windowsHide:true,stdio:'inherit'});process.exit(s.status??2)", str(shell), str(helper)]
    with BackgroundDesktop() as desktop:
        probe = desktop.verify(case, node, scripts, env)
        pkg.portable_write_json(case / 'intent.json', dict(probe=probe, files=payload,
            root=str(root), hero=hero, release=release, argv=command, started=time.time_ns(),
            helpers={f.name: pkg.hash_file(f) for f in (helper, Path(__file__),
                     scripts / 'native_qa_window.cs', scripts / 'native_qa_desktop.py')}))
        with (case / 'out.log').open('xb') as out, (case / 'err.log').open('xb') as err:
            rc, pid = desktop.run(command, scripts, env, out, err)
        if active() == desktop.name:
            raise RuntimeError("Unexpected desktop change")
        pkg.portable_match(candidate, payload)
        pkg.portable_write_json(case / 'exit.json', dict(exit=rc, pid=pid, finished=time.time_ns()))
        return rc


if __name__ == '__main__':
    sys.exit(run(Path(sys.argv[1]).absolute(), Path(sys.argv[2]).absolute(), *sys.argv[3:]))
