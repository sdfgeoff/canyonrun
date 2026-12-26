"""blender -b art/redrock.blend --python-exit-code 1 -P art/export_vector.py"""
import bpy
import struct
import zlib
from pathlib import Path

WIDTH, HEIGHT = 61, 9217
out = Path(bpy.data.filepath).parent.parent / "assets"


def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


obj = bpy.data.objects["Redrock"]
mesh = obj.data
grid = {}
for loop in mesh.loops:
    u, v = mesh.uv_layers.active.data[loop.index].uv
    key = round(u * (WIDTH - 1)), round(v * (HEIGHT - 1))
    assert grid.setdefault(key, loop.vertex_index) == loop.vertex_index
assert len(grid) == len(mesh.vertices) == WIDTH * HEIGHT
mask = obj.vertex_groups["Sandstone"]
rows = bytearray()
for i in range(HEIGHT):
    rows.append(0)
    for j in range(WIDTH):
        n = grid[j, i]
        x, s, y = obj.matrix_world @ mesh.vertices[n].co
        ds = s - (-1536 + 1.5 * i)
        assert abs(ds) < .75
        # The waterline and toe of the cliff share regular station samples.
        if abs(j - 30) <= 10:
            assert ds == 0
        if abs(j - 30) == 1:
            assert y == 0
        # Signed game-space offsets from a flat, evenly spaced lattice.
        delta = ((x - 30 * (j - 30)) * 32, y * 64, -ds * 256)
        rows.extend(struct.pack(">4H", *(32768 + round(d) for d in delta),
                                round(mask.weight(n) * 65535)))

header = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 16, 6, 0, 0, 0)
arches = []
for marker in bpy.context.scene.objects:
    if marker.name.split(".")[0] == "Arch":
        station = marker.matrix_world.translation.y / 12
        assert station.is_integer() and 0 <= station < 900
        arches.append(int(station))
markers = ",".join(map(str, sorted(arches))).encode()
(out / "redrock.png").write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
    + chunk(b"tEXt", b"Arches\0" + markers)
    + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))
