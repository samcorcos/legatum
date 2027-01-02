import { describe, expect, it } from 'vitest';
import type { Order, PlayerView, UnitView } from './types';
import {
  clearUnitOrder,
  describeOrder,
  errorsWhere,
  nextUnitNeedingOrders,
  pendingProduction,
  pendingUnitOrder,
  queueAfterBuild,
  removeOrderAt,
  setProductionQueue,
  setUnitOrder,
  toggleBuy,
  toggleBuyTile,
  pendingTile,
  unitsNeedingOrders,
  acceptedOrders,
  heldOrder,
} from './orders';

const unit = (id: number, over: Partial<UnitView> = {}): UnitView => ({
  id,
  owner: 0,
  kind: 'Spearman',
  pos: { q: id, r: 0 },
  hp: 100,
  moves_left: 2,
  max_moves: 2,
  goto: null,
  fortify: 0,
  strength: 20,
  ranged: 0,
  range: 0,
  military: true,
  upgrade_cost: null,
  ...over,
});

const view = (units: UnitView[], cities: { id: number; owner: number; name: string }[] = []) =>
  ({
    me: 0,
    players: [{ id: 0, faction: 'India' }],
    units,
    cities: cities.map((c) => ({ ...c, pos: { q: 0, r: 0 } })),
  }) as unknown as PlayerView;

describe('unit orders', () => {
  it('one action per unit: a new action replaces the old one', () => {
    let o: Order[] = [];
    o = setUnitOrder(o, { type: 'MoveUnit', unit: 1, to: { q: 3, r: 0 } });
    o = setUnitOrder(o, { type: 'SleepUnit', unit: 2 });
    o = setUnitOrder(o, { type: 'FoundCity', unit: 1 });
    expect(o).toHaveLength(2);
    expect(pendingUnitOrder(o, 1)?.type).toBe('FoundCity');
    expect(pendingUnitOrder(o, 2)?.type).toBe('SleepUnit');
  });

  it('rejects non-unit orders and clears', () => {
    expect(() => setUnitOrder([], { type: 'SetResearch', tech: 'Currency' })).toThrow();
    const o = setUnitOrder([], { type: 'SleepUnit', unit: 5 });
    expect(clearUnitOrder(o, 5)).toEqual([]);
    expect(clearUnitOrder(o, 6)).toEqual(o);
  });

  it('city and research orders stay alongside unit orders', () => {
    let o: Order[] = [{ type: 'SetResearch', tech: 'BronzeWorking' }];
    o = setUnitOrder(o, { type: 'SleepUnit', unit: 1 });
    expect(o).toHaveLength(2);
  });
});

describe('city orders', () => {
  it('production replaces per city', () => {
    const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
    const granary = { kind: 'Building', building: 'Granary' } as const;
    let o: Order[] = [];
    o = setProductionQueue(o, 7, [spearman]);
    o = setProductionQueue(o, 7, [granary]);
    o = setProductionQueue(o, 8, [spearman]);
    expect(o).toHaveLength(2);
    expect(pendingProduction(o, 7)).toEqual(granary);
  });

  it('buy toggles and is at most one per city', () => {
    let o = toggleBuy([], 3, { kind: 'Unit', unit: 'Spearman' });
    expect(o).toEqual([{ type: 'BuyItem', city: 3, item: { kind: 'Unit', unit: 'Spearman' } }]);
    o = toggleBuy(o, 4, { kind: 'Unit', unit: 'Spearman' });
    o = toggleBuy(o, 3, { kind: 'Unit', unit: 'Spearman' });
    expect(o).toEqual([{ type: 'BuyItem', city: 4, item: { kind: 'Unit', unit: 'Spearman' } }]);
  });

  it('a tile purchase shares the city purchase slot with an item and a hire, and toggles off', () => {
    const tile = { q: 3, r: 2 };
    const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
    let o = toggleBuyTile([], 3, tile);
    expect(o).toEqual([{ type: 'BuyTile', city: 3, tile }]);
    expect(pendingTile(o, 3)).toEqual({ type: 'BuyTile', city: 3, tile });
    // Another tile replaces it; an item replaces the tile; the tile replaces an item and a hire.
    o = toggleBuyTile(o, 3, { q: 4, r: 2 });
    expect(o).toEqual([{ type: 'BuyTile', city: 3, tile: { q: 4, r: 2 } }]);
    o = toggleBuy(o, 3, spearman);
    expect(o).toEqual([{ type: 'BuyItem', city: 3, item: spearman }]);
    o = toggleBuyTile(o, 3, tile);
    expect(o).toEqual([{ type: 'BuyTile', city: 3, tile }]);
    // Other cities are untouched, and clicking the queued tile cancels it.
    o = toggleBuyTile([{ type: 'BuyItem', city: 4, item: spearman }, ...o], 3, tile);
    expect(o).toEqual([{ type: 'BuyItem', city: 4, item: spearman }]);
  });

  it('changes production without changing the purchased item or its spending order', () => {
    const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
    const scout = { kind: 'Unit', unit: 'Scout' } as const;
    const original: Order[] = [{ type: 'BuyItem', city: 7, item: spearman }, { type: 'BuyItem', city: 8, item: spearman }];
    const changed = setProductionQueue(original, 7, [spearman]);
    expect(changed).toEqual([{ type: 'SetProductionQueue', city: 7, queue: [spearman] }, ...original]);
    const replaced = setProductionQueue(changed, 7, [scout]);
    expect(replaced).toEqual([{ type: 'SetProductionQueue', city: 7, queue: [scout] }, ...original]);
    expect(toggleBuy(replaced, 7, spearman)).toEqual([
      { type: 'SetProductionQueue', city: 7, queue: [scout] }, { type: 'BuyItem', city: 8, item: spearman },
    ]);
  });

  it('removeOrderAt removes by index', () => {
    const o: Order[] = [
      { type: 'SleepUnit', unit: 1 },
      { type: 'SleepUnit', unit: 2 },
    ];
    expect(removeOrderAt(o, 0)).toEqual([{ type: 'SleepUnit', unit: 2 }]);
  });
});

