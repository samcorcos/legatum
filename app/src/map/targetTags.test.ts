// Target tags (issue 2112): what a tap would attack is what gets a tag, and each tag reads the shared forecast model.
import { describe, expect, it, vi } from 'vitest';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { BattleForecast, Order, PlayerView, UnitView } from '../types';
import { drawTargetTags, landTargets, MAX_TAGS, placeTags, tagParts, unitTags, warForecast, type DrawnTag } from './targetTags';

const at = (q: number, r: number) => ({ q, r });
const hit = (dealt: number, win = 0): BattleForecast => ({
  attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 30, parts: [] }, win_chance: win, loss_chance: 0,
  expected_damage_to_attacker: 0, expected_damage_to_defender: dealt, attacker_hp: 100, defender_hp: 100, ranged: true,
});

describe('target tags', () => {
  it('a unit that fights at range tags what it can shoot in range, cities included, never a friend or what is out of range', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', at(6, 5));
    const near = addUnit(v, 2, 'Spearman', at(8, 5));
    addUnit(v, 2, 'Spearman', at(12, 5));
    addUnit(v, 1, 'Spearman', at(7, 5));
    const city = addCity(v, 2, 'Nicaea', at(6, 7));
    const targets = landTargets(v, archer);
    expect(targets.map((t) => t.at)).toEqual(expect.arrayContaining([near.pos, city.pos]));
    expect(targets).toHaveLength(2);
    expect(targets.every((t) => t.mode === 'Ranged')).toBe(true);
  });

  it('a melee unit tags what it can reach this turn; a unit of someone else, or a locked garrison, tags nothing', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', at(6, 5));
    const near = addUnit(v, 2, 'Archer', at(7, 5));
    addUnit(v, 2, 'Archer', at(14, 5));
    expect(landTargets(v, spear)).toEqual([{ at: near.pos, mode: 'Melee' }]);
    expect(landTargets(v, { ...spear, owner: 2 })).toEqual([]);
    expect(landTargets(v, { ...spear, occupation_lock: 3 } as typeof spear)).toEqual([]);
  });

  it('each tag is the forecast in a few characters, nearest first, capped, and a target core cannot forecast has none', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', at(6, 5));
    const a = addUnit(v, 2, 'Spearman', at(7, 5));
    const b = addUnit(v, 2, 'Spearman', at(8, 5));
    addUnit(v, 2, 'Spearman', at(6, 6));
    const forecast = vi.fn((_u: number, h: { q: number; r: number }) => (h.q === 7 ? hit(100, 100) : h.q === 8 ? hit(30) : null));
    const tags = unitTags(v, archer, [], forecast);
    expect(tags).toEqual([{ hex: a.pos, text: '−100 ✕', tone: 'kill' }, { hex: b.pos, text: '−30', tone: 'hit' }]);
    expect(forecast).toHaveBeenCalledTimes(3);
    expect(MAX_TAGS).toBeLessThanOrEqual(12);
  });

  it('a tag sits above its hex, above a city banner so the name reads, and out from under the chrome', () => {
    const screen = (h: { q: number; r: number }) => ({ x: h.q * 100, y: 300 });
    // Plain hex: above it.
    expect(placeTags([{ hex: at(2, 0), w: 40 }], screen, 30, { banners: [], keepOut: [] })[0]).toEqual({ x: 200, y: 300 - 30 * 0.92 });
    // A city: above its banner's top edge.
    const banner = { hex: at(2, 0), box: { left: 160, right: 240, top: 240, bottom: 270 } };
    expect(placeTags([{ hex: at(2, 0), w: 40 }], screen, 30, { banners: [banner], keepOut: [] })[0]).toEqual({ x: 200, y: 228 });
    // Under a medallion: below the hex instead.
    const medallion = { left: 150, right: 250, top: 200, bottom: 290 };
    expect(placeTags([{ hex: at(2, 0), w: 40 }], screen, 30, { banners: [], keepOut: [medallion] })[0]).toEqual({ x: 200, y: 300 + 30 * 0.62 });
    // Nowhere clear of the chrome: not drawn.
    expect(placeTags([{ hex: at(2, 0), w: 40 }], screen, 30, { banners: [], keepOut: [{ left: 0, right: 1000, top: 0, bottom: 1000 }] })[0]).toBeNull();
  });

  it('a target beside a city never covers its banner: the tag goes just above or below the banner instead', () => {
    const screen = (h: { q: number; r: number }) => ({ x: h.q * 100, y: 300 });
    const overlaps = (s: { x: number; y: number } | null, k: { left: number; right: number; top: number; bottom: number }, w = 40) =>
      !!s && s.x - w / 2 < k.right && k.left < s.x + w / 2 && s.y - 10 < k.bottom && k.top < s.y + 10;
    // A neighbouring city's wide banner lies across both targets' hexes, so above, below and beside each hex all hit it.
    const banner = { hex: at(2, 1), box: { left: 50, right: 350, top: 280, bottom: 320 } };
    const two = placeTags([{ hex: at(2, 0), w: 40 }, { hex: at(3, 0), w: 40 }], screen, 30, { banners: [banner], keepOut: [] });
    expect(two).toEqual([{ x: 200, y: 268 }, { x: 300, y: 268 }]);
    expect(two.some((s) => overlaps(s, banner.box))).toBe(false);
    // Crowded: with below the banner under the chrome and wide tags, a second tag on the same hex overlaps the first tag, never the banner.
    const chrome = { left: 0, right: 1000, top: 322, bottom: 1000 };
    const crowd = placeTags([{ hex: at(2, 0), w: 120 }, { hex: at(2, 0), w: 120 }], screen, 30, { banners: [banner], keepOut: [chrome] });
    expect(crowd).toEqual([{ x: 200, y: 268 }, { x: 200, y: 268 }]);
    expect(crowd.some((s) => overlaps(s, banner.box, 120))).toBe(false);
  });
});

