"""Write the WebP copies the map loads, beside the painted PNG sources.

The PNGs stay the editable masters; the game downloads the WebP copies
(about a twelfth of the bytes, no visible difference on the map). Re-run
after repainting any source listed here.

    python3 tools/art/web_copies.py
"""
from pathlib import Path

from PIL import Image

TERRAIN = Path(__file__).resolve().parents[2] / 'app/public/terrain'
SOURCES = [
    'ground/plains/texture-1024.png',
    'ground/desert/texture-variety-1024.png',
    'ground/grassland/texture-variety-1024.png',
    'ground/improvements/farm-512.png',
    'ground/improvements/irrigated-farm-512.png',
    'ground/improvements/pasture-512.png',
    'library/rock/rock-512.png',
]


def main() -> None:
    for rel in SOURCES:
        src = TERRAIN / rel
        out = src.with_suffix('.webp')
        img = Image.open(src)
        img = img.convert('RGBA' if 'A' in img.getbands() else 'RGB')
        img.save(out, 'WEBP', quality=88, method=6)
        print(f'{rel}: {src.stat().st_size // 1024} KB -> {out.stat().st_size // 1024} KB')


if __name__ == '__main__':
    main()
