import { describe, expect, it } from 'vitest';
import { distance, hexEq, hexAt, neighbors, tileIndex } from './hex';
import {
  settlerFoundCaptureRisk,
  settlerMoveCaptureRisk,
  settlerMoveEndHex,
  settlerOrderCaptureRisks,
} from './settlerRisk';
import { FixtureClient } from './test/fixtureEngine';
import type { Faction, Hex, Order, PlayerView, Terrain, UnitKind, UnitView } from './types';

async function baseView(myFaction: Faction = 'Switzerland', rivalFaction: Faction = 'Germany') {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', myFaction, rivalFaction, 'Ada', 'Bo'));
  const view = structuredClone(client.view(0)) as PlayerView;
  // Flatten a clean explored Plains arena in the middle of the map so coordinates are predictable.
  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i]!;
    t.terrain = 'Plains';
    t.explored = true;
    t.visible = true;
    t.owner = null;
    t.wonder = null;
    t.road = 0;
    t.river = 0;
  }
  const rival = view.players.find((p) => p.team !== view.team)!;
  rival.faction = rivalFaction;
  const teammate = view.players.find((p) => p.id !== view.me && p.team === view.team)!;
  const setWar = (atWar: boolean) => {
    const rel = view.diplomacy.relations.find(
      (r) => (r.a === view.team && r.b === rival.team) || (r.a === rival.team && r.b === view.team),
    );
    if (atWar) {
      if (rel) rel.state = 'War';
      else {
        view.diplomacy.relations.push({
          a: view.team,
          b: rival.team,
          state: 'War',
          effective_turn: view.turn,
          guarantee_until: 0,
          version: 0,
          war_id: 1,
          declarers: [view.team],
        });
      }
    } else if (rel) {
      rel.state = 'Peace';
    }
  };
  setWar(true);
  // Keep only a clean arena with no random starting units/cities interfering unless tests add them.
  const templateUnit = structuredClone(view.units[0]!);
  const templateCity = structuredClone(view.cities[0]!);
  view.units = [];
  view.cities = [];
  const makeUnit = (id: number, owner: number, kind: UnitKind, pos: Hex, extra: Partial<UnitView> = {}): UnitView => ({
    ...structuredClone(templateUnit),
    id,
    owner,
    kind,
    pos,
    hp: 100,
    max_moves: kind === 'Horseman' ? 3 : 2,
    moves_left: kind === 'Horseman' ? 3 : 2,
    military: kind !== 'Settler',
    ranged: 0,
    range: 0,
    strength: kind !== 'Settler' ? 10 : 0,
    fortify: 0,
    occupation_lock: null,
    goto: null,
    path: [],
    automation: null,
    standing_order: null,
    ...extra,
  });
  const setTile = (h: Hex, patch: { terrain?: Terrain; road?: number; river?: number; explored?: boolean }) => {
    const t = view.tiles[tileIndex(h, view.width, view.height)]!;
    if (patch.terrain !== undefined) t.terrain = patch.terrain;
    if (patch.road !== undefined) t.road = patch.road;
    if (patch.river !== undefined) t.river = patch.river;
    if (patch.explored !== undefined) t.explored = patch.explored;
  };
  // Center hex with room in every direction.
  const center = hexAt(Math.floor(view.height / 2) * view.width + Math.floor(view.width / 2), view.width);
  const stepE = (h: Hex, n: number): Hex => ({ q: h.q + n, r: h.r });
  // unitsCanReach caches by PlayerView object identity; return a fresh shallow view after in-place test mutations.
  const snap = (): PlayerView => ({ ...view });
  return { view, snap, rival, teammate, setWar, makeUnit, templateCity, setTile, center, stepE };
}

