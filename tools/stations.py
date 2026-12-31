"""The stations of the Drift, one kind for each kind of place. Used by build_models.py.

+Y is the front. The lane, the cradle and the last metres before it are the same everywhere, so that a pilot
who can berth at one station can berth at all of them. Nothing may stand in front of y = 104 within 60 m of
the axis, and nothing further than 200 m from the middle.

Every station also says where it is solid (`rod`, `hoop_solid`, `disc`). That ends up in assets/models/solids.json
and is what ships bump into, so it has to be roughly true."""

import math

import bmesh
from mathutils import Matrix, Vector, noise

TAU = math.tau
UP = Matrix.Rotation(math.pi / 2, 4, "X")  # turns the +Y axis of a part to +Z


# --- where it is solid ----------------------------------------------------


def rod(b, a, c, r):
    b.solids.append({"kind": "rod", "a": game(a), "b": game(c), "r": r})


def hoop_solid(b, at, normal, major, minor):
    b.solids.append({"kind": "hoop", "a": game(at), "b": game(Vector(normal).normalized()), "r": major, "t": minor})


def disc(b, at, normal, radius, half):
    b.solids.append({"kind": "disc", "a": game(at), "b": game(Vector(normal).normalized()), "r": radius, "t": half})


def game(v):
    """Blender's axes to the game's."""
    return [round(v[0], 3), round(v[2], 3), round(-v[1], 3)]


# --- parts ----------------------------------------------------------------


def frame(at, axis):
    """A place whose +Y axis points along `axis`."""
    return Matrix.Translation(at) @ Vector((0, 1, 0)).rotation_difference(Vector(axis).normalized()).to_matrix().to_4x4()


def turned(b, profile, mats, place, n=48, bevel=0.1, panels=0.0, depth=0.5, accent=0.2):
    """Revolves an open (radius, y) line, starting and ending on the axis or closed with a cap."""
    bm = bmesh.new()
    rows = [[bm.verts.new((r * math.cos(TAU * i / n), y, r * math.sin(TAU * i / n))) for i in range(n)] for r, y in profile]
    for p, q in zip(rows, rows[1:]):
        for i in range(n):
            j = (i + 1) % n
            bm.faces.new((p[i], p[j], q[j], q[i]))
    for row, (r, _) in ((rows[0], profile[0]), (rows[-1], profile[-1])):
        if r > 1e-4:
            bm.faces.new(row)
    bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-4)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    if panels > 0:
        b.panelise(bm, panels, depth, accent, 1 if isinstance(mats, str) else len(mats))
    return b.add(bm, mats, bevel, place)


