import { describe, expect, it } from 'vitest';
import { comingTurnMoves, findPath, moveBonusSource, chariotTerrainNote, ignoresRoughTerrain, isChariotArcher, isWarakaq, pathTurns, planTurns, previewPath, previewRoute, roadBonusNote, roadBonusText, type CostFn } from './path';
import { movesSentence } from './moveWords';
import { chariotStepCost } from './data';
import { fromOffset, distance, tileIndex } from './hex';
import type { Order, PlayerView, Terrain, TileView, UnitView } from './types';
import { reachTiles } from './map/reach';

function grid(w: number, h: number, fill: Terrain) {
  const t: Terrain[] = Array(w * h).fill(fill);
  const cost: CostFn = (x) => {
    const i = tileIndex(x, w, h);
    if (i < 0) return null;
    const tt = t[i];
    return tt === 'Mountains' ? null : tt === 'Forest' || tt === 'Hills' ? 2 : 1;
  };
  return { t, cost };
}

describe('pathfinding (mirrors path.rs)', () => {
  it('straight path on open ground', () => {
    const { cost } = grid(10, 10, 'Grassland');
    const p = findPath(10, 10, fromOffset(1, 1), fromOffset(5, 1), cost)!;
    expect(p).toHaveLength(4);
    expect(p[p.length - 1]).toEqual(fromOffset(5, 1));
    // each step adjacent
    let prev = fromOffset(1, 1);
    for (const h of p) {
      expect(distance(prev, h)).toBe(1);
      prev = h;
    }
  });

  it('routes around mountains and fails when walled', () => {
    const { t, cost } = grid(10, 10, 'Grassland');
    for (let row = 0; row < 9; row++) t[tileIndex(fromOffset(4, row), 10, 10)] = 'Mountains';
    const from = fromOffset(1, 5);
    const to = fromOffset(8, 5);
    expect(findPath(10, 10, from, to, cost)!.length).toBeGreaterThan(7);
    t[tileIndex(fromOffset(4, 9), 10, 10)] = 'Mountains';
    expect(findPath(10, 10, from, to, cost)).toBeNull();
  });

  it('prefers cheap ground over forest', () => {
    const { t, cost } = grid(10, 3, 'Grassland');
    for (let c = 2; c < 8; c++) t[tileIndex(fromOffset(c, 1), 10, 3)] = 'Forest';
    const p = findPath(10, 3, fromOffset(1, 1), fromOffset(8, 1), cost)!;
    const total = p.reduce((s, h) => s + cost(h)!, 0);
    expect(total).toBeLessThan(12);
  });

  it('same tile is an empty path; impassable target is null', () => {
    const { t, cost } = grid(5, 5, 'Grassland');
    expect(findPath(5, 5, fromOffset(2, 2), fromOffset(2, 2), cost)).toEqual([]);
    t[tileIndex(fromOffset(4, 4), 5, 5)] = 'Mountains';
    expect(findPath(5, 5, fromOffset(0, 0), fromOffset(4, 4), cost)).toBeNull();
  });

  it('preview only walks explored tiles', () => {
    const w = 6;
    const h = 1;
    const tiles: TileView[] = Array.from({ length: w }, (_, i) => ({
      explored: i !== 3,
      visible: true,
      terrain: i === 3 ? null : 'Plains',
      ruin: false,
      owner: null,
    }));
    const view = { width: w, height: h, tiles } as unknown as PlayerView;
    expect(previewPath(view, fromOffset(0, 0), fromOffset(2, 0))).toHaveLength(2);
    expect(previewPath(view, fromOffset(0, 0), fromOffset(5, 0))).toBeNull();
  });

  it('allows allied city transit but refuses it as the route destination', () => {
    const width = 6, height = 1;
    const tiles: TileView[] = Array.from({ length: width }, () => ({ explored: true, visible: true, terrain: 'Plains', ruin: false, owner: null }));
    tiles[2].owner = 1;
    const city = { id: 1, owner: 1, name: 'Bern', pos: fromOffset(2, 0) };
    const mover = { id: 1, owner: 0, kind: 'Scout', military: false, pos: fromOffset(0, 0), max_moves: 3 };
    const view = {
      width, height, tiles, me: 0, team: 0, units: [mover], cities: [city], players: [{ id: 0, team: 0 }, { id: 1, team: 1 }],
      diplomacy: { relations: [{ a: 0, b: 1, state: 'Alliance' }] },
    } as unknown as PlayerView;
    expect(previewRoute(view, mover.pos, fromOffset(4, 0), [], mover.id).path).toEqual([1, 2, 3, 4].map((q) => fromOffset(q, 0)));
    expect(previewRoute(view, mover.pos, city.pos, [], mover.id).path).toBeNull();
  });

  it('Peaceful borders block a Scout route', () => {
    const width = 6, height = 1;
    const tiles: TileView[] = Array.from({ length: width }, () => ({ explored: true, visible: true, terrain: 'Plains', ruin: false, owner: 1 }));
    tiles[0].owner = 0;
    const city = { id: 1, owner: 1, name: 'Bern', pos: fromOffset(2, 0) };
    const mover = { id: 1, owner: 0, kind: 'Scout' as const, military: true, pos: fromOffset(0, 0), max_moves: 4 };
    const view = {
      width, height, tiles, me: 0, team: 0, units: [mover], cities: [city],
      players: [{ id: 0, team: 0, faction: 'Mongols' }, { id: 1, team: 1, faction: 'India' }],
      diplomacy: { relations: [{ a: 0, b: 1, state: 'Peace' }] },
    } as unknown as PlayerView;
    expect(previewRoute(view, mover.pos, fromOffset(4, 0), [], mover.id).path).toBeNull();
    expect(reachTiles(view, mover).has(tileIndex(city.pos, width, height))).toBe(false);
    expect(reachTiles(view, mover).has(tileIndex(fromOffset(4, 0), width, height))).toBe(false);
  });

  it('crosses an allied unit but does not end on it', () => {
    const width = 5, height = 1;
    const tiles: TileView[] = Array.from({ length: width }, () => ({ explored: true, visible: true, terrain: 'Plains', ruin: false, owner: null }));
    const mover = { id: 1, owner: 0, kind: 'Spearman', military: true, pos: fromOffset(0, 0), max_moves: 2 };
    const ally = { id: 2, owner: 1, kind: 'Spearman', military: true, pos: fromOffset(1, 0), max_moves: 2 };
    const view = { width, height, tiles, me: 0, team: 0, units: [mover, ally], cities: [],
      players: [{ id: 0, team: 0 }, { id: 1, team: 1 }],
      diplomacy: { relations: [{ a: 0, b: 1, state: 'Alliance' }] },
    } as unknown as PlayerView;
    expect(previewRoute(view, mover.pos, fromOffset(2, 0), [], mover.id).path).toEqual([1, 2].map((q) => fromOffset(q, 0)));
    expect(previewRoute(view, mover.pos, ally.pos, [], mover.id).path).toBeNull();
  });

  it('splits paths into turns with the one-step-at-full-moves rule', () => {
    const { t, cost } = grid(10, 1, 'Grassland');
    // G F F G G   (moves 2)
    t[tileIndex(fromOffset(1, 0), 10, 1)] = 'Forest';
    t[tileIndex(fromOffset(2, 0), 10, 1)] = 'Forest';
    const path = [1, 2, 3, 4].map((c) => fromOffset(c, 0));
    const steps = pathTurns(path, cost, 2);
    expect(steps.map((s) => s.turn)).toEqual([1, 2, 3, 3]);
    expect(steps.map((s) => s.endsTurn)).toEqual([true, true, false, true]);
    // A 1-move unit can still enter forest each turn (full-moves rule).
    expect(pathTurns(path.slice(0, 2), cost, 1).map((s) => s.turn)).toEqual([1, 2]);
  });
});

