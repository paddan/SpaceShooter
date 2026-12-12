"""Build the alien flora and fauna models and export them with named parts.

Run headless from the repository root:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \
        --python art/blender/build_alien_life.py

The script starts from an empty scene, models five subjects from primitives,
saves the source file to `art/blender/alien_life.blend` and exports one GLB
per subject to `assets/models/`. Conventions match the enemy models: the
nose points along −X, +Z is up and +Y is the left side, and every part that
moves has its origin at the joint it rotates around.
"""

import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Euler, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
from organic import profile, sweep  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "assets" / "models"


# --- scene and materials -------------------------------------------------


def reset_scene():
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete()
    for block in (bpy.data.meshes, bpy.data.materials):
        for item in list(block):
            block.remove(item)


def material(name, color, roughness=0.55, metallic=0.0, emission=None, strength=0.0, alpha=1.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = (*color, 1.0)
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metallic
    if emission is not None:
        bsdf.inputs["Emission Color"].default_value = (*emission, 1.0)
        bsdf.inputs["Emission Strength"].default_value = strength
    if alpha < 1.0:
        bsdf.inputs["Alpha"].default_value = alpha
        mat.surface_render_method = "BLENDED"
    return mat


# --- primitive helpers ---------------------------------------------------


def finish(obj, name, mat, smooth=True):
    obj.name = name
    obj.data.name = name
    obj.data.materials.clear()
    obj.data.materials.append(mat)
    if smooth:
        bpy.ops.object.shade_smooth()
    return obj


def ellipsoid(name, mat, size, location=(0, 0, 0), segments=24):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=segments, ring_count=segments // 2, radius=1.0, location=location)
    obj = bpy.context.active_object
    obj.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    return finish(obj, name, mat)


def tapered(name, mat, start, end, r_start, r_end, vertices=12):
    start, end = Vector(start), Vector(end)
    axis = end - start
    bpy.ops.mesh.primitive_cone_add(
        vertices=vertices, radius1=r_start, radius2=r_end, depth=axis.length,
        location=(start + end) / 2,
    )
    obj = bpy.context.active_object
    obj.rotation_euler = axis.to_track_quat("Z", "Y").to_euler()
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=False)
    return finish(obj, name, mat)


def membrane(name, mat, points, thickness=0.02):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    verts = [bm.verts.new(p) for p in points]
    bm.faces.new(verts)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    mod = obj.modifiers.new("solidify", "SOLIDIFY")
    mod.thickness = thickness
    mod.offset = 0.0
    bpy.ops.object.modifier_apply(modifier=mod.name)
    return finish(obj, name, mat, smooth=False)


def join(name, parts):
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = name
    obj.data.name = name
    return obj


def set_origin(obj, point):
    bpy.context.scene.cursor.location = Vector(point)
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.origin_set(type="ORIGIN_CURSOR")


def parent(child, to):
    world = child.matrix_world.copy()
    child.parent = to
    child.matrix_world = world


def export(name, root, parts):
    bpy.ops.object.select_all(action="DESELECT")
    root.select_set(True)
    for p in parts:
        p.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=str(OUT / f"{name}.glb"),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
    )
    print(f"exported {name}: {sorted(p.name for p in parts)}")


def collection(name):
    coll = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(coll)
    return coll


def gather(coll, objects):
    for obj in objects:
        for c in obj.users_collection:
            c.objects.unlink(obj)
        coll.objects.link(obj)


# --- subjects ------------------------------------------------------------


