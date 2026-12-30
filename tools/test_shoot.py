"""Check capture failure paths without opening a window or touching the player's files."""

import contextlib
import io
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from shoot import capture, times


class CaptureTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.binary = self.root / "fake game"
        self.picture = self.root / "ui-title-1.png"
        self.picture.write_bytes(b"old")
        self.enterContext(patch.dict(os.environ, {"APEX_VERIFY": ""}))
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        self.enterContext(contextlib.redirect_stderr(io.StringIO()))

    def run_game(self, script, **options):
        self.binary.write_text("#!/bin/sh\n" + script + "\n")
        self.binary.chmod(0o700)
        return capture(self.binary, self.root, times("1.0"), "ui-title", **options)

    def test_child_exit_and_timeout(self):
        self.assertEqual(self.run_game("exit 37"), 37)
        self.assertEqual(self.run_game("exec sleep 2", timeout=0.1), 124)

    def test_old_output_does_not_count(self):
        with self.assertRaisesRegex(ValueError, "No fresh"):
            self.run_game("exit 0")
        self.assertEqual(self.picture.read_bytes(), b"old")

    def test_verified_run_needs_a_verdict(self):
        os.environ["APEX_VERIFY"] = "1"
        with self.assertRaisesRegex(ValueError, "No passing"):
            self.run_game("exit 0")

    def test_player_files_are_protected(self):
        with self.assertRaisesRegex(ValueError, "player store"):
            self.run_game('echo new > "$HOME/Library/Application Support/Apex/career.json"')

    def test_time_and_view_validation(self):
        self.assertEqual(times("0,4.50,10"), ["0", "4.5", "10"])
        for bad in ["", "-1", "nan", "inf", "2,1", "1,1"]:
            with self.assertRaises(ValueError):
                times(bad)
        with self.assertRaises(ValueError):
            capture(self.binary, self.root, ["1"], "../escape")


if __name__ == "__main__":
    unittest.main()
