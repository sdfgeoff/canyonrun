"""blender -b art/name.blend -P art/export.py"""
import bpy, struct, pathlib
source = pathlib.Path(bpy.data.filepath)
dest = source.parent.parent/'assets'/source.with_suffix('.mesh').name
deps = bpy.context.evaluated_depsgraph_get()
with dest.open('wb') as out:
    for obj in bpy.context.scene.objects:
        if obj.hide_render or obj.type != 'MESH':
            continue
        ob = obj.evaluated_get(deps)
        mesh = ob.to_mesh()
        mesh.calc_loop_triangles()
        mat = ob.matrix_world
        norm = mat.to_3x3().inverted_safe().transposed()
        for tri in mesh.loop_triangles:
            material = mesh.materials[tri.material_index]
            for i in tri.vertices:
                v = mesh.vertices[i]
                x,y,z = mat @ v.co
                a,b,c = (norm @ (v.normal if tri.use_smooth else tri.normal)).normalized()
                out.write(struct.pack('<11f', x,z,-y,a,c,-b,*material.diffuse_color[:3],
                                      material.metallic,material.get('glow',0.)))
        ob.to_mesh_clear()