describe('F8 pending movement reservations', () => {
  function scenario() {
    const middle = { q: 4, r: 4 };
    const unit = (id: number, pos: { q: number; r: number }) => ({ id, owner: 0, kind: 'Archer', pos, military: true, max_moves: 2, goto: null });
    const a = unit(1, { q: 5, r: 4 });
    const b = unit(2, { q: 4, r: 5 });
    const goals = [{ q: 4, r: 3 }, { q: 5, r: 3 }];
    const view = { width: 12, height: 10, me: 0, team: 0,
      units: [a, b], cities: [], players: [{ id: 0, team: 0 }],
      tiles: Array.from({ length: 120 }, () => ({ explored: true, visible: true, terrain: 'Grassland', owner: null, ruin: false } satisfies TileView)),
    } as unknown as PlayerView;
    return { middle, a, b, goals, view };
  }

  it('follows the first Archer through its intermediate hex, even on a confirmed path', () => {
    const { middle, a, b, goals, view } = scenario();
    const first = previewPath(view, a.pos, goals[0], [], a.id)!;
    expect(first[0]).toEqual(middle);
    const pending = [{ type: 'MoveUnitPath' as const, unit: a.id, to: goals[0], path: first }];
    const second = previewPath(view, b.pos, goals[1], pending, b.id)!;
    expect(second).toHaveLength(2);
    expect(second).toContainEqual(middle);
    expect(second.at(-1)).toEqual(goals[1]);
    // Inspecting the earlier order cannot silently replan its confirmed path.
    expect(previewPath(view, a.pos, goals[0], [...pending, { type: 'MoveUnitPath', unit: b.id, to: goals[1], path: second }], a.id)).toEqual(first);
  });

  it('follows ordinary pending gotos and persistent routes, while keeping civilians independent', () => {
    const { middle, a, b, goals, view } = scenario();
    const route = previewPath(view, a.pos, goals[0], [], a.id)!;
    const pending = [{ type: 'MoveUnit' as const, unit: a.id, to: goals[0] }];
    view.units[0].kind = 'Scout';
    expect(previewPath(view, b.pos, goals[1], [{ type: 'SetAutomation', unit: a.id, automation: 'Explore', path: route }], b.id)).toContainEqual(middle);
    view.units[0].kind = 'Archer';
    expect(previewPath(view, b.pos, goals[1], pending, b.id)).toContainEqual(middle);
    Object.assign(view.units[0], { goto: goals[0], path: route });
    expect(previewPath(view, b.pos, goals[1], [], b.id)).toContainEqual(middle);
    view.units[0].military = false;
    expect(previewPath(view, b.pos, goals[1], [], b.id)).toContainEqual(middle);
  });

  it('never uses unexplored detours', () => {
    const { a, b, goals, view } = scenario();
    const route = previewPath(view, a.pos, goals[0], [], a.id)!;
    view.tiles[tileIndex(a.pos, view.width, view.height)] = { explored: false, visible: false, terrain: null, ruin: false, owner: null };
    const planned = previewPath(view, b.pos, goals[1], [{ type: 'MoveUnitPath', unit: a.id, to: goals[0], path: route }], b.id)!;
    for (const step of planned) expect(view.tiles[tileIndex(step, view.width, view.height)].explored).toBe(true);
  });
});

