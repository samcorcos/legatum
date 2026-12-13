#!/usr/bin/env python3
"""Builds the Public Domain & CC0 replacements for the former GPL audio slots (#991).

Covers 9 third-party recordings (the 10th replacement, fx/drone.m4a, is original
CC0-1.0 synthesis in tools/audio/build_original_fx.py):
  - Machine Age & World War orchestral music (6 tracks, eras 6-7):
      Peace: Dvorak Symphony No. 9 II. Largo (Public Domain, Musopen),
             Mahler Symphony No. 5 IV. Adagietto (CC0-1.0, Peabody Symphony Orchestra),
             Brahms Symphony No. 3 II. Andante (Public Domain, Musopen Symphony)
      War:   Dvorak Symphony No. 9 IV. Allegro con fuoco (Public Domain, Musopen),
             Mussorgsky Night on Bald Mountain (Public Domain, Musopen),
             Brahms Symphony No. 4 IV. Allegro energico e passionato (Public Domain, Musopen Symphony)
  - Musket shot (1 clip, CC0-1.0):
      "old musket bang.wav" by bruno.auzet (Freesound #538795; built from the public
      Freesound HQ MP3 preview 538795_11519060-hq.mp3)
  - Gunpowder-age+ soldier falls (2 clips, CC0-1.0):
      "MaleDeathSound13.wav" by Blankened (Freesound #577032; HQ MP3 preview 577032_6512859-hq.mp3)
      "Male Death Sound" by Blankened (Freesound #554443; HQ MP3 preview 554443_6512859-hq.mp3)

Every input is pinned by exact downloadable URL and SHA-256 content hash.

Run (python3 -I) after build_audio.py, import_0ad.py, build_later.py, and build_aztec.py:
  python3 -I tools/audio/build_pd_audio.py <source dir> [--download]
  node app/scripts/audio-credits.mjs
"""
import hashlib, json, math, pathlib, sys, urllib.request
import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build_0ad as b  # shared decode, trim, loudness and encode helpers

SRC_DIR = pathlib.Path(sys.argv[1])
DOWNLOAD = '--download' in sys.argv[2:]
AUDIO = pathlib.Path(__file__).resolve().parents[2] / 'app/public/audio'
TMP = pathlib.Path('/tmp/pd-audio')
TMP.mkdir(exist_ok=True)
SR = b.SR
WARS = [6, 7]
CUT_S = 240
FX_TARGET_LUFS = -24.0
USER_AGENT = 'LegatumAudioBuild/1.0 (https://github.com/samcorcos/legatum)'

# slug, filename, sha256, download_url, listing_url, title, author, license, mood
MUSIC = [
    (
        'new-world-largo',
        'dvorak_sym9_ii_largo.ogg',
        'ba3a97a55babe67965fc19d5227ed9e1a5ede5c73ec31d0feeaf274c448eedd6',
        'https://upload.wikimedia.org/wikipedia/commons/c/c3/Antonin_Dvorak_-_symphony_no._9_in_e_minor_%27from_the_new_world%27%2C_op._95_-_ii._largo.ogg',
        "https://commons.wikimedia.org/wiki/File:Antonin_Dvorak_-_symphony_no._9_in_e_minor_'from_the_new_world',_op._95_-_ii._largo.ogg",
        'Symphony No. 9 "From the New World", II. Largo',
        'Antonín Dvořák (Musopen)',
        'Public-Domain',
        'peace',
    ),
    (
        'mahler-adagietto',
        'mahler_sym5_iv_adagietto.ogg',
        'f311db4a51d0760d6f84d49a32ff78a9c184b9e0e7806b8d7a856950eed3bde2',
        'https://upload.wikimedia.org/wikipedia/commons/b/b2/Mahler_Symphony_No._5%2C_IV._Adagietto.ogg',
        'https://commons.wikimedia.org/wiki/File:Mahler_Symphony_No._5,_IV._Adagietto.ogg',
        'Symphony No. 5, IV. Adagietto',
        'Gustav Mahler (Peabody Symphony Orchestra)',
        'CC0-1.0',
        'peace',
    ),
    (
        'brahms-symphony-3-andante',
        'brahms_sym3_ii_andante.flac',
        '58c8927bd0d4360860d9c8e7c5ab7cf5d2e2311410bcbc851e3f33f9202459c8',
        'https://upload.wikimedia.org/wikipedia/commons/d/da/Brahms_-_Symphony_No._3_in_F_major%2C_Op._90_-_II._Andante_%28Musopen_Symphony%29.flac',
        'https://commons.wikimedia.org/wiki/File:Brahms_-_Symphony_No._3_in_F_major,_Op._90_-_II._Andante_(Musopen_Symphony).flac',
        'Symphony No. 3 in F major, Op. 90, II. Andante',
        'Johannes Brahms (Musopen Symphony)',
        'Public-Domain',
        'peace',
    ),
    (
        'new-world-allegro',
        'dvorak_sym9_iv_allegro.ogg',
        '977ab2a29bc99804328a293d57b4af66a5d09533d1c8dc872a4314da0e188866',
        'https://upload.wikimedia.org/wikipedia/commons/1/17/Antonin_Dvorak_-_symphony_no._9_in_e_minor_%27from_the_new_world%27%2C_op._95_-_iv._allegro_con_fuoco.ogg',
        "https://commons.wikimedia.org/wiki/File:Antonin_Dvorak_-_symphony_no._9_in_e_minor_'from_the_new_world',_op._95_-_iv._allegro_con_fuoco.ogg",
        'Symphony No. 9 "From the New World", IV. Allegro con fuoco',
        'Antonín Dvořák (Musopen)',
        'Public-Domain',
        'war',
    ),
    (
        'night-on-bald-mountain',
        'mussorgsky_bald_mountain.ogg',
        'f0c7f3cd9dc3b746fd8080860012ba152b99760021431f127070a2825d2cefc9',
        'https://upload.wikimedia.org/wikipedia/commons/c/ca/Modest_Mussorgsky_-_night_on_bald_mountain.ogg',
        'https://commons.wikimedia.org/wiki/File:Modest_Mussorgsky_-_night_on_bald_mountain.ogg',
        'Night on Bald Mountain',
        'Modest Mussorgsky (Musopen)',
        'Public-Domain',
        'war',
    ),
    (
        'brahms-symphony-4-allegro',
        'brahms_sym4_iv_allegro.flac',
        'a180d289dd7f7297110e3411becfda382a88f773159bdaaca0562235639cccb0',
        'https://upload.wikimedia.org/wikipedia/commons/7/7c/Brahms_-_Symphony_No._4_in_E_minor%2C_Op._98_-_IV._Allegro_energico_e_passionato_-_Pi%C3%B9_allegro_%28Musopen_Symphony%29.flac',
        'https://commons.wikimedia.org/wiki/File:Brahms_-_Symphony_No._4_in_E_minor,_Op._98_-_IV._Allegro_energico_e_passionato_-_Pi%C3%B9_allegro_(Musopen_Symphony).flac',
        'Symphony No. 4 in E minor, Op. 98, IV. Allegro energico e passionato',
        'Johannes Brahms (Musopen Symphony)',
        'Public-Domain',
        'war',
    ),
]

