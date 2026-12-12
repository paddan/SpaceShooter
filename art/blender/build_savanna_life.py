"""Build the savanna's trees, mounds, grass and animals with named parts.

Run headless from the repository root:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \\
        --python art/blender/build_savanna_life.py

Uses the primitive helpers of `build_alien_life.py` and the same
conventions: nose along −X, +Z up, +Y left, every moving part's origin at
its joint. Saves `art/blender/savanna_life.blend` and one GLB per subject in
`assets/models/`.
"""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_alien_life import (  # noqa: E402
    ROOT, collection, ellipsoid, export, gather, join, material, membrane,
    parent, reset_scene, set_origin, tapered,
)


def empty(name):
    root = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(root)
    return root


def crown(name, mats, centre, radius, height, phase):
    """A fluted, hollow collector with a curled lip and darker gills."""
    verts, faces = [], []
    rings = [(.035,-.37), (.43,-.29), (.81,-.14), (1,.45), (.96,.57),
             (.84,.36), (.65,.15), (.48,.12), (.25,.29), (.025,.78)]
    count = 72
    for i, (r, z) in enumerate(rings):
        for j in range(count):
            angle = j * math.tau / count
            flute = math.cos(9*angle + 2*r + phase)
            wave = .18*math.sin(3*angle + phase) + .11*math.cos(5*angle)
            reach = r * radius * (1 + .086*flute + .26*wave)
            lift = height * (z + r*r*(wave + .19*flute))
            verts.append(centre + Vector((reach*math.cos(angle), reach*math.sin(angle), lift)))
            if i:
                a = i*count+j
                b = i*count+(j+1)%count
                faces.append((a-count,b-count,b,a))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    for key in ("leaf_dark","leaf","lip"):
        mesh.materials.append(mats[key])
    for f in mesh.polygons:
        ring = f.index // count
        f.material_index = 2 if ring == 3 else int(ring > 3 or f.index % 8 == 0)
        f.use_smooth = True
    return obj


def build_canopy_tree(mats, x):
    """An umbrella tree: a thin twisting trunk, a flat cupped crown in two
    tiers and amber seed pods hanging under it."""
    root = empty("canopy_tree")
    trunk_parts = []
    pts = [Vector((x, 0, 0)), Vector((x + 0.35, 0.1, 2.2)), Vector((x - 0.2, -0.15, 4.6)), Vector((x + 0.3, 0.05, 6.9))]
    radius = 0.38
    for i in range(len(pts) - 1):
        trunk_parts.append(tapered(f"Trunk{i}", mats["bark"], pts[i], pts[i + 1], radius, radius * 0.72, 10))
        trunk_parts.append(ellipsoid(f"TKnot{i}", mats["bark"], (radius * 1.05,) * 3, tuple(pts[i + 1])))
        radius *= 0.72
    flare = [
        tapered(f"Root{k}", mats["bark"], (x, 0, 0.5), (x + math.cos(a) * 1.3, math.sin(a) * 1.3, -0.15), 0.22, 0.05, 8)
        for k, a in enumerate(i * math.tau / 5 + 0.4 for i in range(5))
    ]
    branches = [
        tapered(f"Branch{k}", mats["bark"], pts[-1], pts[-1] + Vector((math.cos(a) * 2.2, math.sin(a) * 2.2, 0.6)), 0.12, 0.05, 8)
        for k, a in enumerate(i * math.tau / 4 + 0.2 for i in range(4))
    ]
    body = join("Body", [*trunk_parts, *flare, *branches])
    parent(body, root)
    top = pts[-1] + Vector((0, 0, 0.75))
    lower = crown("Bell", mats, top, 3.75, 2.3, 0)
    upper = crown("Bud", mats, top + Vector((0,0,1.42)), 1.71, 1.53, 1.7)
    canopy = join("Canopy", [lower, upper])
    set_origin(canopy, pts[-1])
    parent(canopy, root)
    pods = []
    for k in range(11):
        a = k * math.tau / 11
        length = 1.4 + .74 * math.sin(k * 2.05)
        hang = top + Vector((math.cos(a) * 2.3, math.sin(a) * 2.3, -0.14))
        stalk = tapered(f"PodStalk{k}", mats["bark"], hang, hang + Vector((0, 0, -length)), 0.04, 0.03, 6)
        pod = ellipsoid(f"Pod{k}", mats["glow_amber"], (0.115, 0.115, 0.32), tuple(hang + Vector((0, 0, -length-.22))))
        pods += [stalk, pod]
    glow = join("Glow", pods)
    set_origin(glow, top)
    parent(glow, canopy)
    return root, [body, canopy, glow]


