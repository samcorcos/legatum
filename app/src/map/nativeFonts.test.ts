// The native map (crates/render) letters names and banners, and the iPhone app (NativeFonts.swift) sets its text,
// with the copies in public/terrain/fonts, so the Rust tests and every app build read them without npm. They must stay the very files the web loads from @fontsource.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const app = (p: string) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
const FACES = [
  ['cormorant', 'cormorant-latin-500-italic.woff'],
  ['cormorant', 'cormorant-latin-600-normal.woff'],
  ['cormorant', 'cormorant-latin-700-normal.woff'],
  ['libre-franklin', 'libre-franklin-latin-500-normal.woff'],
  ['libre-franklin', 'libre-franklin-latin-600-normal.woff'],
  ['libre-franklin', 'libre-franklin-latin-700-normal.woff'],
] as const;

describe('native map fonts', () => {
  it.each(FACES)('%s %s matches the @fontsource package', (family, file) => {
    const copy = readFileSync(app(`public/terrain/fonts/${file}`));
    const source = readFileSync(app(`node_modules/@fontsource/${family}/files/${file}`));
    expect(copy.equals(source)).toBe(true);
  });

  it.each(['cormorant', 'libre-franklin'])('%s licence matches the @fontsource package', (family) => {
    const copy = readFileSync(app(`public/terrain/fonts/${family}-LICENSE.txt`), 'utf8');
    expect(copy).toBe(readFileSync(app(`node_modules/@fontsource/${family}/LICENSE`), 'utf8'));
  });
});
