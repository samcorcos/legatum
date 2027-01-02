import { describe, expect, it } from 'vitest';
import { hexAt, tileIndex } from './hex';
import { settlerFoundCaptureRisk, settlerMoveCaptureRisk, settlerOrderCaptureRisks } from './settlerRisk';
import type { Faction, Hex, Order, PlayerView, Terrain, UnitKind, UnitView } from './types';

function makeUnit(id: number, owner: number, kind: UnitKind, pos: Hex, extra: Partial<UnitView> = {}): UnitView {
  const military = kind !== 'Settler';
  return {
    id,
    owner,
    kind,
    pos,
    hp: 100,
    max_moves: kind === 'Horseman' ? 3 : 2,
    moves_left: kind === 'Horseman' ? 3 : 2,
    military,
    ranged: 0,
    range: 0,
    strength: military ? 10 : 0,
    ...extra,
  } as unknown as UnitView;
}

function makeView(opts: {
  myFaction?: Faction;
  rivalFaction?: Faction;
  atWar?: boolean;
  units: UnitView[];
  terrain?: Record<string, Terrain>;
  roads?: Hex[];
  cities?: { id: number; owner: number; pos: Hex }[];
}): PlayerView {
  const width = 10;
  const height = 8;
  const tiles = Array.from({ length: width * height }, (_, i) => {
    const { q, r } = hexAt(i, width);
    return {
      terrain: (opts.terrain?.[`${q},${r}`] ?? 'Plains') as Terrain,
      explored: true,
      visible: true,
      owner: null,
      road: opts.roads?.some((h) => h.q === q && h.r === r) ? 1 : 0,
    };
  });
  return {
    me: 0,
    team: 0,
    turn: 12,
    width,
    height,
    tiles,
    players: [
      { id: 0, team: 0, faction: opts.myFaction ?? 'Switzerland', alive: true, name: 'Ada' },
      { id: 1, team: 1, faction: opts.rivalFaction ?? 'Germany', alive: true, name: 'Bo' },
    ],
    diplomacy: {
      relations: [{ a: 0, b: 1, state: opts.atWar === false ? 'Peace' : 'War', guarantee_until: 0 }],
      proposals: [],
      actions: opts.atWar === false
        ? [{ order: { type: 'DeclareWar', against: 1 }, effective_turn: 12 }]
        : [],
    },
    units: opts.units,
    cities: opts.cities ?? [],
    research: { known: [], available: [], catalog: [] },
  } as unknown as PlayerView;
}