def build_hive_spire(mats, x):
    """A termite-mound-like spire of red clay, twisted, with small round
    holes that glow turquoise."""
    root = empty("hive_spire")
    lumps = []

    def tower(cx, cy, height, base_r, count, seed):
        for i in range(count):
            t = i / (count - 1)
            wobble = math.sin(i * 2.7 + seed) * 0.22
            r = base_r * (1 - t) ** 0.9 + 0.14 + wobble * 0.3
            a = t * 4.2 + seed
            c = (cx + math.cos(a) * 0.3 * t + wobble * 0.4, cy + math.sin(a) * 0.3 * t, 0.15 + t * height)
            lumps.append(ellipsoid(f"Lump{len(lumps)}", mats["clay"], (r, r * (0.8 + 0.15 * math.sin(i)), 0.7 + 0.2 * math.cos(i * 1.3)), c))

    tower(x, 0, 5.8, 1.5, 11, 0.0)
    tower(x + 1.2, 0.5, 3.0, 0.75, 7, 1.7)
    tower(x - 1.0, -0.6, 2.2, 0.6, 6, 3.1)
    body = join("Body", lumps)
    parent(body, root)
    holes = []
    for k in range(7):
        t = 0.12 + k * 0.11
        r = 1.5 * (1 - t) ** 0.8 + 0.18
        a = t * 4.2 + k * 1.9
        c = Vector((x + math.cos(a) * 0.35 * t, math.sin(a) * 0.35 * t, 0.2 + t * 5.6))
        out = Vector((math.cos(k * 1.9), math.sin(k * 1.9), 0)) * r * 0.92
        holes.append(ellipsoid(f"Hole{k}", mats["glow_teal"], (0.13, 0.13, 0.13), tuple(c + out)))
    glow = join("Glow", holes)
    set_origin(glow, (x, 0, 3.0))
    parent(glow, root)
    return root, [body, glow]


def build_grass_tuft(mats, x):
    """Seven tapering blades, olive with violet tips, each hinged at the root."""
    root = empty("grass_tuft")
    blades = []
    for i in range(7):
        a = i * math.tau / 7 + 0.3
        base = Vector((x + math.cos(a) * 0.08, math.sin(a) * 0.08, 0))
        lean = Vector((math.cos(a) * 0.28, math.sin(a) * 0.28, 1.0 + 0.25 * math.sin(i * 2.3)))
        stem = tapered(f"BladeStem{i}", mats["grass"], base, base + lean * 0.8, 0.035, 0.016, 5)
        tip = tapered(f"BladeTip{i}", mats["grass_tip"], base + lean * 0.8, base + lean * 1.05, 0.016, 0.002, 5)
        blade = join(f"Blade_{i}", [stem, tip])
        set_origin(blade, base)
        parent(blade, root)
        blades.append(blade)
    return root, blades


def build_grazer(mats, x):
    """A six-legged long-necked grazer with ochre hide and back plates."""
    root = empty("grazer")
    hull = ellipsoid("Hull", mats["hide"], (1.1, 0.42, 0.48), (x, 0, 1.55))
    plates = [ellipsoid(f"Plate{i}", mats["plate"], (0.38, 0.36, 0.12), (x - 0.6 + i * 0.4, 0, 2.0 - abs(i - 1.5) * 0.06)) for i in range(4)]
    tail = tapered("TailB", mats["hide"], (x + 1.0, 0, 1.6), (x + 1.7, 0, 1.25), 0.12, 0.03, 8)
    body = join("Body", [hull, *plates, tail])
    parent(body, root)
    shoulder = Vector((x - 0.9, 0, 1.75))
    neck_top = shoulder + Vector((-0.75, 0, 1.0))
    neck = tapered("Neck", mats["hide"], shoulder, neck_top, 0.26, 0.15, 10)
    set_origin(neck, shoulder)
    parent(neck, root)
    skull = ellipsoid("Skull", mats["hide"], (0.36, 0.17, 0.17), tuple(neck_top + Vector((-0.2, 0, 0.0))))
    snout = tapered("Snout", mats["hide"], neck_top + Vector((-0.4, 0, 0)), neck_top + Vector((-0.75, 0, -0.22)), 0.12, 0.06, 8)
    eyes = [ellipsoid(f"Eye{s}", mats["glow_teal"], (0.04,) * 3, tuple(neck_top + Vector((-0.32, side * 0.14, 0.06)))) for s, side in enumerate((1, -1))]
    horns = [tapered(f"Horn{s}", mats["plate"], neck_top + Vector((-0.05, side * 0.08, 0.12)), neck_top + Vector((0.3, side * 0.25, 0.55)), 0.05, 0.01, 6) for s, side in enumerate((1, -1))]
    head = join("Head", [skull, snout, *eyes, *horns])
    set_origin(head, neck_top)
    parent(head, neck)
    legs = []
    for side, label in ((1, "L"), (-1, "R")):
        for i in range(3):
            hip = Vector((x - 0.6 + i * 0.6, side * 0.3, 1.3))
            knee = hip + Vector((0.08, side * 0.12, -0.65))
            foot = knee + Vector((-0.06, 0, -0.66))
            leg = join(f"Leg_{label}{i}", [
                tapered("Thigh", mats["hide"], hip, knee, 0.11, 0.08, 8),
                tapered("Shin", mats["plate"], knee, foot, 0.08, 0.05, 8),
            ])
            set_origin(leg, hip)
            parent(leg, root)
            legs.append(leg)
    return root, [body, neck, head, *legs]


