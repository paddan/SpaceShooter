"""Build the savanna's herd and flock enemies and the herd leader boss.

Run headless from the repository root:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \\
        --python art/blender/build_savanna_herds.py

Uses the primitive helpers of `build_alien_life.py` and the same
conventions: nose along −X, +Z up, +Y left, every moving part's origin at
its joint. Enemy models are centred on their collider: the body's centre is
at the origin and walkers' feet reach down to z = −radius. Saves
`art/blender/savanna_herds.blend` and one GLB per subject in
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


def v(x, y, z, s=1.0, at=0.0):
    """A point scaled by `s` and moved along x to `at`."""
    return Vector((at + x * s, y * s, z * s))


def build_beast(mats, at, name, s, radius, crest, neck):
    """A six-legged runner: a sloping hull with back plates, a horned head,
    a whip tail and amber glands along the spine. `s` scales the runner's
    proportions, `radius` is where the feet reach down to, `crest` adds the
    bull's glowing fan of horn plates and `neck` gives the leader its long
    rearing neck."""
    root = empty(name)
    hide, plate, glow = mats["hide"], mats["plate"], mats["glow"]
    hull = ellipsoid("Hull", hide, (0.62 * s, 0.27 * s, 0.3 * s), tuple(v(0, 0, 0.05, s, at)))
    haunch = ellipsoid("Haunch", hide, (0.34 * s, 0.3 * s, 0.32 * s), tuple(v(0.3, 0, 0.1, s, at)))
    plates = [
        ellipsoid(f"Plate{i}", plate, (0.2 * s, 0.22 * s, 0.07 * s), tuple(v(-0.4 + i * 0.26, 0, 0.33 - abs(i - 1.5) * 0.04, s, at)))
        for i in range(4)
    ]
    body = join("Body", [hull, haunch, *plates])
    parent(body, root)

    glands = [
        ellipsoid(f"Gland{i}", glow, (0.07 * s, 0.07 * s, 0.05 * s), tuple(v(-0.27 + i * 0.26, side * 0.12, 0.33, s, at)))
        for i in range(3)
        for side in (1, -1)
    ]
    if crest:
        glands += [
            tapered(f"Crest{k}", glow, v(-0.35, 0, 0.3, s, at), v(-0.15 + k * 0.12, (k - 2) * 0.1, 0.85, s, at), 0.06 * s, 0.015 * s, 6)
            for k in range(5)
        ]
    gland = join("Glow", glands)
    parent(gland, body)

    tail_root = v(0.6, 0, 0.12, s, at)
    tail = join("Tail", [
        tapered("TailA", hide, tail_root, v(0.95, 0, 0.3, s, at), 0.1 * s, 0.05 * s, 8),
        tapered("TailB", plate, v(0.95, 0, 0.3, s, at), v(1.25, 0, 0.5, s, at), 0.05 * s, 0.01 * s, 6),
    ])
    set_origin(tail, tail_root)
    parent(tail, body)

    shoulder = v(-0.5, 0, 0.18, s, at)
    head_base = shoulder
    parts = [body, tail]
    if neck:
        neck_top = v(-0.95, 0, 0.85, s, at)
        neck_obj = join("Neck", [
            tapered("NeckA", hide, shoulder, neck_top, 0.2 * s, 0.13 * s, 10),
            *[ellipsoid(f"NeckPlate{i}", plate, (0.09 * s, 0.14 * s, 0.05 * s), tuple(shoulder.lerp(neck_top, 0.2 + i * 0.3) + Vector((0.05 * s, 0, 0.12 * s)))) for i in range(3)],
        ])
        set_origin(neck_obj, shoulder)
        parent(neck_obj, root)
        parts.append(neck_obj)
        head_base = neck_top
    skull_at = head_base + Vector((-0.22 * s, 0, 0.08 * s))
    skull = ellipsoid("Skull", hide, (0.26 * s, 0.15 * s, 0.15 * s), tuple(skull_at))
    snout = tapered("Snout", plate, skull_at + Vector((-0.15 * s, 0, -0.02 * s)), skull_at + Vector((-0.42 * s, 0, -0.14 * s)), 0.1 * s, 0.05 * s, 8)
    eyes = [ellipsoid(f"Eye{k}", glow, (0.035 * s,) * 3, tuple(skull_at + Vector((-0.12 * s, side * 0.12 * s, 0.06 * s)))) for k, side in enumerate((1, -1))]
    horns = [
        tapered(f"Horn{k}", plate, skull_at + Vector((-0.05 * s, side * 0.09 * s, 0.1 * s)), skull_at + Vector((-0.45 * s, side * 0.3 * s, 0.32 * s)), 0.05 * s, 0.008 * s, 6)
        for k, side in enumerate((1, -1))
    ]
    head = join("Head", [skull, snout, *eyes, *horns])
    set_origin(head, head_base)
    parent(head, parts[-1] if neck else root)
    parts.append(head)

    for side, label in ((1, "L"), (-1, "R")):
        for i in range(3):
            hip = v(-0.38 + i * 0.36, side * 0.2, -0.05, s, at)
            foot = Vector((hip.x - 0.03 * s, hip.y + side * 0.06 * s, -radius))
            knee = hip.lerp(foot, 0.5) + Vector((0.1 * s if i < 2 else -0.1 * s, side * 0.04 * s, 0))
            leg = join(f"Leg_{label}{i}", [
                tapered("Thigh", hide, hip, knee, 0.09 * s, 0.065 * s, 8),
                tapered("Shin", plate, knee, foot, 0.06 * s, 0.035 * s, 8),
                ellipsoid("Hoof", plate, (0.07 * s, 0.05 * s, 0.03 * s), tuple(foot)),
            ])
            set_origin(leg, hip)
            parent(leg, root)
            parts.append(leg)
    return root, parts


def build_flyer(mats, at, name, s, wing_mat):
    """A glider-bat with a slim body, two hinged membrane wings, a forked
    tail and a glowing throat sac."""
    root = empty(name)
    torso = ellipsoid("Torso", mats["hide_dark"], (0.3 * s, 0.1 * s, 0.09 * s), tuple(v(0, 0, 0, s, at)))
    skull = ellipsoid("Skull", mats["hide_dark"], (0.1 * s, 0.07 * s, 0.06 * s), tuple(v(-0.32, 0, 0.03, s, at)))
    beak = tapered("Beak", mats["plate"], v(-0.4, 0, 0.03, s, at), v(-0.55, 0, -0.01, s, at), 0.035 * s, 0.006 * s, 6)
    body = join("Body", [torso, skull, beak])
    parent(body, root)
    sac = ellipsoid("Sac", mats["glow"], (0.1 * s, 0.06 * s, 0.05 * s), tuple(v(-0.12, 0, -0.08, s, at)))
    sac_eyes = [ellipsoid(f"Eye{k}", mats["glow"], (0.02 * s,) * 3, tuple(v(-0.38, side * 0.05, 0.06, s, at))) for k, side in enumerate((1, -1))]
    glow = join("Glow", [sac, *sac_eyes])
    parent(glow, body)
    tail_root = v(0.28, 0, 0.0, s, at)
    tail = join("Tail", [
        tapered("TailA", mats["hide_dark"], tail_root, v(0.6, 0, 0.02, s, at), 0.05 * s, 0.02 * s, 6),
        membrane("Fork", wing_mat, [tuple(v(0.55, 0, 0.02, s, at)), tuple(v(0.75, 0.12, 0.03, s, at)), tuple(v(0.7, 0, 0.02, s, at)), tuple(v(0.75, -0.12, 0.03, s, at))], 0.01 * s),
    ])
    set_origin(tail, tail_root)
    parent(tail, root)
    wings = []
    for side, label in ((1, "L"), (-1, "R")):
        hinge = v(-0.05, side * 0.08, 0.03, s, at)
        pts = [
            hinge + Vector((-0.16 * s, 0, 0)),
            hinge + Vector((-0.1 * s, side * 0.32 * s, 0.03 * s)),
            hinge + Vector((0.02 * s, side * 0.55 * s, 0.05 * s)),
            hinge + Vector((0.18 * s, side * 0.36 * s, 0.02 * s)),
            hinge + Vector((0.22 * s, 0, 0)),
        ]
        wing = membrane(f"Wing_{label}", wing_mat, [tuple(p) for p in pts], 0.012 * s)
        set_origin(wing, hinge)
        parent(wing, root)
        wings.append(wing)
    return root, [body, tail, *wings]


def build_leader(mats, at):
    """The herd leader: a towering version of the bull with a long rearing
    neck and glowing vents along its spine, collider radius 1.8."""
    s = 2.5
    root, parts = build_beast(mats, at, "herd_leader", s, 1.8, crest=True, neck=True)
    body = next(p for p in parts if p.name == "Body")
    for i in range(4):
        vent = ellipsoid(f"Vent_Glow_{i}", mats["glow"], (0.22, 0.32, 0.08), tuple(v(-0.36 + i * 0.26, 0, 0.42, s, at)))
        parent(vent, body)
        parts.append(vent)
    return root, parts


def main():
    reset_scene()
    mats = {
        "hide": material("M_HerdHide", (0.52, 0.34, 0.18), 0.65),
        "hide_dark": material("M_HerdHideDark", (0.24, 0.16, 0.26), 0.6),
        "plate": material("M_HerdPlate", (0.18, 0.13, 0.17), 0.45, 0.15),
        "wing": material("M_HerdWing", (0.36, 0.14, 0.32), 0.5),
        "wing_matriarch": material("M_HerdWingMatriarch", (0.55, 0.22, 0.12), 0.5),
        "glow": material("M_HerdGlow", (0.7, 0.4, 0.1), 0.3, emission=(1.0, 0.6, 0.15), strength=6.0),
    }
    builders = [
        ("herd_runner", lambda m, x: build_beast(m, x, "herd_runner", 1.0, 0.6, crest=False, neck=False)),
        ("herd_bull", lambda m, x: build_beast(m, x, "herd_bull", 1.45, 0.85, crest=True, neck=False)),
        ("flock_flyer", lambda m, x: build_flyer(m, x, "flock_flyer", 1.0, m["wing"])),
        ("flock_matriarch", lambda m, x: build_flyer(m, x, "flock_matriarch", 1.85, m["wing_matriarch"])),
        ("herd_leader", build_leader),
    ]
    for index, (name, build) in enumerate(builders):
        x = index * 14.0
        root, parts = build(mats, x)
        root.location.x -= x
        # Glands and vents hang below the body, so collect every descendant.
        everything = list(dict.fromkeys([*parts, *[c for p in parts for c in p.children_recursive]]))
        coll = collection(name)
        gather(coll, [root, *everything])
        export(name, root, everything)
        root.location.x += x
        # Free the plain part names for the next subject.
        for p in everything:
            p.name = f"{name}.{p.name}"
    bpy.ops.wm.save_as_mainfile(filepath=str(ROOT / "art" / "blender" / "savanna_herds.blend"))


if __name__ == "__main__":
    main()
