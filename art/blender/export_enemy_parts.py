"""Export the enemy models with named, separately animatable parts.

Run headless (the .blend file is never saved):

    /Applications/Blender.app/Contents/MacOS/Blender -b art/blender/enemies.blend \
        --python art/blender/export_enemy_parts.py

Each enemy's merged mesh in `<name>_final` carries the baked material, so the
parts are cut out of that mesh instead of rebuilt from the source objects: the
mesh is split into its loose islands, each island is matched to the source
object (in collection `<name>`) it came from, and the islands are joined per
part. Every part gets its origin at the joint it rotates around, and the parts
are parented under one root, so the game can find and move them by name.
"""

import re
from pathlib import Path

import bpy
from mathutils import Vector
from mathutils.kdtree import KDTree

ROOT = Path(bpy.data.filepath).resolve().parents[2]
OUT = ROOT / "assets" / "models"


def side(sign):
    return "L" if sign == "1" else "R"


def drone_part(name):
    if m := re.match(r"(Femur|Tibia|Knee)(\d)$", name):
        return f"Leg_{m[2]}"
    if m := re.match(r"(Elytron|Rim)(-?1)$", name):
        return f"Elytron_{side(m[2])}"
    if m := re.match(r"Mandible(-?1)$", name):
        return f"Mandible_{side(m[1])}"
    return "Body"


def tank_part(name):
    if m := re.match(r"(Femur|Tibia|Claw|TKnee)(-?1)_(\d)$", name):
        return f"Leg_{side(m[2])}{m[3]}"
    if name in ("Turret", "TurretGlow"):
        return "Turret"
    if name in ("Barrel", "BarrelSleeve", "Muzzle"):
        return "Barrel"
    if m := re.match(r"TMandible(-?1)$", name):
        return f"Mandible_{side(m[1])}"
    if name == "TRearGlow":
        return "RearGlow"
    return "Body"


def gunship_part(name):
    fins = {"FinTop": "Fin_Top", "FinBottom": "Fin_Bottom", "FinSide1": "Fin_L", "FinSide-1": "Fin_R"}
    if name in fins:
        return fins[name]
    if m := re.match(r"(Cannon|Muzzle)(-?1)$", name):
        return f"Cannon_{side(m[2])}"
    if name == "RearGlow":
        return "RearGlow"
    return "Body"


def carrier_part(name):
    if m := re.match(r"Claw(\d)_(-?1)$", name):
        return f"Claw_{m[1]}{side(m[2])}"
    if name == "DomeGlow":
        return "Dome_Glow"
    if m := re.match(r"VentGlow(\d)$", name):
        return f"Vent_Glow_{m[1]}"
    return "Body"


MODELS = {
    "enemy_drone": drone_part,
    "ground_tank": tank_part,
    "enemy_gunship": gunship_part,
    "enemy_carrier": carrier_part,
}
# Parts whose joint is the point nearest the body (hips, hinges, roots).
HINGED = ("Leg_", "Mandible_", "Fin_", "Claw_", "Elytron_", "Barrel")


def world_bounds(points):
    lo = Vector((min(p.x for p in points), min(p.y for p in points), min(p.z for p in points)))
    hi = Vector((max(p.x for p in points), max(p.y for p in points), max(p.z for p in points)))
    return lo, hi


def evaluated_points(obj, depsgraph):
    evaluated = obj.evaluated_get(depsgraph)
    mesh = evaluated.to_mesh()
    points = [obj.matrix_world @ v.co for v in mesh.vertices]
    evaluated.to_mesh_clear()
    return points


def free_name(name):
    """Renames a source object that already holds `name`, so the exported
    node gets exactly that name. The .blend file is never saved."""
    if existing := bpy.data.objects.get(name):
        existing.name = f"{name}__src"


def select_only(objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]


def export_model(name, part_of):
    depsgraph = bpy.context.evaluated_depsgraph_get()
    sources = [o for o in bpy.data.collections[name].objects if o.type == "MESH"]
    final = bpy.data.collections[f"{name}_final"].objects[0]

    source_points = {o.name: evaluated_points(o, depsgraph) for o in sources}
    all_source = [p for pts in source_points.values() for p in pts]
    final_points = [final.matrix_world @ v.co for v in final.data.vertices]
    lo_s, hi_s = world_bounds(all_source)
    lo_f, hi_f = world_bounds(final_points)
    # The merged mesh was re-centred after joining: shift the sources onto it.
    shift = (lo_f + hi_f) / 2 - (lo_s + hi_s) / 2
    trees = {}
    for obj_name, pts in source_points.items():
        tree = KDTree(len(pts))
        for i, p in enumerate(pts):
            tree.insert(p + shift, i)
        tree.balance()
        trees[obj_name] = tree

    # Work on a copy of the merged mesh, split into loose islands.
    work = final.copy()
    work.data = final.data.copy()
    bpy.context.scene.collection.objects.link(work)
    select_only([work])
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.separate(type="LOOSE")
    bpy.ops.object.mode_set(mode="OBJECT")
    islands = list(bpy.context.selected_objects)

    groups = {}
    for island in islands:
        pts = [island.matrix_world @ v.co for v in island.data.vertices]
        sample = pts[:: max(1, len(pts) // 40)]
        # The source whose surface the island lies on: smallest mean distance
        # from the island's vertices to that source's nearest vertex.
        owner = min(
            trees,
            key=lambda n: sum(trees[n].find(p)[2] for p in sample) / len(sample),
        )
        groups.setdefault(part_of(owner.split(".")[0].removesuffix("__src")), []).append(island)

    parts = {}
    for part, objs in groups.items():
        select_only(objs)
        if len(objs) > 1:
            bpy.ops.object.join()
        obj = bpy.context.view_layer.objects.active
        free_name(part)
        obj.name = part
        obj.data.name = f"{name}_{part}"
        parts[part] = obj
        print(f"{name}: {part} <- {len(objs)} islands")

    body = parts["Body"]
    body_centre = sum((body.matrix_world @ v.co for v in body.data.vertices), Vector()) / len(body.data.vertices)

    def pivot(part, obj):
        pts = [obj.matrix_world @ v.co for v in obj.data.vertices]
        if part == "Barrel" and "Turret" in parts:
            turret = parts["Turret"]
            anchor = sum((turret.matrix_world @ v.co for v in turret.data.vertices), Vector()) / len(turret.data.vertices)
            return min(pts, key=lambda p: (p - anchor).length)
        if part.startswith(HINGED):
            return min(pts, key=lambda p: (p - body_centre).length)
        lo, hi = world_bounds(pts)
        if part == "Turret":
            return Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))
        return (lo + hi) / 2

    for part, obj in parts.items():
        if part == "Body":
            continue
        bpy.context.scene.cursor.location = pivot(part, obj)
        select_only([obj])
        bpy.ops.object.origin_set(type="ORIGIN_CURSOR")

    free_name(name)
    root = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(root)
    for part, obj in parts.items():
        parent = parts["Turret"] if part == "Barrel" and "Turret" in parts else root
        world = obj.matrix_world.copy()
        obj.parent = parent
        obj.matrix_world = world

    select_only([root, *parts.values()])
    bpy.ops.export_scene.gltf(
        filepath=str(OUT / f"{name}.glb"),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=False,
    )
    print(f"exported {name}: {sorted(parts)}")
    # Free the part names for the next model.
    for obj in [*parts.values(), root]:
        bpy.data.objects.remove(obj, do_unlink=True)


for model, mapping in MODELS.items():
    export_model(model, mapping)
