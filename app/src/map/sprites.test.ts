// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { drawTokenHealth, nameSprite, SPRITE_CACHE_LIMIT, spriteCacheSize } from './sprites';
import { MAP_STYLES } from './style';

afterEach(() => {
  vi.restoreAllMocks();
});

function stubCanvas2d() {
  const ctx = {
    scale() {},
    measureText: (s: string) => ({ width: s.length * 6 }),
    fillText() {},
    strokeText() {},
    save() {},
    restore() {},
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    lineJoin: 'round',
    font: '',
    textBaseline: 'alphabetic',
  } as unknown as CanvasRenderingContext2D;
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(ctx as never);
}

describe('sprite cache LRU eviction', () => {
  it('caps size at SPRITE_CACHE_LIMIT and evicts least-recently-used entries instead of clearing all', () => {
    stubCanvas2d();
    const hot = nameSprite('atlas', 'lru-hot', 1);
    const cold = nameSprite('atlas', 'lru-cold', 1);

    // Fill the cache to capacity.
    for (let i = 0; i < SPRITE_CACHE_LIMIT - 2; i++) {
      nameSprite('atlas', `lru-fill-${i}`, 1);
    }
    expect(spriteCacheSize()).toBe(SPRITE_CACHE_LIMIT);

    // Touch `hot` so it moves to the most-recently-used tail while `cold` stays oldest.
    expect(nameSprite('atlas', 'lru-hot', 1)).toBe(hot);

    // Insert 10 new sprites: cache stays capped at SPRITE_CACHE_LIMIT (not cleared to 1),
    // `cold` is evicted and rebuilt, while `hot` remains cached.
    for (let i = 0; i < 10; i++) {
      nameSprite('atlas', `lru-extra-${i}`, 1);
    }
    expect(spriteCacheSize()).toBe(SPRITE_CACHE_LIMIT);
    expect(nameSprite('atlas', 'lru-hot', 1)).toBe(hot);
    expect(nameSprite('atlas', 'lru-cold', 1)).not.toBe(cold);
  });
});

describe('doomed unit health bar cue (#1632 item 15)', () => {
  it('tints the health bar track, fill and outline crimson when doomed', () => {
    const fills: string[] = [];
    const strokes: string[] = [];
    const widths: number[] = [];
    const stub = {
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 0,
      fillRect() { fills.push(String(stub.fillStyle)); },
      strokeRect() { strokes.push(String(stub.strokeStyle)); widths.push(stub.lineWidth); },
    };
    const ctx = stub as unknown as CanvasRenderingContext2D;

    drawTokenHealth(ctx, 'atlas', 60, 100, 100, 14, 0, false);
    const normalFills = [...fills];
    const normalStrokes = [...strokes];
    fills.length = 0; strokes.length = 0; widths.length = 0;

    drawTokenHealth(ctx, 'atlas', 60, 100, 100, 14, 0, true);
    expect(fills[1]).toBe(MAP_STYLES.atlas.tone.red);
    expect(fills[1]).not.toBe(normalFills[1]);
    expect(strokes[0]).toBe(MAP_STYLES.atlas.tone.red);
    expect(strokes[0]).not.toBe(normalStrokes[0]);
    expect(widths[0]).toBeGreaterThan(0.8);
  });
});