describe('settlerFoundCaptureRisk (core unitsCanReach)', () => {
  it('warns when an unescorted Settler is reachable this turn by a visible enemy at War', async () => {
    const { view, rival, makeUnit, center, stepE } = await baseView();
    const settler = makeUnit(10, view.me, 'Settler', center);
    const enemy = makeUnit(20, rival.id, 'Spearman', stepE(center, 2));
    view.units = [settler, enemy];

    const risk = settlerFoundCaptureRisk(view, settler);
    expect(risk).not.toBeNull();
    expect(risk?.action).toBe('found');
    expect(risk?.threats.map((t) => t.id)).toEqual([20]);
    expect(risk?.text).toContain('capture this Settler before it founds the city');
  });

  it('warns for a visible Barbarian in reach, except for the Celts', async () => {
    const sw = await baseView('Switzerland');
    const settler1 = sw.makeUnit(10, sw.view.me, 'Settler', sw.center);
    const barb1 = sw.makeUnit(99, 255, 'Spearman', sw.stepE(sw.center, 1));
    sw.view.units = [settler1, barb1];
    expect(settlerFoundCaptureRisk(sw.view, settler1)).not.toBeNull();

    const ce = await baseView('Celts');
    const settler2 = ce.makeUnit(10, ce.view.me, 'Settler', ce.center);
    const barb2 = ce.makeUnit(99, 255, 'Spearman', ce.stepE(ce.center, 1));
    ce.view.units = [settler2, barb2];
    expect(settlerFoundCaptureRisk(ce.view, settler2)).toBeNull();
  });

  it('suppresses warning for a staying escort or arriving escort, and warns on escort departure or late arrival race', async () => {
    const { view, snap, rival, makeUnit, center, stepE } = await baseView();
    const settler = makeUnit(10, view.me, 'Settler', center);
    const escort = makeUnit(11, view.me, 'Spearman', center);
    const enemy = makeUnit(20, rival.id, 'Spearman', stepE(center, 1));
    view.units = [settler, escort, enemy];

    // Staying escort on same tile: safe.
    expect(settlerFoundCaptureRisk(snap(), settler, [])).toBeNull();
    // Escort moving away: exposed.
    expect(
      settlerFoundCaptureRisk(snap(), settler, [{ type: 'MoveUnit', unit: escort.id, to: stepE(center, -1) }]),
    ).not.toBeNull();

    // Neighbouring escort ordered onto founding Settler: arrives in round 1 -> safe.
    escort.pos = stepE(center, -1);
    const escortOntoSettler: Order[] = [
      { type: 'FoundCity', unit: settler.id },
      { type: 'MoveUnit', unit: escort.id, to: center },
    ];
    expect(settlerFoundCaptureRisk(snap(), settler, escortOntoSettler)).toBeNull();

    // Distant escort (2 steps away) ordered onto founding Settler while enemy is adjacent (1 step away): warns about race.
    escort.pos = stepE(center, -2);
    const lateEscort: Order[] = [
      { type: 'FoundCity', unit: settler.id },
      { type: 'MoveUnit', unit: escort.id, to: center },
    ];
    const raceRisk = settlerFoundCaptureRisk(snap(), settler, lateEscort);
    expect(raceRisk).not.toBeNull();
    expect(raceRisk?.text).toContain('before your escort arrives');

    // Distant escort (2 steps away) vs enemy also 2 steps away: arrives simultaneously -> safe.
    enemy.pos = stepE(center, 2);
    expect(settlerFoundCaptureRisk(snap(), settler, lateEscort)).toBeNull();
  });

  it('suppresses warning when both Settler and Spearman are ordered to the same tile this turn', async () => {
    const { view, rival, makeUnit, center, stepE } = await baseView();
    const dest = stepE(center, 1);
    const settler = makeUnit(10, view.me, 'Settler', center);
    const escort = makeUnit(11, view.me, 'Spearman', center);
    const enemy = makeUnit(20, rival.id, 'Spearman', stepE(dest, 1));
    view.units = [settler, escort, enemy];

    const moveSettler: Extract<Order, { type: 'MoveUnit' }> = { type: 'MoveUnit', unit: settler.id, to: dest };
    const moveEscort: Order = { type: 'MoveUnit', unit: escort.id, to: dest };
    // Moving unescorted warns; moving together with Spearman suppresses the warning.
    expect(settlerMoveCaptureRisk(view, settler, moveSettler, [moveSettler])).not.toBeNull();
    expect(settlerMoveCaptureRisk(view, settler, moveSettler, [moveSettler, moveEscort])).toBeNull();
  });

  it('treats both own and teammate cities as shelter', async () => {
    const { view, snap, rival, teammate, makeUnit, templateCity, center, stepE } = await baseView();
    const settler = makeUnit(10, view.me, 'Settler', center);
    const enemy = makeUnit(20, rival.id, 'Spearman', stepE(center, 1));
    view.units = [settler, enemy];
    expect(settlerFoundCaptureRisk(snap(), settler)).not.toBeNull();

    view.cities = [{ ...structuredClone(templateCity), id: 55, owner: teammate.id, pos: center, detail: null }];
    expect(settlerFoundCaptureRisk(snap(), settler)).toBeNull();
  });

  it('uses core unitsCanReach so a river around the Settler prevents false alarms', async () => {
    const { view, snap, rival, makeUnit, setTile, center, stepE } = await baseView();
    const settler = makeUnit(10, view.me, 'Settler', center);
    const spear = makeUnit(20, rival.id, 'Spearman', stepE(center, 2));
    view.units = [settler, spear];

    // Across open Plains (2 moves): reachable.
    expect(settlerFoundCaptureRisk(snap(), settler)).not.toBeNull();

    // River on all edges of the Settler's tile: entering costs 2 moves, so 2-move Spearman 2 tiles away cannot reach.
    setTile(center, { river: 0x3f });
    expect(settlerFoundCaptureRisk(snap(), settler)).toBeNull();

    // An adjacent Spearman (full moves) CAN still cross the river to capture.
    spear.pos = stepE(center, 1);
    expect(settlerFoundCaptureRisk(snap(), settler)).not.toBeNull();
  });

  it('respects terrain costs, road bonuses, occupation lock, Mountains shelter, fog, and queued DeclareWar', async () => {
    const { view, snap, rival, setWar, makeUnit, setTile, center, stepE } = await baseView('Switzerland', 'Germany');
    const settler = makeUnit(10, view.me, 'Settler', center);
    const spear = makeUnit(20, rival.id, 'Spearman', stepE(center, 2));
    view.units = [settler, spear];

    // Hills on Settler tile (cost 2): 2-move Spearman 2 tiles away cannot reach; 3-move Horseman can.
    setTile(center, { terrain: 'Hills' });
    expect(settlerFoundCaptureRisk(snap(), settler)).toBeNull();
    const horse = makeUnit(21, rival.id, 'Horseman', stepE(center, 2));
    view.units = [settler, horse];
    expect(settlerFoundCaptureRisk(snap(), settler)).not.toBeNull();

    // Mountains shelter: German enemy adjacent cannot capture lone Settler; Swiss enemy can.
    setTile(center, { terrain: 'Mountains' });
    spear.pos = stepE(center, 1);
    view.units = [settler, spear];
    expect(settlerFoundCaptureRisk(snap(), settler)).toBeNull();
    rival.faction = 'Switzerland';
    expect(settlerFoundCaptureRisk(snap(), settler)).not.toBeNull();
    rival.faction = 'Germany';

    // Occupation-locked enemy adjacent on Plains cannot leave its city.
    setTile(center, { terrain: 'Plains' });
    spear.occupation_lock = 0;
    expect(settlerFoundCaptureRisk(snap(), settler)).toBeNull();
    spear.occupation_lock = null;

    // Peaceful rival: ignored unless same-turn DeclareWar is queued.
    setWar(false);
    view.diplomacy.actions = [{ order: { type: 'DeclareWar', against: rival.team }, effective_turn: view.turn, cost: 0, blocked_reason: null }];
    expect(settlerFoundCaptureRisk(snap(), settler, [])).toBeNull();
    expect(settlerFoundCaptureRisk(snap(), settler, [{ type: 'DeclareWar', against: rival.team }])).not.toBeNull();

    // Unexplored tiles around enemy block projection without peeking fog.
    setWar(true);
    spear.pos = stepE(center, 2);
    for (const n of neighbors(center)) {
      if (distance(n, spear.pos) <= 1) setTile(n, { explored: false });
    }
    expect(settlerFoundCaptureRisk(snap(), settler)).toBeNull();
  });
});