def build_reed(mats, x):
    """A tall jointed stalk with a glowing bulb. The stem is a chain of
    segments, each a child of the one below, so it bends like a whip."""
    root = bpy.data.objects.new("alien_reed", None)
    bpy.context.scene.collection.objects.link(root)
    base = ellipsoid("Body", mats["stalk"], (0.18, 0.18, 0.1), (x, 0, 0.05))
    # Twisted basal blades collect dew around the jointed flower stem.
    blades = []
    for k in range(9):
        angle = k * 2.4
        reach = .41 + .21 * math.cos(k * 3.2)
        h = .83 + .49 * math.sin(k * 1.8)
        sections = []
        for t, w in [(0,.065), (.3,.14), (.59,.118), (.81,.071), (1,.003)]:
            a = angle + t * .84
            r = reach * math.sin(t * 2.35)
            sections.append(((x+r*math.cos(a),r*math.sin(a),h*t), w,w*.54))
        blades.append(sweep("Frond", mats["frond"], sections, 8))
    base = join("Body", [base, *blades])
    parent(base, root)
    segments = []
    height, radius = 0.0, 0.075
    previous = root
    for i in range(4):
        length = 0.62 - i * 0.06
        lean = Vector((0.04 * i, 0.02 * (i % 2), length))
        start = Vector((x, 0, 0)) + Vector((0.03 * i * i / 2, 0, height))
        seg = tapered(f"Stem_{i}", mats["stalk"], start, start + lean, radius, radius * 0.78)
        knot = ellipsoid(f"Knot_{i}", mats["stalk"], (radius * 1.25,) * 3, tuple(start))
        fins = []
        for side in (-1, 1):
            fins.append(sweep("Bract", mats["frond"], [
                (start,.028,.021), (start+Vector((.21*side,0,.13)),.086,.053),
                (start+Vector((.31*side,.06,.36)),.054,.031),
                (start+Vector((.24*side,.11,.59)),.003,.003)], 8))
        seg = join(f"Stem_{i}", [seg, knot, *fins])
        set_origin(seg, start)
        parent(seg, previous)
        previous = seg
        segments.append(seg)
        height += length
        radius *= 0.78
    tip = segments[-1].matrix_world.translation + Vector((0.08, 0.02, 0.58))
    bulb = ellipsoid("Bulb_Glow", mats["glow_amber"], (0.13, 0.13, 0.17), tuple(tip))
    spikes = [
        tapered(f"Spike_{k}", mats["stalk"], tip, tip + Vector((math.cos(a) * 0.22, math.sin(a) * 0.22, -0.12)), 0.02, 0.004, 6)
        for k, a in enumerate(i * math.tau / 5 for i in range(5))
    ]
    bulb = join("Bulb_Glow", [bulb, *spikes])
    set_origin(bulb, tip)
    parent(bulb, previous)
    return root, [base, *segments, bulb]


def build_glider(mats, x, name="alien_glider", scale=1.0, membrane_mat="membrane"):
    """A manta-like flyer: a flat body and two membrane wings that flap."""
    root = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(root)
    s = scale
    body = ellipsoid("Body", mats["skin"], (0.42 * s, 0.14 * s, 0.07 * s), (x, 0, 0))
    eyes = [ellipsoid(f"Eye{i}", mats["glow_violet"], (0.03 * s,) * 3, (x - 0.36 * s, side * 0.07 * s, 0.03 * s)) for i, side in enumerate((1, -1))]
    pieces = [body, *eyes]
    if name != "stinger_glider":
        tail = tapered("TailSeg", mats["skin"], (x + 0.38 * s, 0, 0), (x + 0.95 * s, 0, 0.02 * s), 0.035 * s, 0.006 * s, 8)
        pieces.append(tail)
    body = join("Body", pieces)
    parent(body, root)
    wings = []
    for side, label in ((1, "L"), (-1, "R")):
        hinge = Vector((x + 0.02 * s, side * 0.11 * s, 0))
        pts = [
            hinge + Vector((-0.26 * s, 0, 0)),
            hinge + Vector((-0.05 * s, side * 0.62 * s, 0.03 * s)),
            hinge + Vector((0.28 * s, side * 0.34 * s, 0.0)),
            hinge + Vector((0.22 * s, 0, 0)),
        ]
        wing = membrane(f"Wing_{label}", mats[membrane_mat], [tuple(p) for p in pts], 0.018 * s)
        set_origin(wing, hinge)
        # Raise the wings into a shallow V so they read from the side view.
        wing.rotation_euler = (side * 0.5, 0.0, 0.0)
        bpy.ops.object.transform_apply(location=False, rotation=True, scale=False)
        parent(wing, root)
        wings.append(wing)
    return root, [body, *wings]


