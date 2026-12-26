"""What else is out there: satellites, wrecks, the pieces of ships, and rocks. Used by build_models.py.

Satellites are drawn in metres. Rocks are about one unit in radius and scaled in the game."""

import math

import bmesh
from mathutils import Euler, Matrix, Vector, noise

from cargo import spread, strap
from stations import boulder, boxes, dish, frame, hoop, lamps, struts, truss, turned

TAU = math.tau


# --- parts ----------------------------------------------------------------


def foil(b, place, size, mat="foil", crumple=0.05, cuts=14, seed=1):
    """A box wrapped in crumpled foil."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=cuts, use_grid_fill=True)
    off = Vector((seed * 5.3, seed * 2.1, -seed * 3.7))
    for v in bm.verts:
        d = v.co.copy()
        p = Vector((d.x * size[0], d.y * size[1], d.z * size[2]))
        worn = 1.0 - 0.05 * max(0.0, d.length - 0.62) / 0.24
        fold = noise.noise(p * 2.6 + off) + 0.6 * abs(noise.noise(p * 5.5 - off)) + 0.35 * abs(noise.noise(p * 11.0 + off))
        v.co = p * worn + d.normalized() * crumple * fold
    return b.add(bm, mat, 0, place, sharp=24)


def wing(b, place, n, size, gap=0.12, cells=(4, 6), mat="solar", back="ceramic_dark", trim="machinery"):
    """Solar panels in a row along +Y of `place`, facing +Z, each ruled into cells."""
    w, l = size
    panels, lines, hinges = [], [], []
    for i in range(n):
        y = gap + (l + gap) * i + l / 2
        panels.append((place @ Matrix.Translation((0, y, 0)), (w, l, 0.05)))
        for k in range(cells[0] + 1):
            lines.append((place @ Matrix.Translation((-w / 2 + w * k / cells[0], y, 0.012)), (0.035, l, 0.055)))
        for k in range(cells[1] + 1):
            lines.append((place @ Matrix.Translation((0, y - l / 2 + l * k / cells[1], 0.010)), (w, 0.03, 0.052)))
        hinges += [(place @ Matrix.Translation((s * w * 0.3, y - l / 2 - gap / 2, 0)), (0.16, gap + 0.1, 0.10)) for s in (-1, 1)]
    boxes(b, panels, mat)
    boxes(b, lines, trim)
    boxes(b, [(p @ Matrix.Translation((0, 0, -0.045)), (s[0] * 0.98, s[1] * 0.98, 0.03)) for p, s in panels], back)
    boxes(b, hinges, "copper", 0.01)


def thrusters(b, spots, r=0.12):
    for at, look in spots:
        place = frame(at, look)
        turned(b, [(r * 0.5, 0), (r * 0.6, r), (r, r * 2.6), (r * 0.86, r * 2.6), (r * 0.4, r * 0.9)], "copper", place, 14, 0.0)


# --- satellites -----------------------------------------------------------


def relay(b):
    """Passes on prices and gossip. Two fans of nine blades, and a dish that listens to the next system."""
    turned(b, [(0.0, -3.4), (1.5, -3.4), (1.9, -3.0), (1.9, 1.6), (1.5, 2.2), (0.0, 2.2)], "ceramic", Matrix.Identity(4), 6, 0.05)
    for k in range(6):
        t = TAU * (k + 0.5) / 6
        out = Vector((math.cos(t), 0, math.sin(t)))
        turn = Matrix((out.cross(Vector((0, 1, 0))), Vector((0, 1, 0)), out)).transposed().to_4x4()
        foil(b, Matrix.Translation(out * 1.66 + Vector((0, -0.9, 0))) @ turn, (1.55, 3.2, 0.22), "foil" if k % 3 else "foil_silver", 0.05, 9, k)
        boxes(b, [(Matrix.Translation(out * 1.68 + Vector((0, 1.15, 0))) @ turn, (0.9, 0.32, 0.12))], "machinery", 0.02)
    hoop(b, 1.98, 0.09, "machinery", Matrix.Translation((0, 0.85, 0)), n=48, k=6)
    dish(b, (0, 2.6, 0), 3.4, (0.12, 1, 0.22))
    b.tube((0, 2.1, 0), (0, 2.8, 0), 0.5, "machinery", n=16)
    for side in (-1, 1):
        hub = Vector((side * 3.4, -0.6, 0))
        b.tube((side * 1.7, -0.6, 0), hub, 0.17, "machinery", n=12)
        turned(b, [(0.0, -0.22), (0.62, -0.22), (0.62, 0.22), (0.0, 0.22)], "copper", Matrix.Translation(hub) @ Matrix.Rotation(math.pi / 2, 4, "X"), 24, 0.03)
        for i in range(9):
            t = (i - 4) * 0.335
            blade = Matrix.Translation(hub) @ Matrix.Rotation(-side * math.pi / 2 + t, 4, "Z") @ Matrix.Rotation(0.10, 4, "Y")
            bm = bmesh.new()
            tip, root = 6.6 - 0.10 * abs(i - 4), 0.7
            outline = [(-0.16, root), (0.16, root), (0.98, tip - 0.9), (0.52, tip), (-0.52, tip), (-0.98, tip - 0.9)]
            faces = [[bm.verts.new((x, y, z)) for x, y in outline] for z in (-0.03, 0.03)]
            bm.faces.new(faces[0])
            bm.faces.new(faces[1])
            for k in range(6):
                bm.faces.new((faces[0][k], faces[0][(k + 1) % 6], faces[1][(k + 1) % 6], faces[1][k]))
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
            b.add(bm, "solar", 0.0, blade)
            lines = [((0, root - 0.3, 0.035), (0, tip, 0.035))]
            for h in range(1, 9):
                y = root + (tip - 0.9 - root) * h / 8
                w = 0.16 + 0.82 * h / 8
                lines.append(((-w, y, 0.035), (w, y, 0.035)))
            struts(b, [(blade @ Vector(p), blade @ Vector(q)) for p, q in lines], 0.028, "copper", 5)
            rim = [Vector((x, y, 0.0)) for x, y in outline]
            struts(b, [(blade @ p, blade @ q) for p, q in zip(rim, rim[1:] + rim[:1])], 0.045, "machinery", 5)
    b.tube((0.7, -3.3, 0.5), (1.9, -9.4, 1.6), 0.07, "machinery", r2=0.025, n=8)
    b.tube((-0.7, -3.3, -0.5), (-0.7, -5.0, -0.5), 0.16, "copper", n=12)
    thrusters(b, [((s * 0.9, -3.4, u * 0.9), (s * 0.5, -1, u * 0.5)) for s in (-1, 1) for u in (-1, 1)], 0.2)
    lamps(b, [(1.9, -9.4, 1.6), (-0.7, -5.1, -0.5)], 0.13, "glow_ember")
    lamps(b, [(0, 1.15, 1.86)], 0.10, "glow_teal")


def eye(b):
    """A telescope. It looks away from the star, and from everything that goes on around it."""
    # Barrel, crumpled along its length, with a hole at the front.
    bm = bmesh.new()
    n, rows = 56, 46
    ring = []
    for j in range(rows + 1):
        y = -4.4 + 9.6 * j / rows
        wide = 2.35 if y < -0.7 else 1.85 if y > -0.3 else 2.35 - 0.5 * (y + 0.7) / 0.4
        ring.append([])
        for i in range(n):
            t = TAU * i / n
            p = Vector((math.cos(t), y, math.sin(t)))
            fold = noise.noise(Vector((p.x * 3, y * 1.6, p.z * 3))) + 0.7 * abs(noise.noise(Vector((p.x * 6, y * 3.4 + 9, p.z * 6))))
            ring[-1].append(bm.verts.new((p.x * (wide + 0.055 * fold), y, p.z * (wide + 0.055 * fold))))
    for p, q in zip(ring, ring[1:]):
        for i in range(n):
            bm.faces.new((p[i], p[(i + 1) % n], q[(i + 1) % n], q[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    b.add(bm, "foil_silver", sharp=26)
    turned(b, [(1.90, 5.0), (1.92, 5.35), (1.74, 5.35), (1.70, 5.0), (1.66, 0.6), (0.0, 0.5)], "soot", Matrix.Identity(4), 56, 0.0)
    turned(b, [(0.0, 0.85), (0.8, 0.78), (1.5, 0.95)], "mirror", Matrix.Identity(4), 40, 0.0)
    struts(b, [((math.cos(t) * 1.7, 4.4, math.sin(t) * 1.7), (0, 4.4, 0)) for t in (0.5, 2.07, 3.64, 5.21)], 0.05, "soot", 6)
    b.tube((0, 4.1, 0), (0, 4.8, 0), 0.36, "soot", n=20)
    turned(b, [(0.0, -5.6), (1.2, -5.6), (1.9, -5.2), (2.42, -4.4), (2.42, -4.0)], "ceramic", Matrix.Identity(4), 40, 0.04, 0.5, 0.05, 0.3)
    # The lid stands open.
    lid = Matrix.Translation((0, 5.3, 1.95)) @ Matrix.Rotation(1.95, 4, "X")
    turned(b, [(0.0, 0.0), (1.94, 0.0), (1.94, 0.12), (0.0, 0.16)], "foil_silver", lid @ Matrix.Translation((0, 0, -1.95)), 44, 0.02)
    boxes(b, [(Matrix.Translation((x, 5.25, 1.95)), (0.3, 0.3, 0.3)) for x in (-0.6, 0.6)], "machinery", 0.03)
    for y in (-3.9, -0.9, 0.0, 2.4):
        hoop(b, 2.42 if y < -0.5 else 1.93, 0.07, "copper" if y == 0.0 else "machinery", Matrix.Translation((0, y, 0)), n=56, k=6)
    for t in (0.9, 2.2, 4.0, 5.4):
        r = 2.02
        c, s = math.cos(t), math.sin(t)
        struts(b, [((c * r, 0.4, s * r), (c * r, 4.4, s * r))] + [((c * r, y, s * r), (c * 1.8, y, s * 1.8)) for y in (0.4, 1.4, 2.4, 3.4, 4.4)], 0.035, "stripe", 6)
    for k in range(9):
        t = TAU * k / 9 + 0.2
        turn = Matrix.Rotation(-t, 4, "Y")
        boxes(b, [(turn @ Matrix.Translation((2.42, -2.5 + 0.3 * (k % 3), 0)), (0.12, b.rng.uniform(0.8, 1.7), b.rng.uniform(0.5, 1.1)))], "foil" if k % 2 else "bone", 0.03)
    for side in (-1, 1):
        b.tube((side * 2.2, -1.6, 0), (side * 3.4, -1.6, 0), 0.14, "machinery", n=12)
        place = Matrix.Translation((side * 3.4, -1.6, 0)) @ Matrix.Rotation(-side * math.pi / 2, 4, "Z") @ Matrix.Rotation(0.5, 4, "Y")
        wing(b, place, 2, (6.6, 2.6), 0.16, (11, 5))
    dish(b, (0.0, -3.2, -2.9), 0.9, (0.2, 0.5, -1))
    b.tube((0, -3.2, -2.3), (0, -3.2, -2.9), 0.10, "machinery", n=8)
    lamps(b, [(0, -5.75, 0)], 0.12, "glow_teal")


def needle(b):
    """An old probe on its way somewhere else. Long, thin, and older than the station."""
    for z0, z1, r, mat in ((-9.0, -5.2, 0.95, "bone"), (-5.2, 1.0, 0.72, "ceramic"), (1.0, 6.5, 0.56, "bone")):
        turned(b, [(0.0, z0), (r * 0.8, z0), (r, z0 + 0.3), (r, z1 - 0.3), (r * 0.8, z1), (0.0, z1)], mat, Matrix.Identity(4), 24, 0.0, 0.0)
        for i in range(int((z1 - z0) / 1.3)):
            hoop(b, r + 0.02, 0.05, "machinery", Matrix.Translation((0, z0 + 0.8 + i * 1.3, 0)), n=28, k=6)
    turned(b, [(0.42, 6.3), (0.40, 9.2), (0.10, 11.2), (0.0, 11.2)], "copper", Matrix.Identity(4), 20, 0.0)
    b.tube((0, 11.0, 0), (0, 17.5, 0), 0.06, "machinery", r2=0.02, n=8)
    # Collar with instruments between eight ribs.
    turned(b, [(0.9, -3.2), (2.1, -3.0), (2.1, -1.8), (0.9, -1.6)], ["ceramic_dark", "foil"], Matrix.Identity(4), 8, 0.05)
    for k in range(8):
        t = TAU * (k + 0.5) / 8
        turn = Matrix.Rotation(-t, 4, "Y")
        if k % 2:
            foil(b, turn @ Matrix.Translation((2.0, -2.4, 0)), (0.34, 0.95, 1.05), "foil", 0.04, 8, k + 3)
        else:
            boxes(b, [(turn @ Matrix.Translation((2.02, -2.4, 0)), (0.30, 0.8, 0.8))], "machinery", 0.05)
            b.tube(turn @ Vector((2.1, -2.4, 0)), turn @ Vector((2.36, -2.4, 0)), 0.22, "glass", n=20)
    # Four panels swept back like the feathers of a dart.
    for k in range(4):
        t = TAU * k / 4 + TAU / 8
        out = Vector((math.cos(t), 0, math.sin(t)))
        y = (out * 0.90 - Vector((0, 0.42, 0))).normalized()
        z = y.cross(Vector((0, 1, 0)).cross(out)).normalized()
        place = Matrix.Translation(out * 0.8 + Vector((0, -5.6, 0))) @ Matrix((y.cross(z), y, z)).transposed().to_4x4()
        struts(b, [(place @ Vector((0, 0, 0)), place @ Vector((0, 1.4, 0)))], 0.10, "machinery", 8)
        wing(b, place @ Matrix.Translation((0, 1.1, 0)), 3, (1.9, 2.5), 0.12, (4, 6))
    truss(b, (0, -9.0, 0), (0, -13.6, 0), 0.7, r=0.05)
    turned(b, [(0.0, -14.6), (0.55, -14.5), (0.7, -13.6), (0.0, -13.5)], "soot", Matrix.Identity(4), 20, 0.03)
    thrusters(b, [((0, -14.5, 0), (0, -1, 0))] + [((math.cos(t) * 0.9, -8.6, math.sin(t) * 0.9), (math.cos(t), -0.6, math.sin(t))) for t in (0, TAU / 4, TAU / 2, TAU * 0.75)], 0.22)
    lamps(b, [(0, 17.5, 0)], 0.11, "glow_ember")


def ward(b):
    """The wardens' ears: a foil-wrapped box with long wings and too many antennas."""
    foil(b, Matrix.Identity(4), (2.7, 3.4, 2.5), "foil", 0.09, 20, 4)
    boxes(b, [(Matrix.Translation(p), (0.18, 0.18, 0.18)) for p in spread(1.36, 1.70, 1.26)], "machinery", 0.03)
    boxes(b, [(Matrix.Translation((0, 1.78, 0)), (2.1, 0.16, 1.9)), (Matrix.Translation((0, -1.78, 0)), (2.1, 0.16, 1.9))], "ceramic", 0.04)
    strap(b, (2.86, 3.4, 2.66), 0.2, 1, 0.22, "navy", 0.04)
    for side in (-1, 1):
        b.tube((side * 1.3, 0, 0), (side * 2.5, 0, 0), 0.12, "machinery", n=10)
        root = Vector((side * 2.5, 0, 0))
        struts(b, [(root, root + Vector((side * 1.1, s * 1.05, 0))) for s in (-1, 1)] + [(root + Vector((side * 1.1, -1.1, 0)), root + Vector((side * 1.1, 1.1, 0)))], 0.06, "machinery", 8)
        place = Matrix.Translation(root + Vector((side * 1.05, 0, 0))) @ Matrix.Rotation(-side * math.pi / 2, 4, "Z") @ Matrix.Rotation(0.35, 4, "Y")
        wing(b, place, 4, (2.4, 2.9), 0.14, (4, 5))
    # Bundle of helical antennas, two dishes and a mast.
    for x, z in ((-0.55, -0.5), (0.55, -0.5), (0.0, 0.5)):
        coil = [Vector((x + 0.26 * math.cos(t), 1.9 + 0.17 * t, z + 0.26 * math.sin(t))) for t in (i * 0.45 for i in range(28))]
        struts(b, list(zip(coil, coil[1:])), 0.03, "copper", 5)
        b.tube((x, 1.8, z), (x, 4.1, z), 0.045, "bone", n=8)
        turned(b, [(0.0, 0.0), (0.42, 0.0), (0.42, 0.06), (0.0, 0.06)], "bone", Matrix.Translation((x, 1.86, z)), 24, 0.0)
    dish(b, (0.9, -0.4, 1.7), 1.35, (0.5, 0.25, 1))
    dish(b, (-0.8, -0.7, -1.7), 1.0, (-0.4, -0.3, -1))
    b.tube((0.9, -0.4, 1.2), (0.9, -0.4, 1.8), 0.13, "machinery", n=10)
    b.tube((-0.8, -0.7, -1.2), (-0.8, -0.7, -1.8), 0.11, "machinery", n=10)
    b.tube((0.0, -1.8, 0.0), (0.0, -5.6, 0.0), 0.07, "machinery", r2=0.03, n=8)
    struts(b, [((-0.7, -4.2, 0), (0.7, -4.2, 0)), ((-0.45, -4.9, 0), (0.45, -4.9, 0)), ((0, -4.55, -0.6), (0, -4.55, 0.6))], 0.03, "bone", 6)
    thrusters(b, [((s * 1.2, -1.8, u * 1.1), (s * 0.4, -1, u * 0.4)) for s in (-1, 1) for u in (-1, 1)], 0.15)
    lamps(b, [(0, -5.65, 0)], 0.10, "glow_ember")
    lamps(b, [(-0.9, 1.92, 0.75), (0.9, 1.92, 0.75)], 0.07, "glow_teal")


