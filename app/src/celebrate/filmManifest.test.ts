// @vitest-environment node
import { readdirSync, readFileSync, existsSync } from 'node:fs';
import { expect, it } from 'vitest';
import manifest from '../assets/cinematics/manifest.json';
import { FACTIONS } from '../data';
import { filmUrl } from './filmManifest';
import { eraCinematic } from './eraCinematic';
import { finishMomentFilm, momentFilm, resetMomentFilms } from './momentFilms';

const films = new URL('../assets/cinematics/', import.meta.url);
it('pins immutable HTTPS films with provenance and delivery metadata', () => {
  expect(manifest.version).toBe(1);
  expect(manifest.baseUrl).toBe('https://cinematics.playlegatum.com');
  for (const [id, film] of Object.entries(manifest.films)) {
    expect(film.sha256).toMatch(/^[a-f0-9]{64}$/);
    expect(film.url).toBe(`${manifest.baseUrl}/${id}/${film.sha256}.mp4`);
    expect(film.bytes).toBeGreaterThan(0);
    expect(Number.isSafeInteger(film.bytes)).toBe(true);
    expect(film.durationSeconds).toBeGreaterThan(0);
    // Rome's verbatim historical prompt lives in the established period-art provenance directory.
    const prompt = id === 'first-contact/rome' ? '../art/cinematic-first-contact-rome.prompt.txt' : `${id}.prompt.txt`;
    expect(existsSync(new URL(prompt, films)), id).toBe(true);
    expect(filmUrl(id)).toBe(film.url);
  }
});

it('plays the films packed inside the desktop app, from the same path bundle-films.mjs writes', () => {
  for (const [id, film] of Object.entries(manifest.films)) {
    expect(filmUrl(id, true)).toBe(`/cinematics/${id}/${film.sha256}.mp4`);
    expect(filmUrl(id, false)).toBe(film.url);
  }
  expect(filmUrl('missing', true)).toBeNull();
});

it('keeps cinematic binaries out of the source tree', () => {
  expect(readdirSync(films, { recursive: true }).filter((name) => String(name).toLowerCase().endsWith('.mp4'))).toEqual([]);
});

it('uses the manifest for era and moment playback without inventing missing film URLs', () => {
  expect(eraCinematic(1)).toBe(manifest.films.classical.url);
  expect(eraCinematic(0)).toBeNull();
  expect(filmUrl('missing')).toBeNull();
  expect(filmUrl('toString')).toBeNull();
  resetMomentFilms();
  for (const kind of ['opening', 'victory', 'defeat'] as const) {
    expect(momentFilm(kind)).toBe(manifest.films[kind].url);
    finishMomentFilm(kind);
    expect(momentFilm(kind)).toBeNull();
  }
  resetMomentFilms();
});

it('limits hosted media to local audio and the dedicated cinematic origin', () => {
  const headers = readFileSync(new URL('../../hosted/_headers', import.meta.url), 'utf8');
  expect(headers.match(/media-src ([^;]+);/)?.[1]).toBe("'self' https://cinematics.playlegatum.com");
});

it('covers every playable faction with first-contact and empire-fall cinematics', () => {
  // Cuts that show the wrong period or a national flag wait for a new take (their prompt files say why); the still card stands in.
  // Beta faction Mali waits on Google Flow sign-in for its first-contact and fall films; still cards stand in until then.
  const firstContactHeld = ['Mali'];
  const held = ['Athens', 'Byzantium', 'Mali', 'Russia', 'Switzerland'];
  for (const faction of FACTIONS) {
    const slug = faction.toLowerCase();
    expect(!!filmUrl(`first-contact/${slug}`), `first-contact/${slug}`).toBe(!firstContactHeld.includes(faction));
    expect(!!filmUrl(`fall/${slug}`), `fall/${slug}`).toBe(!held.includes(faction));
  }
});
