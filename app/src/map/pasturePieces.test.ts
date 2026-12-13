import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it, vi } from 'vitest';
import { HEX_SIZE } from './grid';
import { TOWN_HOUSE_WORLD } from './minePieces';
vi.mock('./forest', () => ({ treesReady: () => true }));
import { DETAIL_SCALE, loadPasturePieces, PASTURE_SETS, PASTURE_SHELTER_PX, PASTURE_WORLD_PER_PX, pastureLayout, pasturePiecesReady, PEN_SCALE, SHELTER_SCALE } from './pasturePieces';

const dir = resolve(__dirname, '../../public/terrain/library/pasture');

it('ships the pasture pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(PASTURE_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it('keeps the fence pen as the anchor piece and shelters smaller than town houses, well inside a hex', () => {
  expect(PASTURE_SHELTER_PX * PASTURE_WORLD_PER_PX * SHELTER_SCALE).toBeLessThan(TOWN_HOUSE_WORLD);
  expect(PEN_SCALE).toBeGreaterThan(SHELTER_SCALE);
  expect(PEN_SCALE).toBeGreaterThan(DETAIL_SCALE);
  // Widest pen (192 px) and widest shelter (201 px) stay well inside a hex (72 world units across).
  expect(192 * PASTURE_WORLD_PER_PX * PEN_SCALE).toBeLessThan(HEX_SIZE * 0.5);
  expect(201 * PASTURE_WORLD_PER_PX * SHELTER_SCALE).toBeLessThan(HEX_SIZE * 0.3);
});

it('keeps every plain pasture piece in place on Ranch and ensures a shelter is always present', async () => {
  const prevImage = globalThis.Image;
  class FakeImage {
    naturalWidth = 100;
    naturalHeight = 100;
    onload: (() => void) | null = null;
    srcVal = '';
    set src(v: string) {
      this.srcVal = v;
      queueMicrotask(() => this.onload?.());
    }
  }
  globalThis.Image = FakeImage as unknown as typeof Image;
  try {
    await loadPasturePieces();
    let sawAddedShelter = false;
    for (let tile = 0; tile < 20; tile++) {
      const plain = pastureLayout(tile, 3, false);
      const ranch = pastureLayout(tile, 3, true);
      expect(ranch.length - plain.length).toBeLessThanOrEqual(1);
      if (ranch.length > plain.length) sawAddedShelter = true;
      for (const p of plain) {
        expect(ranch.some((r) => r.piece === p.piece && r.dx === p.dx && r.dy === p.dy)).toBe(true);
      }
      const shelters = ranch.filter((r) => (r.piece.img as unknown as FakeImage).srcVal.includes('shelter-'));
      expect(shelters.length).toBe(1);
    }
    expect(sawAddedShelter).toBe(true);
  } finally {
    globalThis.Image = prevImage;
  }
});

it('falls back to the Ranch disc when shelter sprites fail to load, while keeping plain Pasture ready', async () => {
  const prevImage = globalThis.Image;
  class PartialImage {
    naturalWidth = 100;
    naturalHeight = 100;
    onload: (() => void) | null = null;
    onerror: (() => void) | null = null;
    set src(v: string) {
      queueMicrotask(() => (v.includes('shelter-') ? this.onerror?.() : this.onload?.()));
    }
  }
  globalThis.Image = PartialImage as unknown as typeof Image;
  try {
    await loadPasturePieces();
    expect(pasturePiecesReady(false)).toBe(true);
    expect(pasturePiecesReady(true)).toBe(false);
    expect(pastureLayout(0, 0, false).length).toBe(3);
    expect(pastureLayout(0, 0, true)).toEqual([]);
  } finally {
    globalThis.Image = prevImage;
  }
});