# --- wrecks ---------------------------------------------------------------


def torn(b, r, y0, y1, mat, place, seed, bite=0.55):
    """A drum with a hole blown in one end, dark inside."""
    n, rows = 40, 14
    for inner in (0, 1):
        bm = bmesh.new()
        grid = []
        for j in range(rows + 1):
            grid.append([])
            for i in range(n):
                t = TAU * i / n
                edge = y1 - (y1 - y0) * bite * max(0.0, 0.5 + 0.9 * noise.noise(Vector((math.cos(t) * 1.4, seed * 3.1, math.sin(t) * 1.4))) + 0.25 * noise.noise(Vector((math.cos(t) * 5, seed, math.sin(t) * 5))))
                f = j / rows
                y = y0 + (edge - y0) * f
                bent = r * (1.0 - 0.05 * inner) * (1 + 0.16 * f ** 5 * noise.noise(Vector((t * 1.7, seed * 1.3, 0))))
                grid[-1].append(bm.verts.new((bent * math.cos(t), y, bent * math.sin(t))))
        for p, q in zip(grid, grid[1:]):
            for i in range(n):
                f = (p[i], p[(i + 1) % n], q[(i + 1) % n], q[i])
                bm.faces.new(f if inner else f[::-1])
        bm.faces.new(grid[0] if not inner else grid[0][::-1])
        b.add(bm, "soot" if inner else mat, 0, place, sharp=40)


