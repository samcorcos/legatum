import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { WasmClient } from './wasmClient';
import { previewPath } from './path';
import { tileIndex } from './hex';
import { addWaypointSelected, enemyAt, queuedAttack, routeStops, moveSelected, waypointRoute } from './commands';
import { useGame } from './store';
import type { Hex, Order } from './types';

const available = existsSync(fileURLToPath(new URL('./wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;
const middle = { q: 4, r: 4 };

async function fixture(city = false, holding = false, mates = false) {
  const client = makeCore();
  const setup = await client.standardSetup('42', 'Switzerland', 'Switzerland', 'A', 'B');
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: mates ? 0 : i, is_human: true }));
  setup.width = setup.height = 20;
  await client.newGame(setup);
  // Fixture construction only: replace all u64 bitsets with zeros before serializing.
  // Subsequent save/load round trips always keep the save opaque.
  const s = JSON.parse(client.save());
  // These combat fixtures explicitly assume War; new games otherwise begin at Peace.
  s.diplomacy.relations.forEach((r: { state: string }) => { r.state = 'War'; });
  delete s.archive; // This constructed scenario is not a replay of the generated opening.
  s.map.tiles.forEach((t: { terrain: string; ruin: boolean; owner: number | null; city: number | null }) => Object.assign(t, { terrain: 'Grassland', ruin: false, owner: null, city: null }));
  s.players.forEach((p: { explored: { words: number[] }; tile_memory: unknown[] }) => { p.explored.words.fill(0); p.tile_memory.fill(null); });
  const unit = (id: number, owner: number, kind: string, pos: Hex, hp = 100) => ({ id, owner, kind, pos, hp, moves_left: 2, goto: null, fortify: 0, acted: false });
  s.units = {
    1: unit(1, 0, city ? 'Pikeman' : 'Archer', { q: 5, r: 4 }),
    2: unit(2, city ? 1 : 0, city ? 'Spearman' : 'Archer', holding ? middle : { q: 4, r: 5 }, city ? 10 : 100),
  };
  s.next_unit_id = 2;
  const city0 = (id: number, owner: number, name: string, pos: Hex, extra: object) => ({
    id, owner, founder: owner, name, pos, population: 3, food_stored: 0, production_stored: 0, producing: null, bought: null,
    buildings: [], hp: 0, border_progress: 0, tiles_claimed: 0, is_capital: false, founded_turn: 1, resistance: 0, ...extra,
  });
  // A far city each keeps both empires alive (an empire with no city is eliminated at turn end).
  s.cities = {
    ...(city ? { 1: city0(1, 1, 'Redoubt', middle, { is_capital: true }) } : {}),
    2: city0(2, 0, 'Keep 0', { q: 1, r: 1 }, { population: 1, hp: 200, original_capital: true }),
    3: city0(3, 1, 'Keep 1', { q: 10, r: 10 }, { population: 1, hp: 200, original_capital: true }),
  };
  for (const c of [s.cities[2], s.cities[3]] as { id: number; owner: number; pos: Hex }[]) {
    Object.assign(s.map.tiles[tileIndex(c.pos, s.map.width, s.map.height)], { owner: c.owner, city: c.id });
  }
  s.next_city_id = 3;
  client.load(JSON.stringify(s));
  return client;
}

