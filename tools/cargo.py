"""What floats out of a broken hold. Each kind of good travels in something of its own, so a pilot can tell from the
outside whether a crate is worth the detour, or the trouble. Used by build_models.py.

Everything is about two metres across and drawn in the game at 1.4 times that. +Z is up."""

import math

import bmesh
from mathutils import Euler, Matrix, Vector, noise

from stations import boxes, boulder, frame, hoop, lamps, struts, turned

TAU = math.tau
AXES = ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))


# --- parts ----------------------------------------------------------------


def spread(x, y, z):
    """The eight corners of a box."""
    return [Vector((sx * x, sy * y, sz * z)) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]


def cage(b, size, r, mat, foot=None, bevel=0.02):
    """Square posts along the twelve edges of a box, with castings on the corners for the crane to hold."""
    x, y, z = (s / 2 for s in size)
    places = []
    for u in (-1, 1):
        for v in (-1, 1):
            places += [(Matrix.Translation((0, u * y, v * z)), (2 * x, r, r)), (Matrix.Translation((u * x, 0, v * z)), (r, 2 * y, r)),
                       (Matrix.Translation((u * x, v * y, 0)), (r, r, 2 * z))]
    boxes(b, places, mat, bevel)
    boxes(b, [(Matrix.Translation(p), (r * 1.9,) * 3) for p in spread(x, y, z)], foot or mat, bevel * 1.5)


def strap(b, size, at, axis, wide, mat, thick=0.035):
    """A band all the way round a box, across the given axis."""
    half = [s / 2 + thick / 2 for s in size]
    u, v = [i for i in range(3) if i != axis]
    places = []
    for side in (-1, 1):
        for along, off in ((u, v), (v, u)):
            place, long = [0, 0, 0], [thick] * 3
            place[axis], place[off] = at, side * half[off]
            # Two sides run through and two fit between them: shared corners would leave holes.
            long[axis], long[along] = wide, 2 * half[along] + (thick if along == u else -thick)
            places.append((Matrix.Translation(place), long))
    boxes(b, places, mat, 0.008)


def latch(b, at, out, mat="machinery", big=1.0):
    """A toggle that keeps a lid shut. `out` points away from the box."""
    place = frame(at, out)
    boxes(b, [(place @ Matrix.Translation((0, 0.02, 0)), (0.16 * big, 0.05, 0.24 * big)), (place @ Matrix.Translation((0, 0.06, 0.03 * big)), (0.09 * big, 0.05, 0.13 * big))], mat, 0.008)


def ribs(b, along, half, n, size, mat, axis=1):
    """Upright ribs on the two long sides of a box."""
    places = []
    for i in range(n):
        t = -along + 2 * along * (i + 0.5) / n
        for side in (-1, 1):
            places.append((Matrix.Translation((side * half, t, 0) if axis == 1 else (t, side * half, 0)), size if axis == 1 else (size[1], size[0], size[2])))
    boxes(b, places, mat, 0.015)


def cross(b, a, c, r, mat, normal):
    """An X of flat bars between two opposite corners of a panel."""
    a, c, n = Vector(a), Vector(c), Vector(normal)
    mid, d = (a + c) / 2, (c - a)
    places = []
    for way in (d, d - 2 * d.project(Vector((0, 0, 1)))):
        y = way.normalized()
        x = y.cross(n).normalized()
        turn = Matrix((x, y, n)).transposed().to_4x4()
        places.append((Matrix.Translation(mid) @ turn, (r, d.length, r * 0.55)))
    boxes(b, places, mat, 0.012)


def label(b, at, out, size=(0.42, 0.26), mat="bone"):
    boxes(b, [(frame(at, out), (size[0], 0.02, size[1]))], mat, 0.004)


# --- food, water, cloth ---------------------------------------------------