def hulk(b):
    """The front half of a freighter that did not pay, or did."""
    bend = lambda y: Vector((0.012 * (12 - y) ** 2 * 0.35, 0, -0.010 * (12 - y) ** 2 * 0.3))
    posts = [(x, z) for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    rows = [11.5 - 1.7 * i for i in range(12)]
    at = lambda k, y: bend(y) + Vector((posts[k % 4][0], y, posts[k % 4][1]))
    beams, thin = [], []
    for i, (y, z) in enumerate(zip(rows, rows[1:])):
        for k in range(4):
            if i > 7 and b.rng.random() < 0.35:
                continue
            beams.append((at(k, y), at(k, z)))
            if b.rng.random() < 0.85:
                thin += [(at(k, y), at(k + 1, y)), (at(k + i % 2, y), at(k + 1 - i % 2, z))]
    for k in range(4):
        end = at(k, rows[-1])
        thin.append((end, end + Vector((b.rng.uniform(-1.4, 1.4), -b.rng.uniform(0.8, 2.6), b.rng.uniform(-1.4, 1.4)))))
    struts(b, beams, 0.20, "machinery", 8)
    struts(b, thin, 0.10, "oxide", 6)
    for i, (y, t, mat) in enumerate(((7.4, 0.2, "ceramic"), (7.2, 2.5, "stripe"), (3.0, 1.2, "ceramic"), (2.6, 4.3, "ceramic_dark"), (-1.8, 0.4, "bone"), (-2.4, 3.3, "ceramic"))):
        place = Matrix.Translation(bend(y) + Vector((math.cos(t) * 3.5, y, math.sin(t) * 3.5))) @ Euler((b.rng.uniform(-0.12, 0.12) * i, 0, b.rng.uniform(-0.12, 0.12) * i)).to_matrix().to_4x4()
        if i % 2:
            torn(b, 1.9, -2.0, 2.0, mat, place, i + 1, 0.7)
        else:
            turned(b, [(0.0, -2.0), (1.6, -2.0), (1.9, -1.7), (1.9, 1.7), (1.6, 2.0), (0.0, 2.0)], mat, place, 24, 0.03, 0.3, 0.12, 0.0)
        hoop(b, 1.94, 0.08, "machinery", place @ Matrix.Translation((0, -1.0, 0)), n=32, k=6)
    b.loft([(11.0, 2.0, 1.7, 0, -0.6, 4.0), (12.2, 2.6, 2.1, 0, -0.6, 4.0), (15.2, 2.6, 2.0, 0, -0.6, 3.6), (17.2, 1.8, 1.4, 0, -0.9, 3.0), (18.0, 1.1, 0.8, 0, -1.1, 2.6)],
           ["bone", "ceramic_dark", "oxide"], n=28, panels=0.6, depth=0.12, accent=0.35)
    b.box((3.3, 0.5, 0.7), (0, 16.45, 0.28), "glass", rot=(-0.55, 0, 0), bevel=0.05)
    # One side of the cab has been opened.
    for i in range(7):
        place = Matrix.Translation((2.5 + b.rng.uniform(0, 0.5), 12.6 + i * 0.45, -0.4 + b.rng.uniform(-0.8, 0.8))) @ Euler((b.rng.uniform(-1, 1), b.rng.uniform(-0.9, 0.9), b.rng.uniform(-1, 1))).to_matrix().to_4x4()
        boxes(b, [(place, (0.08, b.rng.uniform(0.5, 1.2), b.rng.uniform(0.4, 1.0)))], "soot" if i % 2 else "ceramic", 0.01)
    lamps(b, [(0, 14.0, 1.55)], 0.16, "glow_ember")


def stern(b):
    """The other half of it."""
    turned(b, [(2.0, -6.0), (3.4, -5.6), (3.5, -3.4), (2.6, -2.6), (2.4, 0.4)], ["ceramic", "ceramic_dark"], Matrix.Identity(4), 28, 0.04, 0.6, 0.12, 0.25)
    torn(b, 2.42, 0.2, 3.6, "ceramic_dark", Matrix.Identity(4), 9, 0.8)
    for k in range(4):
        t = TAU * k / 4 + 0.4
        x, z = math.cos(t) * 1.75, math.sin(t) * 1.75
        if k == 2:
            torn(b, 1.0, 0.0, 2.4, "machinery", Matrix.Translation((x, -5.6, z)) @ Matrix.Rotation(math.pi, 4, "X"), 5, 0.9)
        else:
            turned(b, [(0.7, 0.4), (0.95, -0.4), (1.25, -2.3), (1.12, -2.3), (0.84, -0.5), (0.5, -0.1), (0.0, -0.1)], "copper", Matrix.Translation((x, -5.6, z)), 28, 0.0)
    ends = [((math.cos(t) * 1.4, 1.0, math.sin(t) * 1.4), (math.cos(t) * b.rng.uniform(1.0, 2.6), b.rng.uniform(4.0, 7.5), math.sin(t) * b.rng.uniform(1.0, 2.6))) for t in (i * 0.7 for i in range(9))]
    struts(b, ends, 0.13, "machinery", 7)
    for i in range(10):
        t = b.rng.uniform(0, TAU)
        boxes(b, [(Matrix.Rotation(-t, 4, "Y") @ Matrix.Translation((3.5, b.rng.uniform(-5.2, -3.6), 0)), (0.35, b.rng.uniform(0.5, 1.4), b.rng.uniform(0.4, 1.0)))], "machinery", 0.03)
    b.box((0.35, 3.8, 3.2), (-3.9, -4.6, 0.4), "stripe", rot=(0.25, 0.2, 0.1), bevel=0.05, taper=(1.0, 0.6))


def scrap(index):
    """Pieces of whatever just blew up. About two metres long."""
    def make(b):
        if index == 0:
            # A plate, bent, with its ribs still on.
            bm = bmesh.new()
            bmesh.ops.create_grid(bm, x_segments=14, y_segments=14, size=1.0)
            gone = [f for f in bm.faces if noise.noise(f.calc_center_median() * 1.5 + Vector((3, 1, 0))) > 0.18 and f.calc_center_median().length > 0.55]
            bmesh.ops.delete(bm, geom=gone, context="FACES")
            for v in bm.verts:
                v.co = Vector((v.co.x, v.co.y * 0.8, 0.35 * v.co.x ** 2 + 0.16 * noise.noise(v.co * 2.0)))
            bmesh.ops.solidify(bm, geom=bm.faces[:], thickness=0.05)
            b.add(bm, "ceramic", sharp=45)
            struts(b, [((x, -0.6, 0.35 * x * x - 0.10), (x, 0.55, 0.35 * x * x - 0.10)) for x in (-0.6, -0.1, 0.4)], 0.05, "machinery", 6)
        elif index == 1:
            truss(b, (0, -1.2, 0), (0.1, 0.9, 0.1), 0.5, brace="oxide", r=0.05)
            struts(b, [((0.2, 0.8, 0.2), (0.6, 1.5, 0.5)), ((-0.2, 0.8, 0.2), (-0.5, 1.3, 0.1)), ((0.2, 0.8, -0.2), (0.3, 1.6, -0.6))], 0.045, "machinery", 6)
            boxes(b, [(Matrix.Translation((0.35, -0.5, 0)) @ Matrix.Rotation(0.4, 4, "Y"), (0.06, 0.9, 0.8))], "stripe", 0.01)
        elif index == 2:
            torn(b, 0.55, -0.9, 0.9, "ceramic_dark", Matrix.Identity(4), 4, 0.8)
            struts(b, [((0.1, -0.2, 0), (0.3, 1.3, 0.2)), ((-0.2, 0, 0.1), (-0.5, 1.1, 0.4))], 0.06, "copper", 6)
        else:
            boxes(b, [(Matrix.Identity(4), (0.9, 1.1, 0.6)), (Matrix.Translation((0.3, 0.5, 0.3)) @ Matrix.Rotation(0.5, 4, "X"), (0.5, 0.9, 0.4))], "machinery", 0.05)
            struts(b, [((-0.3, 0.4, 0.1), (-0.7, 1.2, 0.5)), ((0.0, -0.5, 0.2), (0.2, -1.2, 0.6)), ((0.3, -0.5, 0), (0.7, -1.0, -0.3))], 0.05, "copper", 6)
            boxes(b, [(Matrix.Translation((-0.48, 0, 0)), (0.05, 0.9, 0.5))], "bone", 0.01)
    return make


# --- rocks ----------------------------------------------------------------


def directions(rng, n):
    return [Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1))).normalized() for _ in range(n)]