describe('next unit needing orders', () => {
  const v = view([
    unit(1),
    unit(2, { goto: { q: 9, r: 9 } }),
    unit(3, { fortify: 3, standing_order: 'Sleep' }),
    unit(4, { kind: 'Settler', military: false }),
    unit(5, { owner: 1 }),
  ]);

  it('lists idle own units without destinations, an explicit Fortify/Wait order or a pending order', () => {
    expect(unitsNeedingOrders(v, []).map((u) => u.id)).toEqual([1, 4]);
    expect(unitsNeedingOrders(v, [{ type: 'SleepUnit', unit: 1 }]).map((u) => u.id)).toEqual([4]);
    expect(unitsNeedingOrders(v, [{ type: 'SkipUnit', unit: 4 }]).map((u) => u.id)).toEqual([1]);
  });

  it('cycles after the current unit and wraps', () => {
    expect(nextUnitNeedingOrders(v, [], null)?.id).toBe(1);
    expect(nextUnitNeedingOrders(v, [], 1)?.id).toBe(4);
    expect(nextUnitNeedingOrders(v, [], 4)?.id).toBe(1);
    expect(nextUnitNeedingOrders(v, [{ type: 'SleepUnit', unit: 1 }, { type: 'SleepUnit', unit: 4 }], null)).toBeNull();
  });

  it('keeps a healing unit out of the cycle until it wakes healed, then returns it', () => {
    const healing = view([unit(1, { hp: 60, standing_order: 'Heal' }), unit(2, { hp: 100, needs_orders: true })]);
    expect(unitsNeedingOrders(healing, []).map((u) => u.id)).toEqual([2]);
    expect(unitsNeedingOrders(healing, [{ type: 'SleepUnit', unit: 2, until_healed: true }]).map((u) => u.id)).toEqual([]);
    expect(describeOrder({ type: 'SleepUnit', unit: 1, until_healed: true }, healing)).toBe('Spearman: healing until full health, then asks for orders');
    // A later plain Fortify replaces a pending Heal for the same unit.
    const replaced = setUnitOrder([{ type: 'SleepUnit', unit: 1, until_healed: true }], { type: 'SleepUnit', unit: 1 });
    expect(replaced).toEqual([{ type: 'SleepUnit', unit: 1 }]);
  });

  it('returns sleeping units whose automation stopped to the cycle', () => {
    const stopped = view([unit(1, { fortify: 6, needs_orders: true }), unit(2, { fortify: 6, standing_order: 'Sleep' })]);
    expect(nextUnitNeedingOrders(stopped, [], null)?.id).toBe(1);
    expect(nextUnitNeedingOrders(stopped, [], 1)?.id).toBe(1);
    expect(nextUnitNeedingOrders(stopped, [{ type: 'SleepUnit', unit: 1 }], null)).toBeNull();
    expect(nextUnitNeedingOrders(stopped, [{ type: 'SkipUnit', unit: 1 }], null)).toBeNull();
  });
});

