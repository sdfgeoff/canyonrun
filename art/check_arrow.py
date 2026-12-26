"""blender -b art/arrow.blend --python-exit-code 1 -P art/check_arrow.py"""
from math import radians

import bpy
from mathutils import Matrix
from mathutils.bvhtree import BVHTree


def check(scene):
    bpy.context.window.scene = scene
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    fixed = {}
    moving = {}
    triangles = 0
    quads = 0
    faces = 0
    for source in scene.objects:
        if source.hide_render or source.type != "MESH":
            continue
        obj = source.evaluated_get(graph)
        mesh = obj.data
        faces += len(source.data.polygons)
        quads += sum(len(p.vertices) == 4 for p in source.data.polygons)
        indices = [tri.vertices[:] for tri in mesh.loop_triangles]
        triangles += len(indices)
        if "game_lod" in scene and any(t.area < 1e-10 for t in mesh.loop_triangles):
            raise ValueError(f"Collapsed triangle on {source.name}")
        vertices = [v.co.copy() for v in mesh.vertices]
        if source.get("control"):
            side = source["control"]
            assert side not in moving
            moving[side] = (obj.matrix_world.copy(), vertices, indices)
        else:
            fixed[source.name] = BVHTree.FromPolygons(
                [obj.matrix_world @ v for v in vertices], indices, all_triangles=True
            )
    assert set(moving) == {-1, 1}
    for side, (matrix, vertices, indices) in moving.items():
        # Check the fixed strip ahead of the light housing, lost in the first LOD 1.
        for x in (3.14, 3.30, 3.48, 3.60):
            for y in (-2.44, -2.52, -2.57):
                if not any(t.ray_cast((side*x, y, 1), (0, 0, -1))[0] is not None
                           for t in fixed.values()):
                    raise ValueError(f"{scene.name} uncovered wingtip at {side*x}, {y}")
        for angle in range(-18, 19):
            transform = matrix @ Matrix.Rotation(radians(angle), 4, "X")
            surface = BVHTree.FromPolygons(
                [transform @ v for v in vertices], indices, all_triangles=True
            )
            for name, tree in fixed.items():
                if surface.overlap(tree):
                    raise ValueError(f"{scene.name}, elevon {side}, {angle} degrees hits {name}")
    print(f"{scene.name}: {triangles} tris, {quads}/{faces} editable faces are quads, "
          f"74 poses clear of {len(fixed)} fixed meshes", flush=True)


for scene in bpy.data.scenes:
    check(scene)