describe('drawing a tag', () => {
  /** A canvas that records what is drawn; each letter is 6 px wide. */
  const record = () => {
    const words: { text: string; x: number }[] = [], strokes: { x: number; y: number }[][] = [], fills: { x: number; y: number }[][] = [];
    let path: { x: number; y: number }[] = [];
    const point = (x: number, y: number) => { path.push({ x, y }); };
    const ctx = {
      save() {}, restore() {}, roundRect() {}, closePath() {},
      beginPath() { path = []; }, moveTo: point, lineTo: point,
      fill() { if (path.length) fills.push(path); }, stroke() { if (path.length) strokes.push(path); },
      measureText: (t: string) => ({ width: t.length * 6 }), fillText: (text: string, x: number) => { words.push({ text, x }); },
    } as unknown as CanvasRenderingContext2D;
    return { ctx, words, strokes, fills };
  };
  const draw = (tag: Omit<DrawnTag, 'hex'>) => {
    const r = record();
    drawTargetTags(r.ctx, [{ hex: at(0, 0), ...tag }], () => ({ x: 100, y: 100 }), 30, 'sans', { bad: 'red', ink: 'ink', paper: 'paper' }, { w: 200, h: 200 });
    return r;
  };

  it('splits the marks from the words', () => {
    expect(tagParts({ text: '−44 ✕', tone: 'kill' })).toEqual({ down: false, words: '−44', cross: true });
    expect(tagParts({ text: '−44 ✕', tone: 'loss' })).toEqual({ down: true, words: '−44', cross: true });
    expect(tagParts({ text: '✕', tone: 'kill' })).toEqual({ down: false, words: '', cross: true });
    expect(tagParts({ text: 'Stopped', tone: 'loss' })).toEqual({ down: true, words: 'Stopped', cross: false });
    expect(tagParts({ text: 'Walls −28', tone: 'hit' })).toEqual({ down: false, words: 'Walls −28', cross: false });
  });

  it('▼ and ✕ are shapes, never letters: the map\'s lettering has neither (#2637)', () => {
    const kill = draw({ text: '−44 ✕', tone: 'kill' });
    expect(kill.words.map((w) => w.text)).toEqual(['−44']);
    expect([kill.fills.length, kill.strokes.length]).toEqual([0, 1]);
    const lost = draw({ text: '−12', tone: 'loss' });
    expect(lost.words.map((w) => w.text)).toEqual(['−12']);
    expect([lost.fills.length, lost.strokes.length]).toEqual([1, 0]);
    const both = draw({ text: '−44 ✕', tone: 'loss' });
    expect(both.words.map((w) => w.text)).toEqual(['−44']);
    expect([both.fills.length, both.strokes.length]).toEqual([1, 1]);
    // ▼, then the number, then ✕, clear of each other and centred on the tag.
    const xs = (p: { x: number }[]) => p.map((q) => q.x);
    expect(Math.max(...xs(both.fills[0]))).toBeLessThan(both.words[0].x);
    expect(Math.min(...xs(both.strokes[0]))).toBeGreaterThan(both.words[0].x + 18);
    expect(both.words[0].x + 9).toBeCloseTo(100);
    // A mark alone sits in the middle, with no words drawn.
    const lone = draw({ text: '✕', tone: 'kill' });
    expect(lone.words).toEqual([]);
    expect((Math.min(...xs(lone.strokes[0])) + Math.max(...xs(lone.strokes[0]))) / 2).toBeCloseTo(100);
  });
});

