#!/usr/bin/env python3
"""Builds the Public Domain & CC0 replacements for the former GPL audio slots (#991).

Covers:
  - Machine Age & World War orchestral music (6 tracks, eras 6-7):
      Peace: Dvorak Symphony No. 9 II. Largo (Public Domain, Musopen),
             Mahler Symphony No. 5 IV. Adagietto (CC0-1.0, Peabody Symphony Orchestra),
             Brahms Symphony No. 3 II. Andante (Public Domain, Musopen Symphony)
      War:   Dvorak Symphony No. 9 IV. Allegro con fuoco (Public Domain, Musopen),
             Mussorgsky Night on Bald Mountain (Public Domain, Musopen),
             Brahms Symphony No. 4 IV. Allegro energico e passionato (Public Domain, Musopen Symphony)
  - Musket shot (1 clip, CC0-1.0):
      "old musket bang.wav" by bruno.auzet (Freesound #538795)
  - Gunpowder-age+ soldier falls (2 clips, CC0-1.0):
      "MaleDeathSound13.wav" by Blankened (Freesound #577032)
      "Male Death Sound" by Blankened (Freesound #554443)

Run (python3 -I) after build_audio.py, import_0ad.py, build_later.py, and build_aztec.py:
  python3 -I tools/audio/build_pd_audio.py <source dir>
  node app/scripts/audio-credits.mjs
"""
import json, math, pathlib, sys
import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build_0ad as b  # shared decode, trim, loudness and encode helpers

SRC_DIR = pathlib.Path(sys.argv[1])
AUDIO = pathlib.Path(__file__).resolve().parents[2] / 'app/public/audio'
TMP = pathlib.Path('/tmp/pd-audio')
TMP.mkdir(exist_ok=True)
SR = b.SR
WARS = [6, 7]
CUT_S = 240
FX_TARGET_LUFS = -24.0

# slug, src filename, title, author, source URL, license, mood
MUSIC = [
    (
        'new-world-largo',
        'cand_music_dvorak_largo.ogg',
        'Symphony No. 9 "From the New World", II. Largo',
        'Antonín Dvořák (Musopen)',
        "https://commons.wikimedia.org/wiki/File:Antonin_Dvorak_-_symphony_no._9_in_e_minor_'from_the_new_world',_op._95_-_ii._largo.ogg",
        'Public-Domain',
        'peace',
    ),
    (
        'mahler-adagietto',
        'cand_music_mahler_adagietto.ogg',
        'Symphony No. 5, IV. Adagietto',
        'Gustav Mahler (Peabody Symphony Orchestra)',
        'https://commons.wikimedia.org/wiki/File:Mahler_Symphony_No._5,_IV._Adagietto.ogg',
        'CC0-1.0',
        'peace',
    ),
    (
        'brahms-symphony-3-andante',
        'brahms_sym3_andante.flac',
        'Symphony No. 3 in F major, Op. 90, II. Andante',
        'Johannes Brahms (Musopen Symphony)',
        'https://commons.wikimedia.org/wiki/File:Brahms_-_Symphony_No._3_in_F_major,_Op._90_-_II._Andante_(Musopen_Symphony).flac',
        'Public-Domain',
        'peace',
    ),
    (
        'new-world-allegro',
        'cand_music_dvorak_allegro.ogg',
        'Symphony No. 9 "From the New World", IV. Allegro con fuoco',
        'Antonín Dvořák (Musopen)',
        "https://commons.wikimedia.org/wiki/File:Antonin_Dvorak_-_symphony_no._9_in_e_minor_'from_the_new_world',_op._95_-_iv._allegro_con_fuoco.ogg",
        'Public-Domain',
        'war',
    ),
    (
        'night-on-bald-mountain',
        'cand_music_mussorgsky_bald.ogg',
        'Night on Bald Mountain',
        'Modest Mussorgsky (Musopen)',
        'https://commons.wikimedia.org/wiki/File:Modest_Mussorgsky_-_night_on_bald_mountain.ogg',
        'Public-Domain',
        'war',
    ),
    (
        'brahms-symphony-4-allegro',
        'brahms_sym4_allegro.flac',
        'Symphony No. 4 in E minor, Op. 98, IV. Allegro energico e passionato',
        'Johannes Brahms (Musopen Symphony)',
        'https://commons.wikimedia.org/wiki/File:Brahms_-_Symphony_No._4_in_E_minor,_Op._98_-_IV._Allegro_energico_e_passionato_-_Pi%C3%B9_allegro_(Musopen_Symphony).flac',
        'Public-Domain',
        'war',
    ),
]

# group, slug, n, src filename, cap_s, title, author, source URL, rationale
SFX = [
    (
        'musket',
        'musket-1',
        1,
        'cand_musket_bruno.mp3',
        2.5,
        'old musket bang.wav',
        'bruno.auzet',
        'https://freesound.org/people/bruno.auzet/sounds/538795/',
        'A musket fires.',
    ),
    (
        'fall',
        'soldier-falls-1',
        1,
        'cand_fall_blankened.mp3',
        1.8,
        'MaleDeathSound13.wav',
        'Blankened',
        'https://freesound.org/people/Blankened/sounds/577032/',
        'A soldier of the gunpowder age or later falls.',
    ),
    (
        'fall',
        'soldier-falls-2',
        2,
        'blankened_554443.mp3',
        1.5,
        'Male Death Sound',
        'Blankened',
        'https://freesound.org/people/Blankened/sounds/554443/',
        'A soldier of the gunpowder age or later falls.',
    ),
]

