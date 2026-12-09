"""Build the savanna boss: an armoured war elephant with a laser trunk.

Run headless from the repository root:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \\
        --python art/blender/build_war_elephant.py

Uses the primitive helpers of `build_alien_life.py` and the same
conventions: nose along −X, +Z up, +Y left, every moving part's origin at
its joint. The model is centred on its collider (radius 2.2): the body's
centre is at the origin and the feet reach down to z = −2.2.

Moving parts: `Head` (ears, tusks, skull) at the shoulder, `Barrel` (the
trunk, which the game raises to fire its laser) at the trunk root,
`Leg_L0`/`Leg_L1`/`Leg_R0`/`Leg_R1` at the hips, `Tail`, and the glowing
`Glow` (eyes and the emitter at the trunk tip) and `Vent_Glow_<n>` lamps on
the armoured howdah. Saves `art/blender/war_elephant.blend` and
`assets/models/war_elephant.glb`.
"""

import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_alien_life import (  # noqa: E402
    ROOT, collection, ellipsoid, export, gather, join, material, membrane,
    parent, reset_scene, set_origin, tapered,
)

RADIUS = 2.2
# The trunk's root; the game's muzzle maths in `boss/herd_leader.rs`
# (`TRUNK_ROOT`, `TRUNK_TIP`) mirrors these two points.
TRUNK_ROOT = Vector((-2.55, 0.0, 0.55))
TRUNK_TIP = Vector((-3.1, 0.0, -1.5))


def empty(name):
    root = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(root)
    return root


def box(name, mat, size, location):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=location)
    obj = bpy.context.active_object
    obj.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.name = name
    obj.data.name = name
    obj.data.materials.clear()
    obj.data.materials.append(mat)
    return obj


