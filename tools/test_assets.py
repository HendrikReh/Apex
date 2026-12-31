"""Exercise asset errors and compare GLBs without changing the shipped files."""

import json
import struct
import unittest

from check_assets import MODELS, canonical, distinct, keyed, same_names


class AssetChecks(unittest.TestCase):
    def test_duplicates_are_named_before_a_dictionary_can_hide_them(self):
        with self.assertRaisesRegex(ValueError, "duplicate JSON key spindle"):
            json.loads('{"spindle": [], "spindle": []}', object_pairs_hook=keyed)
        with self.assertRaisesRegex(ValueError, "duplicate model frost"):
            distinct(["frost", "frost"], "model")

    def test_missing_and_unexpected_files_are_named(self):
        with self.assertRaisesRegex(ValueError, "twins missing .*launch.*unexpected .*old"):
            same_names({"launch"}, {"old"}, "twins")

    def test_only_whole_triangles_may_change_order(self):
        data = (MODELS / "scrap_0.glb").read_bytes()
        length = struct.unpack_from("<I", data, 12)[0]
        info = json.loads(data[20:20 + length])
        indices = info["meshes"][0]["primitives"][0]["indices"]
        accessor = info["accessors"][indices]
        view = info["bufferViews"][accessor["bufferView"]]
        start = 28 + length + view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        size = {5121: 1, 5123: 2, 5125: 4}[accessor["componentType"]]
        ordered = canonical(data)
        for width in (size, 3 * size):
            changed = bytearray(data)
            a, b = start + width, start + 2 * width
            changed[start:a], changed[a:b] = data[a:b], data[start:a]
            self.assertNotEqual(data, changed)
            self.assertEqual(ordered == canonical(changed), width == 3 * size)
        damaged = bytearray(data)
        damaged[start] ^= 1
        self.assertNotEqual(ordered, canonical(damaged))


if __name__ == "__main__":
    unittest.main()
