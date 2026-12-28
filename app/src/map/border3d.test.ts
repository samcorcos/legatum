import { expect, it, vi } from 'vitest';
import type { PlayerView } from '../types';
import { drawTargets } from './render';
import { ATLAS } from './style';
import { TerrainCache } from './terrain';

// The renderer keeps the wash off bare rock itself, so the page gives a mountain's foot the same as any land.
it('draws the same lines and bands on the 3D table as on the painted map, in the same strength, and a lighter wash, on mountains too', () => {
  class Trace { hexes = 0; lines = 0; moveTo() {} lineTo() { this.lines++; } closePath() { this.hexes++; } }
  vi.stubGlobal('Path2D', Trace);
  try {
    const marks = (marksOnly: boolean, zoom: number) => {
      const drawn: unknown[][] = [];
      const g = {
        fillStyle: '', strokeStyle: '', lineWidth: 0, globalAlpha: 1, save() {}, restore() {}, setLineDash(d: number[]) { drawn.push(d); },
        clip(area: Trace) { drawn.push(['clip', area.hexes]); },
        fill(area: Trace) { drawn.push(['fill', this.fillStyle, area.hexes]); },
        stroke(path: Trace) { drawn.push([this.strokeStyle, this.lineWidth, this.globalAlpha, path.lines]); },
      };
      const cache = Object.assign(Object.create(TerrainCache.prototype), {
        variant: 'c', marksOnly, style: ATLAS, w: 3, h: 1, ownerOf: (i: number) => [0, 1, null][i], unmet: new Set([1]),
        tiles: [{ explored: true, visible: true, terrain: 'Mountains' }, { explored: true, visible: false }, { explored: true, visible: true }],
      });
      cache.drawTerritory(g, [0, 1, 2], 0, 0, zoom * 2, 1 / zoom);
      return drawn;
    };
    for (const zoom of [0.4, 1.25, 2.4, 4.8]) {
      const painted = marks(false, zoom), table = marks(true, zoom);
      const wash = (d: unknown[]) => d[0] === 'fill' ? [d[0], String(d[1]).replace(/[\d.]+\)$/, ''), d[2]] : d;
      expect(table.map(wash)).toEqual(painted.map(wash));
      expect(table.filter((d) => d[0] === 'fill').every((d) => String(d[1]).endsWith(',0.12)'))).toBe(true);
      // Each country's wash covers its one hex, the mountain as well, and nothing cuts an owner's band back to less.
      expect(table.filter((d) => d[0] === 'fill').map((d) => d[2])).toEqual([1, 1]);
      expect(table.filter((d) => d[0] === 'clip').map((d) => d[1])).toEqual([1, 1]);
    }
  } finally {
    vi.unstubAllGlobals();
  }
});

it('washes a country\'s sea more lightly than its land on the 3D table, so shallows never look deep', () => {
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} closePath() {} });
  try {
    const washes = (marksOnly: boolean) => {
      const fills: number[] = [];
      const g = {
        fillStyle: '', save() {}, restore() {}, clip() {}, setLineDash() {}, stroke() {},
        fill() { fills.push(Number(/([\d.]+)\)$/.exec(this.fillStyle)![1])); },
      };
      const cache = Object.assign(Object.create(TerrainCache.prototype), {
        variant: 'c', marksOnly, style: ATLAS, w: 2, h: 1, ownerOf: () => 0, unmet: new Set(),
        tiles: [{ terrain: 'Plains', explored: true, visible: true }, { terrain: 'Coast', explored: true, visible: true }],
      });
      cache.drawTerritory(g, [0, 1], 0, 0, 2.5, 0.8);
      return fills;
    };
    expect(washes(false)).toEqual([ATLAS.borders.c.tint]);
    expect(washes(true)).toEqual([0.063, 0.12]);
  } finally {
    vi.unstubAllGlobals();
  }
});

