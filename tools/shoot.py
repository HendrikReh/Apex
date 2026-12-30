#!/usr/bin/env python3
"""Run Apex in a fresh directory so a previous picture cannot satisfy a failed capture."""

import argparse
from decimal import Decimal, InvalidOperation
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile


def times(value):
    try:
        values = [Decimal(s) for s in value.split(",")]
    except InvalidOperation:
        raise ValueError("Invalid screenshot time") from None
    if not all(t.is_finite() and 0 <= t <= 86400 and t.as_tuple().exponent >= -6 for t in values):
        raise ValueError("Use seconds from 0 to 86400 with at most six decimal places")
    if any(a >= b for a, b in zip(values, values[1:])):
        raise ValueError("Screenshot times must increase")
    return [format(t.normalize(), "f") if t else "0" for t in values]


def capture(binary, output, at, spec, timeout=None):
    if not re.fullmatch(r"[a-zA-Z0-9_-]+(?::[0-9]+)?", spec):
        raise ValueError(f"Invalid view {spec!r}")
    view, _, system = spec.partition(":")
    stem = view + (f"-{int(system)}" if system else "")
    log = output / f"{stem}.log"
    output.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, APEX_VIEW=view, APEX_SHOTS=",".join(at), RUST_LOG="warn,apex=info")
    env.pop("APEX_SYSTEM", None)
    if system:
        env["APEX_SYSTEM"] = system
    print(f"== {spec}", flush=True)
    with tempfile.TemporaryDirectory(dir=output) as scratch:
        env["HOME"] = scratch
        # A wrong binary or an accidental player-mode launch must never touch a real career.
        store = Path(scratch) / "Library/Application Support/Apex"
        store.mkdir(parents=True)
        for name in ("career.json", "settings.json"):
            (store / name).write_bytes(b"untouched")
        try:
            with log.open("wb") as stream:
                result = subprocess.run([binary], cwd=scratch, env=env, stdout=stream, stderr=subprocess.STDOUT,
                                        timeout=timeout or float(at[-1]) + 90)
        except subprocess.TimeoutExpired:
            print(f"Timed out. See {log}", file=sys.stderr)
            return 124
        lines = re.sub(r"\x1b\[[0-9;]*m", "", log.read_text(errors="replace")).splitlines()
        for line in lines:
            if re.search(r"ERROR|WARN|error|panicked|note at| say: |lesson |tour: |meter |ms per frame|^Apex|^PASS |^FAIL ", line):
                print(line)
        if result.returncode:
            print(f"Game exited with {result.returncode}. See {log}", file=sys.stderr)
            return result.returncode if result.returncode > 0 else 128 - result.returncode
        if {p.name: p.read_bytes() for p in store.iterdir()} != {"career.json": b"untouched", "settings.json": b"untouched"}:
            raise ValueError(f"Developer run changed the scratch player store. See {log}")
        if env.get("APEX_VERIFY") and not any(line.startswith(f"PASS {view} ") for line in lines):
            raise ValueError(f"No passing result for {view}. See {log}")
        images = [Path(scratch) / "shots" / f"{stem}-{t}.png" for t in at]
        for image in images:
            if not image.is_file() or image.stat().st_size < 33:
                raise ValueError(f"No fresh screenshot {image.name}. See {log}")
            with image.open("rb") as stream:
                if stream.read(8) != b"\x89PNG\r\n\x1a\n":
                    raise ValueError(f"Invalid screenshot {image.name}. See {log}")
        for image in images:
            image.replace(output / image.name)
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("seconds")
    parser.add_argument("views", nargs="+", metavar="VIEW[:SYSTEM]")
    args = parser.parse_args()
    binary = Path(os.environ.get("APEX_BIN", "./target/debug/apex")).resolve()
    try:
        at = times(args.seconds)
        for view in args.views:
            status = capture(binary, Path("shots").resolve(), at, view)
            if status:
                return status
    except (OSError, ValueError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
