import { expect, it } from 'vitest';
import type { TileView } from '../types';
import { HEX_SIZE, HEX_W, centerX, centerY } from './grid';
import { buildRiverNetwork, riverCourse } from './riverArt';
import { ShoreField, type ShorePatch } from './shoreField';
import { leaks } from '../test/surfaceAudit';

const W = 12, H = 10;
const at = (c: number, r: number) => r * W + c;
const tile = (terrain: TileView['terrain'], river = 0): TileView =>
  ({ explored: true, visible: true, terrain, ruin: false, owner: null, river: river || undefined });
/** Land to the west, sea to the east, a river down to the coast and a one-hex island. */
function world() {
  const tiles = Array.from({ length: W * H }, (_, i) => {
    const c = i % W;
    return tile(c < 7 ? 'Plains' : c < 9 ? 'Coast' : 'Ocean');
  });
  tiles[at(9, 4)] = tile('Grassland');
  for (let r = 2; r < 5; r++) {
    tiles[at(4, r)].river = 1 << 0;
    tiles[at(5, r)].river = 1 << 3;
  }
  tiles[at(5, 5)] = tile('Coast');
  return { width: W, height: H, tiles };
}
const hide = (t: TileView): TileView => ({ ...t, explored: false, visible: false, terrain: null, river: undefined });
function canvas(field: ShoreField) {
  const [w, h] = field.size, all = new Uint8Array(w * h * 4);
  return {
    all,
    add: (patches: ShorePatch[]) => {
      for (const p of patches) for (let y = 0; y < p.h; y++) all.set(p.bytes.subarray(y * p.w * 4, (y + 1) * p.w * 4), ((p.y + y) * w + p.x) * 4);
      return patches;
    },
    read: (x: number, y: number) => all.subarray((Math.floor((y + HEX_SIZE) / 2) * w + Math.floor((x + HEX_W / 2) / 2)) * 4).subarray(0, 4),
  };
}
function whole(view: ReturnType<typeof world>, towns?: ReadonlySet<number>) {
  const field = new ShoreField(W, H), c = canvas(field);
  c.add(field.update(view, towns));
  return c;
}

it('keeps every tile on its own side of the shore, down to one-hex islands and straits', () => {
  const view = world();
  view.tiles[at(2, 7)] = tile('Coast');
  const { read } = whole(view);
  view.tiles.forEach((t, i) => {
    const inland = read(centerX(i, W), centerY(i, W))[0] - 128;
    const sea = t.terrain === 'Coast' || t.terrain === 'Ocean';
    expect(sea ? inland < 0 : inland > 0, `${t.terrain} ${i % W},${Math.floor(i / W)}: ${inland}`).toBe(true);
  });
});

it('puts the river under the course the painted map draws, as wide as it is there', () => {
  const view = world();
  const { read } = whole(view);
  const curves = buildRiverNetwork(view)!.curves;
  expect(curves.length).toBeGreaterThan(2);
  for (const p of curves.flatMap(riverCourse)) {
    const [, inside] = read(p.x, p.y);
    // The texel's centre can lie up to 1.42 units off the line.
    expect((inside - 128) / 16).toBeGreaterThan(p.half - 1.5);
  }
});

it('repaints only what a reveal changes, and ends where a fresh map would', () => {
  const full = world(), start = { ...full, tiles: full.tiles.map((t, i) => (i % W > 3 && Math.floor(i / W) < 6 ? hide(t) : t)) };
  const field = new ShoreField(W, H), c = canvas(field);
  c.add(field.update(start));
  const seen = { ...start, tiles: start.tiles.slice() };
  for (const i of [at(4, 2), at(5, 2), at(8, 4), at(9, 4), at(5, 5), at(4, 4), at(11, 0)]) {
    seen.tiles = seen.tiles.slice();
    seen.tiles[i] = full.tiles[i];
    const patches = c.add(field.update(seen));
    expect(patches.reduce((n, p) => n + p.w * p.h, 0)).toBeLessThan(field.size[0] * field.size[1] / 2);
    expect(Buffer.compare(c.all, whole(seen).all), `after tile ${i}`).toBe(0);
  }
  expect(field.update(seen)).toEqual([]);
});

it('ends where a fresh map would after any run of changes', () => {
  let view = world(), dice = 9;
  const roll = (n: number) => (dice = (dice * 48271) % 2147483647) % n;
  const field = new ShoreField(W, H), c = canvas(field);
  c.add(field.update(view));
  for (let step = 0; step < 60; step++) {
    const tiles = view.tiles.slice();
    for (let k = roll(3); k >= 0; k--) {
      const i = roll(W * H), river = tiles[i].river ?? 0;
      tiles[i] = [hide(tiles[i]), { ...tiles[i], visible: false }, tile('Ocean'), tile('Coast', river),
        tile('Plains', river), tile('Forest', roll(64))][roll(6)];
    }
    view = { ...view, tiles };
    c.add(field.update(view));
    expect(Buffer.compare(c.all, whole(view).all), `step ${step}`).toBe(0);
  }
});