describe('the road bonus is said where the route is previewed (Railways, hidden math)', () => {
  // A 12-tile corridor of Grassland; the unit (2 moves) starts on a road tile.
  function corridor(known: string[]) {
    const w = 12;
    const tiles = Array.from({ length: w }, (_, i) => ({ explored: true, visible: true, terrain: 'Grassland', owner: null, ruin: false, ...(i === 0 ? { road: 64 } : {}) } satisfies TileView));
    return { width: w, height: 1, me: 0, team: 0, units: [], cities: [], players: [{ id: 0, team: 0 }], research: { known }, tiles } as unknown as PlayerView;
  }
  const from = fromOffset(0, 0);
  const path = (n: number) => Array.from({ length: n }, (_, i) => fromOffset(i + 1, 0));
  it('names the bonus: +1 on a road, +2 with Railways', () => {
    expect(roadBonusText(corridor([]))).toBe('+1 move');
    expect(roadBonusText(corridor(['Railways']))).toBe('+2 moves (Railways)');
  });
  it('says so when starting on a road saves a turn, and only then', () => {
    const plain = corridor([]);
    const rail = corridor(['Railways']);
    // 4 tiles at 2 moves: 2 turns without the bonus, 2 with +1 (3 moves), 1 with Railways (4 moves).
    expect(planTurns(plain, path(4), from, 2).at(-1)!.turn).toBe(2);
    expect(planTurns(rail, path(4), from, 2).at(-1)!.turn).toBe(1);
    expect(roadBonusNote(rail, planTurns(rail, path(4), from, 2), from, 2)).toBe('Includes +2 moves (Railways) from starting on a road.');
    expect(roadBonusNote(plain, planTurns(plain, path(4), from, 2), from, 2)).toBeNull();
    // Too short to matter: the same single turn either way.
    expect(roadBonusNote(rail, planTurns(rail, path(2), from, 2), from, 2)).toBeNull();
  });
  it('counts the coming turn\'s moves, not what last turn left over (#1536)', () => {
    const marched = { id: 1, owner: 0, pos: from, moves_left: 0, max_moves: 2 } as UnitView;
    expect(comingTurnMoves(corridor([]), marched)).toBe(3);
    expect(comingTurnMoves(corridor(['Railways']), marched)).toBe(4);
    expect(comingTurnMoves(corridor([]), { ...marched, pos: fromOffset(3, 0) })).toBe(2);
  });
  it('counts a rival\'s road bonus by what its empire is known to know, never by the viewer\'s Railways (#2415)', () => {
    const rival = { id: 1, owner: 1, pos: from, moves_left: 0, max_moves: 2 } as UnitView;
    // Two rivals live; `known_by` is how many of them know Railways.
    const view = (knownBy: number) => ({ ...corridor(['Railways']), players: [0, 1, 2].map((id) => ({ id, team: id, alive: true })),
      research: { known: ['Railways'], catalog: [{ tech: 'Railways', known_by: knownBy }] } }) as unknown as PlayerView;
    const says = (v: PlayerView, u = rival) => movesSentence(comingTurnMoves(v, u), u.max_moves, moveBonusSource(v, u));
    expect(says(view(0))).toBe('Moves this turn: 3, including 1 from starting on a road.');
    expect(says(view(1))).toBe('Moves this turn: 3, or 4 if its empire knows Railways.');
    expect(says(view(2))).toBe('Moves this turn: 4, including 2 from starting on a railway.');
    // Barbarians have no technologies; the viewer's own units use its own.
    expect(says(view(2), { ...rival, owner: 9 })).toBe('Moves this turn: 3, including 1 from starting on a road.');
    expect(says(view(0), { ...rival, owner: 0 })).toBe('Moves this turn: 4, including 2 from starting on a railway.');
  });
  it('opens the Ocean route only when the engine reports this empire can cross', () => {
    const v = corridor([]);
    v.tiles[3] = { ...v.tiles[3], terrain: 'Ocean', road: 0 };
    v.research = { ...v.research, known: ['Sailing'], ocean_tech: 'Banking' };
    const route = () => previewPath(v, fromOffset(2, 0), fromOffset(4, 0), []);
    expect(route()).toBeNull();
    v.research.ocean_open = true;
    expect(route()).toEqual([fromOffset(3, 0), fromOffset(4, 0)]);
  });
  it('counts the extra move of a rival on the coast', () => {
    const v = { ...corridor([]), players: [{ id: 0, team: 0 }, { id: 1, team: 1 }] } as unknown as PlayerView;
    v.tiles[3] = { ...v.tiles[3], terrain: 'Coast', road: 0 };
    const rival = { id: 1, owner: 1, pos: fromOffset(3, 0), moves_left: 0, max_moves: 2 } as UnitView;
    expect(comingTurnMoves(v, rival)).toBe(3);
    expect(moveBonusSource(v, rival)).toBe('coast');
  });
});

