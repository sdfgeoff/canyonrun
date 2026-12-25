"""Downsample the packed Arrow master maps with system Python and Pillow."""
from pathlib import Path
from PIL import Image
import sys

out = Path(__file__).resolve().parents[1] / "assets"
source = Path(sys.argv[1])
for channel in ["base", "normal", "orm"]:
    with Image.open(source / (channel + ".png")) as image:
        image.resize((2048, 1024), Image.Resampling.LANCZOS).save(out / f"arrow_{channel}.png")
