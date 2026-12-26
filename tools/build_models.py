"""Builds every Apex model from scratch and exports glTF binaries.

Run:
  /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \
      --python tools/build_models.py -- [--only name,name] [--preview DIR]

All designs are original to this project. Blender +Y is the nose of a ship,
which the glTF exporter turns into -Z, Bevy's forward direction.
"""

import json
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector, noise

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "tools"))
import cargo  # noqa: E402
import orbit  # noqa: E402
import stations  # noqa: E402

OUT = os.path.join(ROOT, "assets", "models")
TAU = math.tau

# name: (base colour, metallic, roughness, emissive colour, emissive strength)
MATERIALS = {
    "ceramic": ((0.62, 0.60, 0.55), 0.05, 0.42, None, 0),
    "ceramic_dark": ((0.10, 0.11, 0.13), 0.15, 0.50, None, 0),
    "copper": ((0.78, 0.36, 0.17), 1.0, 0.30, None, 0),
    "machinery": ((0.16, 0.16, 0.17), 0.90, 0.45, None, 0),
    "stripe": ((0.72, 0.24, 0.05), 0.0, 0.45, None, 0),
    "bone": ((0.80, 0.79, 0.74), 0.0, 0.35, None, 0),
    "oxide": ((0.17, 0.045, 0.03), 0.55, 0.55, None, 0),
    "glass": ((0.01, 0.015, 0.02), 0.0, 0.04, None, 0),
    "rock": ((0.17, 0.15, 0.13), 0.0, 0.92, None, 0),
    "ore": ((0.30, 0.165, 0.085), 0.10, 0.85, None, 0),
    "ice": ((0.42, 0.56, 0.64), 0.0, 0.30, None, 0),
    "leaf": ((0.035, 0.12, 0.030), 0.0, 0.75, (0.10, 0.34, 0.07), 0.45),
    "leaf_young": ((0.13, 0.22, 0.045), 0.0, 0.70, (0.36, 0.48, 0.10), 0.45),
    "soil": ((0.055, 0.035, 0.022), 0.0, 0.95, None, 0),
    "mirror": ((0.86, 0.84, 0.80), 1.0, 0.07, None, 0),
    "solar": ((0.012, 0.022, 0.075), 0.35, 0.18, None, 0),
    "navy": ((0.045, 0.075, 0.12), 0.10, 0.48, None, 0),
    "verdigris": ((0.09, 0.22, 0.19), 0.35, 0.55, None, 0),
    "soot": ((0.035, 0.034, 0.038), 0.10, 0.72, None, 0),
    # Cargo and satellites.
    "olive": ((0.115, 0.125, 0.060), 0.05, 0.60, None, 0),
    "olive_dark": ((0.050, 0.056, 0.030), 0.05, 0.70, None, 0),
    "moss": ((0.075, 0.150, 0.085), 0.0, 0.48, None, 0),
    "ochre": ((0.42, 0.235, 0.055), 0.15, 0.52, None, 0),
    "teal": ((0.025, 0.26, 0.24), 0.0, 0.42, None, 0),
    "violet": ((0.105, 0.075, 0.150), 0.25, 0.45, None, 0),
    "canvas": ((0.33, 0.275, 0.185), 0.0, 0.92, None, 0),
    "cloth_red": ((0.36, 0.060, 0.045), 0.0, 0.88, None, 0),
    "cloth_blue": ((0.050, 0.120, 0.225), 0.0, 0.88, None, 0),
    "oak": ((0.120, 0.066, 0.034), 0.0, 0.82, None, 0),
    "foil": ((0.88, 0.56, 0.16), 0.55, 0.30, None, 0),
    "foil_silver": ((0.74, 0.76, 0.79), 0.60, 0.26, None, 0),
    "glow_salt": ((0.02, 0.02, 0.02), 0.0, 0.5, (0.35, 1.0, 0.55), 14),
    "glow_memory": ((0.05, 0.09, 0.12), 0.0, 0.08, (0.40, 0.80, 1.0), 2.4),
    "glow_dust": ((0.02, 0.02, 0.02), 0.0, 0.5, (0.85, 0.35, 0.9), 10),
    # Nobody in the Drift made these, so they get no seams and no rust (see plate_hulls in scene.rs).
    "alien_pearl": ((0.72, 0.74, 0.82), 0.55, 0.16, None, 0),
    "alien_shell": ((0.055, 0.10, 0.075), 0.25, 0.30, None, 0),
    "alien_rib": ((0.30, 0.34, 0.20), 0.05, 0.42, None, 0),
    "alien_black": ((0.006, 0.006, 0.009), 0.0, 0.06, None, 0),
    "glow_violet": ((0.02, 0.02, 0.02), 0.0, 0.5, (0.62, 0.30, 1.0), 26),
    "glow_moss": ((0.02, 0.02, 0.02), 0.0, 0.5, (0.55, 1.0, 0.20), 16),
    "glow_seam": ((0.02, 0.02, 0.02), 0.0, 0.5, (1.0, 0.86, 0.95), 45),
    "glow_engine": ((0.02, 0.02, 0.02), 0.0, 0.5, (0.30, 0.72, 1.0), 40),
    "glow_ember": ((0.02, 0.02, 0.02), 0.0, 0.5, (1.0, 0.20, 0.05), 40),
    "glow_teal": ((0.02, 0.02, 0.02), 0.0, 0.5, (0.12, 1.0, 0.78), 22),
    "glow_window": ((0.02, 0.02, 0.02), 0.0, 0.5, (1.0, 0.72, 0.38), 9),
    "glow_amber": ((0.02, 0.02, 0.02), 0.0, 0.5, (1.0, 0.50, 0.08), 26),
}


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def material(name):
    found = bpy.data.materials.get(name)
    if found:
        return found
    base, metallic, rough, emit, strength = MATERIALS[name]
    mat = bpy.data.materials.new(name)
    if mat.node_tree is None:
        mat.use_nodes = True
    bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*base, 1)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = rough
    if emit:
        bsdf.inputs["Emission Color"].default_value = (*emit, 1)
        bsdf.inputs["Emission Strength"].default_value = strength
    return mat