describe('Egypt’s Chariot Archer: Forest and Hills take its whole turn (core data::chariot_step_cost)', () => {
  // Grassland to tile 3, then Hills; the archer starts on tile 0.
  function corridor(faction: 'Egypt' | 'Rome') {
    const w = 8;
    const tiles = Array.from({ length: w }, (_, i) => ({ explored: true, visible: true, terrain: i >= 4 ? 'Hills' : 'Grassland', owner: null, ruin: false } satisfies TileView));
    return { width: w, height: 1, me: 0, team: 0, units: [], cities: [], players: [{ id: 0, team: 0, faction }], research: { known: [] }, tiles } as unknown as PlayerView;
  }
  const from = fromOffset(0, 0);
  const path = (n: number) => Array.from({ length: n }, (_, i) => fromOffset(i + 1, 0));
  const turnOf = (view: PlayerView, maxMoves: number) =>
    planTurns(view, path(5), from, maxMoves, undefined, { kind: 'Archer', owner: 0, max_moves: maxMoves }).map((s) => s.turn);
  it('stops short of rough ground, then enters one tile a turn', () => {
    expect(chariotStepCost(2, 3)).toBe(4);
    expect(chariotStepCost(1, 3)).toBe(1);
    expect(isChariotArcher(corridor('Egypt'), { kind: 'Archer', owner: 0, max_moves: 3 })).toBe(true);
    expect(isChariotArcher(corridor('Rome'), { kind: 'Archer', owner: 0, max_moves: 2 })).toBe(false);
    // Three open tiles on turn 1, then a Hill on each of turns 2 and 3.
    expect(turnOf(corridor('Egypt'), 3)).toEqual([1, 1, 1, 2, 3]);
    // A plain Archer: two open tiles, then one with a move left that can't pay for the Hill.
    expect(turnOf(corridor('Rome'), 2)).toEqual([1, 1, 2, 3, 4]);
  });
  it('the tile card says so on rough ground only, and only for the chariot', () => {
    const chariot = { kind: 'Archer', owner: 0, max_moves: 3 } as const;
    expect(chariotTerrainNote(corridor('Egypt'), chariot, fromOffset(4, 0))).toContain('whole turn');
    expect(chariotTerrainNote(corridor('Egypt'), chariot, fromOffset(2, 0))).toBeUndefined();
    expect(chariotTerrainNote(corridor('Rome'), { ...chariot, max_moves: 2 }, fromOffset(4, 0))).toBeUndefined();
    const road = corridor('Egypt');
    road.tiles[4] = { ...road.tiles[4], road: 1 } as TileView;
    expect(chariotTerrainNote(road, chariot, fromOffset(4, 0))).toBeUndefined();
  });
  it('omits the whole-turn note when disembarking from Coast onto adjacent rough ground, but keeps it for land-to-rough', () => {
    const shore = corridor('Egypt');
    shore.tiles[3] = { ...shore.tiles[3], terrain: 'Coast' } as TileView;
    const embarked = { kind: 'Archer', owner: 0, max_moves: 3, pos: fromOffset(3, 0) } as const;
    // Embarked on Coast (3,0) disembarking onto adjacent Hills (4,0): 1-move landing, no whole-turn note.
    expect(chariotTerrainNote(shore, embarked, fromOffset(4, 0))).toBeUndefined();
    // Embarked on Coast (3,0) hovering non-adjacent inland Hills (5,0): still warns.
    expect(chariotTerrainNote(shore, embarked, fromOffset(5, 0))).toContain('whole turn');
    // Land-to-land control: on Grassland (3,0) entering adjacent Hills (4,0) keeps the whole-turn note.
    const onLand = { kind: 'Archer', owner: 0, max_moves: 3, pos: fromOffset(3, 0) } as const;
    expect(chariotTerrainNote(corridor('Egypt'), onLand, fromOffset(4, 0))).toContain('whole turn');
  });
});

