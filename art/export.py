"""Serialize evaluated Blender scenes to glTF 2.0 with optional indexed physics lines."""
import json
import pathlib
import struct

import bpy

source = pathlib.Path(bpy.data.filepath)
dest = source.parent.parent / 'assets' / 'models' / source.with_suffix('.glb').name
fighter = any(scene.get('game_lod') == 0 for scene in bpy.data.scenes)
missile = source.stem == 'missile'
sockets = ['Gun exit', 'Inner R', 'Inner L', 'Outer R', 'Outer L', 'Exhaust R', 'Tip R']


def xyz(p):
    return (p.x, p.z, -p.y)


def wing_texture(channel, data, detail):
    """Composite the mirrored stencils and rivets into ordinary PBR maps."""
    from io import BytesIO
    from PIL import Image
    import numpy as np

    image = Image.open(BytesIO(data)).convert('RGB')
    strip = Image.open(BytesIO(detail)).convert('RGBA')
    assert image.size == (2048, 1024)
    if channel == 'base':
        for x, ink in [(0, 'R'), (3072, 'G')]:
            mask = strip.getchannel(ink).resize((128, 128), Image.Resampling.LANCZOS)
            image.paste((54, 63, 71), ((368+x)//2, 808, (624+x)//2, 936), mask)
    else:
        tile = np.asarray(strip.resize((152, 152), Image.Resampling.LANCZOS))
        normals = np.array(image)
        for start in (0, 960, 3072):
            y, x = np.mgrid[599:765, (start+346)//2:(start+652)//2]
            dx, dy = x-(start+354)//2, y-761
            vertical = abs(dx+.5) < abs(dy+.5)
            along = np.where(vertical, dy, dx)
            across = np.where(vertical, dx, dy)
            valid = (abs(across+.5)<4) & np.where(vertical, (along>=-162)&(along<0),
                                                   (along>=0)&(along<149))
            slope = tile[76+across[valid], along[valid]%152, 2:].astype(float)-128
            slope[vertical[valid]] = slope[vertical[valid], ::-1]
            at = y[valid], x[valid]
            normals[at[0], at[1], :2] = np.clip(normals[at][:,:2]+slope, 0, 255)
        image = Image.fromarray(normals)
    out = BytesIO()
    image.save(out, format='PNG')
    return out.getvalue()


class Asset:
    """One indexed mesh per rigid transform. Never edit the source objects."""
    def __init__(self):
        self.doc = dict(asset=dict(version='2.0', generator='CanyonRun Blender'),
                        scene=0, scenes=[], nodes=[], materials=[], meshes=[],
                        bufferViews=[], accessors=[])
        self.binary = bytearray()
        self.textures = {}
        self.materials = {}

    def add(self, key, record):
        items = self.doc.setdefault(key, [])
        items.append(record)
        return len(items) - 1

    def view(self, data, **fields):
        offset = len(self.binary)
        self.binary.extend(data)
        self.binary.extend(bytes(-len(data) % 4))
        return self.add('bufferViews', dict(buffer=0, byteOffset=offset,
                        byteLength=len(data), **fields))

    def texture(self, channel, image_name):
        image = bpy.data.images[image_name]
        data = image.packed_file.data
        assert data.startswith(b'\x89PNG'), image_name
        if fighter and 'Arrow detail' in bpy.data.images and channel in ('base','normal'):
            data = wing_texture(channel, data, bpy.data.images['Arrow detail'].packed_file.data)
        index = self.add('images', dict(name=channel, bufferView=self.view(data),
                                       mimeType='image/png'))
        self.textures[channel] = dict(index=self.add('textures', dict(source=index)))

    def material(self, m):
        if m in self.materials:
            return self.materials[m]
        # The masters use material display colours, including non-node HUD art.
        pbr = dict(baseColorFactor=list(m.diffuse_color[:3]) + [1.],
                   metallicFactor=m.metallic, roughnessFactor=m.roughness)
        extra = {k: m[k] for k in ('glow', 'radiance', 'flare', 'glow_radius', 'surface', 'collision') if k in m}
        record = dict(name=m.name, pbrMetallicRoughness=pbr, doubleSided=True)
        if m.get('scenery_pbr'):
            def packed(channel):
                image = m.node_tree.nodes[channel].image
                if image.name not in self.textures:
                    self.texture(image.name, image.name)
                return self.textures[image.name]

            pbr.update(baseColorTexture=packed('base'), metallicRoughnessTexture=packed('orm'),
                       baseColorFactor=[1.]*4, metallicFactor=1., roughnessFactor=1.)
            record.update(normalTexture=packed('normal'), occlusionTexture=packed('orm'))
        elif m.get('arrow_pbr'):
            pbr.update(baseColorTexture=self.textures['base'],
                       metallicRoughnessTexture=self.textures['orm'],
                       baseColorFactor=[1., 1., 1., 1.], metallicFactor=1., roughnessFactor=1.)
            record.update(normalTexture=self.textures['normal'],
                          occlusionTexture=self.textures['orm'])
            if m['arrow_pbr'] == 5:
                record['alphaMode'] = 'BLEND'
                pbr['baseColorFactor'][3] = .4
        elif missile and not extra.get('flare'):
            pbr.update(baseColorTexture=self.textures['base'], baseColorFactor=[1.]*4)
        if extra:
            record['extras'] = extra
        self.materials[m] = self.add('materials', record)
        return self.materials[m]

    def primitive(self, material, vertices, indices):
        width = len(next(iter(vertices)))
        fmt = struct.Struct('<%df' % width)
        stride = fmt.size
        pack = fmt.pack
        data = b''.join(pack(*v) for v in vertices)
        view = self.view(data, byteStride=stride, target=34962)
        coords = list(zip(*fmt.iter_unpack(data)))[:3]

        def attr(offset, kind, **fields):
            return self.add('accessors', dict(bufferView=view, byteOffset=offset,
                            componentType=5126, type=kind, count=len(vertices), **fields))

        attrs = dict(POSITION=attr(0, 'VEC3', min=list(map(min, coords)), max=list(map(max, coords))),
                     NORMAL=attr(12, 'VEC3'))
        if width >= 8:
            attrs['TEXCOORD_0'] = attr(24, 'VEC2')
        if width == 11:
            attrs['COLOR_0'] = attr(32, 'VEC3')
        if width == 12:
            attrs['TANGENT'] = attr(32, 'VEC4')
        short = len(vertices) <= 65535
        data = struct.pack('<%d%s' % (len(indices), 'H' if short else 'I'), *indices)
        index = self.add('accessors', dict(bufferView=self.view(data, target=34963),
                        componentType=5123 if short else 5125, type='SCALAR', count=len(indices)))
        return dict(attributes=attrs, indices=index, material=material)

    def scene(self, scene, shared):
        graph = bpy.context.evaluated_depsgraph_get()
        groups = {}
        nodes = list(shared)
        for obj in scene.objects:
            if obj.hide_render or obj.type != 'MESH':
                continue
            control = obj.get('control')
            role = obj.get('hinge_name')
            if control:
                role = 'Elevon L' if control < 0 else 'Elevon R'
            name = role or source.stem.title()
            node, batches = groups.setdefault(name, (dict(name=name), {}))
            ob = obj.evaluated_get(graph)
            mesh = ob.to_mesh()
            mat = ob.matrix_world
            norm = mat.to_3x3().inverted_safe().transposed()
            offset = mat.translation if role else None
            if role:
                node['translation'] = xyz(offset)
                axis = 2 if role.startswith('Rudder') and source.stem == 'comet' else 0
                direction = mat.to_3x3().col[axis].normalized()
                if (direction.z if role.startswith('Rudder') else direction.x) < 0:
                    direction.negate()
                node['extras'] = dict(control=role, axis=xyz(direction))
            materials = [self.material(m) for m in mesh.materials]
            if fighter and mesh.uv_layers.active:
                mesh.calc_tangents(uvmap=mesh.uv_layers.active.name)
            mesh.calc_loop_triangles()
            for tri in mesh.loop_triangles:
                material = materials[tri.material_index]
                vertices, indices = batches.setdefault(material, ({}, []))
                textured = missile or mesh.materials[tri.material_index].get('arrow_pbr')
                for i, loop in zip(tri.vertices, tri.loops):
                    p = mat @ mesh.vertices[i].co
                    if offset is not None:
                        p -= offset
                    vertex = xyz(p) + xyz((norm @ mesh.corner_normals[loop].vector).normalized())
                    if 'surface' in mesh.materials[tri.material_index] or mesh.materials[tri.material_index].get('scenery_pbr'):
                        u, v = mesh.uv_layers.active.data[loop].uv
                        vertex += (u, 1-v) + tuple(mesh.color_attributes['Albedo'].data[i].color[:3])
                    elif textured:
                        u, v = mesh.uv_layers.active.data[loop].uv
                        vertex += (u, 1-v)
                        if fighter:
                            tangent = mat.to_3x3() @ mesh.loops[loop].tangent
                            normal = (norm @ mesh.corner_normals[loop].vector).normalized()
                            tangent -= normal * normal.dot(tangent)
                            if tangent.length < 1e-6:
                                tangent = normal.orthogonal()
                            # Changing UV origin reverses the bitangent.
                            sign = mesh.loops[loop].bitangent_sign or 1.
                            vertex += xyz(tangent.normalized()) + (sign if mat.is_negative else -sign,)
                    indices.append(vertices.setdefault(vertex, len(vertices)))
            ob.to_mesh_clear()
        for name, (node, batches) in groups.items():
            primitives = [self.primitive(m, *batch) for m, batch in batches.items()]
            node['mesh'] = self.add('meshes', dict(name=name, primitives=primitives))
            nodes.append(self.add('nodes', node))
        self.add('scenes', dict(name=scene.name, nodes=nodes))

    def physics(self):
        # One shared, unmodified edge mesh for both visual scenes.
        path = source.with_name(source.stem + '_cage.blend')
        with bpy.data.libraries.load(str(path), link=True) as (_, linked):
            linked.objects = ['Physics']
        obj, = linked.objects
        mesh = obj.data
        assert not mesh.polygons and mesh.edges
        points = [xyz(obj.matrix_world @ v.co) for v in mesh.vertices]
        coordinates = list(zip(*points))
        data = b''.join(struct.pack('<3f', *p) for p in points)
        position = self.add('accessors', dict(bufferView=self.view(data, target=34962),
                            componentType=5126, type='VEC3', count=len(points),
                            min=list(map(min, coordinates)), max=list(map(max, coordinates))))
        lines = b''.join(struct.pack('<2I', *edge.vertices) for edge in mesh.edges)
        indices = self.add('accessors', dict(bufferView=self.view(lines, target=34963),
                           componentType=5125, type='SCALAR', count=len(mesh.edges)*2))
        primitive = dict(mode=1, attributes=dict(POSITION=position), indices=indices)
        index = self.add('meshes', dict(name='Physics', primitives=[primitive]))
        return self.add('nodes', dict(name='Physics', mesh=index))

    def write(self):
        shared = []
        scenes = [bpy.context.scene]
        if fighter:
            shared.append(self.physics())
            scenes = []
            for level in (0, 1):
                scene, = [s for s in bpy.data.scenes if s.get('game_lod') == level]
                scenes.append(scene)
            with bpy.context.temp_override(scene=scenes[0], view_layer=scenes[0].view_layers[0]):
                graph = bpy.context.evaluated_depsgraph_get()
                for name in sockets:
                    pos = scenes[0].objects[name].evaluated_get(graph).matrix_world.translation
                    shared.append(self.add('nodes', dict(name=name, translation=xyz(pos))))
            for channel in ('base', 'orm', 'normal'):
                self.texture(channel, source.stem.title() + ' game ' + channel)
        elif missile:
            self.texture('base', 'Missile paint')
        for scene in scenes:
            with bpy.context.temp_override(scene=scene, view_layer=scene.view_layers[0]):
                self.scene(scene, shared)
        self.doc['buffers'] = [dict(byteLength=len(self.binary))]
        header = json.dumps(self.doc, separators=(',', ':'), allow_nan=False).encode()
        header += b' ' * (-len(header) % 4)
        with dest.open('wb') as out:
            out.write(struct.pack('<4sIII4s', b'glTF', 2, 28+len(header)+len(self.binary),
                                  len(header), b'JSON'))
            out.write(header)
            out.write(struct.pack('<I4s', len(self.binary), b'BIN\0'))
            out.write(self.binary)
        print(dest.name, len(self.doc['meshes']), 'meshes', len(self.doc['nodes']), 'nodes')


if source.stem.endswith('_cage'):
    raise ValueError('Export the corresponding fighter .blend to include this cage')
Asset().write()
