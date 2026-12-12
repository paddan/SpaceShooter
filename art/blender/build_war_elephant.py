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

import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_alien_life import (  # noqa: E402
    ROOT, collection, ellipsoid, export, gather, join, material,
    parent, reset_scene, set_origin, tapered,
)

from organic import profile, sweep

RADIUS = 2.2
# The trunk's root; the game's muzzle maths in `boss/herd_leader.rs`
# (`TRUNK_ROOT`, `TRUNK_TIP`) mirrors these two points.
TRUNK_ROOT = Vector((-2.55, 0.0, 0.55))
TRUNK_TIP = Vector((-3.1, 0.0, -1.5))


def empty(name):
    root = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(root)
    return root


def build(mats):
    root = empty("war_elephant")
    hide, armour, trim, glow, ivory = mats["hide"], mats["armour"], mats["trim"], mats["glow"], mats["ivory"]

    # A heavy barrel of a body under a riveted armour skirt and a howdah.
    shape = profile(0, 1)
    torso = shape(hide, [(-2,.42,.71,.65), (-1.6,.36,1.04,1.11), (-1.05,.32,1.19,1.39),
                        (-.47,.24,1.12,1.28), (.28,.22,1.08,1.13), (1.21,.24,1.15,1.23),
                        (1.85,.29,.97,1.02), (2.24,.31,.52,.67), (2.36,.32,.11,.29)])
    # Layered side scales follow the rib cage and taper into brass points.
    skirt = []
    for side in (-1, 1):
        for i in range(5):
            x = -1.23 + i * .635
            y = side * (1.13 - .12 * abs(i - 2))
            z = -.37 + .16 * abs(i - 2)
            skirt += [
                shape(armour, [(x-.15,1.26,.14,.23,y*.62), (x-.08,.98,.18,.397,y*.91),
                               (x,.51,.18,.386,y), (x+.14,z+.22,.116,.27,y*1.04),
                               (x+.29,z,.064,.055,y)]),
                shape(trim, [(x-.03,.96,.027,.059,y*1.09), (x+.035,.5,.041,.046,y*1.16),
                             (x+.14,z+.23,.045,.042,y*1.14), (x+.29,z,.029,.035,y*1.04)])]
    howdah = shape(armour, [(-.98,1.59,.48,.12),(-.58,1.67,.82,.39),
                            (.08,1.68,.97,.52),(.97,1.69,.795,.43),(1.72,1.96,.14,.041)])
    roof = shape(trim, [(-.89,2.1,.24,.046),(-.44,2.12,.876,.085),
                         (.85,2.12,.81,.079),(1.61,2.21,.17,.031)])
    guns = [
        tapered(f"Gun{k}", trim, (-0.4, side * 0.55, 1.85), (-1.5, side * 0.55, 1.95), 0.12, 0.08, 10)
        for k, side in enumerate((1, -1))
    ]
    body = join("Body", [torso, *skirt, howdah, roof, *guns])
    parent(body, root)

    lamps = []
    for i in range(3):
        lamp = ellipsoid(f"Vent_Glow_{i}", glow, (0.098, 0.68, 0.09), (-0.35 + i * 0.6, 0, 2.206))
        parent(lamp, body)
        lamps.append(lamp)

    # The head hangs off the shoulder: skull, flared ears, tusks, a brow plate.
    shoulder = Vector((-1.55, 0, 0.7))
    skull = shape(hide, [(-3.13,.77,.24,.41),(-2.87,.76,.61,.739),(-2.45,.84,.83,.974),
                        (-2.03,.86,.814,.87),(-1.61,.71,.67,.68)])
    brow = shape(armour, [(-3.14,1.16,.19,.071),(-2.88,1.41,.7,.21),
                          (-2.42,1.58,.74,.295),(-2.05,1.55,.57,.16),(-1.49,1.98,.061,.021)])
    ears = []
    for side in (-1,1):
        for j in range(5):
            z = 1.36 - .244*j
            x = -1.07 - .11*j
            ears.append(shape(mats["ear"], [
                (-2.33,z,.093,.173,.61*side),(-2.04,z+.076,.142,.263,1.02*side),
                (-1.75,z-.015,.127,.267,1.37*side),(x-.11,z-.25,.097,.171,1.61*side),
                (x,z-.43,.029,.014,1.67*side)]))
        ears.append(shape(trim, [(-2.29,1.44,.076,.057,.69*side),(-1.92,1.62,.092,.076,1.08*side),
                                 (-1.53,1.53,.078,.073,1.43*side),(-1.1,1.21,.035,.034,1.62*side)]))
    tusks = []
    for k, side in enumerate((1, -1)):
        base = Vector((-2.75, side * 0.42, 0.15))
        bend = Vector((-3.45, side * 0.5, -0.25))
        tip = Vector((-3.95, side * 0.45, 0.35))
        tusks += [
            sweep("Ivory", ivory, [(base,.152,.151), ((-3.1,.46*side,-.125),.127,.132),
                     (bend,.103,.101), ((-3.68,.49*side,-.177),.083,.086),
                     ((-3.86,.47*side,.026),.053,.055), (tip,.005,.005)]),
            tapered("Cuff", trim, base, base.lerp(bend,.37), .17, .15, 16),
            shape(armour, [(-3.04,1.13,.052,.026,.41*side),(-2.8,1.2,.15,.117,.59*side),
                           (-2.45,1.27,.138,.161,.7*side),(-2.06,1.58,.04,.021,.63*side)])]
    eyes = [ellipsoid(f"Eye{k}", glow, (0.09, 0.07, 0.07), (-2.85, side * 0.55, 1.05)) for k, side in enumerate((1, -1))]
    head = join("Head", [skull, brow, *ears, *tusks])
    set_origin(head, shoulder)
    parent(head, root)
    eye_glow = join("Glow", eyes)
    set_origin(eye_glow, (-2.85, 0, 1.05))
    parent(eye_glow, head)

    # The trunk: armoured rings tapering to a glowing emitter.
    mid = TRUNK_ROOT.lerp(TRUNK_TIP, 0.5) + Vector((-0.25, 0, 0))
    segments = [
        sweep("Trunk", hide, [
            (TRUNK_ROOT.lerp(mid, t) if t <= 1 else mid.lerp(TRUNK_TIP, t - 1),
             .428-.127*t+.017*math.sin(12*t), .416-.125*t+.017*math.sin(12*t))
            for t in (i/20 for i in range(41))], 18),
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
            y = side*.73
            bend = .18 if i == 0 else -.19
            knee = Vector((hip_x+bend,y,-1.23))
            thigh = shape(hide, [(hip_x,.43,.33,.32,y), (hip_x,-.07,.562,.598,y),
                                (hip_x,-.54,.525,.55,y), (knee.x,-1.19,.401,.38,y),
                                (knee.x,-1.47,.259,.26,y)])
            leg = join(f"Leg_{label}{i}", [thigh])
            lower = shape(hide, [(knee.x,-.98,.25,.25,y), (knee.x,-1.22,.397,.39,y),
                                 (hip_x,-1.67,.334,.31,y), (foot.x,-1.96,.437,.472,y),
                                 (foot.x,-RADIUS,.492,.526,y)])
            nails = [ellipsoid("Nail", ivory, (.1,.108,.122),
                      (foot.x-.454+.048*abs(j), y+.22*j, -RADIUS+.12), 12) for j in (-1,0,1)]
            shin = join(f"Shin_{label}{i}", [lower, *nails,
                tapered("Anklet", trim, (hip_x,y,-1.8), (hip_x,y,-1.66), .412,.369,20)])
            set_origin(shin, knee)
            set_origin(leg, hip)
            parent(leg, root)
            parent(shin, leg)
            parts.append(leg)
    return root, parts


def main():
    reset_scene()
    mats = {
        "hide": material("M_ElephantHide", (0.138, 0.109, 0.16), 0.85),
        "ear": material("M_ElephantEar", (0.275, 0.105, 0.092), 0.8),
        "armour": material("M_ElephantArmour", (0.12, 0.083, 0.092), 0.45, 0.6),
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
