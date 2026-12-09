import { existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, it, vi } from 'vitest';
import { HEX_SIZE } from './grid';
import { TOWN_HOUSE_WORLD } from './minePieces';
vi.mock('./forest', () => ({ treesReady: () => true }));
import { CUT_SCALE, loadQuarryPieces, QUARRY_HOUSE_PX, QUARRY_SETS, QUARRY_WORLD_PER_PX, quarryLayout } from './quarryPieces';

const dir = resolve(__dirname, '../../public/terrain/library/quarry');

it('ships the quarry pieces the loader asks for', () => {
  for (const [stem, count] of Object.entries(QUARRY_SETS)) {
    for (let n = 1; n <= count; n++) expect(existsSync(`${dir}/${stem}-${String(n).padStart(2, '0')}.png`)).toBe(true);
  }
});

it("draws a quarry's mason shed as tall as the towns' houses, and keeps every piece well inside its hex", () => {
  expect(QUARRY_HOUSE_PX * QUARRY_WORLD_PER_PX).toBeCloseTo(TOWN_HOUSE_WORLD);
  // The widest working (192 px) and the widest stepped cut face (198 px) stay well inside a hex (72 world units across).
  expect(192 * QUARRY_WORLD_PER_PX).toBeLessThan(HEX_SIZE * 0.5);
  expect(198 * QUARRY_WORLD_PER_PX * CUT_SCALE).toBeLessThan(HEX_SIZE * 0.6);
});

it('keeps every plain quarry piece in place on Deep Quarry and adds one third block stack', async () => {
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
    await loadQuarryPieces();
    for (let tile = 0; tile < 20; tile++) {
      const plain = quarryLayout(tile, 3, false);
      const deep = quarryLayout(tile, 3, true);
      expect(plain.length).toBe(4);
      expect(deep.length).toBe(5);
      for (const p of plain) {
        expect(deep.some((d) => d.piece === p.piece && d.dx === p.dx && d.dy === p.dy)).toBe(true);
      }
    }
  } finally {
    globalThis.Image = prevImage;
  }
});