it('outlines woods, hills and ranges over the 3D surface, but not the edges of sight and of known land', () => {
  vi.stubGlobal('Path2D', class { lines = 0; moveTo() {} lineTo() { this.lines++; } });
  try {
    const strokes: [unknown, unknown][] = [];
    const g = {
      canvas: { width: 800, height: 600 }, strokeStyle: '' as unknown, lineWidth: 0, globalAlpha: 1, lineCap: '', lineJoin: '',
      save() {}, restore() {}, setTransform() {}, translate() {}, clearRect() {}, beginPath() {}, moveTo() {}, lineTo() {},
      setLineDash() {}, fill() {}, stroke(path?: { lines: number }) { if (path?.lines !== 0) strokes.push([this.strokeStyle, this.globalAlpha]); },
    };
    const tile = (terrain: string, over = {}) => ({ terrain, explored: true, visible: true, river: 0, ...over });
    const seat = (tiles: object[]) => ({ width: 5, height: 1, tiles, cities: [], improvements: [], players: [], finished: true });
    const cache = Object.assign(Object.create(TerrainCache.prototype), {
      variant: 'c', marksOnly: true, style: ATLAS, w: 5, h: 1, dpr: 1, regions: null, hold: { towns: new Set() },
      tiles: [], cityAt: new Map(), drawTowns: vi.fn(), drawTerritory: vi.fn(),
    });
    const drawn = (tiles: object[]) => {
      strokes.length = 0;
      cache.update(seat(tiles), 1);
      cache.drawMarks(g, { x: 110, y: 0, zoom: 1.25 }, 800, 600);
      return strokes.map(([ink, alpha]) => `${ink} ${alpha}`);
    };
    const cased = (inks: string[]) => inks.filter((i) => i.startsWith(ATLAS.tableGridArt.dark) || i.startsWith(ATLAS.tableGridArt.light));
    const open = drawn(['Plains', 'Plains', 'Plains', 'Plains', 'Plains'].map((t) => tile(t)));
    expect(cased(open)).toEqual([]);
    // The same map object again after a wood is found: the outline follows what is known.
    const wood = drawn(['Plains', 'Forest', 'Plains', 'Plains', 'Plains'].map((t) => tile(t)));
    expect(cased(wood).length).toBeGreaterThan(0);
    const past = drawn([tile('Plains'), tile('Forest', { visible: false }), tile('Forest', { visible: false }), tile('Plains'), tile('Plains', { explored: false, visible: false })]);
    // Remembered woods show their outline through the wash.
    expect(cased(past).some((i) => i.endsWith(` ${1 - ATLAS.fog.alpha}`))).toBe(true);
    // No thin hex line runs along the edge of sight or of known land: the fog there is soft.
    for (const edge of [ATLAS.fog.edge, ATLAS.unexploredEdge]) expect(past.some((i) => i.startsWith(edge))).toBe(false);
  } finally {
    vi.unstubAllGlobals();
  }
});

it('marks targets in a wood more strongly on the 3D table, and nowhere else', () => {
  const view = { width: 4, height: 1, tiles: ['Plains', 'Forest', 'Plains', 'Forest'].map((terrain) => ({ terrain })) } as unknown as PlayerView;
  const at = (q: number) => ({ q, r: 0 });
  const drawn = (table: boolean) => {
    const marks: string[] = [];
    const g = { fillStyle: '', strokeStyle: '', lineWidth: 0, beginPath() {}, moveTo() {}, lineTo() {}, closePath() {}, setLineDash() {}, fill() { marks.push(this.fillStyle); }, stroke() { marks.push(this.strokeStyle); } };
    drawTargets(g as unknown as CanvasRenderingContext2D, view, { valid: [at(0), at(1)], blocked: [at(2), at(3)] }, ATLAS, 1, table);
    return marks;
  };
  const open = ['rgba(163,57,42,0.16)', 'rgba(163,57,42,0.6)', ATLAS.tone.wash, ATLAS.tone.attackWash];
  expect(drawn(false)).toEqual(open);
  expect(drawn(true)).toEqual([...open.slice(0, 2), 'rgba(163,57,42,0.5)', ATLAS.ink.attack, ...open.slice(2), ATLAS.tone.woodWash, ATLAS.tone.woodDash]);
});
