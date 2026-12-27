"""Write the WebP copies the map loads under app/public/terrain/, from the painted PNG masters in assets/terrain-sources/.

The PNGs stay editable masters outside app/public/ so web and installed app builds ship only the
WebP copies (about a twelfth of the bytes, no visible difference on the map). Re-run after
repainting any source listed here.

    python3 tools/art/web_copies.py
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
MASTER = ROOT / 'assets/terrain-sources'
TERRAIN = ROOT / 'app/public/terrain'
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
        src = MASTER / rel
        out = (TERRAIN / rel).with_suffix('.webp')
        out.parent.mkdir(parents=True, exist_ok=True)
        img = Image.open(src)
        img = img.convert('RGBA' if 'A' in img.getbands() else 'RGB')
        img.save(out, 'WEBP', quality=88, method=6)
        print(f'{rel}: {src.stat().st_size // 1024} KB -> {out.stat().st_size // 1024} KB')


if __name__ == '__main__':
    main()