describe('pending orders name an attack (#1597)', () => {
  // Rome (player 0, team 0) at War with Sparta (player 1, team 1), at Peace with India (player 2, team 2).
  const war = (units: UnitView[], cities: { id: number; owner: number; name: string; pos: { q: number; r: number }; hp?: number; visible?: boolean }[] = []) =>
    ({
      me: 0,
      team: 0,
      players: [{ id: 0, team: 0, faction: 'Rome' }, { id: 1, team: 1, faction: 'Sparta' }, { id: 2, team: 2, faction: 'India' }],
      empires: [{ team: 1, name: 'Sparta' }, { team: 2, name: 'India' }],
      diplomacy: { relations: [{ a: 0, b: 1, state: 'War' }, { a: 0, b: 2, state: 'Peace' }], proposals: [], actions: [] },
      units,
      cities: cities.map((c) => ({ hp: 200, ...c })),
      tiles: [],
      width: 20,
      height: 20,
    }) as unknown as PlayerView;
  const spear = (id: number) => unit(id, { pos: { q: 4, r: 4 } });
  const hoplite = unit(9, { owner: 1, kind: 'Spearman', pos: { q: 5, r: 4 } });

  it('names the enemy unit for a direct attack and a path, and keeps the place', () => {
    const v = war([spear(1), spear(2), hoplite]);
    const direct = describeOrder({ type: 'MoveUnit', unit: 1, to: hoplite.pos }, v);
    const path = describeOrder({ type: 'MoveUnitPath', unit: 2, to: hoplite.pos, path: [hoplite.pos] } as Order, v);
    expect(direct).toMatch(/^Spearman: attack Spartan Hoplite \(.+\)$/);
    expect(path).toBe(direct);
    expect(direct).not.toContain('move to');
  });

  it('names the escort in melee, ranged and air orders on a civilian’s tile (#5105)', () => {
    const target = hoplite.pos;
    const settler = unit(3, { owner: 1, kind: 'Settler', military: false, pos: target });
    const archer = unit(4, { owner: 1, kind: 'Archer', pos: target });
    const shot: Order = { type: 'RangedAttack', unit: 2, target };
    const strike: Order = { type: 'AirStrike', plane: 5, target };
    for (const pair of [[settler, archer], [archer, settler]]) {
      const v = war([spear(1), unit(2, { kind: 'Archer' }), ...pair]);
      expect(describeOrder({ type: 'MoveUnit', unit: 1, to: target }, v)).toContain('attack Archer');
      expect(describeOrder(shot, v)).toContain('ranged attack on Sparta Archer');
      expect(describeOrder(strike, v)).toContain('air strike on Sparta Archer');
    }
    const city = war([settler, archer], [{ id: 3, owner: 1, name: 'Corinth', pos: target }]);
    expect(describeOrder(shot, city)).toContain('ranged attack on Corinth');
    expect(describeOrder(strike, city)).toContain('air strike on Corinth');
  });

  it('names a city with HP, and its garrison once the city is at 0 HP', () => {
    const at = { q: 5, r: 4 };
    const garrison = { ...hoplite, pos: at };
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: at }, war([spear(1), garrison], [{ id: 3, owner: 1, name: 'Sparta', pos: at }])))
      .toBe('Spearman: attack Sparta');
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: at }, war([spear(1), garrison], [{ id: 3, owner: 1, name: 'Sparta', pos: at, hp: 0 }])))
      .toBe('Spearman: attack Spartan Hoplite (Sparta)');
  });

  it('keeps movement wording for friendly, peaceful, empty and unseen destinations, and for civilians', () => {
    const friend = unit(5, { pos: { q: 5, r: 4 } });
    const indian = unit(6, { owner: 2, pos: { q: 6, r: 4 } });
    const v = war([spear(1), friend, indian, hoplite, unit(7, { kind: 'Settler', military: false, pos: { q: 4, r: 5 } })]);
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: friend.pos }, v)).toMatch(/: move to /);
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: indian.pos }, v)).toMatch(/: move to /);
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: { q: 9, r: 9 } }, v)).toMatch(/: move to /);
    expect(describeOrder({ type: 'MoveUnit', unit: 7, to: hoplite.pos }, v)).toMatch(/: move to /);
    // An enemy the viewer no longer sees is not in the view: the line stays a move.
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: hoplite.pos }, war([spear(1)]))).toMatch(/: move to /);
    // A hostile city remembered through fog is still in the view, but it is not a seen target.
    const at = { q: 5, r: 4 };
    const fogged = war([spear(1), spear(2)], [{ id: 3, owner: 1, name: 'Sparta', pos: at, visible: false }]);
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: at }, fogged)).toBe('Spearman: move to Sparta');
    expect(describeOrder({ type: 'MoveUnitPath', unit: 2, to: at, path: [at] } as Order, fogged)).toBe('Spearman: move to Sparta');
    const seen = war([spear(1)], [{ id: 3, owner: 1, name: 'Sparta', pos: at, visible: true }]);
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: at }, seen)).toBe('Spearman: attack Sparta');
  });

  it('names an attack on a War declared this turn, but not one that starts next turn (#2813)', () => {
    const indian = unit(6, { owner: 2, pos: { q: 6, r: 4 } });
    const v = { ...war([spear(1), indian]), turn: 4 } as PlayerView;
    v.diplomacy.relations = v.diplomacy.relations.map((r) => ({ ...r, guarantee_until: 0 }));
    const declare = { type: 'DeclareWar', against: 2, breach: false } as Order;
    const move: Order = { type: 'MoveUnit', unit: 1, to: indian.pos };
    v.diplomacy.actions = [{ order: declare, effective_turn: 4, cost: 0, blocked_reason: null, new_wars: [] }] as unknown as PlayerView['diplomacy']['actions'];
    expect(describeOrder(move, v, [declare, move])).toMatch(/^Spearman: attack Spearman \(/);
    expect(describeOrder(move, v, [move])).toMatch(/: move to /);
    v.diplomacy.actions[0]!.effective_turn = 5;
    expect(describeOrder(move, v, [declare, move])).toMatch(/: move to /);
  });
});