describe('Inca terrain mobility: all Inca units pay 1 move for Hills and Forest (core GameState::unit_step_cost_from)', () => {
  function roughCorridor(faction: 'Inca' | 'Rome') {
    const w = 5;
    const terrains = ['Grassland', 'Hills', 'Forest', 'Hills', 'Forest'] as const;
    const tiles = terrains.map((terrain) => ({ explored: true, visible: true, terrain, owner: null, ruin: false } satisfies TileView));
    return { width: w, height: 1, me: 0, team: 0, units: [], cities: [], players: [{ id: 0, team: 0, faction }], research: { known: [] }, tiles } as unknown as PlayerView;
  }

  it('lets all Inca units (Warak’aq, Spearman, Settler) cross two consecutive rough tiles in one turn while Rome takes two', () => {
    const from = fromOffset(0, 0);
    const twoRough = [fromOffset(1, 0), fromOffset(2, 0)];
    const incaView = roughCorridor('Inca');
    const romeView = roughCorridor('Rome');

    const warakaq = { kind: 'Archer' as const, owner: 0, max_moves: 2 };
    const spearman = { kind: 'Spearman' as const, owner: 0, max_moves: 2 };
    const settler = { kind: 'Settler' as const, owner: 0, max_moves: 2 };

    expect(isWarakaq(incaView, warakaq)).toBe(true);
    expect(isWarakaq(romeView, warakaq)).toBe(false);
    expect(ignoresRoughTerrain(incaView, spearman)).toBe(true);
    expect(ignoresRoughTerrain(incaView, settler)).toBe(true);
    expect(ignoresRoughTerrain(romeView, spearman)).toBe(false);

    // All Inca units pay 1 move each for Hills -> Forest: both steps resolve on turn 1.
    for (const mover of [warakaq, spearman, settler]) {
      expect(planTurns(incaView, twoRough, from, 2, undefined, mover).map((s) => s.turn)).toEqual([1, 1]);
      expect(planTurns(romeView, twoRough, from, 2, undefined, mover).map((s) => s.turn)).toEqual([1, 2]);
      const reach = reachTiles(incaView, { pos: from, ...mover });
      expect(reach.has(tileIndex(fromOffset(1, 0), 5, 1))).toBe(true);
      expect(reach.has(tileIndex(fromOffset(2, 0), 5, 1))).toBe(true);
      const romeReach = reachTiles(romeView, { pos: from, ...mover });
      expect(romeReach.has(tileIndex(fromOffset(1, 0), 5, 1))).toBe(true);
      expect(romeReach.has(tileIndex(fromOffset(2, 0), 5, 1))).toBe(false);
    }
  });

  it('preserves unbridged river crossing cost (+1 move) for Inca in planTurns and reachTiles', () => {
    const from = fromOffset(0, 0);
    const twoRough = [fromOffset(1, 0), fromOffset(2, 0)];
    const mover = { kind: 'Settler' as const, owner: 0, max_moves: 2 };
    const incaView = roughCorridor('Inca');
    // Put a river edge between (0,0) and (1,0) (east edge = bit 0).
    incaView.tiles[0].river = 1;
    // 1 (Hills) + 1 (river) = 2 moves on step 1, so step 2 is turn 2.
    expect(planTurns(incaView, twoRough, from, 2, undefined, mover).map((s) => s.turn)).toEqual([1, 2]);
    const reach = reachTiles(incaView, { pos: from, ...mover });
    expect(reach.has(tileIndex(fromOffset(1, 0), 5, 1))).toBe(true);
    expect(reach.has(tileIndex(fromOffset(2, 0), 5, 1))).toBe(false);
  });

  it('ablating inca_terrain_mobility restores Warak’aq-only mobility, and ablating both disables all', () => {
    const from = fromOffset(0, 0);
    const twoRough = [fromOffset(1, 0), fromOffset(2, 0)];
    const warakaq = { kind: 'Archer' as const, owner: 0, max_moves: 2 };
    const spearman = { kind: 'Spearman' as const, owner: 0, max_moves: 2 };

    const mobilityOff = { ...roughCorridor('Inca'), rule_experiments: { faction_rules_off: ['inca_terrain_mobility'] } } as PlayerView;
    expect(ignoresRoughTerrain(mobilityOff, warakaq)).toBe(true);
    expect(ignoresRoughTerrain(mobilityOff, spearman)).toBe(false);
    expect(planTurns(mobilityOff, twoRough, from, 2, undefined, warakaq).map((s) => s.turn)).toEqual([1, 1]);
    expect(planTurns(mobilityOff, twoRough, from, 2, undefined, spearman).map((s) => s.turn)).toEqual([1, 2]);

    const bothOff = { ...roughCorridor('Inca'), rule_experiments: { faction_rules_off: ['inca_terrain_mobility', 'inca_warakaq'] } } as PlayerView;
    expect(isWarakaq(bothOff, warakaq)).toBe(false);
    expect(ignoresRoughTerrain(bothOff, warakaq)).toBe(false);
    expect(planTurns(bothOff, twoRough, from, 2, undefined, warakaq).map((s) => s.turn)).toEqual([1, 2]);
  });
});