describe('settlerMoveEndHex road bonus and settlerOrderCaptureRisks', () => {
  it('does not double-count the road turn-start bonus when computing Settler turn-1 end hex', async () => {
    const { view, snap, rival, makeUnit, setTile, center, stepE } = await baseView();
    // Settler (max_moves = 2) starts on a Road (+1 move = 3 moves total -> reaches 3 Plains tiles, NOT 4).
    setTile(center, { road: 64 });
    const tile3 = stepE(center, 3);
    const tile4 = stepE(center, 4);
    const settler = makeUnit(10, view.me, 'Settler', center);
    view.units = [settler];

    const order: Extract<Order, { type: 'MoveUnit' }> = { type: 'MoveUnit', unit: settler.id, to: tile4 };
    expect(settlerMoveEndHex(snap(), settler, order)).toEqual(tile3);

    // Enemy 2 tiles past tile4 (distance 3 from tile3, distance 2 from tile4): cannot reach tile3 -> no warning.
    const farEnemy = makeUnit(20, rival.id, 'Spearman', stepE(tile4, 2));
    view.units = [settler, farEnemy];
    expect(settlerMoveCaptureRisk(snap(), settler, order, [order])).toBeNull();

    // Enemy 2 tiles past tile3 (at tile4 + 1, distance 2 from tile3): CAN reach tile3 -> warns on tile3!
    farEnemy.pos = stepE(tile3, 2);
    const risk = settlerMoveCaptureRisk(snap(), settler, order, [order]);
    expect(risk).not.toBeNull();
    expect(hexEq(risk!.tile, tile3)).toBe(true);
  });

  it('tracks queued FoundCity / MoveUnit risks and skips refused orders', async () => {
    const { view, rival, makeUnit, center, stepE } = await baseView();
    const settler = makeUnit(10, view.me, 'Settler', center);
    const enemy = makeUnit(20, rival.id, 'Spearman', stepE(center, 2));
    view.units = [settler, enemy];

    const foundOrders: Order[] = [{ type: 'FoundCity', unit: settler.id }];
    const foundRisks = settlerOrderCaptureRisks(view, foundOrders);
    expect(foundRisks).toHaveLength(1);
    expect(foundRisks[0]?.orderIndex).toBe(0);
    expect(foundRisks[0]?.action).toBe('found');
    expect(settlerOrderCaptureRisks(view, foundOrders, [{ index: 0, message: 'Too close' }])).toEqual([]);

    const retreat: Extract<Order, { type: 'MoveUnit' }> = { type: 'MoveUnit', unit: settler.id, to: stepE(center, -2) };
    expect(settlerMoveCaptureRisk(view, settler, retreat, [retreat])).toBeNull();

    const advance: Extract<Order, { type: 'MoveUnit' }> = { type: 'MoveUnit', unit: settler.id, to: stepE(center, 1) };
    const moveRisks = settlerOrderCaptureRisks(view, [advance]);
    expect(moveRisks).toHaveLength(1);
    expect(moveRisks[0]?.action).toBe('move');
    expect(moveRisks[0]?.text).toContain('at its destination this turn');
  });
});
