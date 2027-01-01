import { afterEach, describe, expect, it, vi } from 'vitest';
import { LANE_WAIT_MS, inFlightWarmCount, queueWarm, smallArtUrls, warmImages } from './artWarm';

afterEach(() => { vi.unstubAllGlobals(); vi.useRealTimers(); });

describe('background fetch of the small paintings', () => {
  it('fetches the setup screen’s backdrop from the title screen, before its portraits', async () => {
    vi.resetModules();
    const asked: string[] = [];
    vi.stubGlobal('Image', class { onload?: () => void; decoding = ''; set src(v: string) { asked.push(v); setTimeout(() => this.onload?.(), 0); } });
    (await import('./artWarm')).warmSetupArt();
    await vi.waitFor(() => expect(asked.length).toBe(3));
    expect(asked[0]).toContain('setup-backdrop');
  });

  it('lists only the small files: unit cards and thumbs, unlock and resource paintings at 64 px', () => {
    const urls = smallArtUrls();
    expect(urls.length).toBeGreaterThan(150);
    for (const url of urls) expect(url, url).toMatch(/-(64|card)[.-]/);
    expect(new Set(urls).size).toBe(urls.length);
  });

  it('fetches every file, four at a time, survives a file that fails, and releases image references on settle', async () => {
    let open = 0, most = 0;
    const made: { src: string; onload?: () => void; onerror?: () => void }[] = [];
    vi.stubGlobal('Image', class {
      onload?: () => void; onerror?: () => void; decoding = ''; private url = '';
      get src() { return this.url; }
      set src(v: string) { this.url = v; open++; most = Math.max(most, open); made.push(this); setTimeout(() => { open--; (v.includes('bad') ? this.onerror : this.onload)?.(); }, 1); }
    });
    const urls = Array.from({ length: 11 }, (_, i) => (i === 3 ? 'bad.png' : `a${i}.png`));
    await warmImages(urls, (cb) => setTimeout(cb, 0));
    expect(made.map((m) => m.src).sort()).toEqual([...urls].sort());
    expect(most).toBeLessThanOrEqual(4);
    expect(inFlightWarmCount()).toBe(0);
  });

  it('resolves cleanly without throwing if Image is removed before a deferred callback fires', async () => {
    let scheduled: (() => void) | undefined;
    const done = warmImages(['a.png', 'b.png'], (cb) => { scheduled = cb; });
    vi.stubGlobal('Image', undefined);
    scheduled?.();
    await expect(done).resolves.toBeUndefined();
    expect(inFlightWarmCount()).toBe(0);
  });

  it('starts the next set after the lane wait even when a request in the set before it never settles', async () => {
    vi.useFakeTimers();
    const asked: string[] = [];
    vi.stubGlobal('Image', class {
      onload?: () => void; onerror?: () => void; decoding = '';
      set src(v: string) { asked.push(v); if (!v.startsWith('stall')) setTimeout(() => this.onload?.(), 1); }
    });
    queueWarm(['stall-tree.png', 'tree.png'], 2, (cb) => setTimeout(cb, 0));
    queueWarm(['plate.png'], 4, (cb) => setTimeout(cb, 0));
    await vi.advanceTimersByTimeAsync(LANE_WAIT_MS - 100);
    expect(asked).toEqual(['stall-tree.png', 'tree.png']);
    await vi.advanceTimersByTimeAsync(200);
    expect(asked).toContain('plate.png');
  });
});