def stretched(rng, low, high):
    return Vector((rng.uniform(low, high), rng.uniform(low, high), rng.uniform(low, high)))


def fit(bm):
    """Every rock ends up with the same reach, because the game takes one radius for it."""
    far = sorted(v.co.length for v in bm.verts)[int(len(bm.verts) * 0.97)]
    for v in bm.verts:
        v.co /= far


def cratered(index):
    """Grey and old: bowls on bowls."""
    def make(b):
        rng = b.rng
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=6, radius=1.0)
        off, size = Vector((index * 13.7, index * 5.1, -index * 9.3)), stretched(rng, 0.72, 1.25)
        bowls = [(d, rng.uniform(0.12, 0.30) if i else 0.62) for i, d in enumerate(directions(rng, 34))]
        for v in bm.verts:
            d = v.co.normalized()
            h = 1.0 + 0.30 * noise.noise(d * 1.1 + off) + 0.10 * noise.noise(d * 2.7 + off) + 0.030 * noise.noise(d * 6.5 + off)
            for axis, radius in bowls:
                x = math.acos(max(-1, min(1, d.dot(axis)))) / radius
                if x < 1.0:
                    h += radius * (0.40 * x * x - 0.29)
                elif x < 1.45:
                    h += radius * 0.11 * ((1.45 - x) / 0.45) ** 2
            v.co = Vector((d.x * size.x, d.y * size.y, d.z * size.z)) * h
        fit(bm)
        b.add(bm, "rock", sharp=180)
    return make


