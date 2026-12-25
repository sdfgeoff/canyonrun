"""Run in Blender on one of the three racer masters. See README.md."""
from itertools import combinations
from math import radians
from pathlib import Path

import bpy
from mathutils import Matrix
from mathutils.bvhtree import BVHTree


# Each object rotates about its own local axis. Directions are mirrored on
# some aircraft, so test both signs independently of controller mappings.
settings = {
    "swift": {"Elevon": ("X", 30), "Rudder": ("X", 30)},
    "comet": {"Elevon": ("X", 24), "Rudder": ("Z", 22)},
    "volt": {"Root flap": ("X", 28), "Elevon": ("X", 24), "Rudder": ("X", 23)},
}


def geometry(obj, graph):
    evaluated = obj.evaluated_get(graph)
    mesh = evaluated.data
    vertices = [v.co.copy() for v in mesh.vertices]
    mesh.calc_loop_triangles()
    faces = [tri.vertices[:] for tri in mesh.loop_triangles]
    transform = evaluated.matrix_world.copy()

    def tree(axis="X", angle=0):
        pose = transform @ Matrix.Rotation(radians(angle), 4, axis)
        return BVHTree.FromPolygons(
            [pose @ p for p in vertices], faces, all_triangles=True
        )

    return tree


def check():
    ship = Path(bpy.data.filepath).stem
    moving = {
        f"{part} {side}": limits
        for part, limits in settings[ship].items()
        for side in ("L", "R")
    }
    graph = bpy.context.evaluated_depsgraph_get()
    objects = {
        o.name: geometry(o, graph)
        for o in bpy.context.scene.objects
        if o.type == "MESH" and not o.hide_render
    }
    missing = set(moving) - objects.keys()
    if missing:
        raise ValueError(f"Missing control surfaces {missing}")
    fixed = {n: build() for n, build in objects.items() if n not in moving}
    contacts = {}
    poses = {}
    for name, (axis, limit) in moving.items():
        poses[name] = {}
        for angle in range(-limit, limit + 1):
            tree = objects[name](axis, angle)
            for part, other in fixed.items():
                if tree.overlap(other):
                    contacts.setdefault((name, part), angle)
            poses[name][angle] = tree
    for a, b in combinations(moving, 2):
        for i, first in poses[a].items():
            for j, second in poses[b].items():
                if first.overlap(second):
                    contacts.setdefault((a, b), (i, j))
    if contacts:
        raise ValueError(f"First sampled contact angles in degrees {contacts}")
    print(f"{ship} passed for {len(moving)} controls against {len(fixed)} fixed meshes")


check()
