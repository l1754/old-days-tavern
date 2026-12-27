"""Noninteractive checks for the shared native desktop launcher."""
import os
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
from unittest.mock import patch

if sys.platform == "win32":
    import native_qa_desktop as qa


@unittest.skipUnless(sys.platform == "win32", "Windows desktop required")
class DesktopTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.node = shutil.which("node")
        self.env = {k: os.environ[k] for k in ("SystemRoot", "WINDIR", "COMSPEC")}

    def test_refuse_unverified_or_input_desktop(self):
        with qa.BackgroundDesktop() as desktop:
            with self.assertRaisesRegex(RuntimeError, "Verify"):
                desktop.run([sys.executable], self.root, self.env, None, None)
            with patch.object(qa, "active", return_value=desktop.name), \
                    patch.object(qa.win32process, "CreateProcess") as spawn:
                with self.assertRaisesRegex(RuntimeError, "isolation"):
                    desktop.verify(self.root, sys.executable, self.root, self.env)
                spawn.assert_not_called()

    def test_reject_child_on_another_desktop(self):
        with qa.BackgroundDesktop() as desktop:
            (self.root / (desktop.name + ".json")).write_text(
                '{"desktop":"Default","input":"Default"}', encoding="utf-8")
            with patch.object(desktop, "_spawn", return_value=(0, 1)):
                with self.assertRaisesRegex(RuntimeError, "mismatch"):
                    desktop.verify(self.root, sys.executable, self.root, self.env)

    def test_child_inheritance_exact_inputs_and_real_exit(self):
        if not self.node:
            self.skipTest("Node required for descendant probe")
        with qa.BackgroundDesktop() as desktop:
            result = desktop.verify(self.root, self.node, self.root, self.env)
            self.assertEqual(result["desktop"], desktop.name)
            self.assertNotEqual(result["input"], desktop.name)
            cmd = [self.node, "-e", "process.exit(17)"]
            for args in ((cmd, self.root, {"other": "1"}),
                         (cmd, self.root.parent, self.env),
                         ([sys.executable], self.root, self.env)):
                with self.assertRaisesRegex(RuntimeError, "Verify"):
                    desktop.run(*args, None, None)
            with (self.root / "out").open("xb") as out, (self.root / "err").open("xb") as err:
                rc, pid = desktop.run(cmd, self.root, self.env, out, err)
            self.assertGreater(pid, 0)
            self.assertEqual(rc, 17)
        with self.assertRaisesRegex(RuntimeError, "Verify"):
            desktop.run(cmd, self.root, self.env, None, None)


if __name__ == "__main__":
    unittest.main()