describe.skipIf(!available)('F8/F12 real WASM scenarios', () => {
  beforeAll(async () => {
    const path = './wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('both confirmed Archer orders follow the actual client preview, through save/load', async () => {
    vi.useFakeTimers();
    try {
      const client = await fixture();
      const view = client.view(0);
      const goals = [{ q: 4, r: 3 }, { q: 5, r: 3 }];
      useGame.setState(useGame.getInitialState(), true);
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [[], []], seat: 0 });
      const previews: Hex[][] = [];
      for (const [i, id] of [1, 2].entries()) {
        useGame.setState({ selection: { kind: 'unit', id } });
        const u = view.units.find((u) => u.id === id)!;
        previews.push(previewPath(view, u.pos, goals[i], useGame.getState().orders[0], id)!);
        moveSelected(goals[i]);
      }
      const orders = useGame.getState().orders[0];
      expect(orders).toEqual([1, 2].map((unit, i) => ({ type: 'MoveUnitPath', unit, to: goals[i], path: previews[i] })));
      expect(previews[0]).toContainEqual(middle);
      expect(previews[1]).toContainEqual(middle);
      expect(client.validate(0, orders)).toEqual([]);
      client.load(client.save());
      const result = client.endTurn({ 0: orders, 1: [] });
      for (const [i, id] of [1, 2].entries()) {
        const walked = result.events.flatMap((e) => e.type === 'UnitMoved' && e.unit === id ? [e.to] : []);
        expect(walked).toEqual(previews[i]);
        expect(client.view(0).units.find((u) => u.id === id)?.pos).toEqual(goals[i]);
      }
      const moved = result.events.flatMap((e) => e.type === 'UnitMoved' && (e.unit === 1 || e.unit === 2)
        ? [{ unit: e.unit, to: e.to }] : []);
      expect(moved).toEqual([
        { unit: 1, to: middle }, { unit: 1, to: goals[0] },
        { unit: 2, to: middle }, { unit: 2, to: goals[1] },
      ]);
      expect(result.events.some((e) => e.type === 'Bounce' || e.type === 'MoveBlocked')).toBe(false);
    } finally {
      useGame.setState(useGame.getInitialState(), true);
      vi.useRealTimers();
    }
  });

  it('Shift+right-click stops build one exact route that core accepts and walks', async () => {
    const client = await fixture();
    const view = client.view(0);
    try {
      useGame.setState(useGame.getInitialState(), true);
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [[], []], seat: 0, selection: { kind: 'unit', id: 1 } });
      const stop = { q: 7, r: 4 }, end = { q: 6, r: 5 };
      addWaypointSelected(stop);
      // The unit stays selected while Shift is held, so the next stop goes to the same unit.
      await new Promise((r) => setTimeout(r, 200));
      expect(useGame.getState().selection).toEqual({ kind: 'unit', id: 1 });
      addWaypointSelected(end);
      expect(useGame.getState().error ?? null).toBeNull();
      expect(routeStops(useGame.getState().orders[0], 1)).toEqual([stop, end]);
      const [order] = useGame.getState().orders[0];
      expect(order).toMatchObject({ type: 'MoveUnitPath', unit: 1, to: end, stop_on_block: true });
      const path = order.type === 'MoveUnitPath' ? order.path : [];
      expect(path).toContainEqual(stop);
      expect(path[path.length - 1]).toEqual(end);
      expect(client.validate(0, [order])).toEqual([]);
      const result = client.endTurn({ 0: [order], 1: [] });
      const walked = result.events.flatMap((e) => e.type === 'UnitMoved' && e.unit === 1 ? [e.to] : []);
      expect(walked).toEqual(path.slice(0, walked.length));
    } finally {
      useGame.setState(useGame.getInitialState(), true);
    }
  });

  it('a stop added to a one-tile move keeps that tile: both are queued, in order, and the route is drawn from it', async () => {
    const client = await fixture();
    const view = client.view(0);
    try {
      useGame.setState(useGame.getInitialState(), true);
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [[], []], seat: 0, selection: { kind: 'unit', id: 1 } });
      const first = { q: 6, r: 4 }, stop = { q: 7, r: 4 };
      moveSelected(first);
      expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: 1, to: first }]);
      useGame.setState({ selection: { kind: 'unit', id: 1 } });
      // The card's Shift preview plans from here (MapCards.tsx `waypointBase`).
      expect(waypointRoute(useGame.getState().orders[0], 1, { q: 5, r: 4 })).toEqual([first]);
      addWaypointSelected(stop);
      expect(useGame.getState().error ?? null).toBeNull();
      const [order] = useGame.getState().orders[0];
      expect(order).toMatchObject({ type: 'MoveUnitPath', unit: 1, to: stop, stop_on_block: true });
      const path = order.type === 'MoveUnitPath' ? order.path : [];
      expect(path[0]).toEqual(first);
      expect(path).toEqual([first, stop]);
      expect(routeStops(useGame.getState().orders[0], 1)).toEqual([first, stop]);
      expect(client.validate(0, [order])).toEqual([]);
      // Without the unit's tile a one-tile move is no route to extend (routeStops' use).
      expect(waypointRoute([{ type: 'MoveUnit', unit: 1, to: first }], 1)).toBeNull();
    } finally {
      useGame.setState(useGame.getInitialState(), true);
    }
  });

  it("a stop added to a longer move marks that move's destination as the first stop", async () => {
    const client = await fixture();
    const view = client.view(0);
    try {
      useGame.setState(useGame.getInitialState(), true);
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [[], []], seat: 0, selection: { kind: 'unit', id: 1 } });
      const first = { q: 7, r: 4 }, stop = { q: 6, r: 5 };
      moveSelected(first);
      useGame.setState({ selection: { kind: 'unit', id: 1 } });
      expect(useGame.getState().orders[0]).toContainEqual(expect.objectContaining({ type: 'MoveUnitPath', unit: 1, to: first }));
      addWaypointSelected(stop);
      expect(useGame.getState().error ?? null).toBeNull();
      expect(routeStops(useGame.getState().orders[0], 1)).toEqual([first, stop]);
    } finally {
      useGame.setState(useGame.getInitialState(), true);
    }
  });

  it('a one-tile attack on a War declared this turn takes no stop: the attack is kept', async () => {
    // Player 1's Spearman stands next to the Pikeman.
    const client = await fixture(true);
    const peace = JSON.parse(client.save());
    peace.diplomacy.relations.forEach((r: { state: string; guarantee_until: number }) => { r.state = 'Peace'; r.guarantee_until = 0; });
    delete peace.archive; // Constructed, as in `fixture`.
    client.load(JSON.stringify(peace));
    const view = client.view(0);
    try {
      useGame.setState(useGame.getInitialState(), true);
      const theirs = { q: 4, r: 5 };
      const team = view.players.find((p) => p.id === 1)!.team;
      const queued: Order[] = [{ type: 'DeclareWar', against: team, breach: false }, { type: 'MoveUnit', unit: 1, to: theirs }];
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [queued, []], seat: 0, selection: { kind: 'unit', id: 1 } });
      // The War is only queued: the view still says Peace, but the move is an attack.
      expect(enemyAt(view, theirs)).toBeNull();
      expect(waypointRoute(queued, 1, { q: 5, r: 4 })).toEqual([theirs]);
      addWaypointSelected({ q: 6, r: 4 });
      expect(useGame.getState().error).toMatch(/^This route already ends in an attack\./);
      expect(useGame.getState().orders[0]).toEqual(queued);
    } finally {
      useGame.setState(useGame.getInitialState(), true);
    }
  });

  it('a longer attack on a War declared this turn takes no stop: the attack is kept (#2779)', async () => {
    const client = await fixture(true);
    const peace = JSON.parse(client.save());
    peace.diplomacy.relations.forEach((r: { state: string; guarantee_until: number }) => { r.state = 'Peace'; r.guarantee_until = 0; });
    peace.units[1].pos = { q: 6, r: 4 }; // Two tiles from the Spearman.
    delete peace.archive; // Constructed, as in `fixture`.
    client.load(JSON.stringify(peace));
    const view = client.view(0);
    try {
      useGame.setState(useGame.getInitialState(), true);
      const theirs = { q: 4, r: 5 };
      const team = view.players.find((p) => p.id === 1)!.team;
      // Declare War queues the attack as a plain move, which `waypointRoute` does not see.
      const queued: Order[] = [{ type: 'DeclareWar', against: team, breach: false }, { type: 'MoveUnit', unit: 1, to: theirs }];
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [queued, []], seat: 0, selection: { kind: 'unit', id: 1 } });
      expect(waypointRoute(queued, 1, { q: 6, r: 4 })).toBeNull();
      expect(queuedAttack(view, queued, 1)).toEqual(theirs);
      addWaypointSelected({ q: 6, r: 5 });
      expect(useGame.getState().error).toMatch(/^This route already ends in an attack\./);
      expect(useGame.getState().orders[0]).toEqual(queued);
      // On the unit's own tile (a far attack's route so far ends there) it is refused too, never cancelled.
      useGame.setState({ error: null });
      addWaypointSelected({ q: 6, r: 4 });
      expect(useGame.getState().error).toMatch(/^This route already ends in an attack\./);
      expect(useGame.getState().orders[0]).toEqual(queued);
      // On the attack's own target nothing changes.
      useGame.setState({ error: null });
      addWaypointSelected(theirs);
      expect(useGame.getState().error ?? null).toBeNull();
      expect(useGame.getState().orders[0]).toEqual(queued);
      // The same for the attack as a route: the unit's own tile is refused, the target changes nothing.
      const route: Order[] = [queued[0], { type: 'MoveUnitPath', unit: 1, to: theirs, path: [{ q: 5, r: 4 }, theirs] }];
      useGame.setState({ orders: [route, []] });
      addWaypointSelected({ q: 6, r: 4 });
      expect(useGame.getState().error).toMatch(/^This route already ends in an attack\./);
      useGame.setState({ error: null });
      addWaypointSelected(theirs);
      expect(useGame.getState().error ?? null).toBeNull();
      expect(useGame.getState().orders[0]).toEqual(route);
    } finally {
      useGame.setState(useGame.getInitialState(), true);
    }
  });

  it("a Settler's move that ends on an enemy takes no stop, and says it ends on an enemy, not in an attack", async () => {
    const client = await fixture(true);
    const save = JSON.parse(client.save());
    save.units[1].kind = 'Settler';
    save.units[1].pos = { q: 6, r: 4 };
    delete save.archive; // Constructed, as in `fixture`.
    client.load(JSON.stringify(save));
    const view = client.view(0);
    try {
      useGame.setState(useGame.getInitialState(), true);
      const queued: Order[] = [{ type: 'MoveUnit', unit: 1, to: { q: 4, r: 5 } }];
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [queued, []], seat: 0, selection: { kind: 'unit', id: 1 } });
      addWaypointSelected({ q: 6, r: 5 });
      expect(useGame.getState().error).toBe('This route ends on an enemy. Right-click without Shift to start a new route.');
      expect(useGame.getState().orders[0]).toEqual(queued);
    } finally {
      useGame.setState(useGame.getInitialState(), true);
    }
  });

  it("a Settler's one-tile move onto a unit at Peace takes a stop: a civilian never attacks", async () => {
    const client = await fixture(true);
    const peace = JSON.parse(client.save());
    peace.diplomacy.relations.forEach((r: { state: string; guarantee_until: number }) => { r.state = 'Peace'; r.guarantee_until = 0; });
    peace.units[1].kind = 'Settler';
    delete peace.archive; // Constructed, as in `fixture`.
    client.load(JSON.stringify(peace));
    const view = client.view(0);
    try {
      useGame.setState(useGame.getInitialState(), true);
      const theirs = { q: 4, r: 5 };
      const queued: Order[] = [{ type: 'MoveUnit', unit: 1, to: theirs }];
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [queued, []], seat: 0, selection: { kind: 'unit', id: 1 } });
      addWaypointSelected({ q: 3, r: 5 });
      expect(useGame.getState().error ?? '').not.toMatch(/ends in an attack/);
      const order = useGame.getState().orders[0].find((o) => o.type === 'MoveUnitPath');
      expect(order && order.type === 'MoveUnitPath' && order.path[0]).toEqual(theirs);
    } finally {
      useGame.setState(useGame.getInitialState(), true);
    }
  });

  it("a stop added to a one-tile move onto a teammate's tile keeps that tile", async () => {
    // Player 1, whose Spearman stands next to the Pikeman, is your teammate.
    const client = await fixture(true, false, true);
    const view = client.view(0);
    try {
      useGame.setState(useGame.getInitialState(), true);
      const mate = { q: 4, r: 5 };
      const queued: Order[] = [{ type: 'MoveUnit', unit: 1, to: mate }];
      useGame.setState({ client, humans: [0, 1], views: [view, client.view(1)], orders: [queued, []], seat: 0, selection: { kind: 'unit', id: 1 } });
      addWaypointSelected({ q: 3, r: 5 });
      expect(useGame.getState().error).toBeFalsy();
      const order = useGame.getState().orders[0].find((o) => o.type === 'MoveUnitPath');
      expect(order && order.type === 'MoveUnitPath' && order.path[0]).toEqual(mate);
    } finally {
      useGame.setState(useGame.getInitialState(), true);
    }
  });

  it.each([false, true])('wins combat and captures a zero-HP city (holding defender: %s)', async (holding) => {
    const client = await fixture(true, holding);
    const forecast = client.forecast(0, 1, middle, 'Melee')!;
    const orders: Record<number, Order[]> = { 0: [{ type: 'MoveUnit', unit: 1, to: middle }], 1: holding ? [] : [{ type: 'MoveUnit', unit: 2, to: middle }] };
    const result = client.endTurn(orders);
    const fights = result.events.filter((e) => e.type === 'Battle');
    expect(fights).toHaveLength(1);
    expect(fights[0].damage_to_defender).toBeGreaterThan(0);
    // An incoming defender reinforces its own city first (user, 2026-10-04): the attack fights the
    // garrison it finds there, a melee rather than a meeting engagement.
    expect(fights[0].meeting).toBe(false);
    expect(result.events.some((e) => e.type === 'CityReinforced')).toBe(!holding);
    if (holding) {
      expect(fights[0].attacker_strength).toEqual(forecast.attacker_strength);
      expect(fights[0].defender_strength).toEqual(forecast.defender_strength);
    }
    expect(client.view(0).cities.find((c) => c.id === 1)?.owner).toBe(0);
    expect(client.view(0).units.find((u) => u.id === 1)?.pos).toEqual(middle);
  });
});
