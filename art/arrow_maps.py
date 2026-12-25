"""Run from arrow_lods.py with system Python, Pillow, numpy and DejaVu Sans."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import numpy as np
import sys

out = Path(__file__).resolve().parents[1] / "assets"
source = Path(sys.argv[1])
base = Image.open(source / "base.png").convert("RGB")
inks = [Image.new("L", (1024, 1024)) for _ in range(2)]
# One decal footprint for the two mirrored upper-wing islands.
for x, y, text, size in [(419,1635,"RAIL",9), (533,1724,"ACT",11),
                          (403,1651,"07",58), (410,1708,"ARROW",13),
                          (377,1831,"NO STEP",11), (557,1656,"NO STEP",10)]:
    font = ImageFont.truetype("DejaVuSans-Bold.ttf", size)
    left, top, right, bottom = ImageDraw.Draw(base).textbbox((x,y), text, font=font)
    for offset in [0,3072]:
        # Continue the underlying diagonal stripe through the stencil.
        for row in range(top,bottom):
            shift = round((row-top+1)*96/372) if x==557 else 0
            start = left+offset-shift
            base.paste(base.crop((start,top-1,start+right-left,top)), (left+offset,row))
    font = ImageFont.truetype("DejaVuSans-Bold.ttf", size*4)
    ImageDraw.Draw(inks[0]).text(((x-368)*4,(y-1616)*4),text,font=font,fill=255)
    box = ((left-368)*4, (top-1616)*4-3, (right-368)*4, (bottom-1616)*4+3)
    inks[1].paste(inks[0].crop(box).transpose(Image.Transpose.FLIP_LEFT_RIGHT), box)

# B/A encode tangent slopes of a 16-repeat strip with recessed flush heads.
y, x = np.indices((1024,1024), dtype=float)
x = x % 64 - 31.5
y -= 511.5
r = np.hypot(x, abs(y)-16)
height = -1.35*np.exp(-(y/1.55)**2)-.65*np.exp(-((r-3.4)/.9)**2)
dy, dx = np.gradient(height)
slopes = [Image.fromarray(np.clip(128-127*v,0,255).astype('uint8')) for v in (dx,dy)]
Image.merge("RGBA", (*inks,*slopes)).save(out/"arrow_detail.png")
for channel in ["base","normal","orm"]:
    image = base if channel=="base" else Image.open(source/(channel+".png"))
    # Dedicated satin grey elastomer in the unused margin beyond the wing.
    swatch = dict(base=(104,110,115), orm=(231,172,1), normal=(128,128,255))
    image.paste(swatch[channel], (4032,976,4096,1072))
    image.resize((2048,1024),Image.Resampling.LANCZOS).save(out/f"arrow_{channel}.png")
