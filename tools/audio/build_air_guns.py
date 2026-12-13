#!/usr/bin/env python3
"""Adds the aircraft machine guns heard when an air strike is intercepted (two takes).

Each take is a burst built from one recorded gunshot, the same CC BY 4.0 recording behind fx/gunshot.m4a:

  "uzzi_full_single" by Deganoth (freesound.org/people/Deganoth/sounds/348685), CC BY 4.0, from the copy in
  Unciv (raw.githubusercontent.com/yairm210/Unciv/master/android/assets/sounds/shot.mp3,
  sha256 f650a5d309850b285dde6018ce65810650edabdc35c59a5c74a5915ef46e02e6)

The shot is repeated at an aircraft gun's rate of fire with fixed small changes of pitch and level per round,
so both takes are deterministic. No GPL audio is used.

Run (python3 -I) after build_audio.py, import_0ad.py, build_later.py, build_aztec.py and build_pd_audio.py:
  python3 -I tools/audio/build_air_guns.py <path to shot.mp3>
  node app/scripts/audio-credits.mjs
"""
import hashlib, json, math, pathlib, sys
import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build_0ad as b  # shared decode, trim, loudness and encode helpers

SHOT = pathlib.Path(sys.argv[1])
SHA = 'f650a5d309850b285dde6018ce65810650edabdc35c59a5c74a5915ef46e02e6'
AUDIO = pathlib.Path(__file__).resolve().parents[2] / 'app/public/audio'
TMP = pathlib.Path('/tmp/air-guns'); TMP.mkdir(exist_ok=True)
SR = b.SR
SRC = ('https://raw.githubusercontent.com/yairm210/Unciv/master/android/assets/sounds/shot.mp3 '
       '(a copy of https://freesound.org/people/Deganoth/sounds/348685/)')
FX_TARGET_LUFS = -24.0
# (rounds, interval in seconds, seed): about 800 and 1,000 rounds a minute, the rates of mid-century aircraft guns.
TAKES = [(8, 0.075, 1), (10, 0.060, 2)]


def burst(full, rounds, step, seed):
    rng = np.random.default_rng(seed)
    # Every round but the last is cut short so each crack stays distinct; the last keeps its full tail at half level.
    k = int(0.07 * SR); short = full[:k] * np.exp(-np.arange(k) / (0.02 * SR))
    tail = int(0.35 * SR)
    out = np.zeros(int(rounds * step * SR) + len(full) + tail)
    for i in range(rounds):
        shot = full if i == rounds - 1 else short
        rate = 1 + rng.uniform(-0.04, 0.04)  # pitch change by resampling
        n = int(len(shot) / rate)
        s = np.interp(np.arange(n) * rate, np.arange(len(shot)), shot)
        lvl = 10 ** (rng.uniform(-2.5, 0.5) / 20) * (1 - 0.25 * i / rounds) * (0.5 if shot is full else 1)
        at = int((i * step + rng.uniform(-0.004, 0.004)) * SR) if i else 0
        out[at:at + n] += s * lvl
    return out


def take(n, rounds, step, seed):
    shot = b.decode(str(SHOT), 1)
    shot, _, _ = b.trim(shot, -55, 0.002)
    shot = b.fade_out(shot[:int(0.45 * SR)], 0.08)[:, 0]
    x = b.trim(burst(shot, rounds, step, seed)[:, None], -60, 0.005)[0]
    x = b.fade_out(b.fade_in(x, 0.003), 0.15)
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
    title = 'uzzi_full_single'  # the recording's own title; the Guide lists each credited recording once
    return {'file': f'fx/{slug}.m4a', 'events': [f'fx:airGuns:{n}'], 'title': title, 'author': 'Deganoth',
            'source': SRC,
            'attribution': f'"uzzi_full_single" by Deganoth (freesound.org), CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/), edited for Legatum',
            'rationale': "An aircraft's machine guns, when a Fighter or an Air Defence meets an air strike.",
            'license': 'CC-BY-4.0',
            'modified': f'one shot (silence trimmed, cut to 0.45 s; each round but the last cut to 0.07 s with a 20 ms decay, the last at half level) repeated {rounds} times {int(step * 1000)} ms apart '
                        f'with fixed per-round pitch (±4%) and level changes, the burst fading 25%; 3 ms fade-in and 150 ms fade-out; '
                        f'static gain {gain:+.1f} dB (now {lufs} LUFS, {pk} dBTP); mixed to mono, resampled to 44.1 kHz, '
                        f'encoded as AAC-LC 64 kb/s .m4a; metadata stripped',
            'gain': play}


if hashlib.sha256(SHOT.read_bytes()).hexdigest() != SHA: sys.exit('shot.mp3 does not match the recorded hash')
manifest = json.loads((AUDIO / 'manifest.json').read_text())
manifest = [e for e in manifest if not any(ev.startswith('fx:airGuns:') for ev in e['events'])]
for n, t in enumerate(TAKES, 1): manifest.append(take(n, *t))
(AUDIO / 'manifest.json').write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + '\n')
print(len(manifest), 'manifest entries')
