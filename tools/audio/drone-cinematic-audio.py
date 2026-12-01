#!/usr/bin/env python3
"""Original synthesized electric multirotor ambience; no third-party samples.

Usage: python3 tools/audio/drone-cinematic-audio.py output.wav
48 kHz stereo, 8.042667 seconds. Three spatially separated four-motor layers;
continuous high-frequency blade harmonics, slight RPM drift and quiet air noise.
No low-frequency helicopter chopping or generated source soundtrack is mixed in.
"""
import array
import math
import random
import sys
import wave

rate = 48000
frames = round(8.042667 * rate)
rng = random.Random(500)
phases = [rng.random() * math.tau for _ in range(12)]
base = [194, 207, 221, 237, 203, 216, 229, 246, 212, 225, 241, 258]
pans = [-0.50] * 4 + [0.05] * 4 + [0.55] * 4
noise_low = [0.0, 0.0]
noise_air = [0.0, 0.0]
samples = array.array('h')
peak = 0.0
energy = 0.0
for i in range(frames):
    t = i / rate
    channels = [0.0, 0.0]
    for j, frequency in enumerate(base):
        # RPM drifts slowly; amplitude stays steady instead of thumping.
        rpm = 1 + .012 * math.sin(math.tau * (.19 + j * .013) * t + j)
        phases[j] += math.tau * frequency * rpm / rate
        p = phases[j]
        tone = (.35 * math.sin(p) + .8 * math.sin(2*p) +
                .5 * math.sin(3*p) + .27 * math.sin(4*p) +
                .16 * math.sin(6*p) + .09 * math.sin(8*p)) * .025
        channels[0] += tone * math.sqrt((1-pans[j])/2)
        channels[1] += tone * math.sqrt((1+pans[j])/2)
    fade = min(1, t/.3, max(0, (frames/rate-t)/.7))
    for c in range(2):
        n = rng.uniform(-1, 1)
        noise_low[c] += .018 * (n-noise_low[c])
        noise_air[c] += .32 * (n-noise_air[c])
        # Broad propeller airflow plus subdued wind, without infrabass.
        x = (channels[c] + .057*(noise_air[c]-noise_low[c])) * fade
        peak = max(peak, abs(x))
        energy += x*x
        samples.append(round(max(-1, min(1, x))*32767))
if sys.byteorder != 'little':
    samples.byteswap()
with wave.open(sys.argv[1], 'wb') as out:
    out.setparams((2, 2, rate, frames, 'NONE', 'not compressed'))
    out.writeframes(samples.tobytes())
print(f'Peak {20*math.log10(peak):.1f} dBFS; RMS {20*math.log10(math.sqrt(energy/(frames*2))):.1f} dBFS')