describe('a War declared this turn (#2099)', () => {
  const unit = (id: number, owner: number, q: number) =>
    ({ id, owner, kind: 'Spearman', pos: { q, r: 3 }, hp: 100, military: true, ranged: 0, range: 0, moves_left: 2, max_moves: 2 }) as unknown as UnitView;
  const peaceView = () => ({
    me: 0, team: 0, turn: 4, width: 7, height: 7,
    players: [{ id: 0, team: 0 }, { id: 1, team: 1 }],
    units: [unit(1, 0, 2), unit(2, 1, 3)], cities: [],
    tiles: Array.from({ length: 49 }, () => ({ explored: true, visible: true, terrain: 'Grassland', owner: null })),
    diplomacy: { legacy: false, queued: [], proposals: [], superseded: [], peace_cooldowns: [],
      actions: [{ order: { type: 'DeclareWar', against: 1, breach: false }, effective_turn: 4, cost: 0, blocked_reason: null }],
      relations: [{ a: 0, b: 1, state: 'Peace', effective_turn: 1, guarantee_until: 0, version: 0, war_id: null, declarers: [] }] },
  }) as unknown as PlayerView;

  it('the phone forecasts with the queued War in force: the tags appear on the turn it is declared', () => {
    const v = peaceView();
    const client = { forecast: vi.fn(() => hit(30)) };
    // At Peace: no target, and the core is asked with no wars.
    const calm = warForecast(client, v, []);
    expect(calm.view).toBe(v);
    expect(landTargets(calm.view, v.units[0])).toEqual([]);
    calm.forecast(1, v.units[1].pos, 'Melee');
    expect(client.forecast).toHaveBeenLastCalledWith(0, 1, v.units[1].pos, 'Melee', undefined);
    // War declared this turn: the enemy is a target, tagged from a forecast that counts the War.
    const orders: Order[] = [{ type: 'DeclareWar', against: 1, breach: false }];
    const war = warForecast(client, v, orders);
    expect(landTargets(war.view, v.units[0])).toEqual([{ at: v.units[1].pos, mode: 'Melee' }]);
    expect(unitTags(war.view, v.units[0], orders, war.forecast)).toEqual([{ hex: v.units[1].pos, text: '−30', tone: 'hit' }]);
    expect(client.forecast).toHaveBeenLastCalledWith(0, 1, v.units[1].pos, 'Melee', undefined, [1]);
  });

  it('pools a second Bomber against a locked garrison only in Limited Wars', () => {
    const v = peaceView();
    const target = v.units[1]!.pos;
    v.units[1]!.occupation_lock = 0;
    v.aircraft = [7, 8].map((id) => ({ id, kind: 'Bomber' as const, owner: 0, city: 1, hp: 100 }));
    const orders: Order[] = [{ type: 'AirStrike', plane: 7, target }];
    const client = {
      forecast: () => hit(30),
      assault: vi.fn(() => ({ attacks: 2, city_hp: 0, city_hp_after: 0, walls_hp: 0, walls_hp_after: 0, can_capture: false, capture_chance: 0 })),
    };
    const strike = () => warForecast(client, v, orders).forecast(8, target, 'Ranged');
    expect(strike()?.air_assault).toBeUndefined();
    expect(client.assault).not.toHaveBeenCalled();
    v.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0 };
    expect(strike()?.air_assault?.attacks).toBe(2);
    expect(client.assault).toHaveBeenCalledOnce();
  });

  it('one Air Defence stops one of your strikes: the lowest aircraft id, whichever was ordered first (#2509)', () => {
    const plane = (id: number, kind = 'Bomber', owner = 0) => ({ id, kind, owner, city: 1, hp: 100 });
    const v = { ...peaceView(), aircraft: [plane(7), plane(8), plane(9, 'StealthBomber'), plane(3, 'StealthBomber'), plane(2, 'Bomber', 1)] } as unknown as PlayerView;
    const duel = { interceptor_strength: 50, striker_strength: 40, expected_damage_to_attacker: 18, loss_chance: 0 };
    const client = { forecast: vi.fn(() => ({ ...hit(30), air_defence: duel })) };
    const city = { q: 5, r: 3 };
    const strike = (id: number, target = city): Order => ({ type: 'AirStrike', plane: id, target });
    const stopped = (id: number, orders: Order[], errors: { index: number }[] = []) => !!warForecast(client, v, orders, errors).forecast(id, city, 'Ranged')?.air_defence;
    expect(stopped(8, [])).toBe(true);
    expect(stopped(8, [strike(7)])).toBe(false);
    expect(warForecast(client, v, [strike(7)]).forecast(8, city, 'Ranged')?.expected_damage_to_defender).toBe(30);
    expect(warForecast(client, v, [strike(7)]).forecast(8, city, 'Ranged')?.air_defence_spent).toBe(true);
    // A stopped strike does nothing to a fallen city's people, whatever the core says one that lands would do.
    const fallen = { forecast: vi.fn(() => ({ ...hit(0), air_defence: duel, bombard: { population: 3, population_lost: 1, destroys: false, camp: false } })) };
    expect(warForecast(fallen, v, []).forecast(8, city, 'Ranged')?.bombard).toBeUndefined();
    // One a teammate's may shield keeps it aside, for the list that says both outcomes (#2539); a certain stop keeps nothing.
    const near = { ...v, cities: [{ id: 1, owner: 1, pos: { q: 5, r: 2 } }] } as unknown as PlayerView;
    const may = warForecast(fallen, near, []).forecast(8, city, 'Ranged');
    expect([may?.air_defence_teammate, may?.bombard, may?.landed?.bombard?.population_lost]).toEqual([true, undefined, 1]);
    expect(warForecast(fallen, v, []).forecast(8, city, 'Ranged')?.landed).toBeUndefined();
    expect([stopped(7, [strike(8), strike(7)]), stopped(8, [strike(8), strike(7)])]).toEqual([true, false]);
    // These don't use the Air Defence up: its own strike, one elsewhere, a Stealth Bomber's, a rival's, a refused one.
    expect(stopped(8, [strike(8)])).toBe(true);
    expect(stopped(8, [strike(7, { q: 5, r: 4 })])).toBe(true);
    expect(stopped(8, [strike(3), strike(2)])).toBe(true);
    expect(stopped(8, [strike(7)], [{ index: 0 }])).toBe(true);
  });

  it('pools queued attacks on a walled city so the map tag matches the forecast strip (#2159)', async () => {
    const v = await arenaView('Mongols');
    const archer1 = addUnit(v, 0, 'Archer', at(6, 5));
    const archer2 = addUnit(v, 0, 'Archer', at(7, 5));
    const city = addCity(v, 2, 'Geneva', at(8, 5));
    city.walls = true;
    const orders: Order[] = [{ type: 'RangedAttack', unit: archer2.id, target: city.pos }];
    const lone = { ...hit(15), defender_hp: 200, walls: { tier: 1, covered: 0, percent: 100, hp: 100, max_hp: 100, expected_damage: 15, break_chance: 0 } };
    const client = {
      forecast: vi.fn(() => lone),
      assault: vi.fn(() => ({ attacks: 2, city_hp: 200, city_hp_after: 200, walls_hp: 100, walls_hp_after: 0, can_capture: false, capture_chance: 0 })),
    };
    const w = warForecast(client, v, orders);
    expect(unitTags(w.view, archer1, orders, w.forecast, w.assault)).toEqual([{ hex: city.pos, text: 'Walls −100', tone: 'hit' }]);
    expect(client.assault).toHaveBeenCalledTimes(1);
  });
});
