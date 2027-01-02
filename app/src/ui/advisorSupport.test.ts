import { DISCOVERY_IDS } from './advisorDiscovery';
import { describe, expect, it, vi } from 'vitest';

// Lethal walled-city fire is computed by the WASM core (covered in cityFireRoute.wasm.test.ts); here
// a switch stands in for it so the Support tip's guard can be checked on the fixture engine.
const fire = vi.hoisted(() => ({ lethal: false, saves: false }));
vi.mock('../cityFire', async (importOriginal) => {
  const m = await importOriginal<typeof import('../cityFire')>();
  return { ...m, cityFireIsLethal: (...a: Parameters<typeof m.cityFireIsLethal>) => fire.lethal || m.cityFireIsLethal(...a),
    // Whether an upgrade saves a doomed unit is a core forecast (cityFireRoute.wasm.test.ts); a switch stands in here.
    upgradeSaves: (...a: Parameters<typeof m.upgradeSaves>) => (fire.lethal ? fire.saves : m.upgradeSaves(...a)) };
});
import { FixtureClient } from '../test/fixtureEngine';
import { distance, hexAt, neighbors } from '../hex';
import type { Event, Order, PlayerView, UnitView } from '../types';
import { advisorSuggestion, advisorWhy, practiceKind, supportedCity } from './advisorModel';
import { strategyTip, supportMove, SUPPORT_EXPLAINED, TIP_COOLDOWN } from './advisorTips';
import { reinforcementNote } from './forecastWarnings';
import { contextFromViews, formatEvents, CITY_HELD_REASON, MOVE_STOPPED_PREFIX } from '../format';
import { itemKey, itemName } from '../data';

