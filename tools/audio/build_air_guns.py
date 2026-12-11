#!/usr/bin/env python3
"""Adds the aircraft machine guns heard when an air strike is intercepted (two takes).

GPL audio from open-source games is allowed for gaps no CC source a cloud session can reach would fill
(docs/design/sound-sources.md). Both files are GPL-2.0-or-later and stay so after editing.

  Warzone 2100 sound  GPL v2+  audio/sfx/weapons/mgheavy.ogg and asltmg.ogg in base.wz (Ubuntu package
                               warzone2100-data 4.4.2-1build3, debian/copyright: Files: *)

Run (python3 -I) after build_gpl.py, which rewrites every GPL entry of the manifest:
  python3 -I tools/audio/build_air_guns.py <dir with mgheavy.ogg and asltmg.ogg>
  node app/scripts/audio-credits.mjs
"""
import json, math, pathlib, sys
import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build_0ad as b  # shared decode, trim, loudness and encode helpers

WZ_WEAPONS = pathlib.Path(sys.argv[1])
AUDIO = pathlib.Path(__file__).resolve().parents[2] / 'app/public/audio'
TMP = pathlib.Path('/tmp/air-guns'); TMP.mkdir(exist_ok=True)
SR = b.SR
LIC = 'GPL-2.0-or-later'
GPL = 'GPL v2 or later (https://www.gnu.org/licenses/old-licenses/gpl-2.0.html)'
WZ_DEB = 'https://archive.ubuntu.com/ubuntu/pool/universe/w/warzone2100/warzone2100-data_4.4.2-1build3_all.deb'
FX_TARGET_LUFS = -24.0
# The burst is cut short (an aircraft's guns fire in bursts of about a second) and faded out.
CAP_S = 1.1
TAKES = [('mgheavy', 'Heavy machine gun (mgheavy.ogg)'), ('asltmg', 'Assault gun (asltmg.ogg)')]


def take(n, name, title):
    x = b.decode(str(WZ_WEAPONS / f'{name}.ogg'), 1)
    x, _, _ = b.trim(x, -55, 0.005)
    if len(x) > int(CAP_S * SR): x = b.fade_out(x[:int(CAP_S * SR)], 0.25)
    x = b.fade_out(b.fade_in(x, 0.003), 0.01)
    slug = f'air-guns-{n}'
    wav = str(TMP / f'{slug}.wav'); out = AUDIO / 'fx' / f'{slug}.m4a'
    b.write_wav(x, wav)
    loops = int(np.ceil(5.0 / (len(x) / SR)))
    i0, pk0 = b.measure(wav, loops)
    gain = min(-20 - i0, -4.0 - pk0)
    b.write_wav(x * 10 ** (gain / 20), wav); b.encode(wav, str(out), 64, 1)
    lufs, pk = b.measure(str(out), loops)
    play = math.floor(min(1.6, max(0.3, 10 ** ((FX_TARGET_LUFS - lufs) / 20)), 10 ** ((-1.0 - pk) / 20)) * 100) / 100
    print(f'fx/{slug}.m4a', round(len(x) / SR, 2), lufs, pk, play, flush=True)
    return {'file': f'fx/{slug}.m4a', 'events': [f'fx:airGuns:{n}'], 'title': title, 'author': 'the Warzone 2100 Project',
            'source': f'{WZ_DEB} (usr/share/games/warzone2100/base.wz: audio/sfx/weapons/{name}.ogg)',
            'attribution': f'"{title}" by the Warzone 2100 Project (https://wz2100.net/), {GPL}, edited for Legatum',
            'rationale': "An aircraft's machine guns, when a Fighter or an Air Defence meets an air strike.",
            'license': LIC,
            'modified': f'silence trimmed, cut to at most {CAP_S} s with a 0.25 s fade-out, 3 ms fade-in and 10 ms fade-out; static gain {gain:+.1f} dB (now {lufs} LUFS, {pk} dBTP); mixed to mono, resampled to 44.1 kHz, encoded as AAC-LC 64 kb/s .m4a; metadata stripped',
            'gain': play}


manifest = json.loads((AUDIO / 'manifest.json').read_text())
manifest = [e for e in manifest if not any(ev.startswith('fx:airGuns:') for ev in e['events'])]
for n, (name, title) in enumerate(TAKES, 1): manifest.append(take(n, name, title))
(AUDIO / 'manifest.json').write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + '\n')
print(len(manifest), 'manifest entries')
