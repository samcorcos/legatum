"""Fixture lines for the native painter's golden tests: the mean colour of every 32x32 block of each dumped chunk.

python3 tools/render-golden/blocks.py OUT.txt
    crates/render/tests/fixtures/terrain-web-blocks.txt, from web-chunks.cjs dumps (web_<level>_<cx>_<cy>.rgba in
    each dump folder; edit the list below).
python3 tools/render-golden/blocks.py --overlays DIR NAME OUT.txt
    crates/render/tests/fixtures/overlay-web-blocks.txt, from web-overlays.cjs dumps (over_<level>_<cx>_<cy>.rgba in
    DIR, a transparent layer), each laid over flat grey (128) first."""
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
out = []
for save, src, chunks in [("p892-sea-rect-t141", "full-p892", ["0_0_0", "4_4_1", "6_4_4", "6_6_2", "9_0_0"]), ("p893-zoom-scout-t34", "full-p893", ["5_4_0", "8_16_2"]), ("rivers-towns", "full-towns", ["2_1_1", "4_4_2", "5_6_2", "6_5_1", "6_7_4", "7_7_2", "7_13_5", "8_8_8", "8_14_13"])]:
    for ch in chunks:
        d = open(f"{src}/web_{ch}.rgba", "rb").read()
        lv, cx, cy = ch.split("_")
        out.append(f"{save} {lv} {cx} {cy} {blocks(d, False)}")
open(sys.argv[1], "w").write("\n".join(out) + "\n")
