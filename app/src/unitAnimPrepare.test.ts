// The first volley of a turn plays only after its attackers' sprite sheets are decoded (#1312).
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { observerAnimElapsedMs } from './observer';

type Settle = { resolve: () => void; reject: () => void };

/** A stand-in for the browser image: it is drawable only once `decode()` settles successfully. */
function fakeImageClass(fetched: string[], pending: Map<string, Settle>) {
  return class FakeImage {
    complete = false;
    naturalWidth = 0;
    naturalHeight = 0;
    onload: (() => void) | null = null;
    private url = '';
    set src(v: string) { this.url = v; fetched.push(v); }
    get src() { return this.url; }
    decode(): Promise<void> {
      return new Promise<void>((resolve, reject) => {
        const name = this.url.split('/').pop() ?? this.url;
        pending.set(name, {
          resolve: () => { this.complete = true; this.naturalWidth = 1024; this.naturalHeight = 256; resolve(); },
          reject: () => { this.complete = true; reject(new Error('EncodingError')); },
        });
      });
    }
  };
}

const sheetName = (url: string) => url.split('/').pop() ?? url;

describe('preparing attack sheets before the first volley', () => {
  let fetched: string[];
  let pending: Map<string, Settle>;
  beforeEach(() => {
    vi.resetModules();
    fetched = [];
    pending = new Map();
    vi.stubGlobal('Image', fakeImageClass(fetched, pending));
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  const keshig = { kind: 'Cataphract' as const, faction: 'Mongols' as const, barbarian: false };
  const cannon = { kind: 'FieldCannon' as const, faction: undefined, barbarian: false };

  it('lists only the sheets the attackers will draw, and none when sprites are off', async () => {
    const { pendingAttackSheets } = await import('./unitAnim');
    expect(pendingAttackSheets([{ ...keshig, attackKind: 'ranged' }, { ...cannon, attackKind: 'ranged' }], 'painterly'))
      .toEqual(['keshig-attack-sheet.webp', 'field-cannon-attack-sheet.webp']);
    // Keshig's bow sheet is ranged-only: a melee charge must not fetch it.
    expect(pendingAttackSheets([{ ...keshig, attackKind: 'melee' }], 'painterly')).toEqual([]);
    expect(pendingAttackSheets([{ ...keshig, attackKind: 'ranged' }], 'off')).toEqual([]);
    expect(fetched).toEqual([]);
  });

  it('resolves once every sheet is decoded, and the contact frame is drawable from the first frame', async () => {
    const { pendingAttackSheets, prepareUnitAnimSheets, unitAnimFrame } = await import('./unitAnim');
    const sheets = pendingAttackSheets([{ ...keshig, attackKind: 'ranged' }, { ...cannon, attackKind: 'ranged' }], 'painterly');
    let done = false;
    const ready = prepareUnitAnimSheets(sheets, 'painterly', 10_000).then(() => { done = true; });
    expect(fetched.map(sheetName).sort()).toEqual(['field-cannon-attack-sheet.webp', 'keshig-attack-sheet.webp']);
    // Before decoding, playback would have drawn the static miniature for the release frame.
    expect(unitAnimFrame('Cataphract', 'Mongols', { cycle: 'attack', facing: 'se', elapsedMs: 0 }, 'painterly')).toBeNull();
    pending.get('keshig-attack-sheet.webp')!.resolve();
    await Promise.resolve();
    expect(done).toBe(false);
    pending.get('field-cannon-attack-sheet.webp')!.resolve();
    await ready;
    expect(pendingAttackSheets([{ ...keshig, attackKind: 'ranged' }, { ...cannon, attackKind: 'ranged' }], 'painterly')).toEqual([]);
    // Keshig's contact frame is 3 at 8 fps: 3.5 frames after the clock's anchor.
    const frame = unitAnimFrame('Cataphract', 'Mongols', { cycle: 'attack', facing: 'se', elapsedMs: 3.5 / 8 * 1000 }, 'painterly');
    expect(frame?.sx).toBe(3 * frame!.meta.cell[0]);
  });

  it('never holds the turn: a failed sheet resolves at once and a stalled one after the timeout', async () => {
    vi.useFakeTimers();
    const { prepareUnitAnimSheets, unitAnimFrame } = await import('./unitAnim');
    let failed = false;
    void prepareUnitAnimSheets(['keshig-attack-sheet.webp'], 'painterly', 1500).then(() => { failed = true; });
    pending.get('keshig-attack-sheet.webp')!.reject();
    await vi.advanceTimersByTimeAsync(0);
    expect(failed).toBe(true);
    // The failed sheet falls back to the static miniature.
    expect(unitAnimFrame('Cataphract', 'Mongols', { cycle: 'attack', facing: 'se', elapsedMs: 0 }, 'painterly')).toBeNull();

    let stalled = false;
    void prepareUnitAnimSheets(['field-cannon-attack-sheet.webp'], 'painterly', 1500).then(() => { stalled = true; });
    await vi.advanceTimersByTimeAsync(1499);
    expect(stalled).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(stalled).toBe(true);
  });

  it('a held playback clock stays at its first frame until it is released', () => {
    expect(observerAnimElapsedMs({ start: 1000, hold: true }, 1800)).toBe(0);
    expect(observerAnimElapsedMs({ start: 1000, offset: 120, hold: true }, 1800)).toBe(120);
    expect(observerAnimElapsedMs({ start: 1000 }, 1800)).toBe(800);
  });
});