def frost(b):
    """Cistern ice: a clear block, sawn from the comet, in an open cage."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=11, use_grid_fill=True)
    for v in bm.verts:
        d = v.co.copy()
        worn = 1.0 - 0.10 * max(0.0, d.length - 0.62) / 0.24
        v.co = Vector((d.x * 1.80, d.y * 2.04, d.z * 1.80)) * worn + d.normalized() * 0.05 * noise.noise(d * 4.0 + Vector((3, 1, 7)))
    b.add(bm, "ice", sharp=40)
    cage(b, (2.0, 2.3, 2.0), 0.11, "ceramic", "machinery")
    for y in (-0.55, 0.55):
        strap(b, (1.80, 2.3, 1.80), y, 1, 0.12, "canvas", 0.03)
    boxes(b, [(Matrix.Translation((0, y, -0.93)), (1.9, 0.22, 0.16)) for y in (-0.8, 0, 0.8)], "machinery", 0.02)
    lamps(b, [(0.98, 1.13, 1.12)], 0.07, "glow_teal")


def larder(b, paint="moss", band="ceramic"):
    """Kelp flour and vat protein: a moulded case with soft corners, deep ribs and a lid that seals."""
    half = 0.86
    for z0, z1 in ((-0.78, 0.18), (0.24, 0.74)):
        b.loft([(-1.26, half - 0.16, (z1 - z0) / 2 - 0.10, 0, (z0 + z1) / 2, 7), (-1.18, half, (z1 - z0) / 2, 0, (z0 + z1) / 2, 7),
                (1.18, half, (z1 - z0) / 2, 0, (z0 + z1) / 2, 7), (1.26, half - 0.16, (z1 - z0) / 2 - 0.10, 0, (z0 + z1) / 2, 7)], paint, n=40, bevel=0.0)
    b.box((2 * half - 0.06, 2.42, 0.10), (0, 0, 0.21), "soot", bevel=0.01)
    ribs(b, 1.05, half + 0.02, 7, (0.10, 0.16, 0.62), paint)
    boxes(b, [(Matrix.Translation((0, -1.05 + 0.30 * i, 0.76)), (1.35, 0.14, 0.07)) for i in range(8)], paint, 0.02)
    for x in (-half - 0.02, half + 0.02):
        for y in (-0.72, 0.0, 0.72):
            latch(b, (x, y, 0.21), (x, 0, 0), big=1.15)
    for y in (-1.27, 1.27):
        struts(b, [((-0.34, y * 1.0, 0.02), (-0.34, y * 1.07, 0.02)), ((0.34, y * 1.0, 0.02), (0.34, y * 1.07, 0.02)), ((-0.36, y * 1.07, 0.02), (0.36, y * 1.07, 0.02))], 0.035, "machinery", 8)
        label(b, (0, y * 0.995, -0.42), (0, y, 0), (0.60, 0.28), band)
    boxes(b, [(Matrix.Translation((x, y, -0.84)), (0.26, 0.34, 0.14)) for x in (-0.56, 0.56) for y in (-0.9, 0.9)], "soot", 0.03)


def bales(b):
    """Loomcloth: five bolts, strapped down on a pallet."""
    boxes(b, [(Matrix.Translation((0, y, -0.86)), (2.0, 0.24, 0.10)) for y in (-1.1, -0.55, 0, 0.55, 1.1)]
          + [(Matrix.Translation((x, 0, -0.97)), (0.18, 2.46, 0.12)) for x in (-0.85, 0, 0.85)], "oak", 0.015)
    rolls = [(-0.66, -0.47, "cloth_red"), (0.0, -0.47, "canvas"), (0.66, -0.47, "cloth_blue"), (-0.33, 0.10, "canvas"), (0.33, 0.10, "cloth_red")]
    for x, z, paint in rolls:
        # The end of a bolt shows how it is wound.
        bm = bmesh.new()
        n, turns, long = 26, 5, 1.18 + b.rng.uniform(-0.04, 0.04)
        line = [(0.05 + 0.27 * i / (n * turns), TAU * i / n) for i in range(n * turns + 1)]
        ends = [[bm.verts.new((x + r * math.cos(t), y - (0.05 * (r / 0.32) if y > 0 else -0.05 * (r / 0.32)), z + r * math.sin(t))) for r, t in line] for y in (-long, long)]
        for i in range(len(line) - 1):
            bm.faces.new((ends[0][i], ends[0][i + 1], ends[1][i + 1], ends[1][i]))
        b.add(bm, paint, sharp=60)
        turned(b, [(0.0, -long + 0.03), (0.315, -long + 0.035), (0.315, long - 0.035), (0.0, long - 0.03)], paint, Matrix.Translation((x, 0, z)), 26, 0.0)
        b.tube((x, -long - 0.06, z), (x, long + 0.06, z), 0.05, "oak", n=10)
    for y in (-0.62, 0.62):
        path = [(-1.02, -0.90), (-1.00, -0.40), (-0.70, 0.02), (-0.62, 0.32), (-0.34, 0.45), (0.34, 0.45), (0.62, 0.32), (0.70, 0.02), (1.00, -0.40), (1.02, -0.90)]
        places = []
        for (x0, z0), (x1, z1) in zip(path, path[1:]):
            places.append((Matrix.Translation(((x0 + x1) / 2, y, (z0 + z1) / 2)) @ Euler((0, -math.atan2(z1 - z0, x1 - x0), 0)).to_matrix().to_4x4(), (math.hypot(x1 - x0, z1 - z0) + 0.02, 0.12, 0.025)))
        boxes(b, places, "stripe", 0.004)
        b.box((0.18, 0.20, 0.09), (0, y, 0.48), "machinery", bevel=0.015)


# --- ore, plate, salt -----------------------------------------------------


def skip(b):
    """Raw ore: a dented tub with what was dug still in it, under a net."""
    bm = bmesh.new()
    low, high = [], []
    outline = [(-0.62, -1.0), (0.62, -1.0), (0.80, -0.82), (0.80, 0.82), (0.62, 1.0), (-0.62, 1.0), (-0.80, 0.82), (-0.80, -0.82)]
    for x, y in outline:
        low.append(bm.verts.new((x * 0.86, y * 0.90, -0.90)))
        high.append(bm.verts.new((x * 1.22, y * 1.18, 0.28)))
    lip = [bm.verts.new((v.co.x * 0.91, v.co.y * 0.92, 0.28)) for v in high]
    deep = [bm.verts.new((v.co.x * 0.80, v.co.y * 0.82, -0.5)) for v in high]
    for p, q in ((low, high), (high, lip), (lip, deep)):
        for i in range(8):
            j = (i + 1) % 8
            bm.faces.new((p[i], p[j], q[j], q[i]))
    bm.faces.new(low)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    b.add(bm, "ochre", 0.025)
    for i in range(3):
        t = -0.58 + 0.44 * i
        f = 0.86 + 0.36 * (t + 0.9) / 1.18
        g = 0.90 + 0.28 * (t + 0.9) / 1.18
        pts = [Vector((x * f * 1.01, y * g * 1.01, t)) for x, y in outline]
        struts(b, list(zip(pts, pts[1:] + pts[:1])), 0.045, "machinery", 6)
    pts = [Vector((x * 1.20, y * 1.165, 0.30)) for x, y in outline]
    struts(b, list(zip(pts, pts[1:] + pts[:1])), 0.075, "machinery", 8)
    for i in range(20):
        t, r = b.rng.uniform(0, TAU), math.sqrt(b.rng.random())
        x, y = r * math.cos(t) * 0.70, r * math.sin(t) * 0.86
        size = b.rng.uniform(0.18, 0.36)
        boulder(b, (x, y, 0.16 + 0.30 * (1 - r * r) + b.rng.uniform(-0.05, 0.12)), size, (b.rng.uniform(0.8, 1.25), b.rng.uniform(0.8, 1.25), b.rng.uniform(0.7, 1.0)), "ore" if i % 3 else "rock", i + 5, sub=3, rough=2.6)
    top = lambda u, v: Vector((u * 0.95, v * 1.14, 0.36 + 0.46 * (1 - abs(u) ** 2.4) * (1 - abs(v) ** 2.4)))
    lines = []
    for k in range(-2, 3):
        run = [i / 7 - 1 for i in range(15)]
        lines += [(top(k / 2.4, p), top(k / 2.4, q)) for p, q in zip(run, run[1:])]
        lines += [(top(p, k / 2.4), top(q, k / 2.4)) for p, q in zip(run, run[1:])]
    struts(b, lines, 0.018, "canvas", 5)
    for y in (-1.16, 1.16):
        hoop(b, 0.20, 0.045, "machinery", Matrix.Translation((0, y, 0.12)) @ Matrix.Rotation(0.2 * (1 if y > 0 else -1), 4, "X"), n=20, k=8)


def plates(b):
    """Hull plate: a stack that nobody trusted to stay a stack."""
    z = -0.80
    paints = ["ceramic", "machinery", "ceramic", "ceramic_dark", "ceramic", "stripe", "ceramic", "machinery", "ceramic"]
    for i, paint in enumerate(paints):
        thick = 0.13 if i % 3 else 0.17
        w, l = 1.72 + b.rng.uniform(-0.05, 0.05), 2.36 + b.rng.uniform(-0.08, 0.08)
        turn = b.rng.uniform(-0.025, 0.025)
        bm = bmesh.new()
        cut = 0.22
        ring = [(-w / 2 + cut, -l / 2), (w / 2 - cut, -l / 2), (w / 2, -l / 2 + cut), (w / 2, l / 2 - cut), (w / 2 - cut, l / 2), (-w / 2 + cut, l / 2), (-w / 2, l / 2 - cut), (-w / 2, -l / 2 + cut)]
        low, high = ([bm.verts.new((x, y, s * thick / 2)) for x, y in ring] for s in (-1, 1))
        for k in range(8):
            j = (k + 1) % 8
            bm.faces.new((low[k], low[j], high[j], high[k]))
        bm.faces.new(high)
        bm.faces.new(low)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        b.add(bm, paint, 0.012, Matrix.Translation((0, 0, z + thick / 2)) @ Matrix.Rotation(turn, 4, "Z"))
        z += thick + 0.035
    tall = z + 0.80
    mid = -0.80 + tall / 2
    holes = [(x, y) for x in (-0.5, 0, 0.5) for y in (-0.85, -0.28, 0.28, 0.85)]
    lamps(b, [(x, y, z - 0.035) for x, y in holes], 0.055, "machinery")
    posts = [(sx * 0.93, sy * 0.72) for sx in (-1, 1) for sy in (-1, 1)]
    boxes(b, [(Matrix.Translation((x, y, mid)), (0.12, 0.26, tall + 0.22)) for x, y in posts], "stripe", 0.02)
    boxes(b, [(Matrix.Translation((0, y, h)), (2.0, 0.20, 0.10)) for y in (-0.72, 0.72) for h in (-0.90, z + 0.04)], "stripe", 0.02)
    struts(b, [((x, y, z + 0.02), (x, y, z + 0.22)) for x, y in posts], 0.05, "machinery", 8)
    lamps(b, [(0, 0.72, z + 0.12)], 0.06, "glow_amber")


def cask(b):
    """Reactor salt: more wall than room. It glows a little where the lid sits, which is considered normal."""
    size = 1.72
    boxes(b, [(Matrix.Identity(4), (size, size, size))], "ceramic_dark", 0.10)
    cage(b, (1.92, 1.92, 1.92), 0.24, "ceramic", "machinery", 0.035)
    for axis in AXES:
        out = Vector(axis)
        place = frame(out * size / 2, out)
        if axis[2] == 0:
            boxes(b, [(place @ Matrix.Rotation(turn, 4, "Y") @ Matrix.Translation((0, 0.05, 0)), (0.17, 0.10, 1.96)) for turn in (math.pi / 4, -math.pi / 4)], "ceramic", 0.02)
            turned(b, [(0.0, 0.17), (0.20, 0.17), (0.26, 0.12), (0.30, 0.0)], "machinery", place, 8, 0.012)
            hoop(b, 0.21, 0.022, "glow_salt", place @ Matrix.Translation((0, 0.165, 0)), n=28, k=6)
        else:
            turned(b, [(0.0, 0.20), (0.44, 0.20), (0.56, 0.13), (0.62, 0.0)], "machinery", place, 24, 0.015)
            hoop(b, 0.60, 0.028, "glow_salt", place @ Matrix.Translation((0, 0.03, 0)), n=48, k=6)
            boxes(b, [(place @ Matrix.Rotation(TAU * k / 6, 4, "Y") @ Matrix.Translation((0.50, 0.17, 0)), (0.10, 0.09, 0.10)) for k in range(6)], "copper", 0.012)


# --- machines, medicine, brandy, glass ------------------------------------


def crate(b):
    """Servo sets: a braced crate on runners, the kind that is dropped a lot."""
    size = (1.66, 2.10, 1.36)
    boxes(b, [(Matrix.Identity(4), size)], "olive_dark", 0.03)
    cage(b, (1.74, 2.18, 1.44), 0.17, "olive", "machinery", 0.02)
    x, y, z = 0.86, 1.08, 0.70
    for s in (-1, 1):
        for a in (-1, 0):
            cross(b, (s * x, a * 1.0 + 0.04, -0.60), (s * x, a * 1.0 + 0.96, 0.60), 0.11, "olive", (s, 0, 0))
        boxes(b, [(Matrix.Translation((s * x, 0, 0)), (0.10, 0.15, 1.30))], "olive", 0.015)
        cross(b, (-0.72, s * y, -0.60), (0.72, s * y, 0.60), 0.11, "olive", (0, s, 0))
    for at in (-0.52, 0.52):
        strap(b, (1.90, 2.3, 1.58), at, 1, 0.13, "canvas")
        b.box((0.20, 0.22, 0.08), (0.25, at, 0.84), "machinery", bevel=0.015)
    boxes(b, [(Matrix.Translation((x, 0, -0.90)), (0.20, 2.30, 0.18)) for x in (-0.62, 0, 0.62)], "oak", 0.02)
    label(b, (0.38, 0.0, 0.745), (0, 0, 1), (0.5, 0.36))


def medic(b):
    """Field medicine: white, clean, and cold inside. Everyone knows the band."""
    b.loft([(-1.12, 0.70, 0.66, 0, 0, 8), (-1.02, 0.84, 0.80, 0, 0, 8), (1.02, 0.84, 0.80, 0, 0, 8), (1.12, 0.70, 0.66, 0, 0, 8)], "bone", n=40, bevel=0.0)
    strap(b, (1.68, 2.2, 1.60), 0.0, 1, 0.34, "teal", 0.03)
    for y in (-0.62, 0.62):
        strap(b, (1.68, 2.2, 1.60), y, 1, 0.07, "ceramic_dark", 0.05)
    for s in (-1, 1):
        # A drop, not a cross: water, medicine, whatever keeps you going.
        bm = bmesh.new()
        ring = []
        for i in range(28):
            t = TAU * i / 28
            h = 0.17 * math.sin(t) + (0.20 * max(0.0, math.sin(t)) ** 6)
            ring.append((0.17 * math.cos(t) * (1 - 0.55 * max(0.0, math.sin(t)) ** 3), h - 0.04))
        near, far = ([bm.verts.new((s * (0.872 + d), u, v)) for u, v in ring] for d in (0.0, 0.03))
        for i in range(28):
            j = (i + 1) % 28
            bm.faces.new((near[i], near[j], far[j], far[i]))
        bm.faces.new(far)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        b.add(bm, "bone", sharp=30)
        for y in (-0.84, 0.84):
            latch(b, (s * 0.83, y, 0.25), (s, 0, 0), "ceramic_dark")
        struts(b, [((-0.42, s * 1.08, 0.18), (-0.42, s * 1.22, 0.18)), ((0.42, s * 1.08, 0.18), (0.42, s * 1.22, 0.18)), ((-0.45, s * 1.22, 0.18), (0.45, s * 1.22, 0.18))], 0.04, "machinery", 8)
        boxes(b, [(Matrix.Translation((0.28, s * 1.115, -0.24)), (0.42, 0.03, 0.22))], "soot", 0.006)
        boxes(b, [(Matrix.Translation((0.14 + 0.09 * i, s * 1.135, -0.24)), (0.055, 0.01, 0.12)) for i in range(4 if s > 0 else 3)], "glow_teal")
    boxes(b, [(Matrix.Translation((x, y, -0.84)), (0.22, 0.30, 0.12)) for x in (-0.55, 0.55) for y in (-0.8, 0.8)], "soot", 0.02)
    lamps(b, [(0.52, 0.86, 0.82), (-0.52, -0.86, 0.82)], 0.05, "glow_teal")


def barrels(b):
    """Ship's brandy: real wood, four to a rack. The rack is the cheap part."""
    for x, z in ((-0.50, -0.50), (0.50, -0.50), (-0.50, 0.50), (0.50, 0.50)):
        rows = [(0.0, -0.98), (0.33, -0.98), (0.35, -1.04), (0.385, -1.04)]
        rows += [(0.385 + 0.095 * (1 - (2 * i / 10 - 1) ** 2), -1.04 + 2.08 * i / 10) for i in range(1, 10)]
        rows += [(0.385, 1.04), (0.35, 1.04), (0.33, 0.98), (0.0, 0.98)]
        turned(b, rows, "oak", Matrix.Translation((x, 0, z)), 26, 0.0)
        for y, r in ((-0.93, 0.408), (-0.62, 0.450), (-0.30, 0.478), (0.30, 0.478), (0.62, 0.450), (0.93, 0.408)):
            hoop(b, r, 0.03, "copper", Matrix.Translation((x, y, z)), n=36, k=6, squash=1.5)
        b.tube((x, 0.0, z + 0.46), (x, 0.0, z + 0.52), 0.05, "canvas", n=10)
    cage(b, (2.10, 1.70, 2.10), 0.09, "machinery", "machinery", 0.012)
    boxes(b, [(Matrix.Translation((0, y, 0)), (2.06, 0.10, 0.08)) for y in (-0.62, 0.62)] + [(Matrix.Translation((0, y, 0)), (0.08, 0.10, 2.06)) for y in (-0.62, 0.62)], "machinery", 0.012)
    lamps(b, [(1.05, 0.85, 1.12)], 0.06, "glow_amber")


