"""Builds every Apex model from scratch and exports glTF binaries.

Run:
  /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \
      --python tools/build_models.py -- [--only name,name] [--preview DIR]

All designs are original to this project. Blender +Y is the nose of a ship,
which the glTF exporter turns into -Z, Bevy's forward direction.
"""

import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector, noise

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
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


def saltwing():
    """Player courier. Deliberately lopsided: cockpit to port, boom to starboard."""
    b = Builder("saltwing", 11)
    skin = ["ceramic", "ceramic_dark", "copper"]
    b.loft([
        (-5.2, 1.15, 0.80, 0.0, 0.0, 3.2), (-4.2, 1.55, 1.02, 0.0, 0.0, 3.4),
        (-2.8, 1.75, 1.10, 0.0, 0.02, 3.6), (-1.2, 1.72, 1.05, 0.0, 0.0, 3.4),
        (0.4, 1.55, 0.95, -0.05, -0.04, 3.0), (2.0, 1.25, 0.78, -0.12, -0.10, 2.7),
        (3.6, 0.92, 0.58, -0.20, -0.16, 2.4), (5.0, 0.58, 0.38, -0.28, -0.20, 2.2),
        (6.1, 0.24, 0.17, -0.34, -0.22, 2.0),
    ], skin, n=28, panels=0.55, depth=0.045, accent=0.16)
    # Offset cockpit blister, faired into the port shoulder.
    b.loft([
        (-0.9, 0.42, 0.34, -0.92, 0.78, 2.4), (0.1, 0.66, 0.56, -0.95, 0.80, 2.4),
        (1.2, 0.68, 0.56, -0.94, 0.66, 2.3), (2.2, 0.50, 0.40, -0.88, 0.44, 2.2),
    ], ["ceramic_dark"], n=20, bevel=0.015)
    b.loft([
        (0.55, 0.60, 0.50, -0.94, 0.88, 2.2), (1.3, 0.62, 0.50, -0.93, 0.76, 2.2),
        (2.2, 0.48, 0.38, -0.88, 0.52, 2.1), (3.0, 0.22, 0.16, -0.80, 0.30, 2.0),
    ], ["glass"], n=24, bevel=0.0)
    for y, r in ((0.62, 0.63), (1.45, 0.62), (2.25, 0.47)):
        b.lathe([(r, y), (r + 0.045, y), (r + 0.045, y + 0.09), (r, y + 0.09)],
                "copper", n=28, at=(-0.93, 0, 0.80 - (y - 0.62) * 0.17))
    # Starboard outrigger: boom, long tank and secondary engine.
    for y in (-3.4, -1.5):
        b.box((3.0, 0.62, 0.24), (2.7, y, 0.05), "ceramic", rot=(0, -0.06, 0.05), bevel=0.05)
        b.tube((1.4, y + 0.42, 0.1), (4.1, y + 0.30, 0.2), 0.07, "copper", n=10)
    b.loft([
        (-4.4, 0.44, 0.44, 4.25, 0.15, 2.4), (-3.4, 0.62, 0.62, 4.25, 0.15, 2.6),
        (-0.6, 0.62, 0.62, 4.25, 0.15, 2.6), (0.9, 0.48, 0.48, 4.25, 0.15, 2.3),
        (1.9, 0.16, 0.16, 4.25, 0.15, 2.0),
    ], skin, n=20, panels=0.5, depth=0.03, accent=0.2)
    b.lathe([(0.63, -2.3), (0.68, -2.3), (0.68, -1.9), (0.63, -1.9)], "stripe", n=28, at=(4.25, 0, 0.15))
    # Port counterweight fin, swept back and canted down.
    b.box((2.3, 2.1, 0.16), (-2.55, -2.9, -0.25), "ceramic", rot=(0, 0.20, 0.30), bevel=0.04, taper=(0.45, 0.8))
    b.box((0.5, 2.0, 0.18), (-3.45, -3.2, -0.45), "stripe", rot=(0, 0.20, 0.30), bevel=0.04)
    # Copper radiator comb along the spine.
    for i in range(13):
        b.box((0.055, 1.7, 0.62 - abs(i - 6) * 0.045), (-0.42 + i * 0.12 + 0.35, -3.1, 1.22), "copper", bevel=0.012)
    b.box((1.75, 1.95, 0.12), (0.65, -3.1, 1.06), "machinery", bevel=0.02)
    # Twin unequal guns under the chin.
    for x, r in ((0.55, 0.105), (-0.75, 0.075)):
        b.tube((x, 1.4, -0.82), (x, 5.2, -0.62), r, "machinery", n=14)
        b.tube((x, 4.5, -0.66), (x, 5.0, -0.64), r * 1.55, "copper", n=14, bevel=0.01)
        b.box((r * 5, 1.5, 0.34), (x, 1.6, -0.86), "ceramic_dark", bevel=0.04)
    b.engine((-0.62, -5.0, 0.0), 0.74, 1.15)
    b.engine((0.78, -5.0, -0.05), 0.52, 0.90)
    b.engine((4.25, -4.3, 0.15), 0.42, 0.75)
    b.greebles(26, ((-1.0, -4.8, 0.98), (-0.55, -1.2, 1.06)), "machinery", (0.09, 0.3))
    b.greebles(30, ((-1.1, -4.6, -1.05), (1.1, 0.0, -0.98)), "machinery", (0.1, 0.42), (0, 0, -1))
    b.ball((-3.85, -4.05, -0.62), 0.07, "glow_ember", 2)
    b.ball((4.90, -0.6, 0.15), 0.07, "glow_teal", 2)
    b.tube((0.2, -1.0, 1.0), (0.2, -1.4, 2.2), 0.025, "machinery", r2=0.008, n=6)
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
    # Berthing cradle at +Y: four bent arms reaching past an open throat.
    b.lathe([(12, 104), (30, 110), (33, 118), (28, 120), (14, 112)], "machinery", n=48, bevel=0.3)
    b.lathe([(20, 113.6), (22, 114.4), (22, 115.4), (20, 114.6)], "glow_teal", n=64)
    for k in range(4):
        t = TAU * k / 4 + 0.4
        c, s = math.cos(t), math.sin(t)
        joints = [(29, 116), (46, 134), (46, 172), (34, 188)]
        for (r0, y0), (r1, y1) in zip(joints, joints[1:]):
            b.tube((c * r0, y0, s * r0), (c * r1, y1, s * r1), 2.6, "ceramic", n=8, bevel=0.2)
            b.tube((c * (r0 + 3.2), y0, s * (r0 + 3.2)), (c * (r1 + 3.2), y1, s * (r1 + 3.2)), 0.7, "copper", n=8)
        for r, y in joints[1:]:
            b.ball((c * r, y, s * r), 3.6, "machinery", 2)
        for i in range(8):
            y = 137 + i * 4.6
            b.ball((c * 43, y, s * 43), 0.8, "glow_amber", 2)
        b.box((5, 8, 5), (c * 31, 191, s * 31), "stripe", rot=(0, -t, 0), bevel=0.4)
    b.greebles(70, ((-10, -58, 21.5), (10, -42, 21.8)), "machinery", (1.0, 4.2))
    b.greebles(60, ((-9, 38, -17.8), (9, 68, -17.5)), "machinery", (1.0, 4.0), (0, 0, -1))
    for i in range(6):
        x, z = b.rng.uniform(-6, 6), b.rng.uniform(-6, 6)
        b.tube((x, -186, z), (x * 1.2, -205 - b.rng.uniform(0, 30), z * 1.2), 0.4, "machinery", r2=0.12, n=6)
    b.ball((0, -192, 0), 2.2, "glow_ember", 2)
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