class Builder:
    """Collects parts, each its own bevelled mesh, then joins them."""

    def __init__(self, name, seed=1):
        self.name = name
        self.rng = random.Random(seed)
        self.parts = []
        # Where a station is solid, see stations.py.
        self.solids = []

    def add(self, bm, mats, bevel=0.0, matrix=None, sharp=38):
        if matrix is not None:
            bm.transform(matrix)
            if matrix.determinant() < 0:
                bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
        if isinstance(mats, str):
            mats = [mats]
        bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-5)
        if bevel > 0:
            bm.normal_update()
            edges = [
                e for e in bm.edges
                if e.is_manifold and e.calc_face_angle(0) > math.radians(28)
            ]
            if edges:
                bmesh.ops.bevel(
                    bm, geom=edges, offset=bevel, segments=2, profile=0.6,
                    affect="EDGES", clamp_overlap=True,
                )
        bm.normal_update()
        for f in bm.faces:
            f.smooth = True
        for e in bm.edges:
            e.smooth = not (e.is_manifold and e.calc_face_angle(0) > math.radians(sharp))
        mesh = bpy.data.meshes.new(f"{self.name}_part")
        bm.to_mesh(mesh)
        bm.free()
        for m in mats:
            mesh.materials.append(material(m))
        obj = bpy.data.objects.new(mesh.name, mesh)
        bpy.context.scene.collection.objects.link(obj)
        self.parts.append(obj)
        return obj

    # --- primitives -----------------------------------------------------

    def box(self, size, at, mat, rot=(0, 0, 0), bevel=0.03, taper=None):
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        for v in bm.verts:
            if taper and v.co.y > 0:
                v.co.x *= taper[0]
                v.co.z *= taper[1]
            v.co = Vector((v.co.x * size[0], v.co.y * size[1], v.co.z * size[2]))
        m = Matrix.Translation(at) @ Euler(rot).to_matrix().to_4x4()
        return self.add(bm, mat, bevel, m)

    def tube(self, a, b, r1, mat, r2=None, n=16, bevel=0.0):
        a, b = Vector(a), Vector(b)
        axis = b - a
        bm = bmesh.new()
        bmesh.ops.create_cone(
            bm, cap_ends=True, segments=n, radius1=r1,
            radius2=r1 if r2 is None else r2, depth=axis.length,
        )
        q = Vector((0, 0, 1)).rotation_difference(axis.normalized())
        m = Matrix.Translation((a + b) / 2) @ q.to_matrix().to_4x4()
        return self.add(bm, mat, bevel, m)

    def ball(self, at, scale, mat, sub=3):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=1.0)
        s = scale if isinstance(scale, (tuple, list)) else (scale,) * 3
        return self.add(bm, mat, 0, Matrix.Translation(at) @ Matrix.Diagonal((*s, 1)))

    def lathe(self, profile, mat, n=32, at=(0, 0, 0), arc=TAU, bevel=0.0):
        """Revolves (radius, y) pairs about the Y axis. Closed profile."""
        bm = bmesh.new()
        full = abs(arc - TAU) < 1e-6
        steps = n if full else n + 1
        rings = []
        for i in range(steps):
            t = arc * i / n
            rings.append([
                bm.verts.new((r * math.cos(t), y, r * math.sin(t))) for r, y in profile
            ])
        k = len(profile)
        for i in range(n):
            a, b = rings[i], rings[(i + 1) % steps]
            for j in range(k):
                q = [a[j], a[(j + 1) % k], b[(j + 1) % k], b[j]]
                if len({tuple(round(c, 6) for c in v.co) for v in q}) >= 3:
                    bm.faces.new(q)
        if not full:
            bm.faces.new(rings[0])
            bm.faces.new(list(reversed(rings[-1])))
        bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-5)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        return self.add(bm, mat, bevel, Matrix.Translation(at))

    def loft(self, sections, mats, n=24, bevel=0.02, panels=0.0, depth=0.04, accent=0.15):
        """Skins superellipse cross-sections: (y, rx, rz, cx, cz, exponent)."""
        bm = bmesh.new()
        rings = []
        for y, rx, rz, cx, cz, p in sections:
            ring = []
            for i in range(n):
                t = TAU * (i + 0.5) / n
                c, s = math.cos(t), math.sin(t)
                x = cx + rx * math.copysign(abs(c) ** (2 / p), c)
                z = cz + rz * math.copysign(abs(s) ** (2 / p), s)
                ring.append(bm.verts.new((x, y, z)))
            rings.append(ring)
        for a, b in zip(rings, rings[1:]):
            for i in range(n):
                bm.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        if panels > 0:
            self.panelise(bm, panels, depth, accent, len(mats) if not isinstance(mats, str) else 1)
        return self.add(bm, mats, bevel)

    def hull(self, sections, mats, n=36, bevel=0.0, panels=0.0, depth=0.03, accent=0.12, belly=None):
        """Skins sections with a sharp waist: (y, half width, height, depth, waist z, cx, roundness above, below)."""
        bm = bmesh.new()
        rings = []
        for y, w, up, down, waist, cx, p, q in sections:
            ring = []
            for i in range(n):
                t = TAU * i / n
                c, s = math.cos(t), math.sin(t)
                e = p if s >= 0 else q
                ring.append(bm.verts.new((
                    cx + w * math.copysign(abs(c) ** (2 / e), c), y,
                    waist + (up if s >= 0 else down) * math.copysign(abs(s) ** (2 / e), s),
                )))
            rings.append(ring)
        for a, b in zip(rings, rings[1:]):
            for i in range(n):
                f = bm.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
                if belly is not None and i >= n // 2:
                    f.material_index = belly
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        if panels > 0:
            self.panelise(bm, panels, depth, accent, 1 if isinstance(mats, str) else len(mats))
        return self.add(bm, mats, bevel)

    def plate(self, outline, thick, mat, matrix, thin=0.35, bevel=0.02):
        """A wing or fin: an outline of (y, reach) that gets thinner the further it reaches."""
        bm = bmesh.new()
        far = max(abs(u) for _, u in outline)
        sides = []
        for sign in (-1, 1):
            sides.append([
                bm.verts.new((sign * thick / 2 * (1 - (1 - thin) * abs(u) / far), y, u)) for y, u in outline
            ])
        k = len(outline)
        bm.faces.new(sides[0])
        bm.faces.new(sides[1])
        for i in range(k):
            j = (i + 1) % k
            bm.faces.new((sides[0][i], sides[0][j], sides[1][j], sides[1][i]))
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        return self.add(bm, mat, bevel, matrix)

    def panelise(self, bm, fraction, depth, accent, mat_count):
        """Raises or sinks random plates so hulls read as assembled, not cast."""
        faces = [f for f in bm.faces if len(f.verts) == 4 and f.calc_area() > 0.02]
        for f in faces:
            if self.rng.random() > fraction:
                continue
            size = math.sqrt(f.calc_area())
            bmesh.ops.inset_individual(
                bm, faces=[f], thickness=min(0.05, size * 0.09), depth=0.0,
                use_even_offset=True,
            )
            f.normal_update()
            shift = f.normal * (depth * self.rng.choice((-0.6, 0.5, 1.0)))
            for v in f.verts:
                v.co += shift
            if mat_count > 1 and self.rng.random() < accent:
                f.material_index = self.rng.randrange(1, mat_count)

    def greebles(self, count, area, mat, size=(0.1, 0.4), normal=(0, 0, 1)):
        """Scatters small machine housings over a rectangle given by corners."""
        (x0, y0, z0), (x1, y1, z1) = area
        up = Vector(normal)
        q = Vector((0, 0, 1)).rotation_difference(up)
        for _ in range(count):
            p = Vector((
                self.rng.uniform(x0, x1), self.rng.uniform(y0, y1), self.rng.uniform(z0, z1)
            ))
            w, l = (self.rng.uniform(*size) for _ in range(2))
            h = self.rng.uniform(size[0], size[1]) * 0.45
            self.box((w, l, h), p + up * h * 0.4, mat, rot=q.to_euler(), bevel=0.012)

    def engine(self, at, r, length, glow="glow_engine"):
        """A copper-lipped bell that opens towards -Y."""
        x, y, z = at
        self.lathe(
            [(r * 0.62, y), (r * 0.86, y - length * 0.35), (r, y - length),
             (r * 0.90, y - length), (r * 0.74, y - length * 0.4), (r * 0.45, y - length * 0.15)],
            "copper", n=32, at=(x, 0, z),
        )
        self.tube((x, y - length * 0.30, z), (x, y - length * 0.24, z), r * 0.70, glow, n=32)
        self.lathe(
            [(r * 0.70, y + r * 0.5), (r * 0.98, y + r * 0.3), (r * 0.98, y - length * 0.25),
             (r * 0.70, y - length * 0.25)],
            "machinery", n=20, at=(x, 0, z), bevel=0.015,
        )
        for i in range(10):
            t = TAU * i / 10
            c, s = math.cos(t), math.sin(t)
            self.tube(
                (x + c * r * 1.0, y + r * 0.35, z + s * r * 1.0),
                (x + c * r * 0.95, y - length * 0.75, z + s * r * 0.95),
                r * 0.045, "machinery", n=6,
            )

    # --- output ---------------------------------------------------------

    def finish(self):
        bpy.ops.object.select_all(action="DESELECT")
        for o in self.parts:
            o.select_set(True)
        bpy.context.view_layer.objects.active = self.parts[0]
        bpy.ops.object.join()
        obj = bpy.context.view_layer.objects.active
        obj.name = self.name
        obj.data.name = self.name
        path = os.path.join(OUT, f"{self.name}.glb")
        bpy.ops.export_scene.gltf(
            filepath=path, export_format="GLB", use_selection=True,
            export_apply=True, export_yup=True, export_normals=True,
            export_texcoords=False, export_animations=False,
        )
        if self.solids:
            book = os.path.join(OUT, "solids.json")
            known = json.load(open(book)) if os.path.exists(book) else {}
            known[self.name] = self.solids
            with open(book, "w") as f:
                json.dump(known, f, indent=1, sort_keys=True)
        obj.data.calc_loop_triangles()
        size = [round(d, 1) for d in obj.dimensions]
        print(f"MODEL {self.name}: {len(obj.data.loop_triangles)} tris, size {size}, "
              f"{os.path.getsize(path) // 1024} KiB")
        return obj


def smooth_path(points, widths, steps):
    """Catmull-Rom resampling of a 2D path and the width along it."""
    rows = [(*p, w) for p, w in zip(points, widths)]
    rows = [rows[0]] + rows + [rows[-1]]
    out = []
    for i in range(1, len(rows) - 2):
        a, b, c, d = rows[i - 1:i + 3]
        for k in range(steps):
            t = k / steps
            out.append(tuple(
                0.5 * (2 * q + (r - p) * t + (2 * p - 5 * q + 4 * r - s) * t * t
                       + (3 * q - p - 3 * r + s) * t ** 3)
                for p, q, r, s in zip(a, b, c, d)))
    out.append(rows[-1])
    return [(r, y) for r, y, _ in out], [w for *_, w in out]


# --- ships ---------------------------------------------------------------


