"""Seed the experimental Redrock EXR once with --seed, or pack an edited EXR.
Run with Python, NumPy, OpenEXR and Pillow. Channels are data, never premultiply.
"""
from pathlib import Path
import sys
import numpy as np
import OpenEXR
from PIL import Image
from struct import unpack_from
from zlib import decompress

art = Path(__file__).resolve().parent
assets = art.parent / "assets"
path = art / "bend.exr"
half = 576
start = 384
stations = np.arange(start, start + 513, 2)
base = np.zeros((257, 1153, 3))
base[:, :, 0] = 2 * (np.arange(1153) - half)
base[:, :, 2] = -stations[:, None]


def seed():
    # The legacy exporter writes a single unfiltered IDAT.
    png = (assets / "redrock.png").read_bytes()
    i = png.index(b'IDAT')
    data = decompress(png[i + 4:i + 4 + unpack_from('>I', png, i - 4)[0]])
    old = np.frombuffer(data, 'u1').reshape(9217, -1)[:, 1:].copy().view('>u2')
    old = (old.reshape(9217,181,4)[:,:,:3].astype(float) - 32768) / [32,64,256]
    old[:,:,0] += (np.arange(181)-90)*10
    out = np.zeros((257,1153,4))
    for row,s in enumerate(stations):
        x = (s+1536)/1.5
        j = int(x)
        line = old[j] + (old[j+1]-old[j])*(x-j)
        for side in (-1,1):
            p = line[90::side]
            dst = out[row,half::side]
            # Preserve each original corner. Use the same cuts along the course.
            for a,b,c,d in [(0,1,0,12),(1,30,12,44),(30,66,44,116),(66,90,116,576)]:
                cuts = np.rint(np.linspace(c,d,b-a+1)).astype(int)
                for axis in range(3):
                    dst[c:d+1,axis] = np.interp(np.arange(c,d+1),cuts,p[a:b+1,axis])
            dst[:,2] -= s
            # IDs 0 red rock, 1 sand, 2 pale worn beds, 3 dark rubble.
            y = dst[:,1]
            bed = y + 0.045*s + 0.6*np.sin(s*0.065)
            dst[:,3] = np.where(np.arange(577)<44,np.where(y<0.95,1,3),
                                np.where((bed%17<2.2)|(y>75),2,0))
    out[:,:,:3] -= base
    OpenEXR.File({'type': OpenEXR.scanlineimage}, {'RGBA':out.astype('f2')}).write(str(path))


if '--seed' in sys.argv:
    seed()
field = OpenEXR.File(str(path)).channels()['RGBA'].pixels
assert field.shape == (257,1153,4) and np.isfinite(field).all()
assert np.isin(field[:,:,3],[0,1,2,3]).all()
assert field.dtype == np.float16, 'Save as half float'
p = field[:,:,:3] + base
for side in (-1, 1):
    section = p[:, half::side]
    assert (section[:, 12, 1] == 0).all(), 'Waterline moved'
    assert (side * np.diff(section[:, 12:45, 0]) > 0).all(), 'Folded bank'
    assert (np.diff(section[:, 44:117, 1]) > 0).all(), 'Wall doubles back'
    assert not field[:, half::side][:, 12:45, 2].any(), 'Bank shifted along course'
assert np.abs(field[:, :, 2]).max() < .75, 'Excess longitudinal offset'
field.astype('<f2').tofile(assets/'bend.rgba16f')
# Largest singular value of the surface derivative, including shear.
q = p[:,half-116:half+117]
u,v = np.diff(q,axis=1)[:-1]/2, np.diff(q,axis=0)[:,:-1]/2
a,b,c = (u*u).sum(2),(v*v).sum(2),(u*v).sum(2)
stretch = np.sqrt((a+b+np.hypot(a-b,2*c))/2)
print("stretch p50/p95/max",np.percentile(stretch,[50,95,100]))
if '--heat' in sys.argv:
    palette = np.array([[34,58,93],[46,161,155],[253,198,88],[235,76,65]])
    heat = palette[np.digitize(stretch,[1,1.5,2.5])]
    Image.fromarray(heat.astype('u1')[::-1]).resize((696,768),Image.Resampling.NEAREST).save('stretch.png')
# Low-frequency height for CPU mesh refinement. Keep the full scan for shading.
rock = Image.open(assets/'sandstone.png').getchannel('R').resize((128,128),Image.Resampling.BOX)
(assets/'bend-height.r8').write_bytes(rock.tobytes())