def vitrine(b):
    """Memory glass: a few kilos of it in a box built like a safe, doors sprung open."""
    x, y, z = 0.84, 0.78, 0.80
    wall = 0.12
    boxes(b, [(Matrix.Translation((s * x, 0, 0)), (wall, 2 * y, 2 * z)) for s in (-1, 1)] + [(Matrix.Translation((0, 0, s * z)), (2 * x + wall, 2 * y, wall)) for s in (-1, 1)]
          + [(Matrix.Translation((0, -y, 0)), (2 * x, wall, 2 * z))], "ceramic_dark", 0.03)
    for s in (-1, 1):
        swing = Matrix.Translation((s * (x + 0.02), y + 0.02, 0)) @ Matrix.Rotation(s * -2.05, 4, "Z")
        boxes(b, [(swing @ Matrix.Translation((-s * 0.41, 0.05, 0)), (0.82, 0.09, 2 * z + 0.08))], "ceramic_dark", 0.025)
        boxes(b, [(swing @ Matrix.Translation((-s * 0.41, 0.11, h)), (0.60, 0.05, 0.42)) for h in (-0.42, 0.42)], "machinery", 0.02)
        struts(b, [((s * (x + 0.04), y + 0.03, -z), (s * (x + 0.04), y + 0.03, z))], 0.05, "copper", 10)
        boxes(b, [(Matrix.Translation((s * (x + 0.07), -0.05, h)), (0.05, 1.10, 0.08)) for h in (-0.55, -0.2, 0.2, 0.55)], "copper", 0.015)
    # Slabs that hold more than anyone has read.
    for h in (-0.38, 0.36):
        boxes(b, [(Matrix.Translation((0, 0, h - 0.33)), (1.5, 1.35, 0.05))], "machinery", 0.01)
        slabs = [(Matrix.Translation((-0.56 + 0.225 * i, 0.12 + b.rng.uniform(-0.05, 0.05), h)) @ Matrix.Rotation(b.rng.uniform(-0.06, 0.06), 4, "Y"), (0.07, 0.86, 0.54 + b.rng.uniform(-0.08, 0.02))) for i in range(6)]
        boxes(b, slabs, "glow_memory", 0.012)
        boxes(b, [(p, (0.10, 0.12, s[2] + 0.05)) for p, s in slabs], "copper", 0.01)
    boxes(b, [(Matrix.Translation(p), (0.22, 0.22, 0.22)) for p in spread(x, y, z)], "machinery", 0.04)


