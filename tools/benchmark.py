#!/usr/bin/env python3
"""Measure a fixed set of Apex workloads one at a time in disposable homes."""

from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import resource
import subprocess
import sys
import tempfile

import shoot

VIEWS = {
    "idle": ("ui-title", 10), "flight": ("ui-flight", 16),
    "combat": ("ui-fight", 16), "heavy": ("ui-heavy", 16),
    "chart": ("ui-chart", 10), "jump": ("ui-tour", 22),
    "docking": ("ui-tour", 88), "travel": ("ui-course", 72),
}
CASES = [*VIEWS, "career"]
METRICS = ("p50_ms", "p95_ms", "p99_ms", "max_ms", "peak_rss_bytes")
SETTINGS = ("seed", "view", "profile", "seconds", "warmup_s", "settings", "actual", "writes", "bytes")
ROOT = Path("target/benchmarks")
GAME = Path("target/release/apex").resolve()


def command(*args):
    return subprocess.check_output(args, text=True).strip()


def digest(binary):
    with binary.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def test_executable():
    lines = command("cargo", "test", "--locked", "--no-run", "--message-format=json")
    return Path(next(row["executable"] for row in map(json.loads, lines.splitlines())
                     if row.get("executable") and row["target"]["name"] == "apex"))


def read_sample(log):
    lines = [line.removeprefix("APEX_SAMPLE ") for line in log.read_text(errors="replace").splitlines()
             if line.startswith("APEX_SAMPLE ")]
    if len(lines) != 1:
        raise ValueError(f"Expected one sample in {log}, got {len(lines)}")
    return json.loads(lines[0])


def worker(name, folder, binary):
    # A separate Python process per case keeps the previous child's peak out of this reading.
    for key in list(os.environ):
        if key.startswith("APEX_"):
            del os.environ[key]
    folder.mkdir()
    if name == "career":
        log = folder / "career.log"
        with tempfile.TemporaryDirectory(dir=folder) as home, log.open("wb") as stream:
            subprocess.run([binary, "late_career_checkpoint_sample", "--nocapture"],
                           env=dict(os.environ, HOME=home), check=True, timeout=90,
                           stdout=stream, stderr=subprocess.STDOUT)
        sample = dict(read_sample(log), profile="test", actual=None)
    else:
        view, seconds = ("ui-title", 6) if name == "warmup" else VIEWS[name]
        os.environ.update(APEX_SIZE="2560x1440", APEX_SCALE="1", APEX_SEED="1984")
        if name == "docking":
            os.environ["APEX_VERIFY"] = "1"
        if name != "warmup":
            os.environ["APEX_METER"] = "sample"
        if shoot.capture(binary, folder, [str(seconds)], view):
            raise ValueError(f"Capture failed in {folder}")
        if name == "warmup":
            return
        sample = dict(read_sample(folder / f"{view}.log"), profile="release")
    rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    sample["peak_rss_bytes"] = rss * (1 if sys.platform == "darwin" else 1024) or None
    (folder / "sample.json").write_text(json.dumps(sample, indent=2) + "\n")


def validate(name, row):
    if name != "career" and row["frames"] < 60:
        elapsed = row.get("elapsed_s", row["seconds"]) - row["warmup_s"]
        raise ValueError(f"{name} sampled {row['frames']} frames in {elapsed:.2f}s after warmup, need 60")
    missing = [key for key in METRICS if not isinstance(row.get(key), (int, float))
               or not math.isfinite(row[key]) or row[key] <= 0]
    if missing:
        raise ValueError(f"{name} missing or invalid metrics: {', '.join(missing)}")
    values = [row[key] for key in METRICS[:-1]]
    if values != sorted(values):
        raise ValueError(f"{name} invalid percentiles")
    if name == "career":
        ok = row["profile"] == "test" and row["writes"] == 20 and row["bytes"] > 0 and row["seed"] == 37
    else:
        ok = (row["profile"] == "release" and (row["view"], row["seconds"]) == VIEWS[name]
              and row["seed"] == 1984 and row["warmup_s"] == 4 and row["actual"] == "2560 × 1440"
              and 0 <= row["late_fraction"] <= 1 and bool(row["settings"]))
        if name == "idle":
            ok &= row["screen"] == "Title"
        elif name == "chart":
            ok &= row["chart"]
        elif name == "docking":
            ok &= row["screen"] == "Docked" and row["berths"] >= 1 and row["jumps"] >= 1
        else:
            ok &= row["screen"] == "Flight" and row["ticks"] > 0
            ok &= row["peak_raiders"] >= {"combat": 2, "heavy": 8}.get(name, 0)
            ok &= row["jumps"] >= {"jump": 1, "travel": 3}.get(name, 0)
    if not ok:
        raise ValueError(f"{name} did not reach its expected settings or outcome")