def build_grass_bird(mats, x):
    """A small turquoise bird with two pointed wings."""
    root = empty("grass_bird")
    body = ellipsoid("Torso", mats["bird"], (0.14, 0.06, 0.06), (x, 0, 0.08))
    beak = tapered("Beak", mats["plate"], (x - 0.13, 0, 0.09), (x - 0.22, 0, 0.08), 0.02, 0.004, 6)
    tail = membrane("TailFan", mats["bird"], [(x + 0.1, 0.0, 0.08), (x + 0.24, 0.05, 0.09), (x + 0.24, -0.05, 0.09)], 0.008)
    body = join("Body", [body, beak, tail])
    parent(body, root)
    wings = []
    for side, label in ((1, "L"), (-1, "R")):
        hinge = Vector((x - 0.02, side * 0.05, 0.1))
        pts = [hinge + Vector((-0.06, 0, 0)), hinge + Vector((0.02, side * 0.3, 0.02)), hinge + Vector((0.08, 0, 0))]
        wing = membrane(f"Wing_{label}", mats["bird_wing"], [tuple(p) for p in pts], 0.01)
        set_origin(wing, hinge)
        parent(wing, root)
        wings.append(wing)
    return root, [body, *wings]


def main():
    reset_scene()
    mats = {
        "bark": material("M_SavBark", (0.095, 0.056, 0.14), 0.75),
        "leaf": material("M_SavLeaf", (0.054, 0.37, 0.38), 0.6),
        "leaf_dark": material("M_SavLeafDark", (0.092, 0.042, 0.17), 0.6),
        "lip": material("M_SavLip", (.22,.75,.66), emission=(.08,.54,.49), strength=.65),
        "clay": material("M_SavClay", (0.24, 0.11, 0.33), 0.85),
        "grass": material("M_SavGrass", (0.053, 0.32, 0.34), 0.7),
        "grass_tip": material("M_SavGrassTip", (0.36, 0.16, 0.38), 0.6),
        "hide": material("M_SavHide", (0.48, 0.38, 0.24), 0.65),
        "plate": material("M_SavPlate", (0.2, 0.17, 0.16), 0.45, 0.2),
        "bird": material("M_SavBird", (0.08, 0.42, 0.45), 0.4),
        "bird_wing": material("M_SavBirdWing", (0.05, 0.3, 0.38), 0.45),
        "glow_amber": material("M_SavGlowAmber", (0.6, 0.35, 0.1), 0.3, emission=(1.0, 0.55, 0.15), strength=1.35),
        "glow_teal": material("M_SavGlowTeal", (0.1, 0.5, 0.45), 0.3, emission=(0.2, 1.0, 0.85), strength=1.35),
    }
    builders = [
        ("canopy_tree", build_canopy_tree),
        ("hive_spire", build_hive_spire),
        ("grass_tuft", build_grass_tuft),
        ("grazer", build_grazer),
        ("grass_bird", build_grass_bird),
    ]
    for index, (name, build) in enumerate(builders):
        x = index * 14.0
        root, parts = build(mats, x)
        root.location.x -= x
        coll = collection(name)
        gather(coll, [root, *parts])
        export(name, root, parts)
        root.location.x += x
        for p in parts:
            p.name = f"{name}.{p.name}"
    bpy.ops.wm.save_as_mainfile(filepath=str(ROOT / "art" / "blender" / "savanna_life.blend"))


if __name__ == "__main__":
    main()