# --- what wardens look for -------------------------------------------------


def blank(b):
    """Unstamped: a good container with the plate that says whose it is ground off."""
    b.loft([(-1.30, 0.62, 0.62, 0, 0, 14), (-1.06, 0.80, 0.80, 0, 0, 14), (1.06, 0.80, 0.80, 0, 0, 14), (1.30, 0.62, 0.62, 0, 0, 14)], "soot", n=48, bevel=0.0)
    for y in (-0.86, -0.02, 0.82):
        strap(b, (1.62, 2.6, 1.62), y, 1, 0.16, "oxide", 0.06)
    places = []
    for y in (-0.62, -0.44, -0.26, 0.22, 0.40, 0.58):
        places += [(Matrix.Translation((s * 0.81, y, 0)), (0.07, 0.07, 1.30)) for s in (-1, 1)] + [(Matrix.Translation((0, y, s * 0.81)), (1.30, 0.07, 0.07)) for s in (-1, 1)]
    boxes(b, places, "soot", 0.012)
    boxes(b, [(Matrix.Translation((s * 0.86, y, 0.72)), (0.12, 0.26, 0.20)) for s in (-1, 1) for y in (-0.86, -0.02, 0.82)], "machinery", 0.02)
    # Bright scratches where the stamp was.
    boxes(b, [(Matrix.Translation((0, 1.31, 0.0)), (0.74, 0.03, 0.44))], "machinery", 0.006)
    boxes(b, [(Matrix.Translation((b.rng.uniform(-0.2, 0.2), 1.33, b.rng.uniform(-0.14, 0.14))) @ Matrix.Rotation(b.rng.uniform(-0.7, 0.7), 4, "Y"), (b.rng.uniform(0.12, 0.34), 0.012, 0.016)) for _ in range(16)], "bone")
    boxes(b, [(Matrix.Translation((s * 0.5, -1.30, 0)), (0.10, 0.10, 0.9)) for s in (-1, 1)], "machinery", 0.015)