def iron(index):
    """Metal that was molten once: smooth hollows with hard ridges where they meet."""
    def make(b):
        rng = b.rng
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=6, radius=1.0)
        off, size = Vector((index * 7.7, -index * 3.1, index * 2.3)), stretched(rng, 0.70, 1.20)
        cups = [(d, rng.uniform(0.75, 0.96)) for d in directions(rng, 46)]
        for v in bm.verts:
            d = v.co.normalized()
            # The hollow of each cup is part of a sphere. The deepest one wins, blended a little, or the ridges would show the mesh.
            soft = 0.030
            hollows = [1.12 + 0.22 * noise.noise(d * 1.2 + off)]
            for axis, near in cups:
                c = d.dot(axis)
                if c > 0.55:
                    reach, away = 0.42 + 0.30 * (near - 0.75) / 0.21, 1.18 + near * 0.12
                    inside = reach * reach - away * away * (1.0 - c * c)
                    if inside > 0:
                        hollows.append(away * c - math.sqrt(inside) + 0.34)
            low = min(hollows)
            total = sum(math.exp((low - h) / soft) for h in hollows)
            h = low - soft * math.log(total)
            v.co = Vector((d.x * size.x, d.y * size.y, d.z * size.z)) * (h + 0.012 * noise.noise(d * 9.0 + off))
        fit(bm)
        b.add(bm, "machinery", sharp=180)
    return make