def reach(at, lean, side=1):
    """Places a plate: its outline grows from `at`, leaning `lean` radians from upright towards `side`."""
    flip = Matrix.Diagonal((side, 1, 1, 1))
    return Matrix.Translation(at) @ flip @ Matrix.Rotation(lean, 4, "Y")


def saltwing():
    """The player's ship. A blunt delta that flies on its belly, with an open crate bay along its back.
    Still lopsided: the cockpit sits to port, and the starboard engine housing is the longer one."""
    b = Builder("saltwing", 11)
    skin = ["ceramic", "bone", "ceramic_dark"]
    b.hull([
        (-5.0, 2.55, 0.95, 0.52, 0.0, 0, 3.0, 5.0), (-4.2, 2.75, 1.08, 0.60, 0.0, 0, 2.9, 5.0),
        (-3.0, 2.72, 1.14, 0.64, 0.0, 0, 2.8, 4.6), (-1.7, 2.58, 1.16, 0.66, 0.0, 0, 2.7, 4.4),
        (-0.4, 2.38, 1.12, 0.66, 0.0, 0, 2.6, 4.2), (0.9, 2.12, 1.04, 0.64, -0.01, 0, 2.5, 4.0),
        (2.2, 1.82, 0.93, 0.60, -0.03, 0, 2.4, 3.6), (3.4, 1.48, 0.78, 0.54, -0.06, 0, 2.3, 3.2),
        (4.4, 1.12, 0.60, 0.45, -0.09, 0, 2.2, 2.8), (5.2, 0.74, 0.41, 0.34, -0.12, 0, 2.1, 2.5),
        (5.7, 0.38, 0.22, 0.20, -0.14, 0, 2.0, 2.2), (5.88, 0.12, 0.08, 0.08, -0.15, 0, 2.0, 2.0),
    ], skin, n=44, panels=0.42, depth=0.028, accent=0.10, belly=2)

    # Wings: long roots, a kink, and tips that hang down like a gull's.
    for side in (-1, 1):
        b.plate([(3.3, 0.0), (0.6, 1.15), (-2.3, 2.45), (-4.7, 2.75), (-5.0, 2.6), (-4.75, 0.0)],
                0.42, skin, reach((side * 1.35, 0, -0.16), math.pi / 2 + 0.05, side), thin=0.45, bevel=0.03)
        b.plate([(-2.35, 0.0), (-4.05, 1.25), (-5.25, 1.45), (-5.35, 1.2), (-4.95, 0.0)],
                0.20, "stripe", reach((side * 4.02, 0, -0.29), math.pi / 2 + 0.62, side), bevel=0.02)
        # Copper along the leading edge, where it gets hot.
        b.tube((side * 1.62, 2.80, -0.17), (side * 2.52, 0.55, -0.21), 0.075, "copper", n=10)
        b.tube((side * 2.52, 0.55, -0.21), (side * 3.82, -2.32, -0.28), 0.075, "copper", n=10)
        for k in range(3):
            b.box((0.62, 0.52, 0.09), (side * (2.55 + k * 0.52), -4.72 - k * 0.05, -0.2 - k * 0.03), "ceramic_dark",
                  rot=(0.10, side * 0.05, 0), bevel=0.02)

    # The bay: sixteen crates between two rails, under hoops.
    b.box((1.62, 4.5, 0.16), (0, -2.25, 1.10), "machinery", bevel=0.02)
    paints = ["stripe", "bone", "ceramic_dark", "copper", "oxide", "ceramic"]
    for row in range(8):
        for side in (-1, 1):
            b.box((0.62, 0.46, 0.40 + 0.05 * b.rng.random()), (side * 0.36, -0.42 - row * 0.525, 1.36), b.rng.choice(paints), bevel=0.035)
            b.box((0.12, 0.06, 0.30), (side * 0.36, -0.655 - row * 0.525, 1.37), "machinery", bevel=0.01)
    for side in (-1, 1):
        b.box((0.13, 4.8, 0.40), (side * 0.80, -2.25, 1.30), "bone", bevel=0.035)
    for k in range(5):
        y = -0.12 - k * 1.06
        b.tube((-0.80, y, 1.48), (-0.52, y, 1.70), 0.055, "copper", n=10)
        b.tube((-0.52, y, 1.70), (0.52, y, 1.70), 0.055, "copper", n=10)
        b.tube((0.52, y, 1.70), (0.80, y, 1.48), 0.055, "copper", n=10)

    # Engine housings on the shoulders. The starboard one was made for a bigger ship.
    for side, nose, r in ((-1, -0.9, 0.50), (1, 0.7, 0.60)):
        x = side * 1.62
        b.loft([
            (-5.0, r * 0.98, r * 0.92, x, 0.92, 2.8), (-3.8, r * 1.10, r * 1.04, x, 0.94, 3.0),
            (nose - 1.1, r * 1.10, r * 1.02, x, 0.94, 3.0), (nose, r * 0.98, r * 0.82, x, 0.92, 3.0),
        ], ["bone", "ceramic", "ceramic_dark"], n=24, panels=0.4, depth=0.025, accent=0.2)
        b.loft([(nose - 0.02, r * 1.02, r * 0.86, x, 0.92, 3.0), (nose + 0.16, r * 0.94, r * 0.78, x, 0.92, 3.0)], "copper", n=24, bevel=0.03)
        b.loft([(nose + 0.12, r * 0.80, r * 0.64, x, 0.92, 3.0), (nose + 0.18, r * 0.78, r * 0.62, x, 0.92, 3.0)], "glass", n=24, bevel=0)
        for k in range(4):
            b.box((r * 1.45, 0.05, 0.05), (x, nose + 0.19, 0.92 - r * 0.42 + k * r * 0.28), "machinery", bevel=0.01)
        b.box((r * 1.7, 0.42, r * 0.5), (x, -3.05, 0.92 + r * 0.80), "stripe", bevel=0.05)
        # Swept fin, leaning out.
        tall = 1.75 if side < 0 else 2.25
        b.plate([(-2.7, 0.0), (-4.35, tall), (-5.35, tall), (-5.55, tall * 0.72), (-4.95, 0.0)],
                0.20, ["bone"], reach((x + side * r * 0.45, 0, 1.25), 0.52, side), bevel=0.025)
        top = reach((x + side * r * 0.45, 0, 1.25), 0.52, side)
        b.plate([(-3.75, tall * 0.62), (-4.36, tall + 0.02), (-5.37, tall + 0.02), (-5.56, tall * 0.70), (-5.40, tall * 0.62)],
                0.17, "stripe", top, thin=0.9, bevel=0.01)
        b.ball(top @ Vector((0, -5.4, tall)), 0.065, "glow_ember" if side < 0 else "glow_teal", 2)

    # Cockpit: a wide greenhouse, off to port, with a coaming behind it.
    b.loft([
        (1.55, 0.62, 0.38, -0.62, 0.92, 2.4), (2.25, 0.74, 0.52, -0.62, 0.84, 2.3),
        (3.05, 0.68, 0.48, -0.60, 0.68, 2.2), (3.85, 0.46, 0.32, -0.55, 0.46, 2.1), (4.35, 0.18, 0.12, -0.50, 0.32, 2.0),
    ], ["glass"], n=28, bevel=0)
    b.loft([
        (0.10, 0.34, 0.16, -0.62, 0.98, 2.4), (0.90, 0.58, 0.36, -0.62, 0.96, 2.5), (1.75, 0.70, 0.49, -0.62, 0.89, 2.4),
    ], ["bone", "ceramic_dark"], n=24, bevel=0.015, panels=0.3, depth=0.02)
    for y, w, h, z in ((1.78, 0.70, 0.49, 0.89), (2.55, 0.73, 0.52, 0.78), (3.30, 0.62, 0.43, 0.61)):
        b.loft([(y - 0.045, w + 0.025, h + 0.025, -0.61, z, 2.3), (y + 0.045, w + 0.02, h + 0.02, -0.61, z - 0.01, 2.3)], "copper", n=28, bevel=0.012)
    # To starboard: a sensor drum instead.
    b.lathe([(0.0, 1.75), (0.40, 1.75), (0.44, 1.85), (0.44, 2.5), (0.36, 2.68), (0.0, 2.74)], "ceramic_dark", n=28, at=(0.92, 0, 0.72), bevel=0.02)
    b.lathe([(0.445, 2.05), (0.47, 2.05), (0.47, 2.2), (0.445, 2.2)], "glow_amber", n=28, at=(0.92, 0, 0.72))
    # Portholes, chin lamps, lances at the wing roots.
    for k in range(4):
        b.ball((-2.20 + k * 0.085, -0.2 + k * 0.52, 0.42), (0.10, 0.12, 0.10), "glow_window", 2)
    for side in (-1, 1):
        b.ball((side * 0.42, 5.18, -0.32), 0.10, "glow_window", 2)
        b.box((0.42, 1.9, 0.36), (side * 1.86, 2.0, -0.46), "ceramic_dark", bevel=0.06)
        b.tube((side * 1.86, 2.6, -0.48), (side * 1.86, 5.0, -0.48), 0.085, "machinery", n=14)
        b.tube((side * 1.86, 4.45, -0.48), (side * 1.86, 4.92, -0.48), 0.135, "copper", n=14, bevel=0.01)
    b.engine((-0.95, -4.75, 0.12), 0.62, 1.0)
    b.engine((0.95, -4.75, 0.12), 0.62, 1.0)
    b.engine((-1.62, -4.9, 0.95), 0.36, 0.7)
    b.engine((1.62, -4.9, 0.95), 0.46, 0.85)
    b.greebles(18, ((-2.2, -4.7, 0.52), (-2.0, -1.5, 0.62)), "machinery", (0.08, 0.26))
    b.greebles(22, ((-1.7, -4.4, -0.66), (1.7, 1.5, -0.63)), "machinery", (0.1, 0.4), (0, 0, -1))
    b.tube((0.45, 0.9, 1.0), (0.45, 0.55, 2.05), 0.022, "machinery", r2=0.008, n=6)
    return b.finish()


