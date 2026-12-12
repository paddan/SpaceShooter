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

import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_alien_life import (  # noqa: E402
    ROOT, collection, ellipsoid, export, gather, join, material, membrane,
    parent, reset_scene, set_origin, tapered,
)


from organic import profile, sweep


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
    shape = profile(at, s)
    hull = shape(hide, [
        (-.69,.2,.11,.115), (-.54,.16,.23,.22), (-.38,.11,.29,.315),
        (-.19,.075,.28,.29), (.04,.09,.22,.21), (.2,.12,.205,.18),
        (.35,.115,.26,.26), (.5,.12,.23,.225), (.63,.14,.08,.09)])
    plates = []
    for i, z in enumerate((.36,.40,.36,.32,.31,.33)):
        x = -.5 + .16*i
        plates.append(shape(plate, [(x-.1,z-.085,.13,.025), (x,z-.04,.225,.093),
                                    (x+.12,z,.175,.057), (x+.22,z+.075,.012,.007)]))
    body = join("Body", [hull, *plates])
    set_origin(body, v(0,0,0,s,at))
    parent(body, root)

    glands = [
        ellipsoid("Stripe", glow, (.062*s,.022*s,.017*s), v(-.4+i*.16, side*.196,z,s,at), 12)
        for i,z in enumerate((.35,.32,.28,.26,.27)) for side in (-1,1)]
    if crest:
        for i in range(5):
            x = -.51 + i*.12
            height = .84 - .07*i
            glands.append(shape(mats["bone"], [(x,.34,.085,.075), (x+.045,.51,.055,.064),
                                                (x+.13,height-.08,.028,.04), (x+.26,height,.003,.003)]))
    gland = join("Glow", glands)
    set_origin(gland, v(0,0,.3,s,at))
    parent(gland, body)

    tail_root = v(.54,0,.14,s,at)
    tail = join("Tail", [
        shape(hide, [(.52,.14,.12,.12), (.72,.19,.075,.065), (.9,.18,.045,.04),
                     (1.04,.24,.028,.026), (1.16,.33,.017,.017)]),
        shape(plate, [(1.02,.23,.023,.02), (1.15,.33,.043,.066), (1.29,.49,.002,.003)])])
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
        parent(neck_obj, body)
        parts.append(neck_obj)
        head_base = neck_top
    def skull_piece(mat, rows):
        return sweep("Feature", mat, [
            (head_base + Vector((x,y,z))*s, w*s, h*s) for x,y,z,w,h in rows])
    skull = skull_piece(hide, [
        (-.64,0,-.09,.064,.043), (-.57,0,-.075,.095,.086), (-.44,0,-.02,.086,.084),
        (-.33,0,.036,.13,.137), (-.22,0,.06,.17,.176), (-.11,0,.047,.165,.161),
        (.065,0,0,.106,.1)])
    features = [skull, skull_piece(plate, [(-.62,0,-.14,.055,.012),
                (-.49,0,-.124,.077,.034), (-.28,0,-.075,.12,.047), (-.17,0,-.04,.1,.036)])]
    for side in (-1,1):
        features += [
            skull_piece(mats["bone"], [(-.22,.1*side,.15,.075,.08), (-.29,.16*side,.26,.055,.06),
                (-.41,.2*side,.31,.036,.04), (-.53,.22*side,.32,.018,.02), (-.65,.23*side,.38,.003,.003)]),
            skull_piece(plate, [(-.41,.09*side,.07,.02,.012), (-.29,.14*side,.133,.05,.044),
                                (-.16,.161*side,.147,.05,.054), (.079,.25*side,.21,.002,.004)])]
        for x,y,z,w,h,mat in [(-.327,.128,.06,.054,.041,plate), (-.34,.154,.059,.03,.017,glow),
                               (-.602,.081,-.058,.028,.016,plate)]:
            features.append(ellipsoid("Detail", mat, (w*s,.019*s,h*s),
                            head_base + Vector((x,y*side,z))*s, 12))
    head = join("Head", features)
    set_origin(head, head_base)
    parent(head, parts[-1] if neck else body)
    parts.append(head)

    for side, label in ((1, "L"), (-1, "R")):
        for i in range(3):
            x = -.39+i*.37
            y = side*.195
            bend = .086 if i < 2 else -.104
            z = -radius/s
            hip = v(x,y,.069,s,at)
            knee = v(x+bend,y*1.23,-.285,s,at)
            leg = join(f"Leg_{label}{i}", [shape(hide, [
                (x,.21,.049,.065,y), (x,.08,.109,.137,y), (x,-.06,.105,.119,y*1.12),
                (x+bend*.7,-.19,.065,.078,y*1.2), (x+bend,-.28,.051,.056,y*1.23),
                (x+bend,-.324,.035,.03,y*1.23)])])
            set_origin(leg, hip)
            parent(leg, body)
            shin = join(f"Shin_{label}{i}", [
                shape(plate, [(x+bend,-.25,.04,.038,y*1.23), (x+bend,-.3,.055,.063,y*1.23),
                              (x+.016,-.43,.035,.036,y*1.31), (x+.02,z+.05,.041,.045,y*1.32)]),
                shape(mats["bone"], [(x+.02,z+.1,.036,.033,y*1.32),
                       (x,z+.045,.058,.052,y*1.32), (x-.087,z+.017,.044,.017,y*1.32)])])
            set_origin(shin, knee)
            parent(shin, leg)
            parts.append(leg)
    return root, parts