def drums(b):
    """Hushdust: sealed drums, no markings, tied together by someone in a hurry."""
    spots = [(-0.46, -0.44), (0.46, -0.48), (0.0, 0.36)]
    for i, (x, z) in enumerate(spots):
        shift = b.rng.uniform(-0.12, 0.12)
        rows = [(0.0, -0.95), (0.36, -0.95), (0.40, -1.0), (0.44, -0.96)]
        for y in (-0.60, 0.0, 0.60):
            rows += [(0.43, y - 0.10), (0.47, y - 0.04), (0.47, y + 0.04), (0.43, y + 0.10)]
        rows += [(0.44, 0.96), (0.40, 1.0), (0.36, 0.95), (0.0, 0.95)]
        turned(b, rows, ["violet", "soot", "violet"][i], Matrix.Translation((x, shift, z)), 30, 0.0)
        b.tube((x + 0.18, shift + 0.95, z + 0.10), (x + 0.18, shift + 1.02, z + 0.10), 0.08, "copper", n=12)
        hoop(b, 0.12, 0.012, "glow_dust", Matrix.Translation((x + 0.18, shift + 0.965, z + 0.10)), n=20, k=5)
    for y in (-0.42, 0.46):
        line = [(-0.96, -0.46), (-0.80, -0.80), (-0.44, -0.95), (0.44, -0.98), (0.80, -0.82), (0.97, -0.46), (0.88, -0.18), (0.42, 0.62), (0.18, 0.84), (-0.18, 0.84), (-0.42, 0.62), (-0.88, -0.16)]
        places = []
        for (x0, z0), (x1, z1) in zip(line, line[1:] + line[:1]):
            places.append((Matrix.Translation(((x0 + x1) / 2, y, (z0 + z1) / 2)) @ Euler((0, -math.atan2(z1 - z0, x1 - x0), 0)).to_matrix().to_4x4(), (math.hypot(x1 - x0, z1 - z0) + 0.02, 0.10, 0.025)))
        boxes(b, places, "canvas", 0.004)
        b.box((0.16, 0.18, 0.10), (0.66, y, 0.27), "machinery", rot=(0, 1.0, 0), bevel=0.015)