def burr():
    """Raider. Three hooked prongs around an exposed core."""
    b = Builder("burr", 23)
    b.loft([
        (-2.2, 0.55, 0.55, 0, 0, 2.2), (-1.2, 1.00, 1.00, 0, 0, 2.4),
        (0.2, 1.05, 1.05, 0, 0, 2.4), (1.3, 0.72, 0.72, 0, 0, 2.2), (1.9, 0.40, 0.40, 0, 0, 2.0),
    ], ["oxide", "ceramic_dark", "machinery"], n=18, panels=0.7, depth=0.06, accent=0.35)
    b.ball((0, 1.75, 0), 0.46, "glow_ember", 3)
    for k in range(3):
        ang = TAU * k / 3 + math.pi / 2
        c, s = math.cos(ang), math.sin(ang)
        # Hook path: out from the waist, back, then curling past the nose.
        path = [(0.7, -1.3), (1.9, -1.9), (2.9, -1.3), (3.25, 0.2), (2.95, 1.9), (2.2, 3.4), (1.25, 4.5)]
        width = [0.62, 0.60, 0.54, 0.46, 0.36, 0.24, 0.05]
        path, width = smooth_path(path, width, 4)
        bm = bmesh.new()
        rings = []
        for (r, y), w in zip(path, width):
            centre = Vector((c * r, y, s * r))
            radial, side = Vector((c, 0, s)), Vector((-s, 0, c))
            i = len(rings)
            a = Vector(path[max(i - 1, 0)])
            d = Vector(path[min(i + 1, len(path) - 1)]) - a
            normal = (radial * d.y - Vector((0, 1, 0)) * d.x).normalized()
            rings.append([bm.verts.new(centre + side * w * u + normal * w * v * 0.62)
                          for u, v in ((-1, 0), (-0.55, 0.8), (0.55, 0.8), (1, 0), (0.45, -0.8), (-0.45, -0.8))])
        for p, q in zip(rings, rings[1:]):
            for i in range(6):
                bm.faces.new((p[i], p[(i + 1) % 6], q[(i + 1) % 6], q[i]))
        bm.faces.new(rings[0])
        bm.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        b.panelise(bm, 0.6, 0.04, 0.4, 3)
        b.add(bm, ["oxide", "ceramic_dark", "copper"], 0.025)
        b.tube((c * 1.0, -0.6, s * 1.0), (c * 2.8, -0.9, s * 2.8), 0.09, "copper", n=10)
        b.tube((c * 0.9, 0.5, s * 0.9), (c * 3.0, 0.7, s * 3.0), 0.06, "machinery", n=8)
        b.tube((c * 2.95, 0.4, s * 2.95), (c * 2.55, 2.3, s * 2.55), 0.05, "glow_ember", n=8)
        b.engine((c * 1.75, -1.9, s * 1.75), 0.40, 0.8, "glow_ember")
        # No two prongs came from the same wreck.
        out = lambda r, y, o=0.0: (c * r - s * o, y, s * r + c * o)
        b.box((0.95, 1.3, 0.16), out(3.02, -0.35), ("bone", "stripe", "verdigris")[k], rot=(0, -ang - math.pi / 2, 0), bevel=0.03)
        for j in range(4):
            b.tube(out(2.95 - j * 0.12, 0.9 + j * 0.62), out(3.62 - j * 0.20, 0.55 + j * 0.62), 0.10 - j * 0.012, "copper", r2=0.012, n=8)
        b.tube(out(1.35, -1.9, 0.62), out(1.35, 0.2, 0.62), 0.24, ("stripe", "machinery", "bone")[k], n=14, bevel=0.05)
    b.lathe([(1.06, -0.55), (1.20, -0.50), (1.20, -0.10), (1.06, -0.05)], "machinery", n=18, bevel=0.03)
    b.greebles(16, ((-0.7, -1.5, 0.86), (0.7, 0.9, 0.95)), "machinery", (0.1, 0.34))
    b.engine((0, -2.0, 0), 0.62, 0.9, "glow_ember")
    return b.finish()


def drayman():
    """Bulk hauler. Open truss spine, staggered cargo drums, cab slung beneath."""
    b = Builder("drayman", 37)
    for x in (-0.7, 0.7):
        for z in (-0.7, 0.7):
            b.tube((x, -13, z), (x, 12, z), 0.14, "machinery", n=10)
    for i in range(17):
        y = -13 + i * 25 / 16
        for p, q in (((-0.7, -0.7), (0.7, -0.7)), ((0.7, -0.7), (0.7, 0.7)),
                     ((0.7, 0.7), (-0.7, 0.7)), ((-0.7, 0.7), (-0.7, -0.7))):
            b.tube((p[0], y, p[1]), (q[0], y, q[1]), 0.08, "machinery", n=8)
            if i < 16:
                b.tube((p[0], y, p[1]), (q[0], y + 25 / 16, q[1]), 0.05, "copper", n=6)
    paints = ["ceramic", "stripe", "bone", "ceramic_dark", "copper", "ceramic"]
    for row in range(5):
        y = -9.6 + row * 4.15
        for k in range(5):
            if b.rng.random() < 0.10:
                continue
            t = TAU * k / 5 + row * 0.31
            x, z = math.cos(t) * 2.75, math.sin(t) * 2.75
            r, half = 1.38, 1.8
            paint = b.rng.choice(paints)
            b.lathe([(0.0, y - half), (r * 0.86, y - half), (r, y - half * 0.86), (r, y + half * 0.86),
                     (r * 0.86, y + half), (0.0, y + half)], paint, n=12, at=(x, 0, z), bevel=0.05)
            for yy in (y - half * 0.62, y, y + half * 0.62):
                b.lathe([(r, yy - 0.08), (r + 0.09, yy - 0.08), (r + 0.09, yy + 0.08), (r, yy + 0.08)],
                        "machinery", n=12, at=(x, 0, z))
            b.tube((x * 0.3, y, z * 0.3), (x * 0.6, y, z * 0.6), 0.2, "machinery", n=8)
    b.loft([
        (9.6, 1.5, 1.2, 0, -2.3, 4.0), (10.8, 1.9, 1.5, 0, -2.3, 4.0),
        (13.0, 1.9, 1.5, 0, -2.3, 3.6), (14.6, 1.3, 1.0, 0, -2.6, 3.0), (15.2, 0.8, 0.6, 0, -2.7, 2.6),
    ], ["bone", "ceramic_dark", "stripe"], n=24, panels=0.5, depth=0.05, accent=0.2)
    b.box((2.7, 0.5, 0.55), (0, 14.1, -1.72), "glass", rot=(-0.55, 0, 0), bevel=0.05)
    b.box((1.2, 2.2, 1.6), (0, 11.4, -0.9), "machinery", bevel=0.08)
    for i in range(6):
        for side in (-1, 1):
            b.box((0.05, 0.22, 0.14), (side * 1.90, 10.9 + i * 0.4, -2.1), "glow_window", bevel=0)
    b.lathe([(2.2, -13.6), (2.75, -13.2), (2.75, -12.2), (2.2, -11.9)], "ceramic", n=40, bevel=0.06)
    for k in range(5):
        t = TAU * k / 5 + 0.3
        b.tube((0, -12.7, 0), (math.cos(t) * 2.3, -12.7, math.sin(t) * 2.3), 0.22, "machinery", n=8)
        b.engine((math.cos(t) * 1.55, -13.2, math.sin(t) * 1.55), 0.72, 1.5)
    b.ball((0, 12.2, 0.95), 0.12, "glow_amber", 2)
    for side in (-1, 1):
        for k in range(7):
            b.box((3.0, 0.07, 0.95), (side * 4.5, -11.4 + k * 0.30, 0), "copper", rot=(0, side * -0.25, 0), bevel=0.012)
        b.tube((side * 0.7, -10.5, 0), (side * 6.0, -10.5, side * 0.0 + 1.3), 0.13, "machinery", n=10)
        b.ball((side * 6.0, -10.5, 1.3), 0.14, "glow_ember" if side < 0 else "glow_teal", 2)
        b.box((0.42, 3.6, 0.55), (side * 1.95, 12.0, -3.0), "stripe", bevel=0.08)
        b.tube((side * 1.1, 14.4, -3.3), (side * 1.1, 16.2, -3.1), 0.05, "machinery", r2=0.02, n=8)
    b.tube((0, 9.2, 0.7), (0, 9.2, 2.6), 0.10, "machinery", n=10)
    b.lathe([(0.0, 9.0), (0.55, 9.08), (1.05, 9.32), (1.30, 9.62), (1.24, 9.66), (0.98, 9.40), (0.0, 9.16)], "bone", n=32, at=(0, 0, 3.1))
    b.tube((0, 9.1, 3.1), (0, 10.1, 3.1), 0.04, "copper", n=8)
    b.greebles(26, ((-0.8, 9.8, -0.82), (0.8, 13.4, -0.80)), "machinery", (0.14, 0.5))
    return b.finish()