MANAGED_FILES = {f'music/{m[0]}.m4a' for m in MUSIC} | {f'fx/{s[1]}.m4a' for s in SFX}


def build_music(slug, filename, title, author, source, lic, mood):
    out = AUDIO / 'music' / f'{slug}.m4a'
    x = b.decode(str(SRC_DIR / filename), 2)
    x, cut_s, cut_e = b.trim(x, -60)
    cut = len(x) > CUT_S * SR
    if cut:
        x = b.fade_out(x[: CUT_S * SR], 6.0)
    faded = b.db(np.sqrt((x[-int(0.3 * SR) :] ** 2).mean())) > -45
    if faded:
        x = b.fade_out(x, 1.5)
    wav = str(TMP / f'{slug}.wav')
    b.write_wav(x, wav)
    i0, pk0 = b.measure(wav)
    gain = min(-20 - i0, -2.0 - pk0)  # one static gain: never a compressor
    b.encode(wav, str(out), 96, 2, f'volume={gain:.2f}dB')
    i1, pk1 = b.measure(str(out))
    print(f'music/{slug}.m4a', round(len(x) / SR, 1), i1, pk1, flush=True)
    return {
        'file': f'music/{slug}.m4a',
        'events': [f'music:{slug}'],
        'title': title,
        'author': author,
        'source': source,
        'license': lic,
        'attribution': (
            f'"{title}" by {author}, Public Domain (Musopen / Wikimedia Commons), edited for Legatum'
            if lic == 'Public-Domain'
            else f'"{title}" by {author}, CC0 1.0 (Wikimedia Commons), edited for Legatum'
        ),
        'modified': (
            f'leading {cut_s:.2f} s and trailing {cut_e:.2f} s below -60 dBFS trimmed; '
            + (f'cut to the first {CUT_S} s with a 6 s fade-out; ' if cut else '')
            + ('1.5 s fade-out added (the source does not end in silence); ' if faded else '')
            + f'static gain {gain:+.1f} dB toward -20 LUFS with the true peak under -2 dBTP (now {i1} LUFS, {pk1} dBTP); '
            'transcoded to AAC-LC 96 kb/s stereo .m4a; metadata stripped'
        ),
        'rationale': (
            'Plays during an empire war' if mood == 'war' else 'Peace music every people hears'
        )
        + ', in the Machine Age and the World War era.',
        'mood': mood,
        'peoples': [],
        'eras': WARS,
    }


def build_one_shot(group, slug, n, filename, cap, title, author, source, rationale):
    x = b.decode(str(SRC_DIR / filename), 1)
    x, _, _ = b.trim(x, -55, 0.005)
    if len(x) > int(cap * SR):
        x = b.fade_out(x[: int(cap * SR)], 0.3)
    x = b.fade_out(b.fade_in(x, 0.003), 0.01)
    wav = str(TMP / f'fx-{slug}.wav')
    out = AUDIO / 'fx' / f'{slug}.m4a'
    b.write_wav(x, wav)
    loops = int(np.ceil(5.0 / (len(x) / SR)))
    i0, pk0 = b.measure(wav, loops)
    gain = min(-20 - i0, -4.0 - pk0)
    b.write_wav(x * 10 ** (gain / 20), wav)
    b.encode(wav, str(out), 64, 1)
    lufs, pk = b.measure(str(out), loops)
    play = math.floor(min(1.6, max(0.3, 10 ** ((FX_TARGET_LUFS - lufs) / 20)), 10 ** ((-1.0 - pk) / 20)) * 100) / 100
    print(f'fx/{slug}.m4a', round(len(x) / SR, 2), lufs, pk, play, flush=True)
    return {
        'file': f'fx/{slug}.m4a',
        'events': [f'fx:{group}:{n}'],
        'title': title,
        'author': author,
        'source': source,
        'license': 'CC0-1.0',
        'attribution': f'"{title}" by {author} (freesound.org), CC0 1.0, edited for Legatum',
        'modified': (
            f'silence trimmed, cut to at most {cap} s, 3 ms fade-in and 10 ms fade-out; '
            f'static gain {gain:+.1f} dB (now {lufs} LUFS, {pk} dBTP); '
            'mixed to mono, resampled to 44.1 kHz, encoded as AAC-LC 64 kb/s .m4a; metadata stripped'
        ),
        'rationale': rationale,
        'gain': play,
    }


def main():
    manifest = json.loads((AUDIO / 'manifest.json').read_text())
    manifest = [
        e
        for e in manifest
        if e['license'] != 'GPL-2.0-or-later' and e['file'] not in MANAGED_FILES
    ]
    for m in MUSIC:
        manifest.append(build_music(*m))
    for s in SFX:
        manifest.append(build_one_shot(*s))
    (AUDIO / 'manifest.json').write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + '\n')
    print(len(manifest), 'manifest entries')


if __name__ == '__main__':
    main()
