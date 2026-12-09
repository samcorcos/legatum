import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it, vi } from 'vitest';
import { HEX_SIZE } from './grid';
vi.mock('./forest', () => ({ treesReady: () => true }));
import { HEAP_SCALE, loadMinePieces, MINE_HOUSE_PX, MINE_SETS, MINE_WORLD_PER_PX, mineLayout, TOWN_HOUSE_WORLD } from './minePieces';

const dir = resolve(__dirname, '../../public/terrain/library/mine');

it('ships the mine pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(MINE_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it("draws a mine's ore house as tall as the towns' houses, and keeps every piece well inside its hex", () => {
  expect(MINE_HOUSE_PX * MINE_WORLD_PER_PX).toBeCloseTo(TOWN_HOUSE_WORLD);
  // The widest working (184 px) and the widest heap (195 px) stay well inside a hex (72 world units across).
  expect(184 * MINE_WORLD_PER_PX).toBeLessThan(HEX_SIZE * 0.5);
  expect(195 * MINE_WORLD_PER_PX * HEAP_SCALE).toBeLessThan(HEX_SIZE * 0.6);
});

it('keeps every plain mine piece in place on Deep Mine and always places all three spoil heaps', async () => {
  const prevImage = globalThis.Image;
  class FakeImage {
    naturalWidth = 100;
    naturalHeight = 100;
    onload: (() => void) | null = null;
    set src(v: string) {
      this._src = v;
      queueMicrotask(() => this.onload?.());
    }
    _src = '';
  }
  globalThis.Image = FakeImage as unknown as typeof Image;
  try {
    await loadMinePieces();
    for (let tile = 0; tile < 20; tile++) {
      const plain = mineLayout(tile, 3, false);
      const deep = mineLayout(tile, 3, true);
      expect(deep.length).toBe(6); // 1 working + 3 heaps + 2 details
      expect(deep.length - plain.length).toBeLessThanOrEqual(1);
      for (const p of plain) {
        expect(deep.some((d) => d.piece === p.piece && d.dx === p.dx && d.dy === p.dy)).toBe(true);
      }
    }
  } finally {
    globalThis.Image = prevImage;
  }
});