describe('errors, pruning, descriptions', () => {
  it('maps validation errors to the orders they belong to', () => {
    const o: Order[] = [
      { type: 'SleepUnit', unit: 1 },
      { type: 'BuyItem', city: 9, item: { kind: 'Unit', unit: 'Spearman' } },
    ];
    const errs = [{ index: 1, message: 'Not enough Gold' }];
    expect(errorsWhere(o, errs, (x) => x.type === 'BuyItem')).toEqual(['Not enough Gold']);
    expect(errorsWhere(o, errs, (x) => x.type === 'SleepUnit')).toEqual([]);
  });

  it('a refused order will not happen, but still holds its place', () => {
    const o: Order[] = [{ type: 'BuyCity', city: 3 }, { type: 'SleepUnit', unit: 1 }], errs = [{ index: 0, message: 'Not enough Gold' }];
    expect(acceptedOrders(o, errs)).toEqual([o[1]]);
    expect(heldOrder(o, errs, (x) => x.type === 'BuyCity')).toEqual({ order: o[0], refused: 'Not enough Gold' });
    expect(heldOrder(o, errs, (x) => x.type === 'SleepUnit')).toEqual({ order: o[1], refused: undefined });
    expect(heldOrder(o, errs, (x) => x.type === 'BuyItem')).toBeUndefined();
  });

  it('describes orders in plain words', () => {
    const v = view([unit(1)], [{ id: 5, owner: 0, name: 'Tithe' }]);
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: { q: 0, r: 2 } }, v)).toBe('Spearman: move to 2 tiles SE of Tithe');
    // Beyond 6 tiles from every known city: still named from the city, never raw coordinates (#5339).
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: { q: 10, r: 0 } }, v)).toBe('Spearman: move to 10 tiles E of Tithe');
    expect(describeOrder({ type: 'MoveUnitPath', unit: 1, to: { q: 10, r: 0 }, path: [{ q: 10, r: 0 }] }, v)).toBe('Spearman: move to 10 tiles E of Tithe');
    // With no cities known at all, falls back to plain English, never coordinates.
    expect(describeOrder({ type: 'MoveUnit', unit: 1, to: { q: 10, r: 0 } }, view([unit(1)]))).toBe('Spearman: move to its destination');
    expect(describeOrder({ type: 'Raze', city: 5, razing: true }, v)).toBe('Raze Tithe');
    expect(describeOrder({ type: 'Raze', city: 5, razing: false }, v)).toBe('Stop razing Tithe');
    expect(describeOrder({ type: 'SetProduction', city: 5, item: { kind: 'Building', building: 'GreatLibrary' } }, v)).toBe(
      'Tithe: build Library of Alexandria',
    );
    expect(describeOrder({ type: 'SetResearch', tech: 'Writing' }, v)).toBe('Research Writing');
    expect(describeOrder({ type: 'SetProduction', city: 5, item: { kind: 'Building', building: 'RiceStorehouse' } }, v)).toBe('Tithe: build Rice Storehouse');
    v.players[0].faction = 'Sparta';
    expect(describeOrder({ type: 'SleepUnit', unit: 1 }, v)).toBe('Spartan Hoplite: fortified until woken');
  });

  it('names a ranged target (its city, or whose unit), never a raw coordinate', () => {
    const v = view([unit(1, { kind: 'Archer' }), unit(4, { owner: 1, kind: 'Scout', pos: { q: 4, r: 0 } })], [{ id: 5, owner: 1, name: 'Harmonia' }]);
    v.players.push({ id: 1, faction: 'Switzerland', team: 1, name: 'AI 2' } as PlayerView['players'][number]);
    expect(describeOrder({ type: 'RangedAttack', unit: 1, target: { q: 0, r: 0 } }, v)).toBe('Archer: ranged attack on Harmonia');
    expect(describeOrder({ type: 'RangedAttack', unit: 1, target: { q: 4, r: 0 } }, v)).toMatch(/^Archer: ranged attack on \S.* Scout$/);
    expect(describeOrder({ type: 'RangedAttack', unit: 1, target: { q: 2, r: 0 } }, v)).toBe('Archer: ranged attack on 2 tiles E of Harmonia');
  });
});