def build_stinger(mats, x):
    """The enemy glider: bigger, armoured, with a curled stinger tail."""
    root, parts = build_glider(mats, x, "stinger_glider", scale=1.9, membrane_mat="membrane_dark")
    tail_base = Vector((x + 0.7, 0, 0.02))
    shape = profile(x, 1)
    segs = [
        shape(mats["chitin"], [(.62,.016,.115,.092),(.87,.014,.101,.078),
            (1.107,.11,.086,.073),(1.267,.257,.069,.061),(1.33,.44,.066,.059),
            (1.29,.575,.073,.068),(1.21,.66,.054,.047)]),
        shape(mats["glow_violet"], [(1.26,.61,.038,.045),(1.17,.69,.048,.045),
                                     (1.056,.711,.024,.021),(.94,.673,.003,.003)])]
    tail = join("Tail", segs)
    set_origin(tail, tail_base)
    parent(tail, root)
    plates = [ellipsoid(f"Plate{i}", mats["chitin"], (0.22, 0.2, 0.05), (x - 0.35 + i * 0.3, 0, 0.1)) for i in range(3)]
    for side in (-1,1):
        plates.append(shape(mats["chitin"], [
            (-.52,.045,.089,.073,.116*side),(-.794,.052,.065,.044,.147*side),
            (-.913,.001,.04,.027,.118*side),(-.961,-.094,.004,.004,.053*side)]))
    body = next(p for p in parts if p.name == "Body")
    body = join("Body", [body, *plates])
    return root, [body, *[p for p in parts if p.name != "Body"], tail]


def build_skitterer(mats, x):
    """A small six-legged sand runner."""
    root = bpy.data.objects.new("alien_skitterer", None)
    bpy.context.scene.collection.objects.link(root)
    body = ellipsoid("Body", mats["skin"], (0.2, 0.11, 0.07), (x, 0, 0.13))
    head = ellipsoid("Head", mats["skin"], (0.07, 0.07, 0.06), (x - 0.2, 0, 0.15))
    eye = ellipsoid("EyeGlow", mats["glow_teal"], (0.025,) * 3, (x - 0.26, 0, 0.17))
    body = join("Body", [body, head, eye])
    parent(body, root)
    legs = []
    for side, label in ((1, "L"), (-1, "R")):
        for i in range(3):
            hip = Vector((x - 0.1 + i * 0.1, side * 0.07, 0.12))
            knee = hip + Vector((0.0, side * 0.12, 0.06))
            foot = knee + Vector((0.02 * (i - 1), side * 0.06, -0.18))
            leg = join(f"Leg_{label}{i}", [
                tapered("Thigh", mats["stalk"], hip, knee, 0.014, 0.011, 6),
                tapered("Shin", mats["stalk"], knee, foot, 0.011, 0.004, 6),
            ])
            set_origin(leg, hip)
            parent(leg, root)
            legs.append(leg)
    return root, [body, *legs]