# group, slug, n, filename, sha256, download_url, listing_url, cap_s, title, author, rationale
SFX = [
    (
        'musket',
        'musket-1',
        1,
        '538795_11519060-hq.mp3',
        '0e0a8dbb7fa9af47c3b62195686284d7202ed6f0baad7b9206331754a13fb8be',
        'https://cdn.freesound.org/previews/538/538795_11519060-hq.mp3',
        'https://freesound.org/people/bruno.auzet/sounds/538795/',
        2.5,
        'old musket bang.wav',
        'bruno.auzet',
        'A musket fires.',
    ),
    (
        'fall',
        'soldier-falls-1',
        1,
        '577032_6512859-hq.mp3',
        'e8ffbec9c67f3cf5df7c837c0c8d4e174335208a01681bd6c1e60fb7c1950123',
        'https://cdn.freesound.org/previews/577/577032_6512859-hq.mp3',
        'https://freesound.org/people/Blankened/sounds/577032/',
        1.8,
        'MaleDeathSound13.wav',
        'Blankened',
        'A soldier of the gunpowder age or later falls.',
    ),
    (
        'fall',
        'soldier-falls-2',
        2,
        '554443_6512859-hq.mp3',
        'ee1370ba2d475a09c5aa9fd832b260ff2a63a6ce24333ffdb2da48a20479b037',
        'https://cdn.freesound.org/previews/554/554443_6512859-hq.mp3',
        'https://freesound.org/people/Blankened/sounds/554443/',
        1.5,
        'Male Death Sound',
        'Blankened',
        'A soldier of the gunpowder age or later falls.',
    ),
]

MANAGED_FILES = {f'music/{m[0]}.m4a' for m in MUSIC} | {f'fx/{s[1]}.m4a' for s in SFX}


def fetch_and_verify(filename, sha256_expected, download_url):
    path = SRC_DIR / filename
    if not path.exists():
        if not DOWNLOAD:
            raise FileNotFoundError(f'{path} missing (pass --download or fetch from {download_url})')
        SRC_DIR.mkdir(parents=True, exist_ok=True)
        req = urllib.request.Request(download_url, headers={'User-Agent': USER_AGENT})
        with urllib.request.urlopen(req) as resp:
            path.write_bytes(resp.read())
    got = hashlib.sha256(path.read_bytes()).hexdigest()
    if got != sha256_expected:
        raise ValueError(f'{filename}: sha256 mismatch (got {got}, expected {sha256_expected})')
    return path


def build_music(slug, filename, sha256_expected, download_url, listing_url, title, author, lic, mood):
    src_path = fetch_and_verify(filename, sha256_expected, download_url)
    out = AUDIO / 'music' / f'{slug}.m4a'
    x = b.decode(str(src_path), 2)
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
        'source': f'{download_url} (via {listing_url})',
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


def build_one_shot(group, slug, n, filename, sha256_expected, download_url, listing_url, cap, title, author, rationale):
    src_path = fetch_and_verify(filename, sha256_expected, download_url)
    x = b.decode(str(src_path), 1)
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
        'source': f'{download_url} (HQ MP3 preview of {listing_url})',
        'license': 'CC0-1.0',
        'attribution': f'"{title}" by {author} (freesound.org), CC0 1.0, edited for Legatum',
        'modified': (
            f'built from Freesound HQ MP3 preview ({filename}); '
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