it('never tells unexplored water or an unexplored river apart from plain unknown', () => {
  const view = world();
  view.tiles = view.tiles.map((t, i) => (i % W > 3 ? { ...t, explored: false, visible: false } : t));
  const blank = { ...view, tiles: view.tiles.map((t) => (t.explored ? t : hide(t))) };
  expect(Buffer.compare(whole(view).all, whole(blank).all)).toBe(0);
});

it('passes the audit of what an upload may show, which finds a hidden river, shore or deep', () => {
  const view = world();
  view.tiles = view.tiles.map((t, i) => (i % W > 6 ? hide(t) : t));
  const sent = (from: typeof view) => {
    const field = new ShoreField(W, H);
    return leaks(view as never, 'update_shores', [new Uint32Array(field.size), ...field.update(from).flatMap((p) => [new Uint32Array([p.x, p.y, p.w, p.h]), p.bytes])]);
  };
  const edit = (i: number, t: Partial<TileView>) => sent({ ...view, tiles: view.tiles.map((u, k) => (k === i ? { ...u, explored: true, ...t } : u)) });
  expect(sent(view)).toEqual([]);
  expect(edit(at(9, 4), { terrain: 'Plains', river: 1 }).join()).toMatch(/river/);
  expect(edit(at(9, 4), { terrain: 'Coast' }).join()).toMatch(/shore/);
  expect(edit(at(9, 4), { terrain: 'Ocean' }).join()).toMatch(/depth/);
});

it('bends a river round a town the seat knows, and leaves the rest of the map alone', () => {
  const view = world(), town = at(4, 3), plain = whole(view), field = new ShoreField(W, H), c = canvas(field);
  c.add(field.update(view));
  const patches = c.add(field.update(view, new Set([town])));
  expect(patches.reduce((n, p) => n + p.w * p.h, 0)).toBeLessThan(field.size[0] * field.size[1] / 4);
  const wet: number[] = [], x0 = centerX(town, W), y0 = centerY(town, W), [w, h] = field.size;
  let moved = 0;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = (y * w + x) * 4, r = Math.hypot((x + 0.5) * 2 - HEX_W / 2 - x0, (y + 0.5) * 2 - HEX_SIZE - y0);
    if (c.all[i + 1] > 128) wet.push(r);
    if (Buffer.compare(c.all.subarray(i, i + 4), plain.all.subarray(i, i + 4))) { moved++; expect(r).toBeLessThan(60); }
  }
  expect(moved).toBeGreaterThan(0);
  // The river still passes, outside the largest town at 30.1 units and the board's own wider bank.
  expect(Math.min(...wet)).toBeGreaterThan(30.1);
  expect(Math.min(...wet)).toBeLessThan(40);
  // The same as a map that always had the town, and as before once it is gone.
  const born = new ShoreField(W, H), b = canvas(born);
  b.add(born.update(view, new Set([town])));
  expect(Buffer.compare(c.all, b.all)).toBe(0);
  c.add(field.update(view));
  expect(Buffer.compare(c.all, plain.all)).toBe(0);
  // A town with no river near it asks for nothing.
  expect(field.update(view, new Set([at(1, 8)]))).toEqual([]);
});

// A hex at the edge of the map also decides the depth of the sea past it.
it.each([
  ['west', [0, 4], [0, 6]], ['east', [11, 5], [11, 7]], ['north', [4, 0], [6, 0]], ['south', [4, 9], [6, 9]],
])('paints the same sea at the %s edge in whichever order it was explored', (_, a, b) => {
  const spots = [a, b].map(([c, r]) => at(c, r));
  const sea = (known: number[]) => ({
    width: W, height: H,
    tiles: Array.from({ length: W * H }, (_, i) => spots.includes(i) ? known.includes(i) ? tile('Ocean') : hide(tile('Ocean')) : tile('Coast')),
  });
  const fresh = whole(sea(spots)).all;
  for (const first of spots) {
    const field = new ShoreField(W, H), c = canvas(field);
    for (const known of [[], [first], spots]) c.add(field.update(sea(known)));
    expect(Buffer.compare(c.all, fresh), `${first} first`).toBe(0);
  }
});

it('ends with the rivers of a fresh map after any run of towns and rivers that come and go', () => {
  let view = world(), dice = 5;
  const roll = (n: number) => (dice = (dice * 48271) % 2147483647) % n;
  const field = new ShoreField(W, H), c = canvas(field), rivers = (all: Uint8Array) => all.filter((_, i) => i % 2 === 1);
  for (let step = 0; step < 60; step++) {
    const tiles = view.tiles.slice(), i = roll(W * H);
    tiles[i] = roll(4) ? tile('Plains', roll(64)) : hide(tiles[i]);
    view = { ...view, tiles };
    const towns = new Set(Array.from({ length: roll(3) }, (_, k) => at(2 + 4 * k, 1 + roll(H - 2))));
    c.add(field.update(view, towns));
    const fresh = whole(view, towns).all;
    expect(Buffer.compare(rivers(c.all), rivers(fresh)), `step ${step}`).toBe(0);
    // Clear of the sea, the water also runs the same way.
    const turned = fresh.findIndex((v, i) => i % 4 === 2 && v !== c.all[i] && fresh[i - 1] > 128 - 32 && fresh[i - 2] > 160);
    expect(turned, `the way a river runs at step ${step}`).toBe(-1);
  }
});