describe('queueAfterBuild with Upgrade Walls copies', () => {
  const walls = { kind: 'Building', building: 'UpgradeWalls' } as const;
  const spear = { kind: 'Unit', unit: 'Spearman' } as const;
  it('replaces the build and keeps every other queued copy', () => {
    expect(queueAfterBuild([spear, walls, walls, walls, walls, walls], spear, walls)).toEqual([walls, walls, walls, walls, walls]);
  });
  it('leaves the plan alone when an upgrade is already the head', () => {
    expect(queueAfterBuild([walls, walls, walls], walls, walls)).toEqual([walls, walls, walls]);
  });
  it('still drops a duplicate of an ordinary building', () => {
    const granary = { kind: 'Building', building: 'Granary' } as const;
    expect(queueAfterBuild([spear, granary], spear, granary)).toEqual([granary]);
  });
  it('drops a queued wonder built now, on that tile or another', () => {
    const dam = (q: number) => ({ kind: 'Wonder', building: 'MaribDam', tile: { q, r: 0 } }) as const;
    expect(queueAfterBuild([spear, dam(1), spear], spear, dam(1))).toEqual([dam(1), spear]);
    expect(queueAfterBuild([spear, dam(1), spear], spear, dam(2))).toEqual([dam(2), spear]);
  });
});

describe('pending orders date a declaration of war (#1644)', () => {
  // Rome (team 0) at plain Peace with Sparta (team 1), allied with India (team 2), on turn 42.
  const v = {
    me: 0,
    team: 0,
    turn: 42,
    players: [{ id: 0, team: 0, faction: 'Rome' }, { id: 1, team: 1, faction: 'Sparta' }, { id: 2, team: 2, faction: 'India' }],
    empires: [{ team: 1, name: 'Sparta' }, { team: 2, name: 'India' }],
    diplomacy: { relations: [{ a: 0, b: 1, state: 'Peace' }, { a: 0, b: 2, state: 'Alliance' }], proposals: [], actions: [] },
    units: [],
    cities: [],
  } as unknown as PlayerView;

  it('a surprise war on a team at Peace begins this turn', () => {
    const text = describeOrder({ type: 'DeclareWar', against: 1 }, v);
    expect(text).toMatch(/^Declare War on .+ · begins this turn$/);
    expect(text).not.toContain('turn 43');
  });

  it('breaking an Alliance still waits a turn and is a betrayal', () => {
    const text = describeOrder({ type: 'DeclareWar', against: 2 }, v);
    expect(text).toMatch(/^Declare War on your ally .+ · betrayal · begins turn 43$/);
  });

  it('a people takes "the", and an empire you have not met keeps its name hidden', () => {
    const celts = { ...v, players: v.players.map((p) => (p.id === 1 ? { ...p, faction: 'Celts' as const } : p)) };
    expect(describeOrder({ type: 'DeclareWar', against: 1 }, celts)).toBe('Declare War on the Celts · begins this turn');
    const unmet = { ...celts, team: 0, diplomacy: { ...v.diplomacy, met: [] } } as unknown as PlayerView;
    expect(describeOrder({ type: 'DeclareWar', against: 1 }, unmet)).toBe('Declare War on an unknown empire · begins this turn');
  });
});