def lantern():
    """Warden patrol ship. A tall lens split by a lit slit, with two lances."""
    b = Builder("lantern", 53)
    skin = ["bone", "ceramic", "ceramic_dark"]
    for side in (-1, 1):
        b.loft([
            (-4.2, 0.30, 1.5, side * 0.62, 0.2, 2.6), (-2.6, 0.48, 2.5, side * 0.70, 0.2, 2.3),
            (-0.4, 0.55, 3.0, side * 0.72, 0.2, 2.2), (1.8, 0.46, 2.3, side * 0.64, 0.2, 2.2),
            (3.6, 0.28, 1.2, side * 0.48, 0.1, 2.2), (4.8, 0.10, 0.4, side * 0.34, 0.0, 2.0),
        ], skin, n=32, panels=0.45, depth=0.035, accent=0.18)
        b.tube((side * 1.45, -1.5, -0.9), (side * 1.45, 6.4, -0.5), 0.13, "machinery", n=14)
        b.tube((side * 1.45, 4.9, -0.58), (side * 1.45, 5.8, -0.53), 0.21, "copper", n=14, bevel=0.02)
        b.box((0.75, 2.2, 0.55), (side * 1.32, -0.8, -0.9), "ceramic_dark", bevel=0.07)
        b.engine((side * 0.85, -4.1, 1.05), 0.46, 0.9, "glow_teal")
        b.engine((side * 0.85, -4.1, -0.75), 0.46, 0.9, "glow_teal")
    b.box((0.30, 6.4, 3.4), (0, -0.4, 0.2), "machinery", bevel=0.05)
    b.box((0.14, 4.6, 4.7), (0, -0.5, 0.2), "glow_teal", bevel=0.0)
    for i in range(9):
        b.box((0.5, 0.10, 5.1 - abs(i - 4) * 0.42), (0, -2.6 + i * 0.52, 0.2), "ceramic_dark", bevel=0.02)
    b.loft([(1.6, 0.42, 0.34, 0, 1.55, 2.2), (2.6, 0.46, 0.38, 0, 1.25, 2.2),
            (3.7, 0.28, 0.22, 0, 0.80, 2.0)], ["glass"], n=20, bevel=0)
    b.tube((0, -1.2, 3.0), (0, -1.9, 4.3), 0.05, "machinery", r2=0.015, n=8)
    b.ball((0, -1.9, 4.3), 0.09, "glow_teal", 2)
    # The lamp that gave the ship its name, caged under the chin.
    b.ball((0, 3.3, -1.25), 0.40, "glow_teal", 3)
    for k in range(8):
        t = TAU * k / 8
        b.tube((math.cos(t) * 0.52, 2.75, -1.25 + math.sin(t) * 0.52), (math.cos(t) * 0.36, 3.85, -1.25 + math.sin(t) * 0.36), 0.045, "copper", n=8)
    b.lathe([(0.44, 2.6), (0.60, 2.6), (0.60, 2.8), (0.44, 2.8)], "copper", n=28, at=(0, 0, -1.25), bevel=0.02)
    b.lathe([(0.28, 3.80), (0.42, 3.80), (0.42, 3.92), (0.28, 3.92)], "copper", n=28, at=(0, 0, -1.25), bevel=0.02)
    for side in (-1, 1):
        b.plate([(-0.2, 0.0), (-2.2, 1.35), (-3.4, 1.35), (-3.0, 0.0)], 0.22, ["bone"], reach((side * 1.0, 0, 0.95), math.pi / 2 - 0.35, side), bevel=0.03)
        b.plate([(-1.55, 0.88), (-2.22, 1.37), (-3.42, 1.37), (-3.28, 0.88)], 0.19, "navy", reach((side * 1.0, 0, 0.95), math.pi / 2 - 0.35, side), thin=0.8, bevel=0.015)
        for k in range(3):
            b.box((0.07, 0.36, 1.0 - k * 0.18), (side * (1.24 - k * 0.012), 0.55 + k * 0.62, 0.45), "navy", rot=(0.45, 0, 0), bevel=0.015)
    return b.finish()