describe('settlerFoundCaptureRisk', () => {
  it('warns when an unescorted Settler is reachable this turn by a visible enemy at War', () => {
    const settler = makeUnit(10, 0, 'Settler', { q: 4, r: 3 });
    const enemy = makeUnit(20, 1, 'Spearman', { q: 6, r: 3 });
    const view = makeView({ units: [settler, enemy] });
    const risk = settlerFoundCaptureRisk(view, settler);
    expect(risk).not.toBeNull();
    expect(risk?.action).toBe('found');
    expect(risk?.threats.map((t) => t.id)).toEqual([20]);
    expect(risk?.text).toContain('capture this Settler before it founds the city');
  });

  it('warns for a visible Barbarian in reach, except for the Celts', () => {
    const settler = makeUnit(10, 0, 'Settler', { q: 4, r: 3 });
    const barb = makeUnit(99, 255, 'Spearman', { q: 5, r: 3 });
    expect(settlerFoundCaptureRisk(makeView({ myFaction: 'Switzerland', units: [settler, barb] }), settler)).not.toBeNull();
    expect(settlerFoundCaptureRisk(makeView({ myFaction: 'Celts', units: [settler, barb] }), settler)).toBeNull();
  });

  it('does not warn when a friendly military escort stays on the Settler tile, but warns if the escort moves away', () => {
    const settler = makeUnit(10, 0, 'Settler', { q: 4, r: 3 });
    const escort = makeUnit(11, 0, 'Spearman', { q: 4, r: 3 });
    const enemy = makeUnit(20, 1, 'Spearman', { q: 5, r: 3 });
    const view = makeView({ units: [settler, escort, enemy] });

    expect(settlerFoundCaptureRisk(view, settler, [])).toBeNull();
    expect(
      settlerFoundCaptureRisk(view, settler, [{ type: 'MoveUnit', unit: escort.id, to: { q: 3, r: 3 } }]),
    ).not.toBeNull();
  });

  it('respects terrain movement costs and road turn-start bonuses without peeking fog', () => {
    const settler = makeUnit(10, 0, 'Settler', { q: 4, r: 3 });
    const spear = makeUnit(20, 1, 'Spearman', { q: 6, r: 3 });
    // Forest across every 2-step approach blocks a 2-move Spearman from reaching (4,3) in one turn.
    const blocked = makeView({
      units: [settler, spear],
      terrain: { '5,3': 'Forest', '5,2': 'Forest', '5,4': 'Forest' },
    });
    expect(settlerFoundCaptureRisk(blocked, settler)).toBeNull();

    // Settler on Hills (cost 2): a 2-move Spearman 2 tiles away across Plains has only 1 move left -> cannot enter.
    const onHills = makeView({ units: [settler, spear], terrain: { '4,3': 'Hills' } });
    expect(settlerFoundCaptureRisk(onHills, settler)).toBeNull();
    // A 3-move Horseman 2 tiles away across Plains has 2 moves left -> CAN enter Hills.
    const horse = makeUnit(21, 1, 'Horseman', { q: 6, r: 3 });
    expect(settlerFoundCaptureRisk(makeView({ units: [settler, horse], terrain: { '4,3': 'Hills' } }), settler)).not.toBeNull();

    // Spearman starting on a Road gets +1 move (3 total) -> reaches 3 Plains tiles away.
    const farSpear = makeUnit(22, 1, 'Spearman', { q: 7, r: 3 });
    expect(settlerFoundCaptureRisk(makeView({ units: [settler, farSpear] }), settler)).toBeNull();
    expect(settlerFoundCaptureRisk(makeView({ units: [settler, farSpear], roads: [{ q: 7, r: 3 }] }), settler)).not.toBeNull();
  });

  it('ignores occupation-locked enemies and respects Mountains shelter for non-Swiss enemies', () => {
    const settler = makeUnit(10, 0, 'Settler', { q: 4, r: 3 });
    const locked = makeUnit(20, 1, 'Spearman', { q: 5, r: 3 }, { occupation_lock: 0 });
    expect(settlerFoundCaptureRisk(makeView({ units: [settler, locked] }), settler)).toBeNull();

    const enemy = makeUnit(21, 1, 'Spearman', { q: 5, r: 3 });
    expect(
      settlerFoundCaptureRisk(makeView({ rivalFaction: 'Germany', units: [settler, enemy], terrain: { '4,3': 'Mountains' } }), settler),
    ).toBeNull();
    expect(
      settlerFoundCaptureRisk(makeView({ rivalFaction: 'Switzerland', units: [settler, enemy], terrain: { '4,3': 'Mountains' } }), settler),
    ).not.toBeNull();
  });

  it('ignores peaceful rivals unless a same-turn DeclareWar order is queued', () => {
    const settler = makeUnit(10, 0, 'Settler', { q: 4, r: 3 });
    const rival = makeUnit(20, 1, 'Spearman', { q: 5, r: 3 });
    const view = makeView({ atWar: false, units: [settler, rival] });
    expect(settlerFoundCaptureRisk(view, settler, [])).toBeNull();
    const declareWar: Order = { type: 'DeclareWar', against: 1 };
    expect(settlerFoundCaptureRisk(view, settler, [declareWar])).not.toBeNull();
  });

  it('ignores unexplored tiles when projecting enemy reach', () => {
    const settler = makeUnit(10, 0, 'Settler', { q: 4, r: 3 });
    const enemy = makeUnit(20, 1, 'Spearman', { q: 6, r: 3 });
    const view = makeView({ units: [settler, enemy] });
    // Hide the only intermediate hexes so reach cannot peek through unexplored fog.
    for (const h of [{ q: 5, r: 3 }, { q: 5, r: 2 }, { q: 5, r: 4 }]) {
      view.tiles[tileIndex(h, view.width, view.height)]!.explored = false;
    }
    expect(settlerFoundCaptureRisk(view, settler)).toBeNull();
  });
});

describe('settlerMoveCaptureRisk and settlerOrderCaptureRisks', () => {
  it('warns on queued FoundCity or MoveUnit into enemy reach, and clears on safe retreat or refused order', () => {
    const settler = makeUnit(10, 0, 'Settler', { q: 4, r: 3 });
    const enemy = makeUnit(20, 1, 'Spearman', { q: 6, r: 3 });
    const view = makeView({ units: [settler, enemy] });

    // FoundCity in place: warned.
    const foundOrders: Order[] = [{ type: 'FoundCity', unit: settler.id }];
    const foundRisks = settlerOrderCaptureRisks(view, foundOrders);
    expect(foundRisks).toHaveLength(1);
    expect(foundRisks[0]?.orderIndex).toBe(0);
    expect(foundRisks[0]?.action).toBe('found');

    // Refused FoundCity order: not double-warned.
    expect(settlerOrderCaptureRisks(view, foundOrders, [{ index: 0, message: 'Too close' }])).toEqual([]);

    // Safe retreat away from enemy (to 2,3 — 4 tiles away from 2-move enemy): no warning.
    const retreat: Extract<Order, { type: 'MoveUnit' }> = { type: 'MoveUnit', unit: settler.id, to: { q: 2, r: 3 } };
    expect(settlerMoveCaptureRisk(view, settler, retreat, [retreat])).toBeNull();

    // Move closer to enemy (to 5,3): warned.
    const advance: Extract<Order, { type: 'MoveUnit' }> = { type: 'MoveUnit', unit: settler.id, to: { q: 5, r: 3 } };
    const moveRisks = settlerOrderCaptureRisks(view, [advance]);
    expect(moveRisks).toHaveLength(1);
    expect(moveRisks[0]?.action).toBe('move');
    expect(moveRisks[0]?.text).toContain('at its destination this turn');
  });
});