def build(mats):
    root = empty("war_elephant")
    hide, armour, trim, glow, ivory = mats["hide"], mats["armour"], mats["trim"], mats["glow"], mats["ivory"]

    # A heavy barrel of a body under a riveted armour skirt and a howdah.
    torso = ellipsoid("Torso", hide, (2.0, 1.15, 1.2), (0.15, 0, 0.25))
    rump = ellipsoid("Rump", hide, (1.0, 1.05, 1.1), (1.35, 0, 0.2))
    skirt = [
        box(f"Skirt{i}", armour, (0.75, 2.45, 0.9), (-1.2 + i * 0.8, 0, 0.35))
        for i in range(4)
    ]
    rivets = [
        ellipsoid(f"Rivet{i}{k}", trim, (0.08, 0.06, 0.08), (-1.2 + i * 0.8, side * 1.24, 0.6))
        for i in range(4)
        for k, side in enumerate((1, -1))
    ]
    howdah = box("Howdah", armour, (1.9, 1.6, 0.8), (0.3, 0, 1.75))
    roof = box("HowdahRoof", trim, (2.1, 1.8, 0.14), (0.3, 0, 2.2))
    guns = [
        tapered(f"Gun{k}", trim, (-0.4, side * 0.55, 1.85), (-1.5, side * 0.55, 1.95), 0.12, 0.08, 10)
        for k, side in enumerate((1, -1))
    ]
    body = join("Body", [torso, rump, *skirt, *rivets, howdah, roof, *guns])
    parent(body, root)

    lamps = []
    for i in range(3):
        lamp = ellipsoid(f"Vent_Glow_{i}", glow, (0.16, 0.85, 0.1), (-0.35 + i * 0.6, 0, 2.3))
        parent(lamp, body)
        lamps.append(lamp)

    # The head hangs off the shoulder: skull, flared ears, tusks, a brow plate.
    shoulder = Vector((-1.55, 0, 0.7))
    skull = ellipsoid("Skull", hide, (0.85, 0.8, 0.9), (-2.3, 0, 0.85))
    brow = ellipsoid("Brow", armour, (0.55, 0.7, 0.25), (-2.55, 0, 1.45))
    ears = [
        membrane(
            f"Ear{k}", mats["ear"],
            [(-1.9, side * 0.7, 1.5), (-1.3, side * 1.65, 1.2), (-1.25, side * 1.8, 0.2), (-1.7, side * 1.3, -0.4), (-2.0, side * 0.75, 0.2)],
            0.06,
        )
        for k, side in enumerate((1, -1))
    ]
    tusks = []
    for k, side in enumerate((1, -1)):
        base = Vector((-2.75, side * 0.42, 0.15))
        bend = Vector((-3.45, side * 0.5, -0.25))
        tip = Vector((-3.95, side * 0.45, 0.35))
        tusks += [
            tapered(f"TuskA{k}", ivory, base, bend, 0.14, 0.1, 10),
            tapered(f"TuskB{k}", ivory, bend, tip, 0.1, 0.02, 10),
            ellipsoid(f"TuskCap{k}", trim, (0.12, 0.12, 0.12), tuple(base.lerp(bend, 0.4))),
        ]
    eyes = [ellipsoid(f"Eye{k}", glow, (0.09, 0.07, 0.07), (-2.85, side * 0.55, 1.05)) for k, side in enumerate((1, -1))]
    head = join("Head", [skull, brow, *ears, *tusks])
    set_origin(head, shoulder)
    parent(head, root)
    eye_glow = join("Glow", eyes)
    parent(eye_glow, head)

    # The trunk: armoured rings tapering to a glowing emitter.
    mid = TRUNK_ROOT.lerp(TRUNK_TIP, 0.5) + Vector((-0.25, 0, 0))
    segments = [
        tapered("TrunkA", hide, TRUNK_ROOT, mid, 0.42, 0.28, 14),
        tapered("TrunkB", hide, mid, TRUNK_TIP, 0.28, 0.17, 14),
        *[
            tapered(f"Ring{i}", trim, TRUNK_ROOT.lerp(mid, t) if t <= 1 else mid.lerp(TRUNK_TIP, t - 1), (TRUNK_ROOT.lerp(mid, t) if t <= 1 else mid.lerp(TRUNK_TIP, t - 1)) + (TRUNK_TIP - TRUNK_ROOT).normalized() * 0.08, 0.38 - 0.1 * t, 0.36 - 0.1 * t, 14)
            for i, t in enumerate((0.4, 0.9, 1.35, 1.75))
        ],
    ]
    trunk = join("Barrel", segments)
    set_origin(trunk, TRUNK_ROOT)
    parent(trunk, head)
    emitter = ellipsoid("Core_Glow", glow, (0.2, 0.2, 0.2), tuple(TRUNK_TIP))
    parent(emitter, trunk)

    tail_root = Vector((2.3, 0, 0.7))
    tail = tapered("Tail", hide, tail_root, (2.75, 0, -0.6), 0.1, 0.04, 8)
    set_origin(tail, tail_root)
    parent(tail, root)

    parts = [body, *lamps, head, eye_glow, trunk, emitter, tail]
    for side, label in ((1, "L"), (-1, "R")):
        for i, hip_x in enumerate((-1.05, 1.2)):
            hip = Vector((hip_x, side * 0.7, -0.3))
            foot = Vector((hip_x - 0.05, side * 0.75, -RADIUS + 0.15))
            leg = join(f"Leg_{label}{i}", [
                tapered("Pillar", hide, hip, foot, 0.48, 0.42, 16),
                box("Greave", armour, (0.75, 0.2, 0.9), (hip_x - 0.25, side * 0.75, -1.1)),
                ellipsoid("Foot", hide, (0.5, 0.5, 0.18), (foot.x, foot.y, -RADIUS + 0.15)),
            ])
            set_origin(leg, hip)
            parent(leg, root)
            parts.append(leg)
    return root, parts


def main():
    reset_scene()
    mats = {
        "hide": material("M_ElephantHide", (0.2, 0.19, 0.19), 0.85),
        "ear": material("M_ElephantEar", (0.27, 0.2, 0.19), 0.8),
        "armour": material("M_ElephantArmour", (0.32, 0.22, 0.12), 0.45, 0.6),
        "trim": material("M_ElephantTrim", (0.62, 0.45, 0.18), 0.35, 0.85),
        "ivory": material("M_ElephantIvory", (0.86, 0.80, 0.66), 0.4),
        "glow": material("M_ElephantGlow", (1.0, 0.2, 0.1), 0.3, emission=(1.0, 0.18, 0.08), strength=8.0),
    }
    root, parts = build(mats)
    everything = list(dict.fromkeys([*parts, *[c for p in parts for c in p.children_recursive]]))
    gather(collection("war_elephant"), [root, *everything])
    export("war_elephant", root, everything)
    bpy.ops.wm.save_as_mainfile(filepath=str(ROOT / "art" / "blender" / "war_elephant.blend"))


if __name__ == "__main__":
    main()
