"""The local gates must stop at the first step that fails and say so with their exit code."""

import os
import shutil
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# Every command a recipe starts ends up here. It notes the call and fails if it is the chosen one.
STUB = """#!/bin/sh
echo "$(basename "$0") $*" >> "$GATE_LOG"
[ "$(wc -l < "$GATE_LOG")" -ne "$GATE_FAIL" ]
"""


@unittest.skipUnless(shutil.which("just"), "just is not installed")
class Gates(unittest.TestCase):
    def run_gate(self, recipe, fail):
        with tempfile.TemporaryDirectory() as folder:
            home = Path(folder)
            shutil.copy(ROOT / "justfile", home)
            (home / "tools").mkdir()
            for name in ["cargo", "python3", "tools/shoot.sh"]:
                (home / name).write_text(STUB)
                (home / name).chmod(stat.S_IRWXU)
            log = home / "calls"
            log.touch()
            env = {**os.environ, "PATH": f"{home}:{os.environ['PATH']}", "GATE_LOG": str(log), "GATE_FAIL": str(fail)}
            done = subprocess.run(["just", "--justfile", str(home / "justfile"), recipe], env=env, cwd=home, capture_output=True, text=True)
            return done.returncode, log.read_text().splitlines()

    def test_every_step_can_stop_its_gate(self):
        for recipe in ["verify-local", "verify-full-local", "compatibility-local", "soak-local", "scenarios-local"]:
            code, calls = self.run_gate(recipe, 0)
            self.assertEqual(code, 0, recipe)
            self.assertTrue(calls, recipe)
            for step in range(1, len(calls) + 1):
                code, made = self.run_gate(recipe, step)
                self.assertNotEqual(code, 0, f"{recipe} hides that this failed: {calls[step - 1]}")
                self.assertEqual(made, calls[:step], f"{recipe} goes on after a failure")

    def test_the_full_gate_leaves_nothing_out(self):
        quick, full = (self.run_gate(name, 0)[1] for name in ["verify-local", "verify-full-local"])
        self.assertEqual(full[:len(quick)], quick)
        rest = "\n".join(full[len(quick):])
        for part in ["audit", "soak", "replay_fight_berth_and_trade", "ui-learn", "ui-pad", "ui-keys", "ui-tour", "ui-wreck"]:
            self.assertIn(part, rest)


if __name__ == "__main__":
    unittest.main()