def build_flyer(mats, at, name, s, wing_mat):
    """A glider-bat with a slim body, two hinged membrane wings, a forked
    tail and a glowing throat sac."""
    root = empty(name)
    shape = profile(at, s)
    dark, plate = mats["hide_dark"], mats["plate"]
    torso = shape(dark, [(-.32,.055,.06,.052),(-.21,.024,.1,.105),(-.1,0,.139,.139),
                          (.04,.008,.113,.1),(.2,.017,.068,.058),(.32,.016,.025,.026)])
    body = join("Body", [torso, shape(plate, [(-.23,.08,.063,.029),(-.08,.111,.111,.059),
                                              (.07,.103,.08,.036),(.32,.135,.003,.003)])])
    set_origin(body, v(0,0,0,s,at))
    parent(body, root)
    features = [
        shape(dark, [(-.45,.044,.05,.05),(-.38,.064,.089,.092),(-.29,.061,.084,.085),
                     (-.16,.121,.043,.039),(-.03,.22,.002,.003)]),
        shape(mats["bone"], [(-.534,-.052,.005,.004),(-.527,.012,.026,.022),
                             (-.491,.043,.043,.036),(-.416,.049,.062,.047)])]
    for side in (-1,1):
        features.append(ellipsoid("Eye", mats["glow"], (.021*s,.012*s,.012*s),
                                  v(-.407,side*.074,.078,s,at), 12))
    head = join("Head", features)
    set_origin(head, v(-.26,0,.05,s,at))
    parent(head, body)
    glow = join("Glow", [shape(mats["glow"], [(-.236,-.038,.036,.018),
                    (-.16,-.089,.069,.056),(-.044,-.111,.044,.017)])])
    set_origin(glow, v(-.16,0,-.089,s,at))
    parent(glow, body)
    tail = join("Tail", [
        shape(dark, [(.24,.02,.054,.04),(.43,-.01,.028,.028),(.55,.028,.019,.016)]),
        *[shape(wing_mat, [(.42,-.01,.021,.022),(.56,.035,.067,.042,side*.043),
                           (.75,.128,.004,.002,side*.137)]) for side in (-1,1)]])
    set_origin(tail, v(.26,0,.02,s,at))
    parent(tail, body)
    for side, label in ((1, "L"), (-1, "R")):
        def point(x,y,z):
            return v(x,side*y,z,s,at)

        hinge = point(-.1,.07,.057)
        elbow = point(-.206,.35,.21)
        trailing = point(.193,.35,.21)
        wing = join(f"Wing_{label}", [
            membrane("Web", wing_mat, [hinge,elbow,trailing,point(.14,.19,.09),point(.24,.047,.03)], .009*s),
            tapered("Arm", dark, hinge, elbow, .046*s,.026*s),
            tapered("Strut", plate, elbow, point(.22,.05,.036), .016*s,.005*s)])
        set_origin(wing, hinge)
        parent(wing, body)
        edge = [point(.043,.762,.31), point(.061,.61,.25), point(.231,.651,.204),
                point(.161,.50,.197), point(.274,.471,.166), trailing]
        tip = join(f"Tip_{label}", [
            membrane("Sail", wing_mat, [elbow,*edge], .009*s),
            *[tapered("Ray", dark, elbow, end, .021*s, .003*s, 8) for end in edge[::2]]])
        set_origin(tip, elbow)
        parent(tip, wing)
    return root, [body]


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
        "bone": material("M_Keratin", (.76,.49,.24), .42),
        "hide": material("M_HerdHide", (0.37, 0.116, 0.052), 0.65),
        "hide_dark": material("M_HerdHideDark", (0.073, 0.028, 0.084), 0.6),
        "plate": material("M_HerdPlate", (0.059, 0.032, 0.063), 0.45, 0.15),
        "wing": material("M_HerdWing", (0.51, 0.068, 0.163), 0.5),
        "wing_matriarch": material("M_HerdWingMatriarch", (0.84, 0.21, 0.041), 0.5),
        "glow": material("M_HerdGlow", (0.7, 0.4, 0.1), 0.3, emission=(1.0, 0.6, 0.15), strength=3.0),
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
