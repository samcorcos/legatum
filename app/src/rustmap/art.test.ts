import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, it } from 'vitest';
import { artUrl, listedArt } from './art';

const app = (path: string) => fileURLToPath(new URL(`../../${path}`, import.meta.url));
const names = listedArt.map((path) => path.slice('terrain/'.length));

it('offers every kind of art the renderer looks through folders for', () => {
  for (const name of [
    'units/scout-256.png', 'units/scout-roundel.svg', 'cities/ancient-city-128.png', 'icons/unit-scout.svg', 'heraldry/glyph-rome.svg',
    '../wonders/uluru-b-128.png',
  ]) expect(names, name).toContain(name);
  for (const folder of ['improvements/', 'map-features/', 'landmarks/', 'resources/', 'unlocks/building-', 'construction/building-', 'icons/building-'])
    expect(names.some((n) => n.startsWith(folder)), folder).toBe(true);
  expect(names.some((n) => n.startsWith('construction/') && n.includes('-walls-stage1'))).toBe(true);
});

it('finds public art beside the page and bundled art where Vite put it', () => {
  const root = 'https://example.test/v/abc/';
  expect(artUrl('terrain/ground/plains/texture-1024.webp', root)).toBe(`${root}terrain/ground/plains/texture-1024.webp`);
  for (const path of listedArt.filter((p) => p.includes('/wonders/'))) {
    const url = new URL(artUrl(path, root));
    expect(existsSync(app(`public/${url.pathname.slice('/v/abc/'.length)}`)), path).toBe(true);
  }
  expect(artUrl('terrain/units/scout-256.png', root)).not.toContain('/v/abc/terrain/');
});
