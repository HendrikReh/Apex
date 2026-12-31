#!/usr/bin/env python3
"""Benchmark acceptance and comparison tests without a display."""

import copy
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import benchmark as bench


def example():
    row = dict(p50_ms=10, p95_ms=14, p99_ms=17, max_ms=22, peak_rss_bytes=4096)
    cases = {"career": dict(row, profile="test", seed=37, bytes=100, writes=20)}
    for name, (view, seconds) in bench.VIEWS.items():
        cases[name] = dict(row, profile="release", seed=1984, view=view, seconds=seconds, warmup_s=4,
                           settings={"shake": True}, actual="2560 × 1440", frames=100, late_fraction=0.01,
                           screen={"idle": "Title", "docking": "Docked"}.get(name, "Flight"),
                           chart=name == "chart", jumps=3, berths=1, ticks=20, peak_raiders=8)
    return dict(schema=1, status="running", machine="Mac", display="fixed", results=cases)


class Benchmark(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.baseline = Path(folder.name) / "baseline.json"

    def test_incomplete_or_failed_run_cannot_publish(self):
        for status in ("failed", "running"):
            report = example()
            report["status"] = status
            if status == "running":
                del report["results"]["travel"]
            with self.assertRaises(ValueError):
                bench.finish(report, self.baseline, publish=True)
            self.assertFalse(self.baseline.exists())

    def test_missing_memory_invalid_timing_and_wrong_scene(self):
        for case, key, value in (("idle", "peak_rss_bytes", None), ("combat", "p95_ms", float("nan")),
                                 ("heavy", "peak_raiders", 7), ("travel", "jumps", 1), ("docking", "berths", 0)):
            report = example()
            report["results"][case][key] = value
            with self.assertRaises(ValueError):
                bench.finish(report, self.baseline, publish=True)
            self.assertFalse(self.baseline.exists())

    def test_publication_requires_a_deliberate_quiet_run(self):
        bench.finish(example(), self.baseline)
        self.assertFalse(self.baseline.exists())
        busy = dict(example(), conditions="busy")
        bench.finish(busy, self.baseline, publish=True)
        self.assertEqual(busy["comparison"]["status"], "incomparable")
        self.assertFalse(self.baseline.exists())

    def test_only_matched_results_compare_and_never_replace(self):
        report = example()
        bench.finish(report, self.baseline, publish=True)
        old = self.baseline.read_bytes()
        self.assertEqual(json.loads(old)["status"], "complete")
        other = example()
        other["results"]["chart"]["settings"]["shake"] = False
        bench.finish(other, self.baseline)
        self.assertEqual(other["comparison"]["status"], "incomparable")
        slower = example()
        slower["results"]["combat"]["p95_ms"] = 16
        bench.finish(slower, self.baseline)
        self.assertEqual(slower["comparison"]["over_5_percent"], ["combat.p95_ms"])
        failed = copy.deepcopy(slower)
        failed["status"] = "failed"
        with self.assertRaises(ValueError):
            bench.finish(failed, self.baseline, publish=True)
        self.assertEqual(self.baseline.read_bytes(), old)

    def test_short_sample_and_failed_capture_keep_later_evidence(self):
        rows = example()["results"]
        rows["chart"].update(frames=31, elapsed_s=10.14)

        def capture(args, **kwargs):
            name, folder = args[2:4]
            if name == "flight":
                raise bench.subprocess.CalledProcessError(1, args)
            if name != "warmup":
                folder.mkdir()
                (folder / "sample.json").write_text(json.dumps(rows[name]))

        report = dict(example(), results={})
        with (patch.object(bench.subprocess, "run", capture),
              patch("sys.stdout", io.StringIO()), patch("sys.stderr", io.StringIO())):
            bench.collect(report, self.baseline.parent, "test")
        self.assertEqual(set(report["failures"]), {"flight", "chart"})
        self.assertIn("31 frames in 6.14s", report["failures"]["chart"])
        self.assertEqual(report["results"]["chart"]["frames"], 31)
        self.assertIn("career", report["results"])
        with self.assertRaises(ValueError):
            bench.finish(report, self.baseline, publish=True)
        self.assertFalse(self.baseline.exists())

    def test_missing_and_duplicate_summary(self):
        log = self.baseline.with_suffix(".log")
        for text in ("", "APEX_SAMPLE {}\nAPEX_SAMPLE {}\n"):
            log.write_text(text)
            with self.assertRaises(ValueError):
                bench.read_sample(log)


if __name__ == "__main__":
    unittest.main()
