"""Check source catalogues and exported files. Optional Blender builds stay in a temporary tree."""

import argparse
import ast
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
MODELS = ROOT / "assets" / "models"
TOOLS = ROOT / "tools"


def distinct(names, what):
    seen = set()
    for name in names:
        if name in seen:
            raise ValueError(f"duplicate {what} {name}")
        seen.add(name)
    return seen


def keyed(pairs):
    distinct((key for key, _ in pairs), "JSON key")
    return dict(pairs)


def names_in(script, table):
    # Check before Python can overwrite an earlier entry. Blender expands computed families.
    module = ast.parse((TOOLS / script).read_text())
    for item in module.body:
        if isinstance(item, ast.Assign) and any(isinstance(t, ast.Name) and t.id == table for t in item.targets):
            return distinct((ast.literal_eval(k) for k in item.value.keys if k is not None), f"{script} {table} key")
    raise ValueError(f"missing {script} {table}")


def same_names(expected, actual, what):
    if expected != actual:
        raise ValueError(f"{what} missing {sorted(expected - actual)}, unexpected {sorted(actual - expected)}")


def model(path):
    data = path.read_bytes()
    if len(data) < 28:
        raise ValueError(f"truncated {path}")
    magic, version, size, length, kind = struct.unpack_from("<4sIII4s", data)
    if (magic, version, size, kind) != (b"glTF", 2, len(data), b"JSON") or length + 28 > size:
        raise ValueError(f"invalid GLB header {path}")
    try:
        info = json.loads(data[20:20 + length], object_pairs_hook=keyed)
        binary, kind = struct.unpack_from("<I4s", data, 20 + length)
        if kind != b"BIN\0" or binary + length + 28 != size or not 0 < info["buffers"][0]["byteLength"] <= binary:
            raise ValueError("invalid binary chunk")
        node = info["nodes"][info["scenes"][0]["nodes"][0]]
        mesh = info["meshes"][node["mesh"]]
        if node["name"] != path.stem or mesh["name"] != path.stem or not mesh["primitives"]:
            raise ValueError(f"expected {path.stem}, found {mesh['name']}")
        return [info["materials"][primitive["material"]]["name"] for primitive in mesh["primitives"]]
    except (ValueError, KeyError, TypeError, IndexError) as error:
        raise ValueError(f"{path}: {error}") from error


def canonical(data):
    # BMesh may emit the same faces in a different order. Preserve winding and material boundaries.
    length = struct.unpack_from("<I", data, 12)[0]
    info = json.loads(data[20:20 + length])
    result = bytearray(data)
    for mesh in info["meshes"]:
        for primitive in mesh["primitives"]:
            if primitive.get("mode", 4) != 4 or "indices" not in primitive:
                continue
            accessor = info["accessors"][primitive["indices"]]
            view = info["bufferViews"][accessor["bufferView"]]
            if "byteStride" in view or accessor["count"] % 3:
                raise ValueError(f"invalid triangles in {mesh['name']}")
            width = 3 * {5121: 1, 5123: 2, 5125: 4}[accessor["componentType"]]
            start = 28 + length + view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
            end = start + width * (accessor["count"] // 3)
            result[start:end] = b"".join(sorted(data[i:i + width] for i in range(start, end, width)))
    return result


def check_sources():
    ships = names_in("build_models.py", "MODELS")
    cargo = names_in("cargo.py", "ALL")
    stations = names_in("stations.py", "ALL")
    orbit = names_in("orbit.py", "ALL")
    lines = names_in("make_voice.py", "LINES")
    known = distinct([*ships, *cargo, *stations, *orbit], "model")
    goods = json.loads((ROOT / "tests/fixtures/goods.json").read_text(), object_pairs_hook=keyed)
    historical = distinct((g["container"] for g in goods), "container")
    if historical - cargo:
        raise ValueError(f"missing cargo generators {sorted(historical - cargo)}")
    for voice in ("twins", "many"):
        files = (ROOT / "assets/audio/voice" / voice).glob("*.ogg")
        same_names(lines, {p.stem for p in files}, voice)
    solids = json.loads((MODELS / "solids.json").read_text(), object_pairs_hook=keyed)
    same_names(stations | {"spindle"}, set(solids), "station solids")
    files = {path.stem: model(path) for path in MODELS.glob("*.glb")}
    if known - files.keys():
        raise ValueError(f"missing models {sorted(known - files.keys())}")
    print(f"Checked {len(files)} GLBs, {len(solids)} stations, {len(cargo)} containers and {len(lines)} lines in each voice.")
    return files, solids


def rebuild(files, solids):
    blender = os.environ.get("BLENDER", "/Applications/Blender.app/Contents/MacOS/Blender")
    with tempfile.TemporaryDirectory(prefix="apex-models-") as tmp:
        tools = Path(tmp) / "tools"
        tools.mkdir()
        for source in ("build_models.py", "cargo.py", "stations.py", "orbit.py"):
            shutil.copyfile(TOOLS / source, tools / source)
        subprocess.run([blender, "-b", "--factory-startup", "--threads", "3", "--python-exit-code", "1",
                        "--python", str(tools / "build_models.py")], cwd=tmp, check=True)
        built = Path(tmp) / "assets/models"
        same_names(set(files), {p.stem for p in built.glob("*.glb")}, "regenerated models")
        shapes = json.loads((built / "solids.json").read_text(), object_pairs_hook=keyed)
        same_names(set(solids), set(shapes), "regenerated solids")
        for station, saved in solids.items():
            if shapes[station] != saved:
                raise ValueError(f"changed collision shapes for {station}")
        for name, materials in files.items():
            path = built / f"{name}.glb"
            if model(path) != materials:
                raise ValueError(f"changed materials for {name}")
            current, saved = path.read_bytes(), (MODELS / path.name).read_bytes()
            if current != saved:
                if canonical(current) != canonical(saved):
                    raise ValueError(f"changed model {name}")
                print(f"Only triangle order changed for {name}")
        print(f"Verified {len(files)} rebuilt model mappings and {len(shapes)} collision catalogues.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rebuild", action="store_true", help="regenerate models in isolation using Blender")
    args = parser.parse_args()
    catalogues = check_sources()
    if args.rebuild:
        rebuild(*catalogues)
