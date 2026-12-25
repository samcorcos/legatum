import { afterEach, describe, expect, it, vi } from 'vitest';
import { TERRAIN_VARIANTS, getTerrainVariant, isOrganic, setTerrainVariant } from './terrainVariant';
import { ATLAS } from './style';
import { ART_WAIT_MS } from './artWait';
import { miniatureGeometry } from './sprites';

describe('terrain variant', () => {
  it('is organic S2 by default, with the old look kept for comparison', () => {
    expect(getTerrainVariant()).toBe('s2');
    expect([...TERRAIN_VARIANTS]).toEqual(['current', 's2']);
  });

  it('is organic only once the trees have loaded, and never on the old look', () => {
    // Nothing is loaded in unit tests, so the drawn glyphs stand in rather than a blank map.
    expect(isOrganic()).toBe(false);
    setTerrainVariant('current');
    expect(isOrganic()).toBe(false);
    setTerrainVariant('s2');
  });
});

describe('grid over the art', () => {
  it('is a pale casing under an ink core, so tiles stay countable in woods and ranges', () => {
    const a = ATLAS.gridArt;
    expect(a.casing).toBeGreaterThan(a.core);
    expect(a.core).toBeGreaterThanOrEqual(1);
    // Over open ground the plain line stays faint.
    expect(Number(/([\d.]+)\)$/.exec(ATLAS.grid)![1])).toBeLessThan(0.2);
  });
});

describe('miniature geometry', () => {
  it('puts the base under the figure and the halo around both', () => {
    const g = miniatureGeometry(14);
    expect(g.baseDy).toBeGreaterThan(g.bodyDy);
    expect(g.halo).toBeGreaterThanOrEqual(g.S * 0.5);
  });
});

describe('waiting for the terrain art', () => {
  afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); vi.resetModules(); });
  async function start(stalled: (url: string) => boolean, delay = () => 0, engineLoaded = true) {
    const late: (() => void)[] = [];
    vi.useFakeTimers();
    vi.stubGlobal('Image', class {
      naturalWidth = 64; naturalHeight = 64; onload?: () => void;
      set src(url: string) {
        if (stalled(url)) { late.push(() => this.onload?.()); return; }
        const ms = delay();
        if (ms) setTimeout(() => this.onload?.(), ms);
        else queueMicrotask(() => this.onload?.());
      }
    });
    vi.resetModules();
    const art = await import('./terrainVariant');
    const { startArtClock } = await import('./artWait');
    if (engineLoaded) startArtClock();
    const ready = vi.fn();
    void art.terrainSpritesReady().then(ready);
    await vi.advanceTimersByTimeAsync(0);
    return { art, ready, late, startArtClock };
  }

  it('is ready as soon as every picture has loaded', async () => {
    const { art, ready } = await start(() => false);
    expect(ready).toHaveBeenCalledOnce();
    expect(art.isOrganic()).toBe(true);
  });

  it('keeps waiting for the painted forests while pictures still trickle in', async () => {
    let n = 0;
    const { art, ready } = await start(() => false, () => 20_000 * Math.ceil(++n / 20));
    await vi.advanceTimersByTimeAsync(ART_WAIT_MS * 3);
    expect(ready).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(ART_WAIT_MS * 20);
    expect(ready).toHaveBeenCalledOnce();
    expect(art.isOrganic()).toBe(true);
  });

  it('gives the pictures their 30 seconds after the engine, which can take the whole line until then', async () => {
    const { ready, startArtClock } = await start((url) => url.endsWith('/conifer-01.png'), undefined, false);
    await vi.advanceTimersByTimeAsync(ART_WAIT_MS * 5);
    expect(ready).not.toHaveBeenCalled();
    startArtClock();
    await vi.advanceTimersByTimeAsync(ART_WAIT_MS - 1);
    expect(ready).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(ready).toHaveBeenCalledOnce();
  });

  it('stops waiting for a picture whose request never answers, and draws the glyph forests', async () => {
    const { art, ready } = await start((url) => url.endsWith('/conifer-01.png') && !url.includes('/128/'));
    await vi.advanceTimersByTimeAsync(ART_WAIT_MS - 1);
    expect(ready).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(ready).toHaveBeenCalledOnce();
    expect(art.isOrganic()).toBe(false);
  });

  it('leaves out pieces that arrive after the map is drawn, so a Mine keeps its disc', async () => {
    const { late } = await start((url) => url.includes('/mine/'));
    await vi.advanceTimersByTimeAsync(ART_WAIT_MS);
    const { fieldsOnly } = await import('./improvementArt');
    expect(fieldsOnly('Quarry', false)).toBe(true);
    expect(fieldsOnly('Mine', false, false, 'Hills')).toBe(false);
    late.forEach((answer) => answer());
    await vi.advanceTimersByTimeAsync(0);
    expect(fieldsOnly('Mine', false, false, 'Hills')).toBe(false);
  });

  it('keeps the painted forests when only another picture stalls', async () => {
    const { art, ready } = await start((url) => url.includes('/rock/'));
    await vi.advanceTimersByTimeAsync(ART_WAIT_MS);
    expect(ready).toHaveBeenCalledOnce();
    expect(art.isOrganic()).toBe(true);
  });
});
