#!/usr/bin/env python3
"""Synthesises original CC0 sound effects owned by Legatum.

Currently generates:
  - app/public/audio/fx/drone.m4a  (seed 601 multi-rotor swarm pass, CC0-1.0)

Standalone run:
  python3 tools/audio/build_original_fx.py
  node app/scripts/audio-credits.mjs

Also called by tools/audio/build_audio.py during a full audio rebuild so
fx/drone.m4a stays present in app/public/audio/manifest.json.
"""
import json, math, pathlib, random, re, struct, subprocess, tempfile, wave

ROOT = pathlib.Path(__file__).resolve().parents[2]
AUDIO = ROOT / 'app/public/audio'
SR = 44100
TARGET_LUFS = -24.0
PEAK_CEILING = -2.0
SOURCE_URL = 'https://github.com/samcorcos/legatum/blob/master/tools/audio/build_original_fx.py'


def lowpass(xs, cutoff, sr=SR):
    rc = 1.0 / (2.0 * math.pi * cutoff)
    dt = 1.0 / sr
    a = dt / (rc + dt)
    out = []
    y = 0.0
    for x in xs:
        y += a * (x - y)
        out.append(y)
    return out


def add_reverb(xs, sr=SR, mix=0.14):
    delays = [int(sr * d) for d in (0.031, 0.053, 0.089, 0.137, 0.191)]
    gains = [0.42, 0.34, 0.26, 0.18, 0.12]
    n = len(xs) + max(delays) + int(sr * 0.25)
    out = list(xs) + [0.0] * (n - len(xs))
    wet = [0.0] * n
    for d, g in zip(delays, gains):
        for i, x in enumerate(xs):
            wet[i + d] += x * g
    wet = lowpass(wet, 2200, sr)
    return [o * (1.0 - mix) + w * mix for o, w in zip(out, wet)]


def gen_drone(seed=601):
    rng = random.Random(seed)
    dur = 1.65
    n = int(SR * dur)
    out = [0.0] * n
    phases = [0.0, 0.0, 0.0, 0.0]
    base_freqs = [178.0, 185.0, 193.0, 201.0]
    for i in range(n):
        t = i / SR
        u = t / dur
        doppler = 1.12 - 0.26 * (1.0 / (1.0 + math.exp(-(u - 0.45) * 9.0)))
        env = math.sin(math.pi * u) ** 0.75
        sig = 0.0
        for k, bf in enumerate(base_freqs):
            f = bf * doppler
            phases[k] += 2.0 * math.pi * f / SR
            p = phases[k]
            sig += (
                math.sin(p)
                + 0.5 * math.sin(2 * p)
                + 0.32 * math.sin(3 * p)
                + 0.18 * math.sin(4 * p)
            ) * 0.22
        air = rng.uniform(-1, 1) * 0.12
        out[i] = (sig + air) * env
    out = lowpass(out, 2800, SR)
    out = add_reverb(out, SR, mix=0.14)
    fade_in = int(SR * 0.003)
    fade_out = int(SR * 0.010)
    for i in range(fade_in):
        out[i] *= i / fade_in
    for i in range(fade_out):
        out[-1 - i] *= i / fade_out
    return out


def _write_wav(samples, path):
    peak = max((abs(x) for x in samples), default=1.0)
    scale = 0.78 / peak if peak > 1e-6 else 1.0
    with wave.open(str(path), 'wb') as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        frames = bytearray()
        for x in samples:
            v = max(-1.0, min(1.0, x * scale))
            frames += struct.pack('<h', int(v * 32767))
        w.writeframes(bytes(frames))


def _measure(path, loops=3):
    cmd = [
        'ffmpeg', '-hide_banner', '-stream_loop', str(loops - 1), '-i', str(path),
        '-af', f'loudnorm=I={TARGET_LUFS}:TP={PEAK_CEILING}:LRA=11:print_format=json',
        '-f', 'null', '-',
    ]
    p = subprocess.run(cmd, capture_output=True, text=True, check=True)
    m = re.search(r'\{[^{}]*"input_i"[^{}]*\}', p.stderr, re.S)
    d = json.loads(m.group(0))
    return float(d['input_i']), float(d['input_tp'])


def build_drone():
    samples = gen_drone(601)
    out_m4a = AUDIO / 'fx/drone.m4a'
    out_m4a.parent.mkdir(parents=True, exist_ok=True)
    dur_s = len(samples) / SR
    with tempfile.TemporaryDirectory() as td:
        raw_wav = pathlib.Path(td) / 'drone-raw.wav'
        _write_wav(samples, raw_wav)
        i0, pk0 = _measure(raw_wav, loops=3)
        gain = min(TARGET_LUFS - i0, PEAK_CEILING - pk0)
        subprocess.run([
            'ffmpeg', '-y', '-hide_banner', '-loglevel', 'error',
            '-i', str(raw_wav),
            '-af', f'volume={gain:.2f}dB',
            '-ac', '1', '-ar', str(SR),
            '-c:a', 'aac', '-profile:a', 'aac_low', '-b:a', '96k',
            '-map_metadata', '-1', '-movflags', '+faststart',
            str(out_m4a),
        ], check=True)
        i1, pk1 = _measure(out_m4a, loops=3)
    print(f'fx/drone.m4a {dur_s:.2f}s {i1:.1f} LUFS {pk1:.1f} dBTP', flush=True)
    return {
        'file': 'fx/drone.m4a',
        'events': ['fx:drone:1'],
        'title': 'Combat drone multi-rotor pass',
        'author': 'Legatum',
        'source': SOURCE_URL,
        'attribution': '"Combat drone multi-rotor pass" by Legatum, CC0 1.0 (https://creativecommons.org/publicdomain/zero/1.0/)',
        'rationale': 'A combat drone flies in.',
        'license': 'CC0-1.0',
        'modified': (
            f'synthesised at 44.1 kHz mono ({dur_s:.2f} s, 3 ms fade-in and 10 ms fade-out); '
            f'static gain {gain:+.1f} dB to {i1:.1f} LUFS ({pk1:.1f} dBTP); '
            'encoded as AAC-LC 96 kb/s mono .m4a; metadata stripped'
        ),
        'gain': 1,
    }


def build_all():
    return [build_drone()]


def main():
    entries = build_all()
    manifest_path = AUDIO / 'manifest.json'
    manifest = json.loads(manifest_path.read_text())
    by_file = {e['file']: e for e in entries}
    updated = [by_file.pop(m['file'], m) for m in manifest]
    updated.extend(by_file.values())
    manifest_path.write_text(json.dumps(updated, indent=2, ensure_ascii=False) + '\n')
    print(len(updated), 'manifest entries')


if __name__ == '__main__':
    main()