def build_spore_pod(mats, x):
    """A ground plant enemy: a bulbous base and five petals around a glowing
    spore core. The petals open before each volley."""
    root = bpy.data.objects.new("spore_pod", None)
    bpy.context.scene.collection.objects.link(root)
    base = ellipsoid("BaseBulb", mats["stalk"], (0.55, 0.55, 0.32), (x, 0, 0.2))
    neck = tapered("Neck", mats["stalk"], (x, 0, 0.3), (x, 0, 0.85), 0.26, 0.2, 14)
    roots = [
        tapered(f"Root{k}", mats["stalk"], (x, 0, 0.1), (x + math.cos(a) * 0.85, math.sin(a) * 0.85, -0.05), 0.08, 0.02, 8)
        for k, a in enumerate(i * math.tau / 6 + 0.3 for i in range(6))
    ]
    body = join("Body", [base, neck, *roots])
    parent(body, root)
    core = ellipsoid("Core_Glow", mats["glow_spore"], (0.2, 0.2, 0.24), (x, 0, 1.05))
    set_origin(core, (x, 0, 1.05))
    parent(core, root)
    petals = []
    for i in range(5):
        a = i * math.tau / 5
        hinge = Vector((x + math.cos(a) * 0.17, math.sin(a) * 0.17, 0.85))
        petal = ellipsoid(f"Petal_{i}", mats["petal"], (0.13, 0.05, 0.42), tuple(hinge + Vector((0, 0, 0.36))))
        for vertex in petal.data.vertices:
            t = (vertex.co.z + .42) / .84
            vertex.co.y *= 2.44 * (1.22 - t)
            vertex.co.x = vertex.co.x * .47 + .14 * math.sin(t * math.pi) + .086*t
        petal.rotation_euler = Euler((0, 0, a))
        bpy.ops.object.select_all(action="DESELECT")
        petal.select_set(True)
        bpy.context.view_layer.objects.active = petal
        bpy.ops.object.transform_apply(location=False, rotation=True, scale=False)
        # Lean the petal in over the core: closed by default.
        set_origin(petal, hinge)
        inward = Vector((-math.sin(a), math.cos(a), 0))
        petal.rotation_euler = (inward * -0.35).to_tuple()
        bpy.ops.object.transform_apply(location=False, rotation=True, scale=False)
        parent(petal, root)
        petals.append(petal)
    return root, [body, core, *petals]


def main():
    reset_scene()
    mats = {
        "frond": material("M_PrismFrond", (.095,.042,.20), .42, .16),
        "stalk": material("M_AlienStalk", (0.16, 0.09, 0.14), 0.6),
        "skin": material("M_AlienSkin", (0.55, 0.37, 0.22), 0.45, 0.15),
        "chitin": material("M_AlienChitin", (0.12, 0.09, 0.13), 0.35, 0.3),
        "petal": material("M_SporePetal", (0.38, 0.12, 0.22), 0.5),
        "membrane": material("M_GliderMembrane", (0.55, 0.3, 0.42), 0.5, alpha=0.8),
        "membrane_dark": material("M_StingerMembrane", (0.22, 0.08, 0.2), 0.45, alpha=0.88),
        # Warm, so the reeds never read as the cyan Graze pickups.
        "glow_amber": material("M_GlowAmber", (0.6, 0.35, 0.1), 0.3, emission=(1.0, 0.55, 0.15), strength=5.0),
        "glow_teal": material("M_GlowTeal", (0.1, 0.5, 0.45), 0.3, emission=(0.2, 1.0, 0.85), strength=6.0),
        "glow_violet": material("M_GlowViolet", (0.4, 0.1, 0.5), 0.3, emission=(0.8, 0.25, 1.0), strength=6.0),
        "glow_spore": material("M_GlowSpore", (0.5, 0.6, 0.1), 0.3, emission=(0.85, 1.0, 0.2), strength=7.0),
    }
    builders = [
        ("alien_reed", build_reed),
        ("alien_glider", build_glider),
        ("alien_skitterer", build_skitterer),
        ("spore_pod", build_spore_pod),
        ("stinger_glider", build_stinger),
    ]
    for index, (name, build) in enumerate(builders):
        x = index * 5.0
        root, parts = build(mats, x)
        # Centre the subject on its own origin for export. Ground enemies are
        # placed with their centre one collider radius above the ground, so
        # the spore pod's base sits that far below its origin.
        drop = {"spore_pod": 0.9}.get(name, 0.0)
        root.location.x -= x
        root.location.z -= drop
        coll = collection(name)
        gather(coll, [root, *parts])
        export(name, root, parts)
        root.location.x += x
        root.location.z += drop
        # Free the part names for the next subject; the .blend keeps a copy
        # under the subject's prefix.
        for p in parts:
            p.name = f"{name}.{p.name}"
    bpy.ops.wm.save_as_mainfile(filepath=str(ROOT / "art" / "blender" / "alien_life.blend"))


if __name__ == "__main__":
    main()