describe('free-action promotions do not shadow route orders', () => {
  function openBoard(units: Partial<UnitView>[]): PlayerView {
    const w = 6;
    const h = 4;
    const tiles = Array.from({ length: w * h }, () => ({
      explored: true,
      visible: true,
      terrain: 'Grassland',
      owner: null,
      ruin: false,
    } satisfies TileView));
    return {
      width: w,
      height: h,
      me: 0,
      team: 0,
      units: units.map((u, i) => ({
        id: i + 1,
        owner: 0,
        kind: 'Warrior',
        pos: fromOffset(0, 1),
        hp: 100,
        max_moves: 2,
        moves_left: 2,
        military: true,
        ...u,
      })) as UnitView[],
      cities: [],
      players: [{ id: 0, team: 0, faction: 'Rome' }],
      research: { known: [] },
      tiles,
    } as unknown as PlayerView;
  }

  it('keeps the exact committed MoveUnitPath whether PromoteUnit is queued before or after it', () => {
    const start = fromOffset(1, 1);
    const detour = fromOffset(1, 2);
    const goal = fromOffset(2, 2);
    const committedPath = [detour, goal];
    const view = openBoard([{ id: 1, pos: start }]);
    const promote: Order = { type: 'PromoteUnit', unit: 1, perk: 'Shock' };
    const move: Order = { type: 'MoveUnitPath', unit: 1, to: goal, path: committedPath };

    expect(previewRoute(view, start, goal, [promote, move], 1).path).toEqual(committedPath);
    expect(previewRoute(view, start, goal, [move, promote], 1).path).toEqual(committedPath);
  });

  it('does not treat a promoted friendly unit with a queued move as stationary', () => {
    const moverPos = fromOffset(1, 1);
    const friendPos = fromOffset(2, 1);
    const friendGoal = fromOffset(3, 1);
    const view = openBoard([
      { id: 1, pos: moverPos },
      { id: 2, pos: friendPos },
    ]);
    const orders: Order[] = [
      { type: 'PromoteUnit', unit: 2, perk: 'Shock' },
      { type: 'MoveUnitPath', unit: 2, to: friendGoal, path: [friendGoal] },
    ];

    const preview = previewRoute(view, moverPos, friendPos, orders, 1);
    expect(preview.path).toEqual([friendPos]);
    expect(preview.risk).toBeNull();
  });

  it('preserves a standing goto route when only PromoteUnit is queued', () => {
    const start = fromOffset(1, 1);
    const detour = fromOffset(1, 2);
    const goal = fromOffset(2, 2);
    const standingPath = [detour, goal];
    const view = openBoard([{ id: 1, pos: start, goto: goal, path: standingPath }]);
    const orders: Order[] = [{ type: 'PromoteUnit', unit: 1, perk: 'Shock' }];

    expect(previewRoute(view, start, goal, orders, 1).path).toEqual(standingPath);
  });
});