def creel():
    """Jettisoned cargo pod: a ribbed drum in a wire basket."""
    b = Builder("creel", 9)
    b.lathe([(0.0, -0.9), (0.55, -0.9), (0.72, -0.7), (0.72, 0.7), (0.55, 0.9), (0.0, 0.9)], "stripe", n=10, bevel=0.03)
    for k in range(5):
        t = TAU * k / 5
        c, s = math.cos(t), math.sin(t)
        b.tube((c * 0.86, -1.05, s * 0.86), (c * 0.86, 1.05, s * 0.86), 0.045, "machinery", n=6)
    for y in (-1.0, 0.0, 1.0):
        b.lathe([(0.80, y - 0.05), (0.92, y - 0.05), (0.92, y + 0.05), (0.80, y + 0.05)], "copper", n=48)
    b.ball((0, 0.98, 0), 0.16, "glow_amber", 2)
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
    cam.location = centre + Vector((0.85, 1.0, 0.62)).normalized() * radius * 4.3
    cam.rotation_euler = (centre - cam.location).to_track_quat("-Z", "Y").to_euler()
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
    scene.render.filepath = os.path.join(directory, f"{obj.name}.png")
    bpy.ops.render.render(write_still=True)


MODELS = {
    "saltwing": saltwing, "burr": burr, "drayman": drayman, "lantern": lantern,
    "spindle": spindle, "buoy": buoy, "creel": creel,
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
