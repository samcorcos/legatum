import { describe, expect, it } from 'vitest';
import { airLabelLayout, airRings, drawAirLabels } from './airOverlay';
import { HEX_SIZE } from './grid';

describe('air range label placement', () => {
  it('prefers the next bearing to a unit, but keeps the original when surrounded', () => {
    const ov = { center: { q: 0, r: 0 }, rings: airRings(['Bomber']), candidates: [], pickKind: null, hover: null };
    const layout = (units: { x: number; y: number; w: number; h: number }[]) =>
      airLabelLayout(ov, (x, y) => ({ x: 600 + x * 0.6, y: 450 + y * 0.6 }), () => 110, { w: 1200, h: 900 }, [], undefined, units);
    const [first] = layout([]);
    const [next] = layout([{ x: first.x - 8, y: first.y - 8, w: 16, h: 16 }]);
    expect(next.x).toBeCloseTo(1200 - first.x);
    expect(next.y).toBeCloseTo(first.y);
    expect(layout([{ x: 0, y: 0, w: 1200, h: 900 }])).toEqual([first]);
  });

  it('keeps the Fighter text off a Spearman between the side panels at 1000×600', () => {
    const ov = { center: { q: 0, r: 0 }, rings: airRings(['Fighter']), candidates: [], pickKind: null, hover: null };
    const panels = [{ x: 0, y: 0, w: 340, h: 600 }, { x: 680, y: 0, w: 320, h: 600 }];
    const [label] = airLabelLayout(ov, (x, y) => ({ x: 157 + x, y: 354 + y }), () => 253,
      { w: 1000, h: 600 }, panels, undefined, [{ x: 446, y: 330, w: 48, h: 60 }]);
    expect(label.y + 9 <= 330 || label.y - 9 >= 390).toBe(true);
    expect(label.x - label.w / 2).toBeGreaterThanOrEqual(340);
  });

  it('keeps five ring labels clear of banners, panels and one another at both review sizes', () => {
    const rings = airRings(['Fighter', 'StealthFighter', 'JetBomber', 'JetFighter', 'Biplane']);
    expect(rings).toHaveLength(5);
    expect(airRings(['StealthBomber'])).toEqual([]);
    for (const [w, h] of [[1000, 600], [1440, 900]]) {
      const avoid = [
        { x: w / 2 - 105, y: h / 2 - 68, w: 210, h: 45 },
        { x: w / 2 + 75, y: h / 2 + 25, w: 150, h: 45 },
        { x: w - 190, y: 55, w: 190, h: h - 55 },
      ];
      const placed = airLabelLayout({ center: { q: 0, r: 0 }, rings, candidates: [], pickKind: null, hover: null },
        (x, y) => ({ x: w / 2 + x * 0.65, y: h / 2 + y * 0.65 }), (label) => label.length * 6, { w, h }, avoid);
      expect(airLabelLayout({ center: { q: 0, r: 0 }, rings, candidates: [], pickKind: null, hover: null },
        (x, y) => ({ x: w / 2 + x * 0.65, y: h / 2 + y * 0.65 }), (label) => label.length * 6, { w, h }, avoid, undefined,
        [{ x: 0, y: 0, w, h }])).toEqual(placed);
      expect(placed, `${w}x${h}: all rings should be labelled`).toHaveLength(5);
      for (const [i, p] of placed.entries()) {
        const box = { x: p.x - p.w / 2, y: p.y - 9, w: p.w, h: 18 };
        expect(box.x).toBeGreaterThanOrEqual(0);
        expect(box.x + box.w).toBeLessThanOrEqual(w);
        expect(box.y).toBeGreaterThanOrEqual(0);
        expect(box.y + box.h).toBeLessThanOrEqual(h);
        for (const other of [...avoid, ...placed.slice(0, i).map((q) => ({ x: q.x - q.w / 2, y: q.y - 9, w: q.w, h: 18 }))]) {
          expect(box.x + box.w <= other.x || other.x + other.w <= box.x || box.y + box.h <= other.y || other.y + other.h <= box.y).toBe(true);
        }
      }
    }
  });

  it('hands back the plates it drew, so the compass keeps clear of them (#2805)', () => {
    const boxes: number[][] = [];
    const ctx = { save() {}, restore() {}, beginPath() {}, fill() {}, stroke() {}, fillText() {}, rect: (...box: number[]) => { boxes.push(box); }, measureText: (t: string) => ({ width: t.length * 6 }) } as unknown as CanvasRenderingContext2D;
    const plates = drawAirLabels(ctx, { center: { q: 0, r: 0 }, rings: airRings(['Bomber', 'Fighter']), candidates: [], pickKind: null, hover: null },
      (x, y) => ({ x: 500 + x, y: 300 + y }), '#345678', 'sans-serif', { w: 1000, h: 600 });
    expect(plates).toHaveLength(2);
    expect(plates.map((p) => [Math.round(p.x) + 0.5, Math.round(p.y) + 0.5, p.w, p.h])).toEqual(boxes);
  });

  it('never puts a label on the base city tile, even zoomed in with every ring off screen (train-1102 review)', () => {
    const rings = airRings(['Fighter', 'StealthFighter']);
    for (const [w, h] of [[1000, 600], [1440, 900]]) for (const zoom of [1, 1.5, 2, 3, 4]) {
      const toScreen = (x: number, y: number) => ({ x: w / 2 + x * zoom, y: h / 2 + y * zoom });
      // The sidebar on the right and the base city's banner just above its tile.
      const avoid = [{ x: w - 370, y: 0, w: 370, h }, { x: w / 2 - 120, y: h / 2 - 1.3 * HEX_SIZE * zoom, w: 240, h: 30 }];
      const placed = airLabelLayout({ center: { q: 0, r: 0 }, rings, candidates: [], pickKind: null, hover: null },
        toScreen, (label) => label.length * 6, { w, h }, avoid);
      expect(placed.length).toBeGreaterThan(0);
      const a = toScreen(-HEX_SIZE, -HEX_SIZE), b = toScreen(HEX_SIZE, HEX_SIZE);
      for (const p of placed) {
        const box = { x: p.x - p.w / 2, y: p.y - 9, w: p.w, h: 18 };
        expect(box.x + box.w <= a.x || b.x <= box.x || box.y + box.h <= a.y || b.y <= box.y, `${w}x${h} zoom ${zoom}: ${p.ring.label}`).toBe(true);
      }
    }
  });
});