/** Your city with a garrison, one melee unit beside it, and a rival at War with three units next to it. */
async function siege() {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  const v: PlayerView = client.view(0);
  v.turn = 20;
  v.stockpiles = [];
  const city = v.cities.find((c) => c.owner === v.me)!;
  const r = v.players.find((p) => p.id !== v.me && p.team !== v.team)!;
  v.diplomacy.relations = [{ ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' as const, declarers: [r.team] }];
  const base = v.units.find((u) => u.owner === v.me && u.military)!;
  v.units = v.units.filter((u) => !u.military || u.owner !== v.me);
  const ring = neighbors(city.pos);
  const garrison: UnitView = { ...base, id: 900, kind: 'Spearman', pos: city.pos };
  const supporter: UnitView = { ...base, id: 901, kind: 'Spearman', pos: ring[0] };
  const enemies: UnitView[] = [3, 4, 5].map((d, i) => ({ ...base, id: 950 + i, owner: r.id, kind: 'Spearman', pos: ring[d] }));
  v.units.push(garrison, supporter, ...enemies);
  const plan: Order[] = [{ type: 'MoveUnit', unit: supporter.id, to: city.pos }];
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  return { v, city, garrison, supporter, enemies, plan, spearman: itemName({ kind: 'Unit', unit: 'Spearman' }, faction) };
}

describe('advisor: supporting a city', () => {
  it('gives a plural people a plural verb', async () => {
    const { v, city, enemies, plan } = await siege();
    v.players.find((p) => p.id === enemies[0].owner)!.faction = 'Mongols';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)!.why).toMatch(new RegExp(`^The Mongols.* have 3 military units near ${city.name}\\.`));
  });

  it('explains support the first times the AI would support, then shortens it', async () => {
    const { v, city, supporter, plan, spearman } = await siege();
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(tip.id).toBe(`tip:support:${city.id}`);
    expect(tip.title).toBe(`Support ${city.name}`);
    expect(tip.why).toMatch(new RegExp(`has 3 military units near ${city.name}\\. Your ${spearman} can support it instead of attacking\\.$`));
    expect(tip.detail).toBe("Supporters stay on their own tile, share the city's damage and all fight back. If the garrison falls, a supporter takes its place. The order ends after two turns without support.");
    expect(tip.steps).toEqual([
      { instruction: `Click your ${spearman}.`, target: { kind: 'tile', hex: supporter.pos } },
      { instruction: `Right-click ${city.name}. On a trackpad, click with two fingers.`, target: { kind: 'tile', hex: city.pos } },
    ]);
    expect(strategyTip(v, {}, true, null, [], null, {}, [], plan)!.steps[1].instruction).toBe(`Tap Move or attack, then tap ${city.name}.`);
    expect(strategyTip(v, {}, false, { kind: 'unit', id: supporter.id }, [], null, {}, [], plan)!.current).toBe(1);
    // The same move refused: it is already ordered, and the turn button asks for its fix (#5077).
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan, undefined, plan)?.id).not.toBe(`tip:support:${city.id}`);
    // After the explained showings: the short rule, no detail. This turn's own showing doesn't count against it.
    const later = strategyTip(v, { '#support': SUPPORT_EXPLAINED }, false, null, [], null, {}, [], plan)!;
    expect(later.why).toMatch(new RegExp(`near ${city.name}\\. Your ${spearman} can support it again\\.$`));
    expect(later.detail).toBeUndefined();
    expect(strategyTip(v, { [`support:${city.id}`]: v.turn, '#support': SUPPORT_EXPLAINED }, false, null, [], null, {}, [], plan)!.detail).toBeDefined();
  });

  it('teaches support for an Archer too, which then counts as a defender (#4787)', async () => {
    const { v, city, supporter, plan } = await siege();
    Object.assign(supporter, { kind: 'Archer', ranged: 18, range: 2 });
    const tip = strategyTip(v, {}, true, null, [], null, {}, [], plan)!;
    expect(tip.id).toBe(`tip:support:${city.id}`);
    expect(tip.steps[1].instruction).toBe(`Tap Move, then tap ${city.name}.`);
    const option = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
    option.resource_blocker = null;
    const build: Order[] = [{ type: 'SetProduction', city: city.id, item: option.item }];
    expect(strategyTip(v, {}, false, null, plan, null, {}, [], build)?.id).not.toBe(`tip:defender:${city.id}`);
    v.units = v.units.filter((u) => u.id !== supporter.id);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], build)?.id).toBe(`tip:defender:${city.id}`);
  });

  it('skips a unit the city fire destroys before it moves (#1647)', async () => {
    const { v, city, plan } = await siege();
    fire.lethal = true;
    try {
      expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:support:${city.id}`);
    } finally { fire.lethal = false; }
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).toBe(`tip:support:${city.id}`);
  });

  it('names barbarians as Barbarians, never as a numbered empire', async () => {
    const { v, city, enemies, plan } = await siege();
    for (const e of enemies) e.owner = 255;
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(tip.id).toBe(`tip:support:${city.id}`);
    expect(tip.why).toMatch(new RegExp(`^Barbarians have 3 military units near ${city.name}\\.`));
    expect(tip.why).not.toMatch(/Empire/);
  });

  it('can send a second supporter to the same threatened city', async () => {
    const { v, city, supporter, plan } = await siege();
    const other = { ...supporter, id: 920, pos: neighbors(city.pos)[1] };
    v.units.push(other);
    const orders: Order[] = [{ type: 'MoveUnit', unit: other.id, to: city.pos }];
    const ctx = { view: v, orders, selection: { kind: 'unit', id: supporter.id }, humans: 1, touch: false, plan };
    const advice = advisorSuggestion(ctx, ['welcome', ...DISCOVERY_IDS, 'report', 'howToWin'], [`answer:siege:${city.id}`, `tip:support:${city.id}`]);
    expect(advice).toMatchObject({ id: `unit:${supporter.id}`, title: expect.stringContaining(`Support ${city.name}`) });
  });

  it('comes before the city alarm it answers', async () => {
    const { v, city, plan } = await siege();
    const ctx = { view: v, orders: [], selection: null, humans: 1, touch: false, plan };
    const seen = ['welcome', 'report', 'howToWin'];
    expect(advisorSuggestion({ ...ctx, plan: [] }, seen, [])?.id).not.toBe(`tip:support:${city.id}`);
    expect(advisorSuggestion(ctx, seen, [])?.id).toBe(`tip:support:${city.id}`);
    expect(advisorSuggestion(ctx, seen, [`tip:support:${city.id}`])?.id).not.toBe(`tip:support:${city.id}`);
  });

  it('shows every turn it holds, without the tip rationing', async () => {
    const { v, city, plan } = await siege();
    expect(TIP_COOLDOWN.support).toBe(0);
    expect(strategyTip(v, { [`support:${city.id}`]: v.turn - 1, '#support': 5, 'army': v.turn - 1 }, false, null, [], null, {}, [], plan)?.id).toBe(`tip:support:${city.id}`);
  });

  it('skips a supporter whose order is still running', async () => {
    const { v, city, supporter, plan } = await siege();
    supporter.goto = city.pos;
    expect(supportMove(v, plan, [])).toBeNull();
    supporter.needs_orders = true;
    expect(supportMove(v, plan, [])?.unit.id).toBe(supporter.id);
  });

  it('stays quiet once ordered, without a support move in the AI\'s plan, or without a garrison or an enemy near', async () => {
    const { v, city, garrison, supporter, enemies, plan } = await siege();
    const id = `tip:support:${city.id}`;
    expect(strategyTip(v, {}, false, null, [{ type: 'MoveUnit', unit: supporter.id, to: city.pos }], null, {}, [], plan)?.id).not.toBe(id);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(id);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], null)?.id).not.toBe(id);
    garrison.pos = neighbors(city.pos)[1];
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(id);
    garrison.pos = city.pos;
    const far = v.tiles.map((_, i) => hexAt(i, v.width)).find((p) => distance(p, city.pos) === 5)!;
    enemies.forEach((e) => { e.pos = far; });
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(id);
  });

  it('suggests a melee defender beside a city held only by its garrison, from the AI\'s plan', async () => {
    const { v, city, supporter, enemies } = await siege();
    v.units = v.units.filter((u) => u.id !== supporter.id);
    const ring2 = v.tiles.map((_, i) => hexAt(i, v.width)).filter((p) => distance(p, city.pos) === 2);
    enemies.slice(0, 2).forEach((e, i) => { e.pos = ring2[i]; });
    v.units = v.units.filter((u) => u.id !== enemies[2].id);
    const option = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
    option.resource_blocker = null;
    const plan: Order[] = [{ type: 'SetProduction', city: city.id, item: option.item }];
    const name = itemName(option.item, v.players.find((p) => p.id === v.me)?.faction);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)).toEqual({
      id: `tip:defender:${city.id}`, title: `Add a defender beside ${city.name}`,
      why: expect.stringMatching(new RegExp(`has 2 military units near ${city.name}, and only its garrison defends it\\. A unit beside ${city.name} can support it when it is attacked\\.$`)),
      detail: undefined,
      steps: [{ instruction: `Click ${city.name}.`, target: { kind: 'tile', hex: city.pos } },
        { instruction: `Build ${name}. It appears beside ${city.name}.`, target: { kind: 'control', name: 'build', value: itemKey(option.item) } }],
      current: 0, acknowledge: true, tip: true,
    });
    // Already building it, a melee unit already beside the city, a non-military plan, or one enemy: quiet.
    expect(strategyTip(v, {}, false, null, [{ type: 'SetProduction', city: city.id, item: option.item }], null, {}, [], plan)?.id).not.toBe(`tip:defender:${city.id}`);
    v.units.push({ ...supporter, pos: neighbors(city.pos)[0] });
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:defender:${city.id}`);
    v.units = v.units.filter((u) => u.id !== supporter.id);
    const building = city.detail!.options.find((o) => o.item.kind === 'Building')!.item;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [{ type: 'SetProduction', city: city.id, item: building }])?.id).not.toBe(`tip:defender:${city.id}`);
    v.units = v.units.filter((u) => u.id !== enemies[1].id);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:defender:${city.id}`);
  });

  it('suggests buying the defender when the AI\'s plan buys one, since a bought unit supports the city this turn', async () => {
    const { v, city, supporter, enemies } = await siege();
    v.units = v.units.filter((u) => u.id !== supporter.id && u.id !== enemies[2].id);
    const ring2 = v.tiles.map((_, i) => hexAt(i, v.width)).filter((p) => distance(p, city.pos) === 2);
    enemies.slice(0, 2).forEach((e, i) => { e.pos = ring2[i]; });
    const option = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
    option.resource_blocker = null;
    const plan: Order[] = [{ type: 'BuyItem', city: city.id, item: option.item }];
    // The city can't pay for it yet: no advice to buy.
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:defender:${city.id}`);
    v.economy.gold = 500;
    Object.assign(option, { buy_blocker: null, buy_block: null });
    const name = itemName(option.item, v.players.find((p) => p.id === v.me)?.faction);
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(tip.id).toBe(`tip:defender:${city.id}`);
    expect(tip.title).toBe(`Buy a defender for ${city.name}`);
    expect(tip.why).toMatch(new RegExp(`only its garrison defends it\\. A melee unit bought there supports it this turn\\.$`));
    expect(tip.steps).toEqual([
      { instruction: `Click ${city.name}.`, target: { kind: 'tile', hex: city.pos } },
      { instruction: `Click Buy beside ${name}.`, target: { kind: 'control', name: 'buyItem', value: itemKey(option.item) } },
    ]);
    // Already bought this turn: quiet.
    expect(strategyTip(v, {}, false, null, [{ type: 'BuyItem', city: city.id, item: option.item }], null, {}, [], plan)?.id).not.toBe(`tip:defender:${city.id}`);
    // A refused purchase still takes the city's one place, an item's or a tile's: every other Buy is off (#5077).
    for (const held of [{ type: 'BuyItem', city: city.id, item: option.item }, { type: 'BuyTile', city: city.id, tile: ring2[0]! }] as Order[]) {
      expect(strategyTip(v, {}, false, null, [], null, {}, [], plan, undefined, [held])?.id).not.toBe(`tip:defender:${city.id}`);
    }
    // The same for a planned build the game refuses, already first in that city's list.
    const build: Order[] = [{ type: 'SetProduction', city: city.id, item: option.item }];
    expect(strategyTip(v, {}, false, null, [], null, {}, [], build)?.id).toBe(`tip:defender:${city.id}`);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], build, undefined, build)?.id).not.toBe(`tip:defender:${city.id}`);
  });

  it('leaves Scouts out of defender threats, second defenders, and Scout builds/buys, while keeping a Scout garrison', async () => {
    const { v, city, garrison, supporter, enemies, plan: supportPlan } = await siege();
    const ring2 = v.tiles.map((_, i) => hexAt(i, v.width)).filter((p) => distance(p, city.pos) === 2);
    const spearmanOpt = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
    const scoutOpt = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Scout')!;
    expect(scoutOpt).toBeDefined();
    spearmanOpt.resource_blocker = null;
    scoutOpt.resource_blocker = null;
    const spearmanBuild: Order[] = [{ type: 'SetProduction', city: city.id, item: spearmanOpt.item }];

    // Regression guard: with a friendly Scout as the garrison, tip:support still shows when the plan moves a Spearman in.
    garrison.kind = 'Scout';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], supportPlan)?.id).toBe(`tip:support:${city.id}`);

    // Regression guard: with a friendly Scout as the garrison, tip:defender still shows against two enemy Spearmen.
    v.units = v.units.filter((u) => u.id !== supporter.id && u.id !== enemies[2].id);
    enemies.slice(0, 2).forEach((e, i) => { e.pos = ring2[i]!; });
    expect(strategyTip(v, {}, false, null, [], null, {}, [], spearmanBuild)?.id).toBe(`tip:defender:${city.id}`);

    // A friendly Scout beside the city does not count as the second defender and does not hide tip:defender.
    const scoutBeside: UnitView = { ...supporter, id: 930, kind: 'Scout', pos: neighbors(city.pos)[0]! };
    v.units.push(scoutBeside);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], spearmanBuild)?.id).toBe(`tip:defender:${city.id}`);
    v.units = v.units.filter((u) => u.id !== 930);

    // An adjacent ranged-only unit (Archer) that is not ordered into the city does not silence tip:defender (#5246),
    // while ordering that Archer to support (#4787) or placing a melee unit (Spearman) beside the city still does.
    const archerBeside: UnitView = { ...supporter, id: 931, kind: 'Archer', pos: neighbors(city.pos)[0]! };
    v.units.push(archerBeside);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], spearmanBuild)?.id).toBe(`tip:defender:${city.id}`);
    expect(strategyTip(v, {}, false, null, [{ type: 'MoveUnit', unit: archerBeside.id, to: city.pos }], null, {}, [], spearmanBuild)?.id).not.toBe(`tip:defender:${city.id}`);
    archerBeside.kind = 'Spearman';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], spearmanBuild)?.id).not.toBe(`tip:defender:${city.id}`);
    v.units = v.units.filter((u) => u.id !== 931);

    // A planned or bought Scout never appears in tip:defender.
    const scoutBuild: Order[] = [{ type: 'SetProduction', city: city.id, item: scoutOpt.item }];
    expect(strategyTip(v, {}, false, null, [], null, {}, [], scoutBuild)?.id).not.toBe(`tip:defender:${city.id}`);
    v.economy.gold = 500;
    Object.assign(scoutOpt, { buy_blocker: null, buy_block: null });
    const scoutBuy: Order[] = [{ type: 'BuyItem', city: city.id, item: scoutOpt.item }];
    expect(strategyTip(v, {}, false, null, [], null, {}, [], scoutBuy)?.id).not.toBe(`tip:defender:${city.id}`);

    // One enemy Scout plus one enemy Spearman within 3 tiles gives no tip:defender.
    garrison.kind = 'Spearman'; // a Scout garrison would show tip:war first and hide this check
    enemies[1].kind = 'Scout';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], spearmanBuild)?.id).not.toBe(`tip:defender:${city.id}`);
  });

  it('names a support move as advice in the unit suggestion and the map note', async () => {
    const { v, city, supporter, spearman } = await siege();
    const order: Order = { type: 'MoveUnit', unit: supporter.id, to: city.pos };
    expect(supportedCity(v, supporter, city.pos)?.id).toBe(city.id);
    expect(practiceKind(order, v)).toBeNull();
    expect(advisorWhy(order, v, undefined, supporter)).toBe(`Support ${city.name}: your ${spearman} stays beside it, shares its damage and fights back.`);
    expect(reinforcementNote(v, supporter, city.pos)).toBe(`Support ${city.name}: your ${spearman} stays beside it, shares its damage and fights back. The order ends after two turns without support.`);
    supporter.pos = v.tiles.map((_, i) => hexAt(i, v.width)).find((p) => distance(p, city.pos) === 2)!;
    expect(reinforcementNote(v, supporter, city.pos)).toBeNull();
    v.diplomacy.relations[0].state = 'Peace';
    supporter.pos = neighbors(city.pos)[0];
    expect(supportedCity(v, supporter, city.pos)).toBeNull();
    expect(practiceKind(order, v)).toBe('move');
  });

  it.each([2, 5])('keeps a march from %i tiles away without promising support (#5123)', async (range) => {
    const { v, city, supporter } = await siege();
    const path = [city.pos];
    for (let i = 1; i < range; i++) path.unshift(neighbors(path[0])[0]);
    Object.assign(supporter, { kind: 'Crossbowman', ranged: 28, range: 2, pos: neighbors(path[0])[0] });
    const move: Order = range === 2 ? { type: 'MoveUnit', unit: supporter.id, to: city.pos }
      : { type: 'MoveUnitPath', unit: supporter.id, to: city.pos, path };
    expect(practiceKind(move, v)).toBe('move');
    expect(supportMove(v, [move], [])).toBeNull();
    const nearby = { ...supporter, id: 920, pos: neighbors(city.pos)[1] };
    v.units.push(nearby);
    const step: Order = { type: 'MoveUnit', unit: nearby.id, to: city.pos };
    for (const plan of [[step, move], [move, step]]) expect(supportMove(v, plan, [])?.unit.id).toBe(nearby.id);
    // A defender already heading there must not hide the distant unit's destination.
    const ctx = { view: v, orders: [step], selection: { kind: 'unit', id: supporter.id }, humans: 1, plan: [move] };
    const seen = ['welcome', ...DISCOVERY_IDS, 'report', 'howToWin'];
    const card = (touch: boolean) => advisorSuggestion({ ...ctx, touch }, seen, [`answer:siege:${city.id}`]);
    const advice = card(false);
    expect(advice?.title).toMatch(/^Move with your Crossbowman/);
    expect(advice?.why).not.toContain('shares its damage');
    expect(advice?.steps[1]).toMatchObject({ instruction: expect.stringContaining(`Right-click ${city.name}.`), target: { kind: 'tile', hex: city.pos } });
    expect(card(true)?.steps[1].instruction).toBe(`Tap Move, then tap ${city.name}.`);
  });

  it('reports a support as support, and a quiet turn as standing by', async () => {
    const { v, city, supporter, spearman } = await siege();
    const ctx = contextFromViews(v, v);
    const blocked = (reason: string): Event => ({ type: 'MoveBlocked', unit: supporter.id, owner: v.me, at: supporter.pos, toward: city.pos, reason });
    expect(formatEvents([blocked(CITY_HELD_REASON)], ctx).map((l) => l.text)).toEqual([`Your ${spearman} supported ${city.name} from beside it`]);
    expect(formatEvents([blocked("blocked by Ada's Spearman, which did not move")], ctx).map((l) => l.text)).toEqual([`Your ${spearman} stayed beside ${city.name} and gave no support`]);
    // The second quiet turn ends the order: one line, which asks for orders.
    const stop = blocked(`${MOVE_STOPPED_PREFIX}blocked by Ada's Spearman at 3,4`);
    expect(formatEvents([blocked("blocked by Ada's Spearman, which did not move"), stop], ctx).map((l) => l.text))
      .toEqual([`Your ${spearman} stayed beside ${city.name} and gave no support. Needs orders`]);
    // Only the stop asks for something, so only it is named in This Turn (#4132), and it is no bad news.
    const urgentOf = (events: Event[]) => formatEvents(events, ctx).map((l) => [l.urgent, l.tone]);
    expect(urgentOf([blocked("blocked by Ada's Spearman, which did not move")])).toEqual([[undefined, 'neutral']]);
    expect(urgentOf([stop])).toEqual([[{ kind: 'stopped', label: `${spearman} stopped supporting ${city.name}` }, 'neutral']]);
    const rival = v.players.find((p) => p.team !== v.team)!.id;
    expect(urgentOf([{ ...stop, owner: rival } as Event]).every(([u]) => u === undefined)).toBe(true);
  });
});