def ribbon(b, spine, mats, n=10, panels=0.0, bevel=0.0):
    """A bent limb: rings of (centre, half width, half height, sideways direction) along a path."""
    bm = bmesh.new()
    rings = []
    for i, (at, w, h, side) in enumerate(spine):
        at, side = Vector(at), Vector(side).normalized()
        along = Vector(spine[min(i + 1, len(spine) - 1)][0]) - Vector(spine[max(i - 1, 0)][0])
        up = side.cross(along).normalized()
        rings.append([bm.verts.new(at + side * w * math.cos(TAU * (k + 0.5) / n) + up * h * math.sin(TAU * (k + 0.5) / n)) for k in range(n)])
    for p, q in zip(rings, rings[1:]):
        for k in range(n):
            bm.faces.new((p[k], p[(k + 1) % n], q[(k + 1) % n], q[k]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    if panels:
        b.panelise(bm, panels, 0.035, 0.3, len(mats))
    b.add(bm, mats, bevel)


def snare():
    """Headhunter. A narrow dark hull that opens into two long tines, with a grapple waiting between them."""
    b = Builder("snare", 83)
    skin = ["ceramic_dark", "verdigris", "soot"]
    b.hull([
        (-4.6, 0.95, 0.70, 0.55, 0, 0, 3.0, 3.4), (-3.2, 1.25, 0.92, 0.70, 0, 0, 2.8, 3.2), (-1.4, 1.30, 0.98, 0.72, 0, 0, 2.6, 3.0),
        (0.4, 1.15, 0.80, 0.62, 0, 0, 2.6, 3.0), (1.5, 0.95, 0.55, 0.50, 0, 0, 2.8, 3.0),
    ], skin, n=32, panels=0.6, depth=0.04, accent=0.30)
    for side in (-1, 1):
        path = [(0.75, 0.6), (1.45, 1.7), (1.72, 3.2), (1.55, 4.9), (0.98, 6.5)]
        wide = [0.42, 0.44, 0.36, 0.25, 0.04]
        path, wide = smooth_path(path, wide, 5)
        ribbon(b, [((side * x, y, -0.02 * y), w, w * 1.25, (1, 0, 0)) for (x, y), w in zip(path, wide)], skin, panels=0.5, bevel=0.015)
        for k in range(5):
            x, y = path[6 + k * 2]
            b.tube((side * (x - 0.30), y, 0), (side * (x - 0.66), y + 0.22, 0), 0.06, "copper", r2=0.01, n=8)
        b.tube((side * 1.72, 2.0, -0.42), (side * 1.66, 5.6, -0.44), 0.085, "machinery", n=12)
        b.tube((side * 1.67, 5.0, -0.44), (side * 1.66, 5.5, -0.44), 0.14, "copper", n=12, bevel=0.01)
        # Radiators folded back like ears.
        for k in range(3):
            b.plate([(-0.6 - k * 0.8, 0.0), (-2.6 - k * 0.8, 1.9 - k * 0.3), (-3.3 - k * 0.8, 1.9 - k * 0.3), (-1.9 - k * 0.8, 0.0)],
                    0.09, "verdigris" if k == 1 else "ceramic_dark", reach((side * 0.75, 0, 0.55), 0.85, side), bevel=0.012)
        b.engine((side * 0.72, -4.4, 0.02), 0.60, 1.2, "glow_amber")
    # The grapple on its drum.
    b.tube((-0.52, 1.75, 0), (0.52, 1.75, 0), 0.40, "machinery", n=24, bevel=0.03)
    for k in range(6):
        b.tube((-0.42 + k * 0.168, 1.75, 0), (-0.32 + k * 0.168, 1.75, 0), 0.44, "copper", n=24)
    b.tube((0, 2.0, 0), (0, 3.3, 0), 0.07, "machinery", n=10)
    for k in range(4):
        t = TAU * k / 4 + 0.785
        c, z = math.cos(t), math.sin(t)
        b.tube((0, 3.2, 0), (c * 0.42, 3.55, z * 0.42), 0.055, "copper", n=8)
        b.tube((c * 0.42, 3.55, z * 0.42), (c * 0.16, 4.15, z * 0.16), 0.055, "copper", r2=0.012, n=8)
    b.loft([(-0.9, 0.42, 0.28, 0, 0.86, 2.2), (0.0, 0.46, 0.32, 0, 0.78, 2.2), (0.9, 0.26, 0.16, 0, 0.62, 2.0)], ["glass"], n=20, bevel=0)
    b.tube((0.5, -2.6, 0.7), (0.62, -3.2, 2.4), 0.035, "machinery", r2=0.01, n=6)
    b.ball((0.62, -3.2, 2.4), 0.07, "glow_amber", 2)
    # Tally marks: one bar for every writ brought in.
    for k in range(7):
        b.box((0.03, 0.06, 0.26), (-1.27, -2.9 + k * 0.17, 0.10), "bone", rot=(0.15, 0, 0), bevel=0)
    b.greebles(18, ((-0.8, -4.2, -0.72), (0.8, 0.5, -0.66)), "machinery", (0.1, 0.36), (0, 0, -1))
    return b.finish()


def moth():
    """Smuggler. Broad, flat and dark, with ragged wings that hide the glow of its engines from below and ahead."""
    b = Builder("moth", 97)
    skin = ["soot", "ceramic_dark", "navy"]
    b.hull([
        (-3.4, 0.95, 0.50, 0.45, 0, 0, 2.6, 3.0), (-2.2, 1.35, 0.82, 0.72, 0, 0, 2.4, 2.8), (-0.6, 1.45, 0.98, 0.86, 0, 0, 2.3, 2.6),
        (1.0, 1.25, 0.84, 0.74, 0, 0, 2.2, 2.5), (2.3, 0.86, 0.55, 0.50, 0, 0, 2.1, 2.4), (3.2, 0.36, 0.22, 0.22, 0, 0, 2.0, 2.0),
    ], skin, n=32, panels=0.55, depth=0.035, accent=0.25)
    for side in (-1, 1):
        # Three overlapping leaves, each hanging a little lower than the last.
        for k, (root, far, lean, mat) in enumerate((((2.0, -1.4), 5.4, 0.10, "soot"), ((0.4, -2.6), 4.6, 0.22, "ceramic_dark"), ((-1.2, -3.4), 3.4, 0.36, "navy"))):
            front, back = root
            b.plate([(front, 0.0), (front - 0.55, far * 0.55), (front - 1.75, far * 0.94), (front - 2.35, far), (front - 2.55, far * 0.86),
                     (back - 0.95, far * 0.72), (back - 0.70, far * 0.55), (back - 1.10, far * 0.42), (back - 0.55, far * 0.22), (back, 0.0)],
                    0.20, mat, reach((side * 0.95, 0, 0.18 - k * 0.20), math.pi / 2 + lean, side), thin=0.3, bevel=0.02)
        b.tube((side * 0.95, 1.95, 0.18), (side * 3.85, 1.42, -0.12), 0.055, "machinery", n=8)
        # Eyes that are not eyes: two dark receivers.
        b.ball((side * 0.62, 2.35, 0.30), (0.34, 0.40, 0.28), "glass", 3)
        b.lathe([(0.32, 2.12), (0.40, 2.12), (0.40, 2.24), (0.32, 2.24)], "copper", n=24, at=(side * 0.62, 0, 0.30))
        for k in range(2):
            b.tube((side * 0.35, 2.9, 0.1), (side * (0.9 + k * 0.5), 4.4 - k * 0.5, 0.75 - k * 0.3), 0.03, "copper", r2=0.008, n=6)
        b.tube((side * 0.95, 0.6, -0.72), (side * 0.95, 3.4, -0.66), 0.07, "machinery", n=12)
    # The belly hold, with one crate door left open.
    b.loft([(-2.4, 0.70, 0.36, 0, -0.92, 4.0), (-1.9, 0.86, 0.46, 0, -0.96, 4.0), (0.6, 0.86, 0.46, 0, -0.96, 4.0), (1.1, 0.66, 0.34, 0, -0.90, 4.0)],
           ["ceramic_dark", "oxide", "soot"], n=24, panels=0.5, depth=0.03)
    # A shroud keeps the engines out of sight.
    b.box((2.5, 1.5, 0.10), (0, -3.75, 0.56), "soot", rot=(-0.10, 0, 0), bevel=0.03)
    b.box((2.5, 1.5, 0.10), (0, -3.75, -0.50), "soot", rot=(0.10, 0, 0), bevel=0.03)
    for k in range(4):
        b.engine((-0.84 + k * 0.56, -3.1, 0.02), 0.27, 0.6)
    return b.finish()


def rampart():
    """The Muster's gunship. Slabs of armour hung on a frame, two turrets, and no attempt to look friendly."""
    b = Builder("rampart", 113)
    skin = ["navy", "ceramic_dark", "bone"]
    b.loft([
        (-7.4, 1.5, 1.25, 0, 0, 6.0), (-6.2, 1.9, 1.55, 0, 0, 6.0), (0.5, 1.9, 1.55, 0, 0, 6.0), (3.4, 1.55, 1.25, 0, -0.05, 5.0),
        (6.2, 0.95, 0.80, 0, -0.20, 4.0), (7.6, 0.45, 0.42, 0, -0.32, 3.2),
    ], ["machinery", "ceramic_dark"], n=32, panels=0.7, depth=0.05, accent=0.4)
    for side in (-1, 1):
        for k, (y, long, tall) in enumerate(((-5.3, 3.0, 2.5), (-2.1, 3.0, 3.1), (1.1, 3.0, 2.8), (4.1, 2.5, 2.0))):
            lean = side * (0.02 + max(0, k - 2) * 0.12)
            b.box((0.42, long, tall), (side * (2.28 - max(0, k - 1) * 0.22), y, 0.02 - k * 0.04), skin[0 if k != 1 else 1], rot=(0, side * 0.06, lean), bevel=0.09, taper=(0.8, 0.86))
            b.box((0.10, long * 0.62, 0.16), (side * (2.52 - max(0, k - 1) * 0.24), y - 0.1, tall * 0.30), "bone", rot=(0, side * 0.06, lean), bevel=0.02)
        # Sponsons with the long guns.
        b.box((1.1, 3.4, 0.85), (side * 3.0, -0.4, -0.75), "navy", bevel=0.10, taper=(0.7, 0.7))
        for z in (-0.60, -0.92):
            b.tube((side * 3.05, 0.8, z), (side * 3.05, 6.6, z), 0.10, "machinery", n=14)
            b.tube((side * 3.05, 5.8, z), (side * 3.05, 6.45, z), 0.16, "copper", n=14, bevel=0.012)
        for z in (0.62, -0.62):
            b.engine((side * 0.82, -7.0, z), 0.66, 1.25)
        b.plate([(-4.2, 0.0), (-6.1, 1.5), (-7.6, 1.5), (-7.0, 0.0)], 0.30, ["navy"], reach((side * 1.5, 0, 1.4), 0.75, side), bevel=0.04)
        b.ball((side * 2.55, 2.6, 1.0), 0.09, "glow_ember" if side < 0 else "glow_teal", 2)
    # Turrets fore and aft of the bridge.
    for y, z, turn in ((3.3, 1.12, 0.12), (-4.3, 1.62, -0.35)):
        b.tube((0, y, z), (0, y, z + 0.22), 0.92, "machinery", n=28, bevel=0.03)
        place = Matrix.Translation((0, y, z + 0.52)) @ Matrix.Rotation(turn, 4, "Z")
        at = place @ Vector((0, 0, 0))
        b.box((1.35, 1.5, 0.62), at, "navy", rot=(0, 0, turn), bevel=0.10, taper=(0.72, 0.6))
        for x in (-0.30, 0.30):
            b.tube(place @ Vector((x, 0.5, 0.02)), place @ Vector((x, 2.5, 0.16)), 0.085, "machinery", n=12)
            b.tube(place @ Vector((x, 2.15, 0.135)), place @ Vector((x, 2.45, 0.157)), 0.13, "copper", n=12, bevel=0.01)
    b.box((1.7, 2.4, 0.9), (0, -0.9, 1.85), "navy", bevel=0.12, taper=(0.8, 0.7))
    b.box((1.45, 0.14, 0.20), (0, 0.27, 1.98), "glow_window", bevel=0)
    b.box((0.9, 1.3, 0.5), (0, -1.4, 2.45), "ceramic_dark", bevel=0.07)
    b.tube((0.25, -1.6, 2.6), (0.25, -1.9, 4.1), 0.05, "machinery", r2=0.015, n=8)
    b.tube((-0.25, -1.4, 2.6), (-0.25, -1.5, 3.5), 0.04, "machinery", r2=0.015, n=8)
    b.box((0.7, 7.5, 0.8), (0, -1.8, -1.75), "ceramic_dark", bevel=0.10, taper=(0.4, 0.5))
    b.greebles(34, ((-1.5, -7.0, 1.52), (1.5, 1.2, 1.56)), "machinery", (0.14, 0.55))
    b.greebles(30, ((-1.6, -6.8, -1.57), (1.6, 2.0, -1.53)), "machinery", (0.14, 0.55), (0, 0, -1))
    return b.finish()


# --- visitors ------------------------------------------------------------
# Three kinds, three ideas of what a ship is. None of them has a cockpit, an engine bell or a rivet.


def reeds():
    """Rods that keep formation around nothing. No two of them touch."""
    b = Builder("reeds", 131)
    for k in range(11):
        t = k * 2.399963
        r = 0.55 + 0.34 * math.sqrt(k) * 1.35
        x, z = math.cos(t) * r, math.sin(t) * r
        long = 9.5 - k * 0.42 + b.rng.uniform(-0.5, 0.5)
        mid = 0.9 - k * 0.22
        thick = 0.20 - k * 0.006
        lean = 0.035 * r
        rows = []
        for i in range(15):
            f = i / 14
            y = mid - long / 2 + long * f
            w = thick * max(0.02, math.sin(math.pi * min(1, max(0, f))) ** 0.45)
            pull = 1 + lean * math.cos(math.pi * f)
            rows.append(((x * pull, y, z * pull), w, w, (math.cos(t + math.pi / 2), 0, math.sin(t + math.pi / 2))))
        ribbon(b, rows, ["alien_pearl"], n=12)
        for f in (0.30, 0.52, 0.78):
            y = mid - long / 2 + long * f
            pull = 1 + lean * math.cos(math.pi * f)
            b.lathe([(thick * 1.25, y - 0.05), (thick * 1.75, y), (thick * 1.25, y + 0.05)], "glow_violet", n=16, at=(x * pull, 0, z * pull))
    return b.finish()


def coil():
    """Something grown. A shell wound on itself, open in front, trailing threads."""
    b = Builder("coil", 149)
    turns, steps = 2.35, 104
    spine = []
    for i in range(steps + 1):
        f = i / steps
        t = f * turns * TAU
        r = 0.34 * math.exp(0.152 * t)
        # Winds in the YZ plane and leans outwards, so it is not a flat disc.
        at = Vector((1.15 - 1.5 * f, math.cos(t - 0.75) * r * 1.0 - 0.4, math.sin(t - 0.75) * r * 1.0))
        spine.append((at, 0.10 + r * 0.40, 0.10 + r * 0.33, (1, 0, 0)))
    ribbon(b, spine, ["alien_shell"], n=22)
    for i in range(6, steps, 4):
        at, w, h, side = spine[i]
        along = (spine[i + 1][0] - spine[i - 1][0]).normalized()
        up = Vector(side).cross(along).normalized()
        ring = [at + Vector(side) * w * 1.04 * math.cos(TAU * k / 18) + up * h * 1.05 * math.sin(TAU * k / 18) for k in range(18)]
        for k in range(18):
            b.tube(ring[k], ring[(k + 1) % 18], 0.022 + 0.022 * w, "alien_rib", n=6)
        if i % 8 == 6:
            for q in (-0.75, 0.75):
                b.ball(at + Vector(side) * w * math.sin(q) + up * -h * 1.0 * math.cos(q), 0.05 + 0.05 * w, "glow_moss", 2)
    mouth, w, h, side = spine[-1]
    along = (spine[-1][0] - spine[-2][0]).normalized()
    up = Vector(side).cross(along).normalized()
    b.ball(mouth - along * 0.15, (w * 0.80, h * 0.80, h * 0.80), "glow_moss", 3)
    for k in range(13):
        t = TAU * k / 13
        root = mouth + Vector(side) * w * math.cos(t) + up * h * math.sin(t)
        long = b.rng.uniform(1.8, 4.2)
        thread = []
        for i in range(9):
            f = i / 8
            drift = Vector((math.sin(f * 4 + k) * 0.35 * f, 0, math.cos(f * 3 + k * 1.7) * 0.35 * f))
            thread.append((root + along * (0.5 * f) + Vector((0, -long * f * f, 0)) + drift, 0.055 * (1 - f) + 0.008, 0.055 * (1 - f) + 0.008, (1, 0, 0.01)))
        ribbon(b, thread, ["alien_rib"], n=6)
    return b.finish()


def shard():
    """Black blades standing around a line of light. It has no front until it decides on one."""
    b = Builder("shard", 163)
    b.tube((0, -3.6, 0), (0, 3.9, 0), 0.07, "glow_seam", r2=0.02, n=10)
    b.ball((0, 0.2, 0), (0.24, 0.85, 0.24), "glow_seam", 3)
    for k in range(7):
        t = TAU * k / 7 + 0.2
        long = (4.9, 2.7, 3.9, 2.3, 4.4, 2.9, 3.5)[k]
        out = (2.5, 1.7, 2.9, 1.5, 2.1, 2.7, 1.9)[k]
        place = Matrix.Rotation(-t + math.pi / 2, 4, "Y") @ Matrix.Translation((0, (k % 3 - 1) * 0.45, 0.42))
        b.plate([(long, 0.0), (long * 0.25, out * 0.72), (-long * 0.12, out), (-long * 0.55, out * 0.50), (-long * 0.80, 0.0), (0.0, -0.16)],
                0.34, "alien_black", place @ Matrix.Rotation(0.10, 4, "X"), thin=0.05, bevel=0.0)
        # The light leaks out along the edges, or nobody would see it coming.
        for (y0, u0), (y1, u1) in (((long, 0.0), (long * 0.25, out * 0.72)), ((long * 0.25, out * 0.72), (-long * 0.12, out))):
            lean = place @ Matrix.Rotation(0.10, 4, "X")
            b.tube(lean @ Vector((0, y0, u0)), lean @ Vector((0, y1, u1)), 0.018, "glow_seam", n=6)
        # A splinter hangs off each blade without touching it.
        b.plate([(0.8, 0.0), (0.1, 0.55), (-0.9, 0.25), (-0.7, 0.0)], 0.12, "alien_black",
                place @ Matrix.Translation((0.35, long * 0.30, out * 0.92)) @ Matrix.Rotation(0.35, 4, "Y"), thin=0.05, bevel=0.0)
    return b.finish()


# --- structures ----------------------------------------------------------


def spindle():
    """Station. A long axle, three unequal rings, and open berthing arms."""
    b = Builder("spindle", 71)
    skin = ["ceramic", "ceramic_dark", "bone", "copper"]
    b.loft([
        (-190, 8, 8, 0, 0, 2.2), (-176, 15, 15, 0, 0, 2.4), (-130, 17, 17, 0, 0, 2.6),
        (-120, 11, 11, 0, 0, 2.4), (-92, 11, 11, 0, 0, 2.4), (-84, 20, 20, 0, 0, 2.6),
        (-60, 22, 22, 0, 0, 2.6), (-40, 22, 22, 0, 0, 2.6), (-30, 13, 13, 0, 0, 2.4),
        (0, 13, 13, 0, 0, 2.4), (28, 13, 13, 0, 0, 2.4), (36, 18, 18, 0, 0, 2.6),
        (70, 18, 18, 0, 0, 2.6), (82, 12, 12, 0, 0, 2.4), (104, 12, 12, 0, 0, 2.4),
    ], skin, n=40, bevel=0.15, panels=0.7, depth=0.8, accent=0.22)

    def ring(y, radius, tube_r, squash, spokes, arc=TAU, phase=0.0):
        n = max(48, int(radius * 1.1))
        prof = [(radius + tube_r * math.cos(TAU * i / 10 + TAU / 20),
                 y + tube_r * squash * math.sin(TAU * i / 10 + TAU / 20)) for i in range(10)]
        bm = bmesh.new()
        full = abs(arc - TAU) < 1e-6
        steps = n if full else n + 1
        rows = []
        for i in range(steps):
            t = phase + arc * i / n
            rows.append([bm.verts.new((r * math.cos(t), yy, r * math.sin(t))) for r, yy in prof])
        for i in range(n):
            p, q = rows[i], rows[(i + 1) % steps]
            for j in range(10):
                bm.faces.new((p[j], p[(j + 1) % 10], q[(j + 1) % 10], q[j]))
        if not full:
            bm.faces.new(rows[0])
            bm.faces.new(rows[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        b.panelise(bm, 0.65, 0.5, 0.25, 4)
        b.add(bm, skin, 0.08)
        for k in range(spokes):
            t = phase + arc * (k + 0.5) / spokes
            c, s = math.cos(t), math.sin(t)
            for dy in (-tube_r * 0.5, tube_r * 0.5):
                b.tube((c * 9, y + dy, s * 9), (c * (radius - tube_r * 0.7), y + dy * 0.6, s * (radius - tube_r * 0.7)),
                       1.5, "ceramic_dark", n=10)
            b.tube((c * 12, y, s * 12), (c * (radius - tube_r), y, s * (radius - tube_r)), 0.6, "copper", n=8)
        # Two decks of lit windows on the rim, with dark gaps so it looks lived in.
        count = int(radius * arc * 0.42)
        for i in range(count):
            t = phase + arc * (i + 0.5) / count
            if b.rng.random() < 0.34:
                continue
            for dy in (-0.32, 0.32):
                if b.rng.random() < 0.25:
                    continue
                r = radius + tube_r * 0.955
                bm = bmesh.new()
                bmesh.ops.create_cube(bm, size=1.0)
                m = (Matrix.Rotation(-t, 4, "Y") @ Matrix.Translation((r, y + tube_r * squash * dy, 0))
                     @ Matrix.Diagonal((0.5, 0.9, 1.5, 1)))
                b.add(bm, "glow_window", 0, m)

    ring(-108, 62, 8.5, 1.25, 5)
    ring(12, 104, 10.5, 0.95, 7)
    # The third ring was never finished: two thirds of a hoop with open girders.
    ring(58, 44, 6.0, 1.1, 4, arc=TAU * 0.66, phase=0.6)
    for k in range(3):
        for i in range(7):
            t = 0.6 + TAU * 0.66 + 0.10 + i * 0.13
            u = t + 0.13
            r = 41 + k * 3
            b.tube((r * math.cos(t), 58, r * math.sin(t)), (r * math.cos(u), 58, r * math.sin(u)), 0.35, "copper", n=6)
    # Radiator sails, two long and one short, set off-axis.
    for ang, length in ((0.5, 92), (2.75, 92), (4.4, 58)):
        c, s = math.cos(ang), math.sin(ang)
        b.tube((c * 16, -154, s * 16), (c * (24 + length), -154, s * (24 + length)), 1.2, "machinery", n=10)
        for i in range(int(length / 6.5)):
            r = 26 + i * 6.5
            m = Matrix.Rotation(-ang, 4, "Y") @ Matrix.Translation((r, -154, 0)) @ Matrix.Diagonal((5.8, 30, 0.35, 1))
            bm = bmesh.new()
            bmesh.ops.create_cube(bm, size=1.0)
            b.add(bm, "copper" if i % 4 else "ceramic_dark", 0.06, m)
    stations.cradle(b)
    stations.rod(b, (0, -171, 0), (0, 88, 0), 24)
    stations.hoop_solid(b, (0, 12, 0), (0, 1, 0), 104, 11.5)
    stations.hoop_solid(b, (0, -108, 0), (0, 1, 0), 62, 10)
    b.greebles(70, ((-10, -58, 21.5), (10, -42, 21.8)), "machinery", (1.0, 4.2))
    b.greebles(60, ((-9, 38, -17.8), (9, 68, -17.5)), "machinery", (1.0, 4.0), (0, 0, -1))
    for i in range(6):
        x, z = b.rng.uniform(-6, 6), b.rng.uniform(-6, 6)
        b.tube((x, -186, z), (x * 1.2, -205 - b.rng.uniform(0, 30), z * 1.2), 0.4, "machinery", r2=0.12, n=6)
    b.ball((0, -192, 0), 2.2, "glow_ember", 2)
    return b.finish()


def build(name, make, seed):
    b = Builder(name, seed)
    make(b)
    return b.finish()


def buoy():
    """Approach-lane marker."""
    b = Builder("buoy", 5)
    b.lathe([(0.0, -1.5), (0.5, -1.2), (0.8, 0.0), (0.5, 1.2), (0.0, 1.5)], "ceramic_dark", n=8, bevel=0.05)
    b.lathe([(1.5, -0.12), (1.7, -0.12), (1.7, 0.12), (1.5, 0.12)], "glow_teal", n=96)
    for k in range(3):
        t = TAU * k / 3
        b.tube((0.6 * math.cos(t), 0, 0.6 * math.sin(t)), (1.6 * math.cos(t), 0, 1.6 * math.sin(t)), 0.07, "copper", n=8)
    return b.finish()


def asteroid(index):
    b = Builder(f"rock_{index}", 100 + index)
    rng = b.rng
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=6, radius=1.0)
    offset = Vector((index * 13.7, index * 5.1, -index * 9.3))
    stretch = Vector((rng.uniform(0.75, 1.3), rng.uniform(0.75, 1.3), rng.uniform(0.65, 1.0)))
    craters = []
    for _ in range(16):
        d = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1))).normalized()
        craters.append((d, rng.uniform(0.10, 0.42)))
    for v in bm.verts:
        d = v.co.normalized()
        h = 1.0 + 0.42 * noise.noise(d * 1.1 + offset)
        h += 0.17 * noise.noise(d * 2.7 + offset)
        h += 0.045 * noise.noise(d * 5.5 + offset)
        h += 0.010 * noise.noise(d * 13.0 + offset)
        for axis, radius in craters:
            x = math.acos(max(-1, min(1, d.dot(axis)))) / radius
            if x < 1.0:
                h += radius * 0.20 * (x * x - 1.0)
            elif x < 1.45:
                h += radius * 0.09 * (1.45 - x) / 0.45
        v.co = Vector((d.x * stretch.x, d.y * stretch.y, d.z * stretch.z)) * h
    b.add(bm, "rock", sharp=180)
    return b.finish()