def longcase(b):
    """Stolen lances: two of the military's own cases, long, green, and missed by somebody."""
    for z, turn in ((-0.36, 0.0), (0.36, 0.05)):
        place = Matrix.Translation((0, 0, z)) @ Matrix.Rotation(turn, 4, "Z")
        for h, tall in ((-0.13, 0.36), (0.20, 0.22)):
            boxes(b, [(place @ Matrix.Translation((0, 0, h)), (0.92, 3.0, tall))], "olive", 0.06)
        boxes(b, [(place @ Matrix.Translation((0, 0, 0.075)), (0.86, 2.94, 0.06))], "soot", 0.0)
        boxes(b, [(place @ Matrix.Translation((s * 0.46, -1.1 + 0.55 * i, 0.07)), (0.07, 0.17, 0.26)) for s in (-1, 1) for i in range(5)], "machinery", 0.015)
        boxes(b, [(place @ Matrix.Translation((s * 0.38, t * 1.42, h)), (0.24, 0.24, 0.20)) for s in (-1, 1) for t in (-1, 1) for h in (-0.24, 0.24)], "machinery", 0.03)
        boxes(b, [(place @ Matrix.Translation((0.0, -0.75 + 0.5 * i, 0.32)), (0.62, 0.20, 0.03)) for i in range(4)], "olive", 0.01)
        boxes(b, [(place @ Matrix.Translation((s * 0.472, -0.28, -0.14)), (0.012, 0.62, 0.10)) for s in (-1, 1)], "ochre")
        for s in (-1, 1):
            struts(b, [(place @ Vector((-0.2, s * 1.48, -0.1)), place @ Vector((-0.2, s * 1.60, -0.1))), (place @ Vector((0.2, s * 1.48, -0.1)), place @ Vector((0.2, s * 1.60, -0.1))),
                       (place @ Vector((-0.22, s * 1.60, -0.1)), place @ Vector((0.22, s * 1.60, -0.1)))], 0.03, "machinery", 8)
    for y in (-0.85, 0.85):
        strap(b, (1.06, 3.2, 1.50), y, 1, 0.12, "canvas", 0.03)
    lamps(b, [(0.34, 1.44, 0.72)], 0.05, "glow_ember")


