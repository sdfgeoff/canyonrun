"""blender -b art/name.blend -P art/export.py"""
import bpy, struct, pathlib
source = pathlib.Path(bpy.data.filepath)
dest = source.parent.parent/'assets'/source.with_suffix('.mesh').name
deps = bpy.context.evaluated_depsgraph_get()
missile = source.stem == 'missile'
fleet = source.stem in ('swift', 'volt', 'comet')
if source.stem == 'arrow' or fleet:
    # Order by retained inventory. The highest occupied station releases first.
    names = ["Gun exit", "Inner R", "Inner L", "Outer R", "Outer L"]
    if fleet:
        names.extend(["Exhaust R", "Tip R"])
    mounts = []
    for name in names:
        x, y, z = bpy.data.objects[name].evaluated_get(deps).matrix_world.translation
        mounts.append(f"    vec3({round(x, 6)}, {round(z, 6)}, {round(-y, 6)}), // {name}")
    dest.with_suffix(".mounts.rs").write_text("[\n" + "\n".join(mounts) + "\n]\n")
hinges = {}
if fleet:
    # Pair controls by side, keeping a consistent axis direction on mirrored parts.
    records = []
    for role in ('Elevon', 'Rudder', 'Root flap'):
        if role == 'Root flap' and source.stem != 'volt':
            continue
        for side in ('L', 'R'):
            name = role + ' ' + side
            mat = bpy.data.objects[name].matrix_world
            x,y,z = mat.translation
            rudder = role == 'Rudder'
            axis = mat.to_3x3().col[2 if rudder and source.stem == 'comet' else 0].normalized()
            if (axis.z if rudder else axis.x) < 0:
                axis.negate()
            hinges[name] = 11 + len(records)
            records.append(struct.pack('<6f', x,z,-y, axis.x,axis.z,-axis.y))
    dest.with_suffix('.hinges').write_bytes(b''.join(records))

if source.stem == 'arrow':
    import runpy
    runpy.run_path(str(source.with_name("arrow_lods.py")))
    raise SystemExit(0)
if fleet:
    for channel in ('base', 'orm', 'normal'):
        image = bpy.data.images[source.stem.title() + ' ' + channel]
        dest.with_name(source.stem + '_' + channel + '.png').write_bytes(image.packed_file.data)
if missile:
    # UV colour atlas is packed into the editable master.
    dest.with_suffix('.png').write_bytes(bpy.data.images['Missile paint'].packed_file.data)
with dest.open('wb') as out:
    for obj in bpy.context.scene.objects:
        if obj.hide_render or obj.type != 'MESH':
            continue
        ob = obj.evaluated_get(deps)
        mesh = ob.to_mesh()
        mesh.calc_loop_triangles()
        mat = ob.matrix_world
        norm = mat.to_3x3().inverted_safe().transposed()
        hinge = hinges.get(obj.name)
        for tri in mesh.loop_triangles:
            # Tiny slivers left by recessed catches can collapse at float precision.
            if fleet and tri.area <= 5e-11:
                continue
            material = mesh.materials[tri.material_index]
            for i, loop in zip(tri.vertices, tri.loops):
                v = mesh.vertices[i]
                x,y,z = mat @ v.co
                a,b,c = (norm @ (v.normal if tri.use_smooth else tri.normal)).normalized()
                data = (*material.diffuse_color[:3], material.metallic, material.get('glow', 0.))
                if material.get('arrow_pbr'):
                    # Preserve the 11-float vertex stride used by the wreck splitter.
                    u, v = mesh.uv_layers.active.data[loop].uv
                    a,b,c = (norm @ mesh.corner_normals[loop].vector).normalized()
                    data = (u, 1-v, material.get('radiance', 0.), material['arrow_pbr'], 0.)
                    if obj.get("control"):
                        # Store the hinge line in local game Y and Z. Negative
                        # last component keeps it distinct from emissive parts.
                        pivot = mat.translation
                        data = (u, 1-v, pivot.z, 4.15+obj['control']*.05, pivot.y)
                if hinge:
                    data = (*data[:4], hinge)
                if missile:
                    u, v = mesh.uv_layers.active.data[loop].uv
                    data = (u, 1-v, float(material.get('flare', False)), material.metallic, 0.)
                out.write(struct.pack('<11f', x,z,-y,a,c,-b,*data))
        ob.to_mesh_clear()