def pumice(index):
    """Long, light and full of holes."""
    def make(b):
        rng = b.rng
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=6, radius=1.0)
        off = Vector((-index * 4.7, index * 6.1, index * 1.3))
        size = Vector((rng.uniform(0.50, 0.64), 1.35, rng.uniform(0.48, 0.60)))
        for v in bm.verts:
            d = v.co.normalized()
            waist = 1.0 - 0.24 * math.exp(-((d.y - 0.18) * 3.2) ** 2)
            h = 1.0 + 0.26 * noise.noise(d * 1.4 + off) + 0.11 * noise.noise(d * 3.6 + off)
            pit = noise.voronoi(d * 4.2 + off)[0][0]
            fine = noise.voronoi(d * 9.5 - off)[0][0]
            h -= 0.13 * max(0.0, 1 - pit / 0.36) ** 0.7 + 0.055 * max(0.0, 1 - fine / 0.36) ** 0.7
            v.co = Vector((d.x * size.x * waist, d.y * size.y, d.z * size.z * waist)) * h
        fit(bm)
        b.add(bm, "rock", sharp=180)
    return make


def rubble(index):
    """A heap that never became one rock: a few large pieces, and all the small ones that came along."""
    def make(b):
        rng = b.rng
        cores = [(Vector((0, 0, 0)), 0.52)]
        for d in directions(rng, 5 + index):
            r = rng.uniform(0.22, 0.42)
            cores.append((d * (0.50 + r * 0.45), r))
        for i, (at, r) in enumerate(cores):
            boulder(b, at, r, stretched(rng, 0.8, 1.2), "rock", index * 20 + i + 1, sub=5, rough=2.3)
        for i in range(90):
            at, r = cores[rng.randrange(len(cores))]
            size = 0.030 + 0.085 * rng.random() ** 2.5
            d = directions(rng, 1)[0]
            boulder(b, at + d * (r + size * rng.uniform(-0.2, 0.9)), size, stretched(rng, 0.7, 1.3), "rock", i * 3 + index, sub=2, rough=3.0)
    return make