def berth(b):
    """Captives: a pressure drum with one small window. Somebody has left the light on."""
    turned(b, [(0.0, -1.30), (0.40, -1.26), (0.72, -1.08), (0.84, -0.80), (0.84, 0.80), (0.72, 1.08), (0.40, 1.26), (0.0, 1.30)], ["ceramic", "ceramic_dark"], Matrix.Identity(4), 32, 0.0, 0.5, 0.02, 0.3)
    for y in (-0.80, -0.27, 0.27, 0.80):
        hoop(b, 0.86, 0.055, "machinery", Matrix.Translation((0, y, 0)), n=48, k=8)
    face = frame((0, 1.24, 0), (0, 1, 0))
    turned(b, [(0.0, 0.05), (0.42, 0.05), (0.50, 0.0), (0.50, -0.12)], "machinery", face, 28, 0.015)
    turned(b, [(0.0, 0.075), (0.21, 0.075)], "glow_window", face, 24, 0.0)
    hoop(b, 0.24, 0.045, "copper", face @ Matrix.Translation((0, 0.07, 0)), n=32, k=8)
    struts(b, [(face @ Vector((-0.08, 0.09, -0.2)), face @ Vector((-0.08, 0.09, 0.2))), (face @ Vector((0.08, 0.09, -0.2)), face @ Vector((0.08, 0.09, 0.2)))], 0.018, "machinery", 6)
    for s in (-1, 1):
        b.tube((s * 0.62, -0.95, 0.74), (s * 0.62, 0.95, 0.74), 0.15, "stripe", n=16, bevel=0.03)
        struts(b, [((s * 0.62, y, 0.74), (s * 0.48, y, 0.60)) for y in (-0.6, 0.6)], 0.05, "machinery", 8)
        boxes(b, [(Matrix.Translation((s * 0.56, 0, -0.86)), (0.12, 2.0, 0.12))], "machinery", 0.02)
        struts(b, [((s * 0.56, y, -0.86), (s * 0.48, y, -0.66)) for y in (-0.8, 0.8)], 0.05, "machinery", 8)
        # Chained shut from the outside.
        boxes(b, [(face @ Matrix.Rotation(0.6 * s, 4, "Y") @ Matrix.Translation((0, 0.12, 0)), (0.07, 0.03, 1.25))], "oxide", 0.01)
    lamps(b, [(0, -1.32, 0)], 0.07, "glow_ember")


ALL = {
    "frost": (frost, 11), "larder": (larder, 12), "vat": (lambda b: larder(b, "ochre", "bone"), 13), "bales": (bales, 14), "skip": (skip, 15), "plates": (plates, 16),
    "cask": (cask, 17), "crate": (crate, 18), "medic": (medic, 19), "barrels": (barrels, 20), "vitrine": (vitrine, 21),
    "blank": (blank, 22), "drums": (drums, 23), "longcase": (longcase, 24), "berth": (berth, 25),
}
