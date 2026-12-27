"""Run in Blender on Swift, Comet or Volt. See README.md."""
from itertools import combinations
from math import radians
from pathlib import Path

import bpy
from mathutils import Matrix, Vector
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


def missile_vertices():
    # Load exactly the GLB used by the game, omitting the emissive plume.
    path = Path(__file__).resolve().parent.parent / "assets/models/missile.glb"
    original = bpy.context.scene
    scratch = bpy.data.scenes.new("Store check")
    bpy.context.window.scene = scratch
    try:
        bpy.ops.import_scene.gltf(filepath=str(path))
        bpy.context.view_layer.update()
        points = []
        for obj in scratch.objects:
            if obj.type != 'MESH':
                continue
            mesh = obj.data
            for tri in mesh.loop_triangles:
                if not mesh.materials[tri.material_index].get('flare'):
                    points.extend(obj.matrix_world @ mesh.vertices[i].co for i in tri.vertices)
        if not points:
            raise ValueError("No solid missile geometry")
        print("Missile solid triangles", len(points)//3)
        return points
    finally:
        bpy.context.window.scene = original
        bpy.data.scenes.remove(scratch)


def loaded_stores(graph, fixed):
    vertices = store_vertices
    faces = [(i, i + 1, i + 2) for i in range(0, len(vertices), 3)]
    for station in ("Inner R", "Inner L", "Outer R", "Outer L"):
        mount = bpy.data.objects[station].evaluated_get(graph)
        origin = mount.matrix_world.translation
        store = BVHTree.FromPolygons(
            [origin + p for p in vertices], faces, all_triangles=True
        )
        for name, other in fixed.items():
            if store.overlap(other):
                raise ValueError(f"Missile on {station} intersects {name}")
        fixed[f"Missile {station}"] = store
    exit_point = bpy.data.objects["Gun exit"].evaluated_get(graph).matrix_world.translation
    for name, other in fixed.items():
        if other.ray_cast(exit_point, (0, 1, 0))[0] is not None:
            raise ValueError(f"Muzzle obstructed by {name}")


def check(scene):
    bpy.context.window.scene = scene
    bpy.context.view_layer.update()
    ship = Path(bpy.data.filepath).stem
    moving = {
        f"{part} {side}": limits
        for part, limits in settings[ship].items()
        for side in ("L", "R")
    }
    graph = bpy.context.evaluated_depsgraph_get()
    fixed = {}
    controls = {name: [] for name in moving}
    tris = 0
    for obj in scene.objects:
        if obj.type != "MESH" or obj.hide_render:
            continue
        mesh = obj.evaluated_get(graph).data
        tris += len(mesh.loop_triangles)
        if "game_lod" in scene and any(t.area == 0 for t in mesh.loop_triangles):
            raise ValueError(f"{scene.name}: zero-area triangle on {obj.name}")
        key = obj.get("hinge_name", obj.name)
        if key in controls:
            ref = bpy.data.objects[key].matrix_world
            actual = obj.matrix_world
            axis = 2 if moving[key][0] == "Z" else 0
            if ((actual.translation - ref.translation).length > 1e-4 or
                actual.to_3x3().col[axis].normalized().dot(
                    ref.to_3x3().col[axis].normalized()) < .99999):
                raise ValueError(f"{obj.name} pivot differs from master {key}")
            controls[key].append(geometry(obj, graph))
        elif "hinge_name" in obj:
            raise ValueError(f"Unknown control {key} on {obj.name}")
        else:
            fixed[obj.name] = geometry(obj, graph)()
    missing = [key for key, parts in controls.items() if not parts]
    if missing:
        raise ValueError(f"{scene.name} missing controls {missing}")
    loaded_stores(graph, fixed)
    contacts = {}
    poses = {}
    for name, (axis, limit) in moving.items():
        poses[name] = {}
        for angle in range(-limit, limit + 1):
            trees = [part(axis, angle) for part in controls[name]]
            for part, other in fixed.items():
                if any(tree.overlap(other) for tree in trees):
                    contacts.setdefault((name, part), angle)
            poses[name][angle] = trees
    for a, b in combinations(moving, 2):
        for i, first in poses[a].items():
            for j, second in poses[b].items():
                if any(x.overlap(y) for x in first for y in second):
                    contacts.setdefault((a, b), (i, j))
    if contacts:
        raise ValueError(f"{scene.name} first contacts in degrees {contacts}")
    print(f"{ship} {scene.name}: {tris} tris, {len(moving)} controls clear of {len(fixed)} fixed meshes", flush=True)


master, = [s for s in bpy.data.scenes if "Elevon L" in s.objects and "game_lod" not in s]
levels = [s for s in bpy.data.scenes if "game_lod" in s]
if sorted(s["game_lod"] for s in levels) != [0, 1]:
    raise ValueError("Expected one game scene per LOD (0 and 1)")
store_vertices = missile_vertices()
check(master)
for scene in levels:
    for name in ("Gun exit", "Inner R", "Inner L", "Outer R", "Outer L", "Exhaust R", "Tip R"):
        if scene.objects.get(name) != master.objects[name]:
            raise ValueError(f"{scene.name} does not share {name} with master")
    check(scene)