def crystal(index):
    """Ice, split along its grain: flat faces, sharp edges."""
    def make(b):
        rng = b.rng
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=3, radius=1.05)
        for d in directions(rng, 19):
            cut = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=d * rng.uniform(0.58, 0.88), plane_no=d, clear_outer=True)
            rim = [e for e in cut["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
            if rim:
                bmesh.ops.edgeloop_fill(bm, edges=rim)
        size = Vector((rng.uniform(0.6, 0.8), rng.uniform(1.0, 1.25), rng.uniform(0.65, 0.9)))
        for v in bm.verts:
            v.co = Vector((v.co.x * size.x, v.co.y * size.y, v.co.z * size.z))
        fit(bm)
        b.add(bm, "ice", bevel=0.022, sharp=24)
    return make


def pebble(index):
    """Small enough that nobody counts the corners."""
    def make(b):
        boulder(b, (0, 0, 0), 0.9, stretched(b.rng, 0.7, 1.2), "rock", index * 9 + 2, sub=3, rough=2.6)
    return make


ALL = {
    "relay": (relay, 31), "eye": (eye, 32), "needle": (needle, 33), "ward": (ward, 34),
    "hulk": (hulk, 35), "stern": (stern, 36), **{f"scrap_{i}": (scrap(i), 40 + i) for i in range(4)},
    **{f"{name}_{i}": (kind(i), seed + i) for name, kind, seed in (("cratered", cratered, 50), ("iron", iron, 60), ("pumice", pumice, 70), ("rubble", rubble, 80), ("crystal", crystal, 90), ("pebble", pebble, 95)) for i in range(2)},
}
