"""blender -b art/name.blend -P art/export.py"""
import bpy, struct, pathlib
source = pathlib.Path(bpy.data.filepath)
dest = source.parent.parent/'assets'/source.with_suffix('.mesh').name
missile = source.stem == 'missile'
fleet = source.stem in ('swift', 'volt', 'comet')
if fleet:
    # Mounts and hinge axes are authoritative in the original rig.
    master, = [s for s in bpy.data.scenes if "Elevon L" in s.objects and "game_lod" not in s]
    bpy.context.window.scene = master
deps = bpy.context.evaluated_depsgraph_get()
if source.stem == 'arrow' or fleet:
    # Order by retained inventory. The highest occupied station releases first.
    names = ["Gun exit", "Inner R", "Inner L", "Outer R", "Outer L"]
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

# LOD membership, shape, split normals, UVs and texture resolution all
# belong to the blend file. Export every triangle Blender evaluates.
outputs = [(bpy.context.scene, dest)]
has_lods = source.stem == 'arrow' or fleet
if has_lods:
    outputs = []
    for level, path in enumerate((dest, dest.with_name(source.stem + '_far.mesh'))):
        scene, = [s for s in bpy.data.scenes if s.get('game_lod') == level]
        outputs.append((scene, path))
if source.stem == 'arrow':
    detail = bpy.data.images['Arrow detail']
    dest.with_name('arrow_detail.png').write_bytes(detail.packed_file.data)
if source.stem == 'arrow' or fleet:
    prefix = source.stem.title() + ' game'
    for channel in ('base', 'orm', 'normal'):
        image = bpy.data.images[prefix + ' ' + channel]
        dest.with_name(source.stem + '_' + channel + '.png').write_bytes(image.packed_file.data)
if missile:
    # UV colour atlas is packed into the editable master.
    dest.with_suffix('.png').write_bytes(bpy.data.images['Missile paint'].packed_file.data)


def write_mesh(scene, out):
    graph = bpy.context.evaluated_depsgraph_get()
    for obj in scene.objects:
        if obj.hide_render or obj.type != 'MESH':
            continue
        ob = obj.evaluated_get(graph)
        mesh = ob.to_mesh()
        mesh.calc_loop_triangles()
        mat = ob.matrix_world
        norm = mat.to_3x3().inverted_safe().transposed()
        hinge = hinges.get(obj.get('hinge_name', obj.name))
        for tri in mesh.loop_triangles:
            material = mesh.materials[tri.material_index]
            for i, loop in zip(tri.vertices, tri.loops):
                v = mesh.vertices[i]
                x,y,z = mat @ v.co
                a,b,c = (norm @ mesh.corner_normals[loop].vector).normalized()
                data = (*material.diffuse_color[:3], material.metallic, material.get('glow', 0.))
                if material.get('arrow_pbr'):
                    # Preserve the 11-float vertex stride used by the wreck splitter.
                    u, v = mesh.uv_layers.active.data[loop].uv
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


def write_cage():
    obj = bpy.context.scene.objects['Physics']
    mesh = obj.data
    def values(domain, i, names):
        for key in names:
            a = mesh.attributes[key]
            assert a.domain == domain
            yield a.data[i].value
    with dest.with_suffix('.cage').open('w') as out:
        for v in mesh.vertices:
            x,y,z = obj.matrix_world @ v.co
            print('v', x,z,-y, *values('POINT', v.index, ['radius','mass','region']), file=out)
        for edge in mesh.edges:
            print('e', *edge.vertices, *values('EDGE', edge.index,
                  ['stiffness','yield_strain','tear_strain']), file=out)


if source.stem.endswith('_cage'):
    write_cage()
else:
    for scene, path in outputs:
        with bpy.context.temp_override(scene=scene, view_layer=scene.view_layers[0]):
            with path.open('wb') as out:
                write_mesh(scene, out)
        print(scene.name, path.name, path.stat().st_size // 132, 'triangles')