def compare(report, baseline):
    changes = []
    for key in ("schema", "machine", "display"):
        if report[key] != baseline.get(key):
            changes.append(key)
    for name in CASES:
        old = baseline.get("results", {}).get(name, {})
        changes.extend(f"{name}.{key}" for key in SETTINGS if report["results"][name].get(key) != old.get(key))
    if changes or baseline.get("status") != "complete":
        return {"status": "incomparable", "different": changes}
    deltas = {}
    for name in CASES:
        old = baseline["results"][name]
        validate(name, old)
        deltas[name] = {key: round(100 * (report["results"][name][key] / old[key] - 1), 2) for key in METRICS}
    flags = [f"{name}.{key}" for name in CASES for key, value in deltas[name].items() if abs(value) > 5]
    return {"status": "matched", "percent_change": deltas, "over_5_percent": flags}


def finish(report, path, *, publish=False):
    if report.get("failures") or set(report["results"]) != set(CASES) or report["status"] != "running":
        raise ValueError("Incomplete or failed run")
    for name in CASES:
        validate(name, report["results"][name])
    report["status"] = "complete"
    if report.get("conditions") == "busy":
        report["comparison"] = {"status": "incomparable", "different": ["concurrent workload"]}
    elif path.exists():
        report["comparison"] = compare(report, json.loads(path.read_text()))
    elif not publish:
        report["comparison"] = {"status": "no baseline"}
    else:
        # Publish one complete file without replacing a baseline made by another run.
        with tempfile.NamedTemporaryFile("w", dir=path.parent, delete=False) as tmp:
            json.dump(report, tmp, indent=2, allow_nan=False)
        try:
            os.link(tmp.name, path)
        finally:
            os.unlink(tmp.name)
        report["comparison"] = {"status": "initial"}


def collect(report, folder, test):
    for name in ["warmup", *CASES]:
        try:
            dest = folder / name
            binary = test if name == "career" else GAME
            print(name, flush=True)
            with (folder / f"{name}.log").open("wb") as stream:
                subprocess.run([sys.executable, __file__, name, dest, binary], check=True,
                               stdout=stream, stderr=subprocess.STDOUT)
            if name == "warmup":
                continue
            row = report["results"][name] = json.loads((dest / "sample.json").read_text())
            validate(name, row)
            print(f"  p50 {row['p50_ms']:.2f} ms, p95 {row['p95_ms']:.2f} ms, peak {row['peak_rss_bytes']/2**20:.0f} MiB",
                  flush=True)
        except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
            report.setdefault("failures", {})[name] = str(error)
            print(f"{name} failed: {error}", file=sys.stderr, flush=True)


def main():
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S.%fZ")
    folder = (ROOT / stamp).resolve()
    folder.mkdir(parents=True)
    path = folder / "report.json"
    print(path, flush=True)
    report = {"schema": 1, "utc": stamp, "status": "running", "results": {},
              "conditions": os.environ.get("APEX_BENCH_CONDITIONS", "unspecified")}
    try:
        test = test_executable()
        report["build"] = {"commit": command("git", "rev-parse", "HEAD"), "dirty": bool(command("git", "status", "--porcelain")),
                           "rustc": command("rustc", "-V"), "release_sha256": digest(GAME), "test_sha256": digest(test)}
        report["machine"] = {"chip": command("sysctl", "-n", "machdep.cpu.brand_string"),
                             "os": platform.mac_ver()[0], "arch": platform.machine()}
        report["display"] = {"offscreen": True, "size": [2560, 1440], "scale": 1}
        collect(report, folder, test)
        if report.get("failures"):
            raise ValueError("Failed cases: " + ", ".join(report["failures"]))
        finish(report, ROOT / "baseline.json", publish=os.environ.get("APEX_BENCH_BASELINE") == "1")
        print(report["comparison"]["status"])
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        report.update(status="failed", error=str(error))
        print(error, file=sys.stderr)
        return 1
    finally:
        path.write_text(json.dumps(report, indent=2) + "\n")
    return 0


if __name__ == "__main__":
    if len(sys.argv) == 1:
        sys.exit(main())
    worker(sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]))
