"""Smooth elliptical sections for hides, horns and jointed limbs (Blender)."""
import math

import bpy
from mathutils import Vector


def sweep(name, mat, sections, sides=12):
    """Sweep (centre, lateral radius, profile radius) along a sagittal curve."""
    points = [Vector(p) for p, _, _ in sections]
    verts, faces = [], []
    for i, (centre, width, depth) in enumerate(sections):
        axis = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        up = axis.cross(Vector((0, 1, 0))).normalized()
        lateral = up.cross(axis)
        for j in range(sides):
            a = math.tau * j / sides
            verts.append(points[i] + lateral * (width * math.cos(a)) + up * (depth * math.sin(a)))
            if i:
                k = i * sides + j
                n = i * sides + (j + 1) % sides
                faces.append((k - sides, n - sides, n, k))
    faces.extend([tuple(reversed(range(sides))), tuple(range(len(verts) - sides, len(verts)))])
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.materials.append(mat)
    for face in mesh.polygons:
        face.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def profile(at, scale):
    """Create scaled sections described by x, z, width, height and optional y."""
    def shape(mat, rows):
        return sweep("Contour", mat, [
            ((at + x * scale, (y[0] if y else 0) * scale, z * scale), w * scale, h * scale)
            for x, z, w, h, *y in rows
        ])
    return shape