def hoop(b, radius, r, mats, place, n=0, k=10, arc=TAU, start=0.0, squash=1.0, panels=0.0, bevel=0.0):
    """A ring around the +Y axis of `place`, or a piece of one."""
    n = n or max(48, int(radius * 1.1))
    full = abs(arc - TAU) < 1e-6
    bm = bmesh.new()
    rows = []
    for i in range(n if full else n + 1):
        t = start + arc * i / n
        rows.append([bm.verts.new(((radius + r * math.cos(u)) * math.cos(t), r * squash * math.sin(u), (radius + r * math.cos(u)) * math.sin(t)))
                     for u in (TAU * (j + 0.5) / k for j in range(k))])
    for i in range(n):
        p, q = rows[i], rows[(i + 1) % len(rows)]
        for j in range(k):
            bm.faces.new((p[j], p[(j + 1) % k], q[(j + 1) % k], q[j]))
    if not full:
        bm.faces.new(rows[0])
        bm.faces.new(rows[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    if panels > 0:
        b.panelise(bm, panels, r * 0.05, 0.25, 1 if isinstance(mats, str) else len(mats))
    return b.add(bm, mats, bevel, place)


def struts(b, pairs, r, mat, n=6):
    """Many thin rods as one part."""
    bm = bmesh.new()
    for a, c in pairs:
        a, c = Vector(a), Vector(c)
        turn = Vector((0, 0, 1)).rotation_difference((c - a).normalized()).to_matrix().to_4x4()
        bmesh.ops.create_cone(bm, cap_ends=True, segments=n, radius1=r, radius2=r, depth=(c - a).length, matrix=Matrix.Translation((a + c) / 2) @ turn)
    return b.add(bm, mat)


def boxes(b, places, mat, bevel=0.0):
    """Many boxes as one part: (matrix, size)."""
    bm = bmesh.new()
    for place, size in places:
        bmesh.ops.create_cube(bm, size=1.0, matrix=place @ Matrix.Diagonal((*size, 1)))
    return b.add(bm, mat, bevel)


def windows(b, radius, y, place, share=0.65, size=(0.5, 0.9, 1.5), step=2.4, arc=TAU, start=0.0):
    """A deck of lit windows around the +Y axis of `place`, with dark gaps so it looks lived in."""
    n = max(4, int(radius * arc / step))
    lit = [start + arc * (i + 0.5) / n for i in range(n) if b.rng.random() < share]
    if lit:
        boxes(b, [(place @ Matrix.Rotation(-t, 4, "Y") @ Matrix.Translation((radius, y, 0)), size) for t in lit], "glow_window")


def truss(b, a, c, wide, mat="machinery", brace="copper", r=0.5):
    """A square girder with braces."""
    a, c = Vector(a), Vector(c)
    place, long = frame(a, c - a), (c - a).length
    corners = [(wide / 2 * x, wide / 2 * z) for x, z in ((1, 1), (-1, 1), (-1, -1), (1, -1))]
    at = lambda k, y: place @ Vector((corners[k % 4][0], y, corners[k % 4][1]))
    struts(b, [(at(k, 0), at(k, long)) for k in range(4)], r, mat, 8)
    bays = max(1, round(long / wide))
    step = long / bays
    struts(b, [(at(k + (i % 2), i * step), at(k + 1 - (i % 2), (i + 1) * step)) for i in range(bays) for k in range(4)], r * 0.55, brace)
    struts(b, [(at(k, i * step), at(k + 1, i * step)) for i in range(bays + 1) for k in range(4)], r * 0.55, mat)


def capsule(b, a, c, r, mats, panels=0.5, bands=3, band="machinery", n=28):
    """A pressure hull: a cylinder with rounded ends and a few bands."""
    a, c = Vector(a), Vector(c)
    place, long = frame(a, c - a), (c - a).length
    cap = min(r * 0.6, long * 0.25)
    turned(b, [(r * 0.45, 0), (r * 0.82, cap * 0.35), (r, cap)] + [(r, cap + (long - 2 * cap) * i / 6) for i in range(1, 7)]
           + [(r * 0.82, long - cap * 0.35), (r * 0.45, long)], mats, place, n, 0.06, panels, 0.25, 0.25)
    for i in range(bands):
        y = cap + (long - 2 * cap) * (i + 0.5) / bands
        hoop(b, r + 0.15, 0.55, band, place @ Matrix.Translation((0, y, 0)), n=n, k=6, squash=1.6)


def dish(b, at, r, look):
    place = frame(at, look)
    turned(b, [(0.0, 0.0), (r * 0.45, r * 0.10), (r * 0.8, r * 0.30), (r, r * 0.52), (r * 1.02, r * 0.46), (r * 0.8, r * 0.22), (r * 0.4, 0.0), (0.0, -r * 0.08)],
           "bone", place, 28, 0.0)
    struts(b, [(place @ Vector((r * 0.7 * math.cos(t), r * 0.27, r * 0.7 * math.sin(t))), place @ Vector((0, r * 0.95, 0))) for t in (0.3, 2.4, 4.5)], r * 0.025, "machinery")
    b.ball(place @ Vector((0, r * 0.95, 0)), r * 0.08, "copper", 2)


def lamps(b, points, r=0.8, mat="glow_amber"):
    bm = bmesh.new()
    for p in points:
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=r, matrix=Matrix.Translation(p))
    return b.add(bm, mat)


def boulder(b, at, radius, stretch, mats, seed, sub=6, shape=None, rough=1.0, cut=None):
    """A lump of rock or ice. `shape(direction, height)` may carve it, and `cut` says where the inside shows."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=1.0)
    off = Vector((seed * 3.7, -seed * 1.9, seed * 0.7))
    for v in bm.verts:
        d = v.co.normalized()
        h = 1.0 + rough * (0.20 * noise.noise(d * 1.2 + off) + 0.10 * noise.noise(d * 2.9 + off) + 0.035 * noise.noise(d * 7.0 + off) + 0.012 * noise.noise(d * 17.0 + off))
        if shape:
            h = shape(d, h)
        v.co = d * h
    if cut:
        for f in bm.faces:
            f.material_index = 1 if cut(f.calc_center_median().normalized()) else 0
    for v in bm.verts:
        v.co = Vector((v.co.x * stretch[0], v.co.y * stretch[1], v.co.z * stretch[2])) * radius
    return b.add(bm, mats, 0, Matrix.Translation(at), sharp=32)


# --- the same everywhere --------------------------------------------------


def cradle(b):
    """Berthing cradle at +Y: four bent arms reaching past an open throat."""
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


def neck(b, y0, skin, r=11.5):
    """From the body of a station out to its cradle."""
    long = 104 - y0
    b.loft([(y0, r * 1.25, r * 1.25, 0, 0, 2.6), (y0 + long * 0.12, r * 1.25, r * 1.25, 0, 0, 2.6), (y0 + long * 0.2, r, r, 0, 0, 2.4),
            (y0 + long * 0.5, r, r, 0, 0, 2.4), (y0 + long * 0.8, r, r, 0, 0, 2.4), (y0 + long * 0.86, r * 1.18, r * 1.18, 0, 0, 2.6), (104.5, r * 1.18, r * 1.18, 0, 0, 2.6)],
           skin, n=36, bevel=0.12, panels=0.6, depth=0.5, accent=0.2)
    for y in (y0 + long * 0.34, y0 + long * 0.66):
        windows(b, r + 0.1, y, Matrix.Identity(4))
    rod(b, (0, y0, 0), (0, 106 - r * 1.3, 0), r * 1.3)
    cradle(b)


# --- quarry ---------------------------------------------------------------


def grist(b):
    """A small asteroid held in a cage, with a terraced pit cut into its shoulder."""
    skin = ["ceramic", "ceramic_dark", "stripe", "copper"]
    mid = Vector((0, -30, 0))
    pit = Vector((0.62, 0.30, 0.72)).normalized()

    def dig(d, h):
        x = d.angle(pit) / 0.66
        if x >= 1.0:
            return h
        # Six benches, each a step further down.
        bench = math.floor((1.0 - x) * 6.0) / 6.0
        ramp = min(1.0, ((1.0 - x) * 6.0 % 1.0) * 7.0) / 6.0
        return min(h, 1.02) - 0.44 * (bench + ramp)

    boulder(b, mid, 78, (0.98, 1.16, 0.92), ["rock", "ore"], 4, 7, dig, 0.8, lambda d: d.angle(pit) < 0.655)
    rod(b, (0, -52, 0), (0, -8, 0), 74)

    # The cage: ribs from the front collar to the rear one, clear of the pit.
    away = math.atan2(pit.z, pit.x)
    for k in range(6):
        t = away + math.radians(48) + k * math.radians(264 / 5)
        c, s = math.cos(t), math.sin(t)
        path = [Vector((c * 97 * math.sin(p), -30 + 108 * math.cos(p), s * 97 * math.sin(p))) for p in (math.radians(12 + 156 * i / 12) for i in range(13))]
        for a, e in zip(path, path[1:]):
            b.tube(a, e, 2.5, "ceramic" if k % 2 else "ceramic_dark", n=8, bevel=0.2)
        struts(b, [(a * 1.0 + Vector((c, 0, s)) * 4.2, e + Vector((c, 0, s)) * 4.2) for a, e in zip(path, path[1:])], 0.8, "copper", 8)
        for i in (3, 6, 9):
            p = path[i]
            inward = (mid - p).normalized()
            b.tube(p, p + inward * 14, 2.0, "machinery", n=10)
            b.tube(p + inward * 12, p + inward * 17, 5.5, "stripe", r2=7.0, n=12, bevel=0.3)
            b.ball(p, 4.2, "machinery", 2)
        lamps(b, [path[i] + Vector((c, 0, s)) * 5.6 for i in range(1, 12, 2)])
    hoop(b, 97, 2.2, "ceramic_dark", Matrix.Translation((0, -30, 0)), k=8, arc=math.radians(264), start=away + math.radians(48))
    hoop(b, 24, 4.0, skin, Matrix.Translation((0, 74, 0)), k=8, panels=0.5)
    hoop(b, 24, 4.0, skin, Matrix.Translation((0, -134, 0)), k=8, panels=0.5)

    # A bucket wheel on a boom, working its way round the pit.
    rim = mid + Vector((pit.x * 58, pit.y * 58 + 52, pit.z * 58 + 6))
    face = mid + pit * 60
    truss(b, rim + pit * 14, face + pit * 10, 6, "stripe", "machinery", 0.7)
    b.tube(rim - pit * 14, rim + pit * 22, 5, "machinery", n=16, bevel=0.3)
    b.box((14, 12, 10), rim + pit * 20, "stripe", bevel=0.5)
    axle = (face - rim).cross(pit).normalized()
    wheel = frame(face + pit * 10, axle)
    hoop(b, 11, 1.2, "machinery", wheel, n=40, k=8)
    struts(b, [(wheel @ Vector((0, 0, 0)), wheel @ Vector((11 * math.cos(TAU * i / 6), 0, 11 * math.sin(TAU * i / 6)))) for i in range(6)], 0.6, "copper")
    boxes(b, [(wheel @ Matrix.Rotation(TAU * i / 12, 4, "Y") @ Matrix.Translation((12.5, 0, 0)), (4.0, 5.0, 2.2)) for i in range(12)], "copper", 0.15)
    side = pit.orthogonal().normalized()
    other = pit.cross(side)
    for ring, down in ((0.52, 60), (0.36, 52), (0.18, 46)):
        lamps(b, [mid + (pit * math.cos(ring) + (side * math.cos(a) + other * math.sin(a)) * math.sin(ring)) * (down + 12) for a in (TAU * i / 14 + ring for i in range(14))], 0.9)

    # Ore silos around the neck, fed by pipes out of the rock.
    neck(b, 56, ["ceramic", "ceramic_dark", "bone", "copper"])
    for k in range(6):
        t = TAU * (k + 0.5) / 6
        c, s = math.cos(t), math.sin(t)
        place = Matrix.Translation((c * 27, 0, s * 27))
        turned(b, [(2.0, 66), (8.0, 74), (8.2, 76), (8.2, 82), (8.2, 88), (8.2, 94), (6.0, 98), (1.5, 99)], ["oxide" if k % 3 == 0 else "bone", "stripe", "ceramic_dark"], place, 20, 0.12, 0.35, 0.3)
        b.tube((c * 27, 67, s * 27), (c * 36, 40, s * 36), 1.6, "copper", n=10)
    disc(b, (0, 82, 0), (0, 1, 0), 35.5, 17)

    # People live at the back, as far from the dust as they can get.
    b.loft([(-190, 5, 5, 0, 0, 2.4), (-184, 13, 13, 0, 0, 2.6), (-172, 15, 15, 0, 0, 2.6), (-160, 15, 15, 0, 0, 2.6), (-148, 13, 13, 0, 0, 2.6), (-128, 20, 20, 0, 0, 2.6)], skin[:2] + ["bone"], n=32, bevel=0.15, panels=0.6, depth=0.5)
    for y in (-178, -166, -154):
        windows(b, 14.9, y, Matrix.Identity(4), 0.7)
    for ang in (0.9, 4.0):
        c, s = math.cos(ang), math.sin(ang)
        b.tube((c * 12, -168, s * 12), (c * 80, -168, s * 80), 1.1, "machinery", n=10)
        boxes(b, [(Matrix.Rotation(-ang, 4, "Y") @ Matrix.Translation((26 + i * 6.6, -168, 0)), (5.8, 24, 0.4)) for i in range(8)], "copper", 0.05)
    rod(b, (0, -184, 0), (0, -128, 0), 16)


# --- orchard --------------------------------------------------------------


def trellis(b):
    """Five greenhouses on a wreath around a hub. The last one is still only ribs."""
    skin = ["bone", "ceramic", "ceramic_dark", "verdigris"]
    turned(b, [(0, -52), (6, -50), (10, -34), (19, -30), (22, -24), (22, -16), (22, -8), (22, 0), (22, 8), (22, 16), (17, 21), (13, 23), (13, 34), (18, 37), (18, 44), (10, 49), (4, 51), (0, 51)],
           skin, UP, 40, 0.15, 0.6, 0.6)
    for y in (-20, -12, 4, 12, 40.5):
        windows(b, 18.1 if y > 30 else 22.1, y, UP, 0.7)
    rod(b, (0, 0, -38), (0, 0, 40), 24)
    neck(b, 18, skin)

    for r, z in ((106, 0), (118, 0)):
        hoop(b, r, 2.4, skin, UP @ Matrix.Translation((0, z, 0)), k=8, panels=0.35)
    struts(b, [((106 * math.cos(t), 106 * math.sin(t), 0), (118 * math.cos(t), 118 * math.sin(t), 0)) for t in (TAU * i / 60 for i in range(60))], 0.8, "copper")
    hoop_solid(b, (0, 0, 0), (0, 0, 1), 112, 8)

    for k, (deg, r) in enumerate(((48, 27), (132, 31), (200, 37), (272, 33), (340, 28))):
        t = math.radians(deg)
        at = Vector((112 * math.cos(t), 112 * math.sin(t), 3))
        place = Matrix.Translation(at)
        done = k != 4
        # The dish the garden stands in.
        turned(b, [(0, -r * 0.62), (r * 0.16, -r * 0.60), (r * 0.30, -r * 0.42), (r * 0.72, -r * 0.24), (r * 1.02, -r * 0.08), (r * 1.06, 0), (r * 1.04, 1.4), (r * 0.98, 1.4), (r * 0.96, 0.2), (0, 0.2)],
               skin, place @ UP, 48, 0.12, 0.45, 0.4)
        windows(b, r * 0.90, -r * 0.15, place @ UP, 0.6)
        b.tube(at + Vector((0, 0, -r * 0.6)), at + Vector((0, 0, -r * 0.95)), 0.8, "machinery", r2=0.2, n=8)
        rod(b, at, at, r * 1.05)
        out = at.normalized()
        for dz in (-3, 5):
            b.tube(Vector((0, 0, dz)) + out * 18, at - out * r * 0.98 + Vector((0, 0, dz - 3)), 2.0, "ceramic_dark", n=10)
        b.tube(out * 18, at - out * r * 0.98, 1.0, "copper", n=8)

        # Ribs, and a few panes that are shut.
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=3, radius=r)
        ribs = [(place @ e.verts[0].co, place @ e.verts[1].co) for e in bm.edges if min(v.co.z for v in e.verts) > -0.5]
        if done:
            struts(b, ribs, 0.30, "bone", 5)
        else:
            struts(b, [e for e in ribs if (e[0] + e[1]).z / 2 - at.z < r * (0.35 + 0.5 * b.rng.random())], 0.34, "copper", 5)
        shut = bmesh.new()
        for f in bm.faces:
            if done and f.calc_center_median().z > 0 and b.rng.random() < 0.20:
                shut.faces.new([shut.verts.new(v.co * 0.995) for v in f.verts]).material_index = 0 if b.rng.random() < 0.7 else 1
        bm.free()
        bmesh.ops.solidify(shut, geom=shut.faces[:], thickness=0.12)
        b.add(shut, ["glass", "ceramic"], 0, place)

        if not done:
            truss(b, at + Vector((r * 0.5, 0, 0)), at + Vector((r * 0.5, 0, r * 1.25)), 3, "stripe", "machinery", 0.4)
            truss(b, at + Vector((r * 0.5 + 6, 0, r * 1.2)), at + Vector((-r * 0.7, 0, r * 1.2)), 2.4, "stripe", "machinery", 0.35)
            boxes(b, [(place @ Matrix.Translation((b.rng.uniform(-0.6, 0.6) * r, b.rng.uniform(-0.6, 0.6) * r, 1.4)) @ Matrix.Rotation(b.rng.random() * 3, 4, "Z"), (3.4, 2.4, 2.2)) for _ in range(16)], "copper", 0.1)
            lamps(b, [at + Vector((r * 0.5 - i * 5, 0, r * 1.2 - 1.8)) for i in range(6)], 0.6)
            continue
        # The garden: a pond, beds, and trees that lean towards the lamp.
        turned(b, [(0, 0.3), (r * 0.94, 0.3), (r * 0.94, 0.7), (0, 0.9)], "soil", place @ UP, 40, 0)
        turned(b, [(0, 0.8), (r * 0.26, 0.8), (r * 0.26, 1.05), (0, 1.05)], "glass", Matrix.Translation(at + Vector((r * 0.4, -r * 0.3, 0))) @ UP, 28, 0)
        green = bmesh.new()
        for _ in range(int(r * 5)):
            a, d = b.rng.random() * TAU, r * 0.88 * math.sqrt(b.rng.random())
            tall = min(b.rng.uniform(1.2, 3.8), math.sqrt(max(1.0, (r * 0.93) ** 2 - d * d)) * 0.4)
            m = Matrix.Translation((d * math.cos(a), d * math.sin(a), 0.8 + tall * 0.7)) @ Matrix.Diagonal((tall * 0.9, tall * b.rng.uniform(0.7, 1.1), tall, 1))
            before = set(green.faces)
            bmesh.ops.create_icosphere(green, subdivisions=2, radius=1.0, matrix=m)
            shade = 0 if b.rng.random() < 0.6 else 1
            for f in set(green.faces) - before:
                f.material_index = shade
        # Blender changes the offsets of noise_vector at startup. Keep three fixed channels.
        offsets = (Vector((0, 0, 0)), Vector((17, 3, 5)), Vector((7, 29, 11)))
        for v in green.verts:
            p = v.co * 0.7
            v.co += Vector(tuple(noise.noise(p + offset) for offset in offsets)) * 0.45
        b.add(green, ["leaf", "leaf_young"], 0, place, sharp=180)
        b.tube(at, at + Vector((0, 0, r * 0.72)), 0.45, "machinery", n=8)
        lamps(b, [at + Vector((0, 0, r * 0.74))] + [at + Vector((r * 0.5 * math.cos(a), r * 0.5 * math.sin(a), r * 0.55)) for a in (TAU * i / 5 for i in range(5))], 1.0, "glow_window")

    # Mirrors that throw starlight down into the domes.
    b.tube((0, 0, 48), (0, 0, 92), 2.0, "machinery", n=12)
    b.ball((0, 0, 92), 4.5, "copper", 3)
    for i in range(7):
        t = math.radians(-20 - i * 140 / 6 - 20)
        m = Matrix.Translation((0, 0, 92)) @ Matrix.Rotation(t, 4, "Z") @ Matrix.Rotation(math.radians(-32), 4, "Y")
        b.tube(m @ Vector((3, 0, 0)), m @ Vector((62, 0, 0)), 0.7, "machinery", n=8)
        boxes(b, [(m @ Matrix.Translation((14 + j * 10.4, 0, 0.8)) @ Matrix.Rotation(0.10, 4, "X"), (9.8, 13 + j * 1.6, 0.3)) for j in range(5)], "mirror", 0.05)
    rod(b, (0, 0, 40), (0, 0, 92), 6)


# --- foundry --------------------------------------------------------------


def bellows(b):
    """Three furnaces side by side, cranes above them, and a hull on the slip below."""
    skin = ["soot", "oxide", "machinery", "ceramic_dark"]
    for x, z, r, back in ((-48, 4, 21, -128), (0, 10, 26, -104), (47, 2, 18, -140)):
        long = 44 - back
        sections = [(back, r * 0.70, r * 0.70, x, z, 2.6), (back + 8, r * 0.98, r * 0.98, x, z, 2.8)]
        sections += [(back + 8 + (long - 16) * i / 9, r, r, x, z, 2.8) for i in range(1, 10)] + [(44, r * 0.9, r * 0.9, x, z, 2.8)]
        b.loft(sections, skin, n=32, bevel=0.15, panels=0.65, depth=0.7, accent=0.25)
        for i in range(5):
            y = back + 18 + i * (long - 34) / 4
            hoop(b, r + 0.8, 1.7, "machinery" if i % 2 else "copper", Matrix.Translation((x, y, z)), n=32, k=6, squash=1.5)
        # The throat, open to the cold.
        turned(b, [(r * 0.62, 6), (r * 0.70, 2), (r * 1.02, -9), (r * 1.08, -9), (r * 1.0, -4), (r * 0.86, 4)], "copper", Matrix.Translation((x, back, z)), 40, 0.2)
        turned(b, [(0, -1.0), (r * 0.60, -1.0), (r * 0.60, 0.4), (0, 0.4)], "glow_ember", Matrix.Translation((x, back, z)), 40, 0)
        for i in range(5):
            b.box((r * 1.30, 1.2, 1.5), (x, back - 4, z - r * 0.44 + i * r * 0.22), "machinery", bevel=0.1)
        # Slits along the flank where the melt shows.
        boxes(b, [(Matrix.Translation((x, back + 18 + (i + 0.5) * (long - 34) / 4, z)) @ Matrix.Rotation(a, 4, "Y") @ Matrix.Translation((0, 0, r + 0.25)), (1.1, 9, 0.8)) for i in range(4) for a in (-0.75, -0.45, 0.45, 0.75)], "glow_ember")
        rod(b, (x, back + r, z), (x, 44 - r * 0.6, z), r * 1.05)

    # Everything meets in one heavy bulkhead, with offices along its brow.
    b.loft([(38, 70, 19, 0, 4, 5.0), (44, 74, 22, 0, 4, 5.0), (52, 74, 22, 0, 4, 5.0), (60, 74, 22, 0, 4, 5.0), (66, 62, 16, 0, 4, 5.0), (70, 24, 13, 0, 1, 4.0)], ["ceramic_dark", "soot", "stripe", "oxide"], n=64, bevel=0.3, panels=0.55, depth=0.8, accent=0.18)
    boxes(b, [(Matrix.Translation((-60 + i * 4.0, 60.5, 21 + 3.4 * j)), (2.2, 9.5, 1.1)) for i in range(31) for j in range(1) if b.rng.random() < 0.7], "glow_window")
    b.greebles(60, ((-66, 42, 25.5), (66, 58, 25.5)), "machinery", (1.5, 6.0))
    b.greebles(50, ((-66, 42, -17.5), (66, 58, -17.5)), "machinery", (1.5, 6.0), (0, 0, -1))
    rod(b, (-54, 53, 4), (54, 53, 4), 21)
    neck(b, 64, ["ceramic_dark", "soot", "stripe", "copper"])

    # Two crane rails and the bridges that run on them.
    for x in (-76, 74):
        truss(b, (x, 52, 58), (x, -118, 58), 7, "stripe", "machinery", 0.8)
        for y in (46, -34, -108):
            truss(b, (x * 0.82, y, 14), (x, y, 55), 4.5, "machinery", "copper", 0.6)
        rod(b, (x, 50, 58), (x, -116, 58), 5)
    for y, load in ((18, -34), (-52, 20), (-92, -8)):
        truss(b, (-76, y, 63), (74, y, 63), 6, "machinery", "copper", 0.7)
        b.box((13, 9, 7), (load, y, 58), "stripe", bevel=0.4)
        struts(b, [((load + dx, y, 55), (load + dx, y, 44)) for dx in (-4, 4)], 0.3, "machinery")
        b.box((18, 7, 4), (load, y, 42), "glow_ember" if load > 0 else "ceramic_dark", bevel=0.3)
        lamps(b, [(-68 + i * 17, y, 58.6) for i in range(9)], 0.7)
        rod(b, (-72, y, 63), (70, y, 63), 5)

    # Fins fanned out behind, to be rid of the heat.
    for i in range(11):
        a = math.radians(-60 + i * 12)
        m = Matrix.Translation((0, -96, 22)) @ Matrix.Rotation(a, 4, "Y")
        long = 74 - abs(i - 5) * 4
        b.box((0.7, 30, long), m @ Vector((0, 0, 20 + long / 2)), "copper" if i % 3 else "ceramic_dark", rot=(0, a, 0), bevel=0.1)
        b.box((1.0, 28, 0.5), m @ Vector((0, 0, 20 + long)), "glow_ember", rot=(0, a, 0), bevel=0)
        b.tube((0, -96, 26), m @ Vector((0, 0, 22)), 1.4, "machinery", n=8)
    disc(b, (0, -96, 38), (0, 1, 0), 60, 15)

    # The slip: a hull that so far is a keel, some ribs and a first few plates.
    truss(b, (0, 40, -72), (0, -120, -72), 5, "machinery", "copper", 0.7)
    for x in (-34, 34):
        for y in (30, -30, -90):
            truss(b, (x * 0.5, y, -16), (x, y, -52), 4, "machinery", "copper", 0.55)
        truss(b, (x, 40, -55), (x, -120, -55), 4.5, "stripe", "machinery", 0.6)
        rod(b, (x, 38, -55), (x, -118, -55), 4)
    for i in range(12):
        y = 32 - i * 12.5
        wide = 24 * math.sqrt(max(0.08, 1 - ((i - 6.2) / 7.2) ** 2))
        hoop(b, wide, 0.9, "bone", Matrix.Translation((0, y, -70 + wide)) @ Matrix.Diagonal((1, 1, 1, 1)), n=28, k=6, arc=math.radians(230), start=math.radians(155))
        if 2 < i < 9:
            for a in range(6):
                if b.rng.random() < 0.6:
                    t = math.radians(172 + a * 32)
                    b.box((1.0, 11.6, wide * 0.52), (wide * 1.03 * math.cos(t), y - 6.2, -70 + wide + wide * 1.03 * math.sin(t)), b.rng.choice(["bone", "stripe", "ceramic_dark"]), rot=(0, -t, 0), bevel=0.1)
    lamps(b, [(s * 31, 34 - i * 14, -52) for i in range(11) for s in (-1, 1)], 0.8)
    rod(b, (0, 24, -56), (0, -108, -56), 22)

    for x, y, tall in ((-22, 30, 34), (-14, 36, 46), (24, 28, 40)):
        turned(b, [(4.5, 0), (3.2, tall * 0.4), (2.8, tall), (3.6, tall + 2), (2.4, tall + 2), (2.2, tall)], "oxide", Matrix.Translation((x, y, 22)) @ UP, 18, 0.1)
        turned(b, [(0, tall + 0.6), (2.1, tall + 0.6), (2.1, tall + 1.0), (0, tall + 1.0)], "glow_ember", Matrix.Translation((x, y, 22)) @ UP, 18, 0)


# --- cistern --------------------------------------------------------------


def carafe(b):
    """Three parasols on stems, water hanging under them in drops, and the comet it comes from."""
    skin = ["bone", "ceramic", "navy", "ceramic_dark"]

    def drop(at, r, long):
        """A tank that hangs from its neck."""
        turned(b, [(0, -long), (r * 0.42, -long * 0.975), (r * 0.78, -long * 0.88), (r * 0.97, -long * 0.74), (r, -long * 0.62), (r * 0.90, -long * 0.46), (r * 0.62, -long * 0.26), (r * 0.34, -long * 0.12), (r * 0.24, 0), (0, 0)],
               ["ceramic", "bone", "navy"], Matrix.Translation(at) @ UP, 24, 0.0, 0.3, 0.2, 0.12)
        hoop(b, r * 1.0, r * 0.045, "copper", Matrix.Translation(at) @ UP @ Matrix.Translation((0, -long * 0.62, 0)), n=32, k=6)
        # The level, showing through a slit.
        full = b.rng.uniform(0.3, 0.9)
        boxes(b, [(Matrix.Translation(at) @ Matrix.Rotation(a, 4, "Z") @ Matrix.Translation((r * 1.005, 0, -long * (0.62 + 0.10 * (1 - full)))), (0.4, 0.9, long * 0.20 * full)) for a in (0.6, 2.7, 4.8)], "glow_teal")
        rod(b, Vector(at) + Vector((0, 0, -long * 0.45)), Vector(at) + Vector((0, 0, -long + r)), r)

    def parasol(at, r, thick, ring, drops, big):
        at = Vector(at)
        place = Matrix.Translation(at) @ UP
        turned(b, [(0, thick * 1.9), (r * 0.10, thick * 1.85), (r * 0.16, thick * 1.35), (r * 0.36, thick * 1.05), (r * 0.60, thick * 0.72), (r * 0.82, thick * 0.38), (r * 0.98, 0.0), (r, -thick * 0.14),
                   (r * 0.98, -thick * 0.32), (r * 0.80, -thick * 0.30), (r * 0.76, -thick * 0.55), (r * 0.40, -thick * 0.62), (r * 0.20, -thick * 0.9), (0, -thick * 0.9)],
               skin, place, 54, 0.0, 0.45, 0.4)
        for part, high in ((0.36, 1.05), (0.60, 0.72), (0.82, 0.38)):
            hoop(b, r * part, r * 0.011, "copper", place @ Matrix.Translation((0, thick * high + 0.2, 0)), n=54, k=6)
        lines = ((0.18, 1.33), (0.36, 1.07), (0.60, 0.74), (0.82, 0.40), (0.975, 0.04))
        struts(b, [(place @ Vector((r * p * math.cos(t), thick * h + 0.3, r * p * math.sin(t))), place @ Vector((r * q * math.cos(t), thick * g + 0.3, r * q * math.sin(t))))
                   for t in (TAU * i / 9 for i in range(9)) for (p, h), (q, g) in zip(lines, lines[1:])], r * 0.011, "ceramic_dark", 6)
        boxes(b, [(place @ Matrix.Rotation(-t, 4, "Y") @ Matrix.Translation((r * 0.71, thick * 0.62, 0)) @ Matrix.Rotation(-0.18, 4, "Z"), (r * 0.10, thick * 0.35, r * 0.13)) for t in (TAU * (i + 0.5) / 9 for i in range(9)) if b.rng.random() < 0.7], "ceramic", 0.25)
        windows(b, r * 0.985, -thick * 0.06, place, 0.75)
        windows(b, r * 0.165, thick * 1.6, place, 0.8)
        struts(b, [(place @ Vector((r * 0.80 * math.cos(t), -thick * 0.45, r * 0.80 * math.sin(t))), place @ Vector((r * 0.2, 0, 0)).lerp(Vector((0, -thick * 0.9, 0)), 0.2)) for t in (TAU * i / 9 for i in range(9))], 0.5, "copper")
        b.tube(at + Vector((0, 0, thick * 1.8)), at + Vector((0, 0, thick * 1.8 + r * 0.45)), r * 0.018, "machinery", r2=r * 0.005, n=8)
        for i in range(drops):
            t = TAU * i / drops + r
            size = r * 0.17 * b.rng.uniform(0.85, 1.1)
            drop(at + Vector((ring * math.cos(t), ring * math.sin(t), -thick * 0.4)), size, size * b.rng.uniform(3.0, 3.8))
        drop(at + Vector((0, 0, -thick * 0.8)), big, big * 3.4)
        disc(b, at + Vector((0, 0, thick * 0.35)), (0, 0, 1), r, thick * 0.9)

    a, c, d = Vector((0, -4, 34)), Vector((-96, -42, 4)), Vector((78, -70, -12))
    parasol(a, 80, 10, 54, 7, 19)
    parasol(c, 50, 8, 32, 5, 13)
    parasol(d, 42, 7, 27, 5, 11)
    # The front stem carries the dock, straight out under the biggest parasol.
    b.box((30, 34, 26), (0, 2, 10), "ceramic_dark", bevel=1.2)
    b.greebles(40, ((-13, -12, 23), (13, 16, 23)), "machinery", (1, 4))
    neck(b, 16, skin)
    for e, z in ((c, -3), (d, -3)):
        way = Vector((e.x - a.x, e.y - a.y, 0)).normalized()
        truss(b, Vector((way.x * 14, way.y * 14, 6)), Vector((e.x, e.y, e.z + z)) - way * 10, 6, "bone", "copper", 0.7)
        rod(b, Vector((way.x * 14, way.y * 14, 6)), Vector((e.x, e.y, e.z + z)), 5)

    # A comet, held at arm's length and slowly boiled away.
    ice = Vector((-14, -146, 26))
    boulder(b, ice, 32, (1.15, 1.0, 0.85), "ice", 9, 6)
    rod(b, ice, ice, 33)
    truss(b, (0, -14, 10), ice + Vector((4, 44, -8)), 7, "ceramic_dark", "copper", 0.8)
    grip = ice + Vector((4, 44, -8))
    b.ball(grip, 7, "machinery", 3)
    for k in range(5):
        t = TAU * k / 5 + 0.3
        u = Vector((math.cos(t), 0, math.sin(t)))
        knee, tip = ice + u * 47 + Vector((0, 16, 0)), ice + u * 32 + Vector((0, -14, 0))
        b.tube(grip, knee, 2.2, "bone", n=10, bevel=0.2)
        b.tube(knee, tip, 1.9, "bone", r2=0.9, n=10)
        b.ball(knee, 3.4, "copper", 2)
        lamps(b, [knee + u * 3.6], 1.0)
    for k in range(3):
        b.tube(grip + Vector((k * 3 - 3, 0, 6)), (k * 3 - 3, -8, 20), 1.0, "copper", n=8)


# --- archive --------------------------------------------------------------


def orrery(b):
    """A stack of platters, each a shelf of memory, inside three hoops that read them."""
    plates = 21
    bm_dark = ["navy", "soot", "ceramic_dark"]
    for i in range(plates):
        k = (i - (plates - 1) / 2) / (plates / 2)
        r = 20 + 32 * math.sqrt(1 - k * k) * (0.90 + 0.10 * math.cos(i * 2.4))
        y = k * 66
        turned(b, [(0, -1.7), (r - 1.4, -1.7), (r, -0.9), (r, 0.9), (r - 1.4, 1.7), (0, 1.7)], [bm_dark[i % 3], "copper", "bone"], UP @ Matrix.Translation((0, y, 0)), 72, 0.12, 0.12, 0.15)
        # Light between the shelves, not on every floor.
        lit = b.rng.random()
        turned(b, [(0, 1.8), (r * 0.86, 1.8), (r * 0.86, 4.2), (0, 4.2)], "glow_teal" if lit < 0.16 else "machinery", UP @ Matrix.Translation((0, y, 0)), 56, 0)
        if lit >= 0.16:
            windows(b, r * 0.86, 3.0, UP @ Matrix.Translation((0, y, 0)), 0.45, (0.4, 1.0, 1.1), 2.0)
        for t in (0.9, 2.6, 4.1, 5.6):
            b.tube((r * 0.95 * math.cos(t), r * 0.95 * math.sin(t), y - 3), (r * 0.95 * math.cos(t), r * 0.95 * math.sin(t), y + 3), 0.6, "copper", n=8)
    disc(b, (0, 0, 0), (0, 0, 1), 53, 64)

    skin = ["bone", "ceramic", "navy", "copper"]
    turned(b, [(21, 62), (16, 70), (9, 76), (7, 92), (10, 96), (10, 102), (5, 107), (4, 130), (6, 133), (6, 137), (2, 141), (0.8, 178), (0, 178)], skin, UP, 32, 0.12, 0.5, 0.4)
    turned(b, [(21, -62), (17, -70), (8, -78), (6, -100), (11, -105), (11, -110), (4, -116), (1.2, -140), (0, -146)], skin, UP, 32, 0.12, 0.5, 0.4)
    windows(b, 10.1, 99, UP, 0.8, step=2.0)
    windows(b, 6.1, 135, UP, 0.8, step=2.0)
    rod(b, (0, 0, 62), (0, 0, 172), 8)
    rod(b, (0, 0, -62), (0, 0, -140), 8)
    neck(b, 46, ["bone", "ceramic", "ceramic_dark", "copper"])

    # Tilted so that none of them ever crosses the lane.
    for radius, normal, thick, heads in ((126, (0.22, 0.60, 0.77), 3.4, 9), (108, (-0.74, 0.54, 0.40), 2.8, 7), (90, (0.72, 0.52, -0.46), 2.4, 6)):
        n = Vector(normal).normalized()
        place = frame((0, 0, 0), n)
        hoop(b, radius, thick, ["copper", "bone"], place, k=8, squash=1.5, panels=0.25)
        hoop(b, radius - thick * 1.3, 0.35, "glow_teal", place, k=5)
        for i in range(heads):
            t = TAU * i / heads + radius
            m = place @ Matrix.Rotation(-t, 4, "Y") @ Matrix.Translation((radius, 0, 0))
            b.box((thick * 3.0, thick * 4.6, thick * 5.0), m.translation, "ceramic_dark", rot=m.to_euler(), bevel=0.4)
            b.tube(m @ Vector((-thick, 0, 0)), m @ Vector((-thick * 5.5, 0, 0)), thick * 0.5, "bone", r2=thick * 0.15, n=10)
            lamps(b, [m @ Vector((-thick * 5.8, 0, 0))], 0.8, "glow_teal")
        # Held from the spire above and the keel below, along the hoop's own steepest line.
        steep = (Vector((0, 0, 1)) - n * n.z).normalized()
        for end, root in ((steep, (0, 0, 99)), (-steep, (0, 0, -107))):
            struts(b, [(root, end * (radius - thick))], 0.9, "machinery", 8)
        hoop_solid(b, (0, 0, 0), n, radius, thick * 1.6)
    for t, z, r in ((0.8, 88, 9), (2.5, 84, 6.5), (4.3, 86, 8), (5.5, 118, 5)):
        way = Vector((math.cos(t), math.sin(t), 0.7))
        root = Vector((0, 0, z))
        b.tube(root, root + way * 14, 0.9, "machinery", n=8)
        dish(b, root + way * 14, r, way)


# --- outpost --------------------------------------------------------------


def leanto(b):
    """Whatever drifted past, bolted together. The roof of scrap plates came first, the name after."""
    spine = [Vector(p) for p in ((0, 62, 0), (-7, 22, -4), (6, -34, 5), (-9, -96, -2))]
    for p, q in zip(spine, spine[1:]):
        truss(b, p, q, 8, "machinery", "copper", 0.8)
        b.ball(q, 6.5, "machinery", 3)
        rod(b, p, q, 6)
    neck(b, 58, ["verdigris", "ceramic_dark", "oxide", "bone"])

    for a, c, r, mats in (
        ((-24, 30, -6), (-27, -38, -2), 13, ["verdigris", "bone", "ceramic_dark"]),
        ((19, 36, 9), (47, -18, 24), 9.5, ["ceramic", "stripe", "navy"]),
        ((16, -42, -20), (22, -108, -34), 14, ["oxide", "machinery", "copper"]),
        ((-14, -62, 12), (-56, -86, 34), 8.5, ["bone", "navy", "oxide"]),
        ((0, 12, -16), (5, 4, -60), 7.5, ["navy", "ceramic", "stripe"]),
        ((8, -28, 16), (13, -38, 58), 7, ["stripe", "bone", "soot"]),
    ):
        a, c = Vector(a), Vector(c)
        capsule(b, a, c, r, mats)
        place = frame(a, c - a)
        for y in ((c - a).length * 0.32, (c - a).length * 0.68):
            windows(b, r + 0.1, y, place, 0.32, step=3.0)
        near = min(spine, key=lambda p: (p - (a + c) / 2).length)
        b.tube((a + c) / 2, near, 3.2, "ceramic_dark", n=12, bevel=0.2)
        way = (c - a).normalized()
        rod(b, a + way * r * 0.6, c - way * r * 0.6, r * 1.05)

    # The lean-to: a slanting roof over the last stretch before the dock.
    slope = Matrix.Translation((0, 62, 40)) @ Matrix.Rotation(0.42, 4, "Y") @ Matrix.Rotation(-0.12, 4, "X")
    for i in range(7):
        for j in range(5):
            if b.rng.random() < 0.10:
                continue
            m = slope @ Matrix.Translation((-39 + i * 13, -26 + j * 13, b.rng.uniform(-0.8, 0.8))) @ Matrix.Rotation(b.rng.uniform(-0.05, 0.05), 4, "Z")
            b.box((b.rng.uniform(11, 14.5), b.rng.uniform(11, 14.5), 0.7), m.translation, b.rng.choice(["oxide", "verdigris", "bone", "ceramic_dark", "stripe", "ceramic", "copper"]), rot=m.to_euler(), bevel=0.12)
    struts(b, [(slope @ Vector((x, -34, -1.6)), slope @ Vector((x, 34, -1.6))) for x in (-42, -14, 14, 42)], 1.0, "machinery", 8)
    struts(b, [(slope @ Vector((-46, y, -2.8)), slope @ Vector((46, y, -2.8))) for y in (-28, 0, 28)], 0.8, "copper", 8)
    struts(b, [(slope @ Vector((x, y, -3)), (x * 0.25, 62 + y * 0.8, 9)) for x in (-38, 38) for y in (-26, 26)], 1.2, "machinery", 8)
    lamps(b, [slope @ Vector((x, 34, -2.6)) for x in range(-40, 41, 10)], 0.8)
    disc(b, slope.translation, slope.to_3x3() @ Vector((0, 0, 1)), 44, 3)

    # Sails: one whole, one that has lost most of an argument.
    for root, way, gone in ((Vector((6, -34, 5)), Vector((0.94, 0.10, -0.32)), 0.0), (Vector((-9, -96, -2)), Vector((-0.80, -0.35, -0.48)), 0.45)):
        way.normalize()
        place = frame(root, way)
        truss(b, root, root + way * 112, 3, "machinery", "copper", 0.4)
        for i in range(8):
            for side in (-1, 1):
                if b.rng.random() < gone:
                    continue
                m = place @ Matrix.Translation((side * 11.5, 30 + i * 10.4, 0)) @ Matrix.Rotation(side * b.rng.uniform(-0.03, 0.03) * (1 + gone * 6), 4, "Y")
                b.box((18, 9.6, 0.35), m.translation, "solar", rot=m.to_euler(), bevel=0.05)
                b.box((18.4, 0.5, 0.6), m @ Vector((0, 4.9, 0)), "bone", rot=m.to_euler(), bevel=0.05)
        rod(b, root + way * 22, root + way * 108, 8)

    # Cargo in a net, a mast of aerials, and a tank that nobody dares to open.
    boxes(b, [(Matrix.Translation(Vector((-34, -4, -34)) + Vector((b.rng.gauss(0, 5), b.rng.gauss(0, 7), b.rng.gauss(0, 5)))) @ Matrix.Rotation(b.rng.random() * 3, 4, (0.3, 0.5, 0.8)), (5, 4, 4)) for _ in range(26)], "copper", 0.2)
    boxes(b, [(Matrix.Translation(Vector((-34, -4, -34)) + Vector((b.rng.gauss(0, 5), b.rng.gauss(0, 7), b.rng.gauss(0, 5)))) @ Matrix.Rotation(b.rng.random() * 3, 4, (0.6, 0.1, 0.8)), (4, 5, 4)) for _ in range(20)], "verdigris", 0.2)
    struts(b, [((-7, 10 - i * 6, -4), (-34, 2 - i * 5, -26)) for i in range(4)], 0.35, "machinery")
    mast = Vector((13, -38, 58))
    b.tube(mast, mast + Vector((4, -6, 52)), 0.9, "machinery", r2=0.3, n=8)
    for i in range(5):
        p = mast + Vector((4, -6, 52)) * (0.35 + i * 0.13)
        struts(b, [(p + Vector((-7 + i, 0, 0)), p + Vector((7 - i, 2, 0)))], 0.22, "copper")
    b.ball(mast + Vector((4, -6, 53)), 1.0, "glow_ember", 2)
    dish(b, mast + Vector((-9, 4, 10)), 9, (-0.5, 0.6, 0.6))
    b.tube(mast, mast + Vector((-9, 4, 10)), 0.8, "machinery", n=8)
    dish(b, Vector((-56, -86, 34)) + Vector((-10, -4, 8)), 6, (-0.8, -0.2, 0.5))
    b.ball((-10, -112, -4), (13, 15, 13), "stripe", 4)
    hoop(b, 13.2, 0.8, "machinery", Matrix.Translation((-10, -112, -4)), n=36, k=6)
    rod(b, (-10, -112, -4), (-10, -112, -4), 15)


ALL = {"grist": (grist, 31), "trellis": (trellis, 32), "bellows": (bellows, 33), "carafe": (carafe, 34), "orrery": (orrery, 35), "leanto": (leanto, 36)}
