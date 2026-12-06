import { expect, it, vi } from 'vitest';

const saw = vi.hoisted(() => ({ img: { tag: 'sawmill' }, w: 14, h: 8 }));
vi.mock('./millPieces', async (orig) => ({
  ...(await orig<typeof import('./millPieces')>()),
  millPiecesReady: () => true,
  millSawmill: () => saw,
  millLogs: () => [],
}));
import { TerrainCache } from './terrain';

it('draws a Lumber Mill\'s sawmill on a chunk that has no tree sprites', () => {
  const drawn: unknown[] = [];
  const g = {
    save() {}, restore() {}, beginPath() {}, ellipse() {}, fill() {},
    drawImage: (img: unknown) => { drawn.push(img); },
  } as unknown as CanvasRenderingContext2D;
  const fake = {
    w: 4, h: 4,
    style: { fog: { glyph: 0.5 } },
    tiles: [{ visible: true }],
    artFade: 1,
    millWood: (i: number) => i === 0,
    millShift: () => 0,
  };
  const drawForest = (TerrainCache.prototype as unknown as { drawForest: (...a: unknown[]) => void }).drawForest;
  drawForest.call(fake, g, { trees: [], byTile: new Map() }, [0], 1, false);
  expect(drawn).toEqual([saw.img]);
});
