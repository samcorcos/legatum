"""Fixture lines for the native painter's golden tests: the mean colour of every 32x32 block of each dumped chunk.

python3 tools/render-golden/blocks.py OUT.txt
    crates/render/tests/fixtures/terrain-web-blocks.txt, from web-chunks.cjs dumps (web_<level>_<cx>_<cy>.rgba in
    each dump folder; edit the list below).
python3 tools/render-golden/blocks.py --overlays DIR NAME OUT.txt
    crates/render/tests/fixtures/overlay-web-blocks.txt, from web-overlays.cjs dumps (over_<level>_<cx>_<cy>.rgba in
    DIR, a transparent layer), each laid over flat grey (128) first.
python3 tools/render-golden/blocks.py --marks DIR FIXTURE
    crates/render/tests/fixtures/marks-web.txt, from web-marks.cjs dumps (marks_<n>.rgba in DIR, a transparent layer
    in device px): rewrites each case's `blocks` line with the bounding box of the drawn pixels, padded by 16 and
    snapped to 8, and the mean colour of every 8x8 block in it, laid over the map's background (BG). The same for
    crates/render/tests/fixtures/effects-web.txt, from web-marks.cjs --effects.
python3 tools/render-golden/blocks.py --crops RGBA WIDTH OUT.txt [AIR_RGBA]
    crates/render/tests/fixtures/pieces-web-blocks.txt, from a web-map.cjs dump (OUT.rgba of the p892 save, camera on
    col 20 row 23 at zoom 1.2, 1200x800, dpr 1): the mean colour of every 8x8 block of each crop in CROPS below (city
    banners and units, clear of the medallions, selection and strength cues the native map does not draw yet), then
    with AIR_RGBA (the same dump of p892-sea-rect-t141-air) each crop in AIR_CROPS (the air wing badges)."""
import os
import sys
B = 32
N = 512
GREY = 128


def blocks(d, flat):
    vals = []
    for by in range(N // B):
        for bx in range(N // B):
            s = [0.0, 0.0, 0.0]
            for y in range(by * B, by * B + B):
                r = (y * N + bx * B) * 4
                for x in range(B):
                    i = r + 4 * x
                    a = d[i + 3] if flat else 255
                    for c in range(3):
                        s[c] += (d[i + c] * a + GREY * (255 - a)) / 255 if flat else d[i + c]
            vals += [round(v / (B * B)) for v in s]
    return bytes(vals).hex()


if sys.argv[1] == '--overlays':
    src, name, dst = sys.argv[2:5]
    out = []
    for f in sorted(os.listdir(src)):
        if f.startswith('over_') and f.endswith('.rgba'):
            lv, cx, cy = f[5:-5].split('_')
            out.append(f"{name} {lv} {cx} {cy} {blocks(open(os.path.join(src, f), 'rb').read(), True)}")
    open(dst, 'w').write('\n'.join(out) + '\n')
    sys.exit(0)
BG = (0xd9, 0xcf, 0xb4)  # legatum_render::palette::BACKGROUND
if sys.argv[1] == '--marks':
    import json
    src, fixture = sys.argv[2:4]
    cases = [json.loads(line) for line in open(fixture) if line.startswith('{')]
    out = []
    for n, c in enumerate(cases):
        d = open(os.path.join(src, f"marks_{n}.rgba"), 'rb').read()
        w, h = round(c['w'] * c['dpr']), round(c['h'] * c['dpr'])
        xs = [i // 4 % w for i in range(3, len(d), 4) if d[i]]
        ys = [i // 4 // w for i in range(3, len(d), 4) if d[i]]
        x0, y0 = max(0, (min(xs) - 16) // 8 * 8), max(0, (min(ys) - 16) // 8 * 8)
        x1, y1 = min(w // 8 * 8, -(-(max(xs) + 17) // 8) * 8), min(h // 8 * 8, -(-(max(ys) + 17) // 8) * 8)
        vals = []
        for by in range(y0, y1, 8):
            for bx in range(x0, x1, 8):
                s = [0.0, 0.0, 0.0]
                for y in range(by, by + 8):
                    for x in range(bx, bx + 8):
                        i = 4 * (y * w + x)
                        a = d[i + 3]
                        for k in range(3):
                            s[k] += (d[i + k] * a + BG[k] * (255 - a)) / 255
                vals += [round(v / 64) for v in s]
        out.append(json.dumps(c, separators=(',', ':')))
        out.append(f"blocks {x0} {y0} {x1} {y1} {bytes(vals).hex()}")
    head = [line.rstrip('\n') for line in open(fixture) if line.startswith('#')]
    open(fixture, 'w').write('\n'.join(head + out) + '\n')
    sys.exit(0)
CROPS = [("thun", 528, 290, 672, 338), ("bern", 344, 508, 488, 556), ("zurich", 84, 452, 220, 500),
         ("sakai", 1000, 86, 1096, 102), ("swiss_unit", 528, 44, 584, 108), ("unit_column", 152, 100, 256, 244)]
AIR_CROPS = [("air_thun", 640, 264, 672, 304), ("air_bern", 456, 480, 504, 520)]
if sys.argv[1] == '--crops':
    plain, w, dst = open(sys.argv[2], 'rb').read(), int(sys.argv[3]), sys.argv[4]
    air = open(sys.argv[5], 'rb').read() if len(sys.argv) > 5 else None
    out = []
    for name, x0, y0, x1, y1 in CROPS + (AIR_CROPS if air else []):
        d = air if name.startswith('air_') else plain
        vals = []
        for by in range(y0, y1, 8):
            for bx in range(x0, x1, 8):
                s = [0, 0, 0]
                for y in range(by, by + 8):
                    for x in range(bx, bx + 8):
                        for c in range(3):
                            s[c] += d[4 * (y * w + x) + c]
                vals += [round(v / 64) for v in s]
        out.append(f"{name} {x0} {y0} {x1} {y1} {bytes(vals).hex()}")
    open(dst, 'w').write('\n'.join(out) + '\n')
    sys.exit(0)
out = []
for save, src, chunks in [("p892-sea-rect-t141", "full-p892", ["0_0_0", "4_4_1", "6_4_4", "6_6_2", "9_0_0"]), ("p893-zoom-scout-t34", "full-p893", ["5_4_0", "8_16_2"]), ("rivers-towns", "full-towns", ["2_1_1", "4_4_2", "5_6_2", "6_5_1", "6_7_4", "7_7_2", "7_13_5", "8_8_8", "8_14_13"])]:
    for ch in chunks:
        d = open(f"{src}/web_{ch}.rgba", "rb").read()
        lv, cx, cy = ch.split("_")
        out.append(f"{save} {lv} {cx} {cy} {blocks(d, False)}")
open(sys.argv[1], "w").write("\n".join(out) + "\n")
