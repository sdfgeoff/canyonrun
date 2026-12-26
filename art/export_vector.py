"""blender -b art/redrock.blend --python-exit-code 1 -P art/export_vector.py
Two 193 x 17 UV grids, each column stored bottom to top. RGB encodes
signed XYZ displacement at 1/256 metre, alpha is the Sandstone group.
"""
import bpy
import struct
import zlib
from pathlib import Path

out = Path(bpy.data.filepath).parent.parent / "assets"
def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

rows = bytearray()
for side, name in [(-1, "Left"), (1, "Right")]:
    obj = bpy.data.objects[name]
    mesh = obj.data
    grid = {}
    for loop in mesh.loops:
        u, v = mesh.uv_layers.active.data[loop.index].uv
        key = round(u * 192), round(v * 16)
        assert grid.setdefault(key, loop.vertex_index) == loop.vertex_index
    assert len(grid) == len(mesh.vertices) == 193 * 17
    mask = obj.vertex_groups["Sandstone"]
    for i in range(193):
        rows.append(0)
        for j in range(17):
            n = grid[i, j]
            x, s, y = obj.matrix_world @ mesh.vertices[n].co
            ds = s - (480 + 1.5 * i)
            assert abs(ds) < .75 and (i not in (0, 192) or ds == 0)
            delta = (x - (60 + side * 64), y - j * 4, -ds)
            rows.extend(struct.pack(">4H", *(32768 + round(d * 256) for d in delta),
                                    round(mask.weight(n) * 65535)))
header = struct.pack(">IIBBBBB", 17, 386, 16, 6, 0, 0, 0)
arch = bpy.data.objects["Arch"].matrix_world.translation.y / 12
assert arch.is_integer() and 40 <= arch < 64
(out / "redrock.png").write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
    + chunk(b"tEXt", b"Arch\0" + str(int(arch)).encode())
    + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))
