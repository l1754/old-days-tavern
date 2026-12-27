"""Run a native QA host and its child processes on a private Windows desktop.

Requires pywin32. Call from a single-threaded coordinator. No desktop switch,
visible fallback, shell, or inheritance of the coordinator's environment.
"""
import ctypes
from ctypes import wintypes as w
import json
import msvcrt
from pathlib import Path
import secrets
import subprocess
import sys

import win32api
import win32con
import win32event
import win32process


def _check(value, function, args):
    if not value:
        raise ctypes.WinError(ctypes.get_last_error())
    return value


def _api(name, result, *args):
    function = getattr(_user32, name)
    function.argtypes = args
    function.restype = result
    function.errcheck = _check
    return function


_user32 = ctypes.WinDLL("user32", use_last_error=True)
_create = _api("CreateDesktopW", w.HANDLE, w.LPCWSTR, w.LPCWSTR, w.LPVOID, w.DWORD, w.DWORD, w.LPVOID)
_close = _api("CloseDesktop", w.BOOL, w.HANDLE)
_thread = _api("GetThreadDesktop", w.HANDLE, w.DWORD)
_info = _api("GetUserObjectInformationW", w.BOOL, w.HANDLE, ctypes.c_int, w.LPVOID, w.DWORD, w.LPDWORD)
_input = _api("OpenInputDesktop", w.HANDLE, w.DWORD, w.BOOL, w.DWORD)


def _name(handle):
    name = ctypes.create_unicode_buffer(256)
    size = w.DWORD()
    _info(handle, 2, name, ctypes.sizeof(name), ctypes.byref(size))  # UOI_NAME
    return name.value


def active():
    handle = _input(0, False, 1)
    try:
        return _name(handle)
    finally:
        _close(handle)


class BackgroundDesktop:
    def __init__(self):
        self.name = "OldDaysQA-" + secrets.token_hex(16)
        self._handle = None
        self._verified = False

    def __enter__(self):
        if self._handle is not None:
            raise RuntimeError("Desktop already open")
        self._handle = _create(self.name, None, None, 0, 0x1ff, None)
        return self

    def __exit__(self, *args):
        self._verified = False
        _close(self._handle)
        self._handle = None

    def _spawn(self, cmd, cwd, env, out, err):
        if not self._handle or _name(self._handle) != self.name or active() == self.name:
            raise RuntimeError("Cannot prove desktop isolation")
        if not Path(cmd[0]).is_absolute() or not env:
            raise ValueError("Explicit executable and environment required")
        startup = win32process.STARTUPINFO()
        startup.lpDesktop = self.name
        startup.dwFlags = win32con.STARTF_USESTDHANDLES
        with open("NUL", "rb") as null:
            handles = [msvcrt.get_osfhandle(f.fileno()) for f in (null, out, err)]
            startup.hStdInput, startup.hStdOutput, startup.hStdError = handles
            previous = [win32api.GetHandleInformation(h) & 1 for h in handles]
            try:
                for h in handles:
                    win32api.SetHandleInformation(h, 1, 1)
                proc, thread, pid, _ = win32process.CreateProcess(
                    cmd[0], subprocess.list2cmdline(cmd), None, None, True,
                    subprocess.CREATE_NO_WINDOW | 0x400, dict(env), str(cwd), startup,
                )
            finally:
                for h, flag in zip(handles, previous):
                    win32api.SetHandleInformation(h, 1, flag)
            thread.Close()
            try:
                if win32event.WaitForSingleObject(proc, win32event.INFINITE) != win32event.WAIT_OBJECT_0:
                    raise RuntimeError("QA host wait failed")
                return win32process.GetExitCodeProcess(proc), pid
            finally:
                proc.Close()

    def verify(self, folder, node, cwd, env):
        """Check the desktop inherited by a child of the actual Node host."""
        self._verified = False
        path = Path(folder).resolve() / (self.name + ".json")
        probe = (
            "const s=require('node:child_process').spawnSync(process.argv[1],"
            "['-B','-X','utf8',process.argv[2],process.argv[3]],"
            "{windowsHide:true,stdio:'inherit'});process.exit(s.status??2)"
        )
        cmd = [node, "-e", probe, sys.executable, str(Path(__file__).resolve()), str(path)]
        with path.with_suffix(".stdout").open("xb") as out, path.with_suffix(".stderr").open("xb") as err:
            rc, _ = self._spawn(cmd, cwd, env, out, err)
        if rc:
            raise RuntimeError(f"Desktop probe failed ({rc}), see {path.with_suffix('.stderr')}")
        check = json.loads(path.read_bytes())
        if check["desktop"] != self.name or check["input"] == self.name or active() == self.name:
            raise RuntimeError("QA child desktop mismatch")
        self._verified = (node, Path(cwd).resolve(), dict(env))
        return check

    def run(self, cmd, cwd, env, out, err):
        if self._verified != (cmd[0], Path(cwd).resolve(), dict(env)):
            raise RuntimeError("Verify the host and environment on this desktop first")
        return self._spawn(cmd, cwd, env, out, err)


if __name__ == "__main__":
    with open(sys.argv[1], "x", encoding="utf-8") as output:
        json.dump({"desktop": _name(_thread(win32api.GetCurrentThreadId())), "input": active()}, output)
