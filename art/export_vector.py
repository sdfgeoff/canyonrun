"""blender -b art/redrock.blend --python-exit-code 1 -P art/export_vector.py"""
import bpy
import numpy as np
import struct
import zlib
from pathlib import Path

WIDTH, HEIGHT = 181, 9217
out = Path(bpy.data.filepath).parent.parent / "assets"


def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


obj = bpy.data.objects["Redrock"]
mesh = obj.data
# UVs address the image even if Blender has renumbered the vertices.
count = WIDTH * HEIGHT
assert len(mesh.vertices) == count
uv = np.empty((len(mesh.loops), 2), dtype=np.float32)
mesh.uv_layers.active.data.foreach_get("uv", uv.ravel())
u, v = np.rint(uv * [WIDTH - 1, HEIGHT - 1]).astype(np.int32).T
assert u.min() == v.min() == 0 and u.max() < WIDTH and v.max() < HEIGHT
address = v * WIDTH + u
indices = np.empty(len(mesh.loops), dtype=np.int32)
mesh.loops.foreach_get("vertex_index", indices)
grid = np.full(count, -1, dtype=np.int32)
grid[address] = indices
assert np.array_equal(grid[address], indices) and len(np.unique(grid)) == count and grid.min() >= 0

points = np.empty((count, 3), dtype=np.float32)
mesh.vertices.foreach_get("co", points.ravel())
matrix = np.array(obj.matrix_world)
points = points[grid] @ matrix[:3, :3].T + matrix[:3, 3]
x, s, y = points.reshape(HEIGHT, WIDTH, 3).transpose(2, 0, 1)
ds = s - (-1536 + 1.5 * np.arange(HEIGHT)[:, None])
assert np.max(np.abs(ds)) < .75
assert not ds[:, 60:121].any() and not y[:, [89, 91]].any()
# Check the quantized surface too. The wall query needs ordered heights,
# and the shore and plateau must progress outward from the river.
for side in (-1, 1):
    outward = np.rint(x[:, 90::side] * (side * 32))
    height = np.rint(y[:, 90::side] * 64)
    assert (np.diff(outward[:, 1:31]) > 0).all(), "Fold in river bank"
    assert (np.diff(height[:, 30:67]) > 0).all(), "Wall doubles back in height"
    assert (np.diff(outward[:, 66:]) > 0).all(), "Fold behind the rim"
mask = obj.vertex_groups["Sandstone"]
weights = np.fromiter((mask.weight(i) for i in range(count)), float)[grid]
data = np.empty((HEIGHT, WIDTH, 4), dtype=">u2")
for channel, delta in enumerate(((x - 10 * (np.arange(WIDTH) - 90)) * 32, y * 64, -ds * 256)):
    encoded = 32768 + np.rint(delta)
    assert encoded.min() >= 0 and encoded.max() < 65536
    data[:, :, channel] = encoded
data[:, :, 3] = np.rint(weights.reshape(HEIGHT, WIDTH) * 65535)
rows = b"".join(b"\0" + row.tobytes() for row in data)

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
