"""blender -b art/arrow.blend --python-exit-code 1 -P art/arrow_lods.py"""
import bpy, pathlib, struct
root=pathlib.Path(bpy.data.filepath).parent.parent
dg=bpy.context.evaluated_depsgraph_get()
def ratio(name,n,far):
    key=name.split()[0]
    if name.startswith("Captive head"): return 0 if far else .06
    if name.startswith("Inner glow"): return .24 if far else .55
    if name.startswith("Flush cuff pins"): return 0 if far else .083
    if key in 'Retaining Captive Flush Countersink Mask Surround Sill Bearing Runner Shield Headrest Mounting'.split(): return 0
    if name.startswith('Elevon ') and 'fork' not in name:return .46 if far else 1
    if key=='Chassis':return .030 if far else .240
    if key=='Pressed':return .0045 if far else .043
    if key in ('Formed','Hinged','Reinforced','Dry','Glazing'):return .021 if far else .145
    if 'cover' in name or 'lid' in name or key in ('Leading','Blast','Fin','Rudder','Tip','Main','Gear','Nose','RF'):
        return min(1,max(12/n,.018)) if far else min(1,max(42/n,.113))
    if key in ('Liner','Slip','Thermal','Annular','Cooling','Root','Cuff','Rebate','Seal','Intake','Inlet','Folded','Louvre'):
        return min(1,max(10/n,.038)) if far and n>=200 else (0 if far else .145)
    if far and key not in ('Helmet','Visor','Ejection','Outboard','Pressure','Power','Rail','Edge','Vent'):return 0
    return min(1,max(12/n,.028)) if far else min(1,max(18/n,.22))
# Keep the exposed band of each cover seal. Collapsing all four rim loops
# together left gaps through to the dark bay underneath the panel.
from mathutils import Vector
def seal_surface(mesh, axis):
    n = len(mesh.vertices) // 4
    assert len(mesh.polygons) == 3*n
    coords = []
    for j in range(n):
        outside, inside = (mesh.vertices[j+i*n].co for i in (1,2))
        # Extend slightly beneath both lips to tolerate the simplified cutout.
        edge = (outside-inside).normalized()
        for p in (outside + edge*.0014, inside - edge*.001):
            coords.append(p + axis*.00165)
    faces = []
    for i in range(0,2*n,2):
        k = (i+2)%(2*n)
        face = (i,k,k+1,i+1)
        if (coords[k]-coords[i]).cross(coords[i+1]-coords[i]).dot(axis)<0:
            face = face[::-1]
        faces.append(face)
    band = bpy.data.meshes.new("Seal face")
    band.from_pydata(coords,[],faces)
    band.materials.append(mesh.materials[0])
    layer = band.uv_layers.new()
    for loop in layer.data:
        loop.uv = (4064/4096, .5)
    return band

bands={}
original=[]
for obj in bpy.context.scene.objects:
    if obj.hide_render or obj.type!='MESH': continue
    ob=obj.evaluated_get(dg)
    m=bpy.data.meshes.new_from_object(ob)
    if obj.name.startswith(("Seal ","Rebate ")) and not obj.name.startswith("Seal strip"):
        cover = bpy.data.objects.get(obj.name.split(" ",1)[1]+" • cover")
        if cover and "removal_axis" in cover:
            if obj.name.startswith("Rebate "):
                bands[obj.name] = None
            else:
                axis = ob.matrix_world.to_3x3().inverted() @ Vector(cover["removal_axis"])
                bands[obj.name] = seal_surface(m, axis)
    original.append((obj.name,m,ob.matrix_world.copy(),obj.get('control')))
for far in (False,True):
    parts=[]
    for name,m,mat,control in original:
        r=ratio(name,len(m.loop_triangles),far)
        if not far and name in bands:
            m = bands[name]
            if m is None:
                continue
            r = 1
        if not r:continue
        o=bpy.data.objects.new('LOD '+name,m)
        bpy.context.scene.collection.objects.link(o)
        if r<1 and len(m.polygons)>3:
            mod=o.modifiers.new('Simplify','DECIMATE')
            mod.ratio=r
            mod.use_collapse_triangulate=True
        parts.append((o,m,mat,control))
    bpy.context.view_layer.update()
    out=bytearray()
    for o,src,mat,control in parts:
        ob=o.evaluated_get(dg)
        mesh=ob.data
        norm=mat.to_3x3().inverted_safe().transposed()
        uv=mesh.uv_layers.active.data
        pivot=mat.translation
        for tri in mesh.loop_triangles:
            if tri.area<1e-10: continue
            material=mesh.materials[tri.material_index]
            for i,loop in zip(tri.vertices,tri.loops):
                x,y,z=mat@mesh.vertices[i].co
                a,b,c=(norm@mesh.corner_normals[loop].vector).normalized()
                u,v=uv[loop].uv
                data=(u,1-v,material.get('radiance',0.),material['arrow_pbr'],0.)
                if control:data=(u,1-v,pivot.z,4.15+control*.05,pivot.y)
                out.extend(struct.pack('<11f',x,z,-y,a,c,-b,*data))
    print('RESULT',far,len(out)//132,len(parts),flush=True)
    (root/'assets'/('arrow_far.mesh' if far else 'arrow.mesh')).write_bytes(out)
    for o,*_ in parts:bpy.data.objects.remove(o,do_unlink=True)

import tempfile, subprocess
with tempfile.TemporaryDirectory(dir=root) as tmp:
    for channel in ("base","normal","orm"):
        packed=bpy.data.images["Arrow "+channel].packed_file
        (pathlib.Path(tmp)/(channel+".png")).write_bytes(packed.data)
    subprocess.run(["python3",str(root/"art"/"arrow_maps.py"),tmp],check=True)