# --- preview renders -----------------------------------------------------


def preview(obj, directory):
    scene = bpy.context.scene
    radius = max(obj.dimensions) / 2
    centre = sum((obj.matrix_world @ Vector(c) for c in obj.bound_box), Vector()) / 8
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    cam.data.lens = 60
    cam.data.clip_end = radius * 40
    scene.camera = cam
    for energy, rot in ((4.5, (0.7, 0.2, 2.2)), (0.7, (2.2, 0.4, -0.6))):
        sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
        sun.data.energy = energy
        sun.rotation_euler = rot
        scene.collection.objects.link(sun)
    world = bpy.data.worlds.new("w")
    world.color = (0.02, 0.025, 0.035)
    scene.world = world
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = 900, 620
    for view, way in (("front", (0.85, 1.0, 0.62)), ("back", (-0.9, -1.0, 0.7)), ("top", (0.01, 0.02, 1.0))):
        cam.location = centre + Vector(way).normalized() * radius * 4.3
        cam.rotation_euler = (centre - cam.location).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = os.path.join(directory, f"{obj.name}-{view}.png")
        bpy.ops.render.render(write_still=True)


MODELS = {
    "saltwing": saltwing, "burr": burr, "drayman": drayman, "lantern": lantern,
    "snare": snare, "moth": moth, "rampart": rampart, "reeds": reeds, "coil": coil, "shard": shard,
    "spindle": spindle, "buoy": buoy,
    **{name: (lambda name=name, make=make, seed=seed: build(name, make, seed)) for name, (make, seed) in stations.ALL.items()},
    **{name: (lambda name=name, make=make, seed=seed: build(name, make, seed)) for name, (make, seed) in {**cargo.ALL, **orbit.ALL}.items()},
    **{f"rock_{i}": (lambda i=i: asteroid(i)) for i in range(4)},
}


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    names = list(MODELS)
    out = None
    if "--only" in args:
        names = args[args.index("--only") + 1].split(",")
    if "--preview" in args:
        out = args[args.index("--preview") + 1]
        os.makedirs(out, exist_ok=True)
    os.makedirs(OUT, exist_ok=True)
    for name in names:
        reset()
        obj = MODELS[name]()
        if out:
            preview(obj, out)


main()
