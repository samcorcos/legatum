import { headNameIfMet } from '../empires';
import { upperFirst } from '../plural';
import { withThe } from '../resources';
import { describe, expect, it, vi } from 'vitest';
// Lethal walled-city fire comes from the WASM core (cityFireRoute.wasm.test.ts); a switch stands in for it here.
const fire = vi.hoisted(() => ({ lethal: false, saves: false }));
vi.mock('../cityFire', async (importOriginal) => {
  const m = await importOriginal<typeof import('../cityFire')>();
  return { ...m, cityFireIsLethal: (...a: Parameters<typeof m.cityFireIsLethal>) => fire.lethal || m.cityFireIsLethal(...a),
    // Whether an upgrade saves a doomed unit is a core forecast (cityFireRoute.wasm.test.ts); a switch stands in here.
    upgradeSaves: (...a: Parameters<typeof m.upgradeSaves>) => (fire.lethal ? fire.saves : m.upgradeSaves(...a)) };
});
import { missionTree } from '../missions/catalog';
import { FixtureClient } from '../test/fixtureEngine';
import { hexAt, hexEq, neighbors, distance, tileIndex } from '../hex';
import type { CityView, Event, Order, PeaceProposal, PlayerView, ProductionItem } from '../types';
import { ARCHER_WITHOUT_STEEL, CAVALRY_TO_ROBOTS, stockRow } from '../test/stockFixture';
import { advisorSuggestion, type AdvisorContext } from './advisorModel';
import { DISCOVERY_IDS } from './advisorDiscovery';
import { unqueuedTeams } from '../diplomacy';
import { joinButtonLabel } from '../rivalWin';
import { EARLY_WAR_TURNS, effectiveTipLog, strategyTip, TIP_COOLDOWN, TIP_GAP, tipRationState } from './advisorTips';
import { ownerName } from '../barbarians';
import * as cityFire from '../cityFire';
import { captureForecast } from '../siege';
import { itemKey, itemName, treeTechs } from '../data';

async function game(turn = 20, industry = false): Promise<PlayerView> {
  const client = new FixtureClient();
  const setup = await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo');
  if (industry) Object.assign(setup, { industry: true, rule_experiments: { ...setup.rule_experiments, industry: true } });
  await client.newGame(setup);
  const v = client.view(0);
  v.turn = turn;
  v.economy = { ...v.economy, gold: 50 };
  v.stockpiles = [];
  return v;
}
const mine = (v: PlayerView) => v.cities.find((c) => c.owner === v.me)!;
const rival = (v: PlayerView) => v.players.find((p) => p.id !== v.me && p.team !== v.team)!;

/** What the advisor says once "Not now" has passed each decision, a refused order among them. `refused` are queued, and the game refuses them all. */
function pastDecisions(view: PlayerView, refused: Order[], plan: Order[]) {
  const ctx: AdvisorContext = { view, orders: refused, errors: refused.map((_, index) => ({ index, message: 'Refused' })), plan, selection: null, humans: 1, touch: false };
  const skipped: string[] = [];
  for (;;) {
    const s = advisorSuggestion(ctx, ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS], skipped);
    if (!s?.id.startsWith('answer:') || skipped.includes(s.id)) return s;
    skipped.push(s.id);
  }
}

describe('situational tips', () => {
  it('warns about a war declared on the team and an exposed city, using a military build from the AI\'s plan', async () => {
    // Past the early-war window: a declaration then gets the rationed war tip, not the early-war forecast.
    const v = await game(EARLY_WAR_TURNS + 10);
    const city = mine(v), r = rival(v);
    const relation = { ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' as const, declarers: [r.team] };
    v.diplomacy.relations = [relation];
    const events: Event[] = [{ type: 'WarDeclared', relation }];
    const unit = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    v.units.filter((u) => u.owner === v.me && u.military).forEach((u) => { u.pos = neighbors(city.pos)[0]; });
    const build = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit !== 'Scout')!.item;
    const plan: Order[] = [{ type: 'SetProduction', city: city.id, item: build }];
    const people = upperFirst(withThe(ownerName(v, r.id)));
    expect(strategyTip(v, {}, false, null, [], null, {}, events, plan)).toEqual({
      id: `tip:war:${city.id}`, title: `${people} declared war`, why: `${people} declared war on your team. Defend ${city.name}.`,
      steps: [{ instruction: `Click ${city.name}.`, target: { kind: 'tile', hex: city.pos } },
        { instruction: `Build ${itemName(build, v.players.find((p) => p.id === v.me)?.faction)}.`, target: { kind: 'control', name: 'build', value: itemKey(build) } }],
      current: 0, acknowledge: true, tip: true,
    });
    expect(strategyTip(v, {}, false, null, [], null, {}, events, [])?.steps[1].instruction).toBe('Build a military unit.');
    const planned = city.detail!.options.find((o) => itemKey(o.item) === itemKey(build))!;
    planned.resource_blocker = 'Needs Iron';
    const blocked = strategyTip(v, {}, false, null, [], null, {}, events, plan)!.steps[1];
    expect(blocked.instruction).toBe('Build a military unit.');
    expect(blocked.target).not.toEqual({ kind: 'control', name: 'build', value: itemKey(build) });
    city.detail!.options.filter((o) => o.item.kind === 'Unit').forEach((o) => { o.resource_blocker = 'Needs Iron'; });
    expect(strategyTip(v, {}, false, null, [], null, {}, events, plan)!.steps[1].target).toBeNull();
    planned.resource_blocker = null;
    city.detail!.options.forEach((o) => { o.resource_blocker = null; });
    // A unit with no room would only wait in the queue, so the tip doesn't name it (#2838).
    planned.no_room = true;
    expect(strategyTip(v, {}, false, null, [], null, {}, events, plan)!.steps[1].instruction).toBe('Build a military unit.');
    planned.no_room = false;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:war:${city.id}`);
    const enemy = { ...unit, id: unit.id + 9000, owner: r.id, kind: 'Spearman' as const, pos: v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 4)! };
    v.units.push(enemy);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)).toMatchObject({
      id: `tip:war:${city.id}`, title: `Defend ${city.name}`, why: `${people} has 1 military unit near ${city.name}.`,
    });
    city.detail!.colony = true;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:war:${city.id}`);
    city.detail!.colony = false;
    const faction = r.faction;
    r.faction = 'Mongols';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)!.why).toMatch(/^The Mongols.* have 1 military unit near /);
    r.faction = faction;
    unit.pos = city.pos;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:war:${city.id}`);
    unit.pos = neighbors(city.pos)[0];
    r.army = 100;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).toBe('tip:army');
    r.army = 0;
    expect(strategyTip(v, { [`war:${city.id}`]: v.turn - 1, '#war': 1 }, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:war:${city.id}`);
    v.turn += TIP_COOLDOWN.war;
    expect(strategyTip(v, { [`war:${city.id}`]: 20, '#war': 1 }, false, null, [], null, {}, [], plan)?.id).toBe(`tip:war:${city.id}`);
    enemy.pos = neighbors(city.pos)[0];
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:war:${city.id}`);
    enemy.pos = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 3)!;
    v.units.push({ ...enemy, id: enemy.id + 1 });
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:war:${city.id}`);
    v.diplomacy.relations[0].state = 'Peace';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:war:${city.id}`);
  });

  it('ignores Scouts as war threats, city defenders, or war-tip builds, while keeping WarDeclared', async () => {
    // A Scout alone can't take a healthy city, so warTip leaves Scouts out of threats, city defenders, and builds.
    const v = await game(EARLY_WAR_TURNS + 10);
    const city = mine(v), r = rival(v);
    const relation = { ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' as const, declarers: [r.team] };
    v.diplomacy.relations = [relation];
    const events: Event[] = [{ type: 'WarDeclared', relation }];
    const ownUnit = v.units.find((u) => u.owner === v.me && u.military)!;
    v.units.filter((u) => u.owner === v.me && u.military).forEach((u) => { u.pos = neighbors(city.pos)[0]; });
    const scoutOpt = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Scout');
    const combatOpt = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit !== 'Scout');
    expect(scoutOpt).toBeDefined();
    expect(combatOpt).toBeDefined();
    scoutOpt!.resource_blocker = null;
    scoutOpt!.no_room = false;
    combatOpt!.resource_blocker = null;
    combatOpt!.no_room = false;
    const people = upperFirst(withThe(ownerName(v, r.id)));
    const tile4 = v.tiles.map((_, i) => hexAt(i, v.width)).filter((pos) => distance(pos, city.pos) === 4);

    // Lone enemy Scout within 6 tiles gives no tip:war.
    const enemyScout = { ...ownUnit, id: ownUnit.id + 9100, owner: r.id, kind: 'Scout' as const, hp: 100, pos: tile4[0]! };
    v.units.push(enemyScout);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:war:${city.id}`);

    // A WarDeclared event after turn 50 with only an enemy Scout near still shows the declaration card.
    const declared = strategyTip(v, {}, false, null, [], null, {}, events, [])!;
    expect(declared).toMatchObject({
      id: `tip:war:${city.id}`,
      title: `${people} declared war`,
      why: `${people} declared war on your team. Defend ${city.name}.`,
    });
    expect(declared.steps[1].instruction).toBe('Build a military unit.');
    expect(declared.steps[1].target).toEqual({ kind: 'control', name: 'build', value: itemKey(combatOpt!.item) });
    expect(declared.steps[1].target).not.toEqual({ kind: 'control', name: 'build', value: 'u:Scout' });

    // Adding an enemy Spearman brings tip:war back with a count of 1 (not 2).
    const enemySpearman = { ...ownUnit, id: ownUnit.id + 9101, owner: r.id, kind: 'Spearman' as const, hp: 100, pos: tile4[1]! };
    v.units.push(enemySpearman);
    const noPlan = strategyTip(v, {}, false, null, [], null, {}, [], [])!;
    expect(noPlan).toMatchObject({
      id: `tip:war:${city.id}`,
      title: `Defend ${city.name}`,
      why: `${people} has 1 military unit near ${city.name}.`,
    });
    // With no plan, the last step never names or rings u:Scout.
    expect(noPlan.steps[1].instruction).toBe('Build a military unit.');
    expect(noPlan.steps[1].target).toEqual({ kind: 'control', name: 'build', value: itemKey(combatOpt!.item) });
    expect(noPlan.steps[1].target).not.toEqual({ kind: 'control', name: 'build', value: 'u:Scout' });

    // With a plan to build a Scout, the last step never names or rings u:Scout either.
    const scoutPlan: Order[] = [{ type: 'SetProduction', city: city.id, item: scoutOpt!.item }];
    const withScoutPlan = strategyTip(v, {}, false, null, [], null, {}, [], scoutPlan)!;
    expect(withScoutPlan.id).toBe(`tip:war:${city.id}`);
    expect(withScoutPlan.steps[1].instruction).toBe('Build a military unit.');
    expect(withScoutPlan.steps[1].target).toEqual({ kind: 'control', name: 'build', value: itemKey(combatOpt!.item) });
    expect(withScoutPlan.steps[1].target).not.toEqual({ kind: 'control', name: 'build', value: 'u:Scout' });

    // A friendly Scout sitting in the city does not count as its defender against an approaching Spearman.
    const ownScout = { ...ownUnit, id: ownUnit.id + 9102, owner: v.me, kind: 'Scout' as const, hp: 100, pos: city.pos };
    v.units.push(ownScout);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).toBe(`tip:war:${city.id}`);
  });

  it('forecasts an early war declared on the team once, past the rationing, and points at a defence', async () => {
    const v = await game(20);
    const city = mine(v), r = rival(v);
    const relation = { ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' as const, declarers: [r.team] };
    v.diplomacy.relations = [relation];
    const events: Event[] = [{ type: 'WarDeclared', relation }];
    const own = v.units.find((u) => u.owner === v.me && u.military)!;
    own.pos = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 2)!;
    const far = v.tiles.map((_, i) => hexAt(i, v.width)).filter((pos) => distance(pos, city.pos) === 5);
    const enemies = [0, 1].map((i) => ({ ...own, id: own.id + 9000 + i, owner: r.id, kind: 'Spearman' as const, pos: far[i] }));
    v.units.push(...enemies);
    const build = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit !== 'Scout')!.item;
    const plan: Order[] = [{ type: 'SetProduction', city: city.id, item: build }];
    const people = ownerName(v, r.id);
    // The numbers are the city alarm's own forecast, as if the whole army stood beside the city.
    const ring = neighbors(city.pos);
    const { forecast } = captureForecast(v, city.id, enemies.map((u, i) => ({ ...u, pos: ring[i] })));
    const id = `tip:war:declared:${r.team}`;
    // Another tip last turn and an earlier war tip do not hold it back: it shows the turn the declaration arrives.
    const busy = { gold: v.turn - 1, [`war:${city.id}`]: v.turn - 2, '#war': 3 };
    const tip = strategyTip(v, busy, false, null, [], null, {}, events, plan)!;
    expect(tip).toEqual({
      id, title: `${people} declared War`,
      why: `2 Spearmen stand near ${city.name}. If they all attack, ${city.name} ${forecast.text.charAt(0).toLowerCase()}${forecast.text.slice(1)}.`,
      detail: `You have 1 military unit within 3 tiles: move it into ${city.name}.`,
      steps: [{ instruction: `Click ${city.name}.`, target: { kind: 'tile', hex: city.pos } },
        { instruction: `Build ${itemName(build, v.players.find((p) => p.id === v.me)?.faction)}.`, target: { kind: 'control', name: 'build', value: itemKey(build) } }],
      current: 0, acknowledge: true, tip: true,
      // The card keeps the city and the army it names in view.
      keepClear: [city.pos, ...enemies.map((e) => e.pos)],
    });
    expect(strategyTip(v, busy, false, { kind: 'city', id: city.id }, [], null, {}, events, plan)?.current).toBe(1);
    // A city holds one military unit: with two outside an empty city, one goes in and the rest stand beside it.
    const second = { ...own, id: own.id + 8000, kind: 'Spearman' as const, pos: ring.find((h) => !v.units.some((u) => hexEq(u.pos, h)))! };
    v.units.push(second);
    expect(strategyTip(v, busy, false, null, [], null, {}, events, plan)?.detail).toBe(`You have 2 military units within 3 tiles: move one into ${city.name} and the rest beside it.`);
    // A garrisoned city: units outside it go beside it, and the garrison is not counted.
    const garrison = { ...own, id: own.id + 8001, kind: 'Spearman' as const, pos: city.pos };
    v.units.push(garrison);
    expect(strategyTip(v, busy, false, null, [], null, {}, events, plan)?.detail).toBe(`You have 2 military units within 3 tiles: move them beside ${city.name}.`);
    // A click on the garrisoned city selects the garrison first: the step rings its unit card's Open city link
    // (a touch screen's short unit sheet has none, so there it asks for the second click).
    expect(strategyTip(v, busy, false, { kind: 'unit', id: garrison.id }, [], null, {}, events, plan)?.steps[0])
      .toEqual({ instruction: 'Click Open city.', target: { kind: 'control', name: 'openCity', value: String(city.id) } });
    expect(strategyTip(v, busy, true, { kind: 'unit', id: garrison.id }, [], null, {}, events, plan)?.steps[0].instruction).toBe(`Tap ${city.name} again to open it.`);
    // The card stays up with the garrison in hand, but not over another unit in hand.
    const inHand = (id: number) => advisorSuggestion({ view: v, orders: [], selection: { kind: 'unit', id }, humans: 1, touch: false, plan, events }, ['welcome', 'report', 'howToWin'], [], {}, busy)?.id;
    expect(inHand(garrison.id)).toBe(id);
    expect(inHand(second.id)).not.toBe(id);
    // With a Settler and an aircraft there too, clicks cycle garrison, Settler, aircraft, then the city: the step
    // counts the clicks left and the card stays up through the whole cycle.
    const settler = { ...own, id: own.id + 8002, kind: 'Settler' as const, military: false, pos: city.pos };
    v.units.push(settler);
    const plane = { id: 9901, owner: v.me, kind: 'Fighter', city: city.id } as unknown as NonNullable<typeof v.aircraft>[number];
    const hangar = v.aircraft;
    v.aircraft = [...(v.aircraft ?? []), plane];
    const step = (sel: { kind: string; id: number }, touch = false) => strategyTip(v, busy, touch, sel, [], null, {}, events, plan)?.steps[0].instruction;
    expect(step({ kind: 'unit', id: garrison.id })).toBe('Click Open city.');
    expect(step({ kind: 'unit', id: settler.id })).toBe('Click Open city.');
    expect(step({ kind: 'unit', id: garrison.id }, true)).toBe(`Tap ${city.name} 3 more times to open it.`);
    expect(step({ kind: 'unit', id: settler.id }, true)).toBe(`Tap ${city.name} 2 more times to open it.`);
    // An aircraft in the hangar has no unit card: the step counts the clicks left.
    expect(step({ kind: 'air', id: plane.id })).toBe(`Click ${city.name} again to open it.`);
    const held = (sel: { kind: 'unit' | 'air'; id: number }) => advisorSuggestion({ view: v, orders: [], selection: sel, humans: 1, touch: false, plan, events }, ['welcome', 'report', 'howToWin'], [], {}, busy)?.id;
    expect(held({ kind: 'unit', id: settler.id })).toBe(id);
    expect(held({ kind: 'air', id: plane.id })).toBe(id);
    v.aircraft = hangar;
    v.units = v.units.filter((u) => u.id !== second.id && u.id !== garrison.id && u.id !== settler.id);
    // The visible army picks the threatened city: a border city beside one of their towns does not win over it.
    const tiles = v.tiles.map((_, i) => hexAt(i, v.width));
    const borderAt = tiles.find((pos) => enemies.every((e) => distance(pos, e.pos) >= 9) && distance(pos, city.pos) >= 9 && neighbors(pos).every((n) => tiles.some((t) => hexEq(t, n))))!;
    v.cities.push({ ...city, id: 7101, name: 'Borderton', is_capital: false, pos: borderAt },
      { ...city, id: 7102, owner: r.id, name: 'Their town', is_capital: false, pos: neighbors(borderAt)[0] });
    expect(strategyTip(v, busy, false, null, [], null, {}, events, plan)?.steps[0].target).toEqual({ kind: 'tile', hex: city.pos });
    v.cities = v.cities.filter((c) => c.id !== 7101 && c.id !== 7102);
    // Once per declaration: the next turn, without the event, it does not come back.
    expect(strategyTip(v, { [id.slice(4)]: v.turn - 1, '#war': 1 }, false, null, [], null, {}, [], plan)?.id).not.toBe(id);
    // Not for a war your own team declared.
    const ours = { ...relation, declarers: [v.team] };
    expect(strategyTip(v, {}, false, null, [], null, {}, [{ type: 'WarDeclared', relation: ours }], plan)?.id).not.toBe(id);
    // Not after the early turns.
    v.turn = EARLY_WAR_TURNS + 1;
    expect(strategyTip(v, {}, false, null, [], null, {}, events, plan)?.id).not.toBe(id);
    v.turn = EARLY_WAR_TURNS;
    expect(strategyTip(v, {}, false, null, [], null, {}, events, plan)?.id).toBe(id);
    // Even with the enemy already at its gates (city alarm up), the early-War card still shows its build step (#5246).
    enemies.forEach((e) => { v.units.find((u) => u.id === e.id)!.pos = ring[0]; });
    const alarmed = strategyTip(v, {}, false, null, [], null, {}, events, plan)!;
    expect(alarmed.id).toBe(id);
    expect(alarmed.steps[1]).toEqual({
      instruction: `Build ${itemName(build, v.players.find((p) => p.id === v.me)?.faction)}.`,
      target: { kind: 'control', name: 'build', value: itemKey(build) },
    });
    // No army in sight: it still names the closest city and the defence, omitting Walls when Masonry is unknown (#5246).
    v.units = v.units.filter((u) => u.owner !== r.id);
    city.detail!.options.filter((o) => o.item.kind === 'Unit').forEach((o) => { o.resource_blocker = 'Needs Iron'; });
    const walls = city.detail!.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Walls');
    const quiet = strategyTip(v, {}, false, null, [], null, {}, events, [])!;
    expect(quiet.why).toBe(`You see no enemy army within 6 tiles of ${city.name}. It is your closest city to them.`);
    expect(quiet.steps[1]).toEqual(walls
      ? { instruction: `Build ${itemName(walls.item, v.players.find((p) => p.id === v.me)?.faction)}.`, target: { kind: 'control', name: 'build', value: itemKey(walls.item) } }
      : { instruction: 'Build a defender.', target: null });
    // Once Masonry is known (non-Mongols), the fallback mentions Walls; for Mongols it still omits Walls.
    if (!walls) {
      v.research = { ...v.research, known: [...v.research.known, 'Masonry'] };
      expect(strategyTip(v, {}, false, null, [], null, {}, events, [])!.steps[1]).toEqual({ instruction: 'Build a defender or Walls.', target: null });
      const me = v.players.find((p) => p.id === v.me)!;
      const prevFaction = me.faction;
      me.faction = 'Mongols';
      expect(strategyTip(v, {}, false, null, [], null, {}, events, [])!.steps[1]).toEqual({ instruction: 'Build a defender.', target: null });
      me.faction = prevFaction;
    }
  });

  it('treats WarJoined like WarDeclared for early-War and late-War advisor cards (#5246)', async () => {
    const v = await game(20);
    const city = mine(v), r = rival(v);
    const relation = { ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' as const, declarers: [] };
    v.diplomacy.relations = [relation];
    const events: Event[] = [{ type: 'WarJoined', relation, team: r.team, ally: 99 }];
    const own = v.units.find((u) => u.owner === v.me && u.military)!;
    const ring = neighbors(city.pos);
    // Put the joining empire right beside the city so the city alarm is up too.
    v.units.push({ ...own, id: own.id + 9200, owner: r.id, kind: 'Spearman' as const, hp: 100, pos: ring[0]! });
    const build = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit !== 'Scout')!.item;
    const people = upperFirst(withThe(ownerName(v, r.id)));

    const early = strategyTip(v, {}, false, null, [], null, {}, events, [{ type: 'SetProduction', city: city.id, item: build }])!;
    expect(early.id).toBe(`tip:war:declared:${r.team}`);
    expect(early.title).toBe(`${people} joined the War`);
    expect(early.steps[1].target).toEqual({ kind: 'control', name: 'build', value: itemKey(build) });

    // Your own team joining an ally's war does not trigger the enemy-declared card.
    const ownJoin: Event[] = [{ type: 'WarJoined', relation, team: v.team, ally: 99 }];
    expect(strategyTip(v, {}, false, null, [], null, {}, ownJoin, [])?.id).not.toBe(`tip:war:declared:${r.team}`);

    // Past the early-war window, WarJoined also triggers warTip when no alarm hides the city.
    v.turn = EARLY_WAR_TURNS + 10;
    v.units = v.units.filter((u) => u.owner !== r.id);
    const late = strategyTip(v, {}, false, null, [], null, {}, events, [])!;
    expect(late.id).toBe(`tip:war:${city.id}`);
    expect(late.title).toBe(`${people} joined the War`);
    expect(late.why).toContain('joined the War against your team.');
  });

  it('warns at Peace when a visible rival soldier stands within 2 tiles of an unwalled, undefended city (#5246)', async () => {
    const v = await game(20);
    const city = mine(v), r = rival(v);
    r.faction = 'Sparta';
    v.diplomacy.relations = [{ ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'Peace' as const, declarers: [] }];
    const own = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    const farOwn = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 6)!;
    v.units.filter((u) => u.owner === v.me && u.military).forEach((u) => { u.pos = farOwn; });
    const tile2 = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 2)!;
    const tile3 = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 3)!;

    // A rival Scout within 2 tiles never triggers the border warning (#5378).
    const rivalScout = { ...own, id: 9301, owner: r.id, kind: 'Scout' as const, hp: 100, pos: tile2 };
    v.units.push(rivalScout);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    v.units = v.units.filter((u) => u.id !== 9301);

    // A rival combat soldier 3 tiles away (or hidden in fog, absent from view.units) gives no warning.
    const hoplite = { ...own, id: 9302, owner: r.id, kind: 'Spearman' as const, hp: 100, pos: tile3 };
    v.units.push(hoplite);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);

    // At 2 tiles: fires with plain factual wording and never leaks war plans.
    hoplite.pos = tile2;
    const buildOpt = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
    buildOpt.turns = 3;
    buildOpt.buy_cost = 160;
    buildOpt.buy_quote = null;
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], [])!;
    expect(tip).toMatchObject({
      id: `tip:border:${city.id}`,
      title: `Defend ${city.name}`,
      why: `A Spartan Hoplite is 2 tiles from ${city.name}, and ${city.name} has no defender.`,
      keepClear: [city.pos, tile2],
    });
    expect(tip.why.toLowerCase()).not.toMatch(/war|attack|invad|plan/);
    expect(tip.steps[1]).toEqual({ instruction: 'Build Spearman.', target: { kind: 'control', name: 'build', value: 'u:Spearman' } });

    // Included in Only important tips and beats generic armyTip when the rival is stronger at the gate.
    r.army = 100;
    v.diplomacy = { ...v.diplomacy, met: [r.team] };
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [], undefined, [], undefined)?.id).toBe(`tip:border:${city.id}`);
    expect(advisorSuggestion({ view: v, orders: [], selection: null, humans: 1, touch: false, importantOnly: true, plan: [] }, ['welcome'], [])?.id).toBe(`tip:border:${city.id}`);
    r.army = 0;

    // A friendly Scout inside the city does NOT count as a defender.
    const ownScout = { ...own, id: 9303, owner: v.me, kind: 'Scout' as const, hp: 100, pos: city.pos };
    v.units.push(ownScout);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).toBe(`tip:border:${city.id}`);
    v.units = v.units.filter((u) => u.id !== 9303);

    // Cheapest defence #1: a nearby free own combat soldier moves inside.
    own.pos = neighbors(city.pos)[0]!;
    const moveTip = strategyTip(v, {}, false, null, [], null, {}, [], [])!;
    expect(moveTip.id).toBe(`tip:border:${city.id}`);
    expect(moveTip.steps[0].target).toEqual({ kind: 'tile', hex: own.pos });
    expect(moveTip.steps[1]).toEqual({ instruction: `Right-click ${city.name} to move it inside.`, target: { kind: 'tile', hex: city.pos } });
    // Moving it in clears the warning immediately.
    expect(strategyTip(v, {}, false, null, [{ type: 'MoveUnit', unit: own.id, to: city.pos }], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    own.pos = farOwn;

    // Cheapest defence #2: already building a slow defender with Gold on hand -> Buy button.
    city.detail!.producing = { kind: 'Unit', unit: 'Spearman' };
    city.detail!.turns_to_complete = 3;
    v.economy.gold = 200;
    const buyTip = strategyTip(v, {}, false, null, [], null, {}, [], [])!;
    expect(buyTip.id).toBe(`tip:border:${city.id}`);
    expect(buyTip.steps[1]).toEqual({ instruction: 'Click Buy beside Spearman (160 Gold).', target: { kind: 'control', name: 'buyItem', value: 'u:Spearman' } });
    v.economy.gold = 50;

    // Cheapest defence #3: cannot buy and already building a slow defender, Masonry not known -> Research Masonry.
    const masonryTip = strategyTip(v, {}, false, null, [], null, {}, [], [])!;
    expect(masonryTip.id).toBe(`tip:border:${city.id}`);
    expect(masonryTip.title).toBe('Research Masonry for Walls');
    expect(masonryTip.steps[0].target).toEqual({ kind: 'control', name: 'research' });
    // Queuing Masonry clears it; Mongols never get the Masonry-for-Walls suggestion.
    expect(strategyTip(v, {}, false, null, [{ type: 'SetResearch', tech: 'Masonry' }], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    const me = v.players.find((p) => p.id === v.me)!;
    const prevFaction = me.faction;
    me.faction = 'Mongols';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    me.faction = prevFaction;
    city.detail!.producing = null;

    // Standing or unfinished Walls (#5230) suppress the warning; breached Walls (0 HP) do not.
    city.walls = false;
    city.walls_hp = 35;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    city.walls = true;
    city.walls_hp = 100;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    city.walls_breached = true;
    city.walls_hp = 0;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).toBe(`tip:border:${city.id}`);
    city.walls = false;
    city.walls_breached = false;

    // A combat defender inside suppresses the warning; an Alliance suppresses it; 10-turn cooldown holds.
    own.pos = city.pos;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    own.pos = farOwn;
    v.diplomacy.relations[0].state = 'Alliance';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    v.diplomacy.relations[0].state = 'Peace';
    expect(TIP_COOLDOWN.border).toBe(10);
    expect(strategyTip(v, { [`border:${city.id}`]: v.turn - 1, '#border': 1 }, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:border:${city.id}`);
    v.turn += TIP_COOLDOWN.border;
    expect(strategyTip(v, { [`border:${city.id}`]: 20, '#border': 1 }, false, null, [], null, {}, [], [])?.id).toBe(`tip:border:${city.id}`);
  });

  it('prefers warTip over borderTip when an at-War enemy threatens one city while a neutral soldier stands beside another (#5246)', async () => {
    const v = await game(60);
    const cityA = mine(v);
    const rivals = v.players.filter((p) => p.id !== v.me && p.team !== v.team);
    const neutral = rivals[0]!, enemy = rivals[1] ?? { ...neutral, id: 99, team: 99, faction: 'Rome' as const, name: 'Rome' };
    if (!v.players.some((p) => p.id === enemy.id)) v.players.push(enemy);
    const tiles = v.tiles.map((_, i) => hexAt(i, v.width));
    const cityBPos = tiles.find((pos) => distance(pos, cityA.pos) >= 8)!;
    const cityB: CityView = { ...cityA, id: cityA.id + 500, name: 'Delhi', is_capital: false, pos: cityBPos, walls: false, walls_hp: 0 };
    v.cities.push(cityB);
    v.diplomacy.relations = [
      { ...v.diplomacy.relations[0]!, a: v.team, b: neutral.team, state: 'Peace', declarers: [] },
      { ...v.diplomacy.relations[0]!, a: v.team, b: enemy.team, state: 'War', declarers: [enemy.team] },
    ];
    const own = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    const farOwn = tiles.find((pos) => distance(pos, cityA.pos) >= 5 && distance(pos, cityB.pos) >= 5)!;
    v.units.filter((u) => u.owner === v.me && u.military).forEach((u) => { u.pos = farOwn; });
    const neutralSpot = tiles.find((pos) => distance(pos, cityA.pos) === 2 && distance(pos, cityB.pos) >= 6)!;
    const warSpot = tiles.find((pos) => distance(pos, cityB.pos) === 4 && distance(pos, cityA.pos) >= 6)!;
    v.units.push(
      { ...own, id: 9401, owner: neutral.id, kind: 'Spearman', hp: 100, pos: neutralSpot },
      { ...own, id: 9402, owner: enemy.id, kind: 'Spearman', hp: 100, pos: warSpot },
    );
    // Real War warning on cityB must fire on T60 instead of being delayed 4 turns by neutral soldier beside cityA.
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).toBe(`tip:war:${cityB.id}`);
  });

  it('suggests Heal for a badly hurt unlocked unit near a visible enemy', async () => {
    const v = await game();
    const r = rival(v), unit = v.units.find((u) => u.owner === v.me && u.military)!;
    const enemy = { ...unit, id: unit.id + 9000, owner: r.id, kind: 'Spearman' as const, pos: neighbors(mine(v).pos)[0] };
    v.units.push(enemy);
    v.diplomacy.relations = [{ ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' }];
    unit.hp = 39;
    const name = itemName({ kind: 'Unit', unit: unit.kind }, v.players.find((p) => p.id === v.me)?.faction);
    expect(strategyTip(v, {})).toEqual({ id: `tip:heal:${unit.id}`, title: `Heal your ${name}`,
      why: 'Units heal faster in your territory. A badly hurt unit can die in one attack.',
      steps: [{ instruction: `Click your ${name}.`, target: { kind: 'tile', hex: unit.pos } },
        { instruction: `Use Heal, or move toward ${mine(v).name}.`, target: { kind: 'control', name: 'heal' } }],
      current: 0, acknowledge: true, tip: true });
    expect(strategyTip(v, {}, false, { kind: 'unit', id: unit.id })?.current).toBe(1);
    // Heal refused: its button is already chosen (#5077).
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [], undefined, [{ type: 'SleepUnit', unit: unit.id }])?.id).not.toBe(`tip:heal:${unit.id}`);
    // An auto-exploring unit retreats and rests by itself: no Heal tip.
    unit.automation = 'Explore';
    expect(strategyTip(v, {})?.id).not.toBe(`tip:heal:${unit.id}`);
    unit.automation = null;
    expect(strategyTip(v, { [`heal:${unit.id}`]: v.turn - 1, '#heal': 1 })?.id).not.toBe(`tip:heal:${unit.id}`);
    v.turn += TIP_COOLDOWN.heal;
    expect(strategyTip(v, { [`heal:${unit.id}`]: 20, '#heal': 1 })?.id).toBe(`tip:heal:${unit.id}`);
    unit.resting_heal = { total: 0, parts: [] };
    expect(strategyTip(v, {})?.title).toBe(`Pull your ${name} back to heal`);
    expect(strategyTip(v, {})?.steps[1]).toEqual({ instruction: `Right-click ${mine(v).name} to move there.`, target: { kind: 'tile', hex: mine(v).pos } });
    unit.resting_heal = null;
    expect(strategyTip(v, {})?.steps[1]).toEqual({ instruction: `Right-click ${mine(v).name} to move there.`, target: { kind: 'tile', hex: mine(v).pos } });
    expect(strategyTip(v, {}, true)?.steps[1]).toEqual({ instruction: `Tap ${mine(v).name}, then tap it again to move there.`, target: { kind: 'tile', hex: mine(v).pos } });
    unit.hp = 40;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:heal:${unit.id}`);
    unit.hp = 39;
    unit.occupation_lock = r.id;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:heal:${unit.id}`);
    unit.occupation_lock = null;
    unit.standing_order = 'Heal';
    expect(strategyTip(v, {})?.id).not.toBe(`tip:heal:${unit.id}`);
    unit.standing_order = null;
    expect(strategyTip(v, {}, false, null, [{ type: 'SleepUnit', unit: unit.id, until_healed: true }])?.id).not.toBe(`tip:heal:${unit.id}`);
    v.diplomacy.relations[0].state = 'Peace';
    expect(strategyTip(v, {})?.id).not.toBe(`tip:heal:${unit.id}`);
  });

  it('chooses a Food building from its completion bonus, not its core build preview', async () => {
    const v = await game();
    const city = mine(v), detail = city.detail!;
    const granary = detail.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Granary')!;
    const previewFood = granary.yields.total.food;
    city.population = Math.max(2, Math.floor(previewFood / 2) + 1);
    detail.yields = { ...detail.yields, total: { ...detail.yields.total, food: previewFood } };
    expect(granary.yields.total.food).toBe(detail.yields.total.food);
    expect(strategyTip(v, {})).toMatchObject({ id: `tip:food:${city.id}`,
      steps: [{ instruction: `Click ${city.name}.`, target: { kind: 'tile', hex: city.pos } },
        { instruction: 'Build Granary.', target: { kind: 'control', name: 'build', value: 'b:Granary' } }] });
  });

  it('says only what the player may have missed when asked for only important tips', async () => {
    const v = await game();
    const ctx: AdvisorContext = { view: v, orders: [], plan: [], selection: null, humans: 1, touch: false };
    const say = (importantOnly: boolean) => advisorSuggestion({ ...ctx, importantOnly }, ['welcome'], [])?.id;
    // A lesson, then routine steps, in full; nothing at all with only important tips.
    expect(say(false)).toBe('report');
    expect(advisorSuggestion(ctx, ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS], [])?.id).toMatch(/^(city|unit|research)/);
    expect(say(true)).toBeUndefined();
    // A badly hurt unit near an enemy is on its own card; a starving city and unspent Gold are easy to miss.
    const city = mine(v), detail = city.detail!, unit = v.units.find((u) => u.owner === v.me && u.military)!, r = rival(v);
    v.diplomacy.relations = [{ ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War', declarers: [v.team] }];
    unit.hp = 20;
    unit.pos = city.pos;
    v.units.push({ ...unit, id: 9901, owner: r.id, hp: 100, pos: hexAt(v.tiles.findIndex((_, i) => distance(hexAt(i, v.width), city.pos) === 3), v.width) });
    expect(strategyTip(v, {})?.id).toBe(`tip:heal:${unit.id}`);
    expect(say(true)).toBeUndefined();
    city.population = 2;
    detail.yields = { ...detail.yields, total: { ...detail.yields.total, food: 0 } };
    expect(say(true)).toBe(`tip:food:${city.id}`);
    detail.yields.total.food = 2 * city.population;
    v.economy.gold = 400;
    expect(say(true)).toBe('tip:gold');
    // It waits for a free moment, as it does in full.
    unit.pos = hexAt(v.tiles.findIndex((_, i) => distance(hexAt(i, v.width), city.pos) === 2), v.width);
    expect(advisorSuggestion({ ...ctx, importantOnly: true, selection: { kind: 'unit', id: unit.id } }, [], [])).toBeNull();
    expect(advisorSuggestion({ ...ctx, importantOnly: true, techOpen: true }, [], [])).toBeNull();
  });

  it('names a Granary a slow city is missing, only when asked for only important tips', async () => {
    const v = await game();
    const city = mine(v), detail = city.detail!;
    const say = (orders: Order[] = [], importantOnly = true) => advisorSuggestion({ view: v, orders, plan: [], selection: null, humans: 1, touch: false, importantOnly }, ['welcome'], []);
    const granary = detail.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Granary')!;
    city.population = 2;
    detail.yields = { ...detail.yields, total: { ...detail.yields.total, food: 8 } };
    detail.turns_to_grow = 11;
    expect(say()).toBeNull();
    detail.turns_to_grow = 14;
    expect(say()).toMatchObject({ id: `tip:growth:${city.id}`, title: `Build Granary in ${city.name}`,
      why: `${city.name} grows in 14 turns. Granary adds 2 Food a turn.`,
      steps: [{ target: { kind: 'tile', hex: city.pos } }, { instruction: 'Build Granary.', target: { kind: 'control', name: 'build', value: 'b:Granary' } }] });
    expect(say([], false)?.id).not.toMatch(/^tip:growth/);
    expect(say([{ type: 'SetProduction', city: city.id, item: granary.item }])).toBeNull();
    expect(say([{ type: 'BuyItem', city: city.id, item: granary.item }])).toBeNull();
    // Egypt would build it with the Food a city on Grow is growing on.
    const me = v.players.find((p) => p.id === v.me)!, people = me.faction;
    me.faction = 'Egypt';
    detail.producing = { kind: 'Project', project: 'Grow' };
    expect(say()).toBeNull();
    me.faction = people;
    detail.producing = null;
    // One finished only after the city has grown anyway is no help, nor is one with no forecast.
    const turns = granary.turns;
    for (const late of [14, 0]) {
      granary.turns = late;
      expect(say()).toBeNull();
    }
    granary.turns = turns;
    // A build chosen this turn that already speeds growth answers it.
    const other = detail.options.find((o) => o.item.kind === 'Unit')!, before = other.yields;
    other.yields = { ...before, total: { ...before.total, food: 4 + detail.growth_threshold } };
    expect(say([{ type: 'SetProduction', city: city.id, item: other.item }])).toBeNull();
    other.yields = before;
    // With no Food to spare it never grows.
    detail.turns_to_grow = null;
    detail.yields.total.food = 4;
    expect(say()?.why).toBe(`${city.name} isn’t growing. Granary adds 2 Food a turn.`);
    detail.resistance = 3;
    expect(say()).toBeNull();
    detail.resistance = 0;
    detail.turns_to_grow = 14;
    // Food it would hardly notice is not worth interrupting for.
    detail.yields.total.food = 40;
    expect(say()).toBeNull();
  });

  it('points a starving city at an available Food build and stops when its net Food recovers', async () => {
    const v = await game();
    const city = mine(v), detail = city.detail!;
    city.population = 2;
    const granary = detail.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Granary')!;
    detail.yields = { ...detail.yields, total: { ...detail.yields.total, food: 0 } };
    granary.yields = { ...granary.yields, total: { ...granary.yields.total, food: 2 } };
    detail.turns_to_starve = 3;
    expect(strategyTip(v, {})).toEqual({ id: `tip:food:${city.id}`, title: `${city.name} is starving`,
      why: `${city.name} loses 4 Food a turn and shrinks in 3 turns.`,
      steps: [{ instruction: `Click ${city.name}.`, target: { kind: 'tile', hex: city.pos } },
        { instruction: 'Build Granary.', target: { kind: 'control', name: 'build', value: 'b:Granary' } }],
      current: 0, acknowledge: true, tip: true });
    expect(strategyTip(v, {}, false, { kind: 'city', id: city.id })?.current).toBe(1);
    // With the Granary refused here, the next starving city that can build one gets the advice (#5077).
    const second: CityView = { ...city, id: 8802, name: 'Second', pos: neighbors(city.pos)[0]!, detail: { ...detail, options: [granary] } };
    detail.options = [granary];
    v.cities.push(second);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], null, undefined, [{ type: 'SetProduction', city: city.id, item: granary.item }]))
      .toMatchObject({ id: 'tip:food:8802', steps: [{}, { target: { name: 'build', value: 'b:Granary' } }] });
    v.cities.pop();
    expect(strategyTip(v, { [`food:${city.id}`]: v.turn - 1, '#food': 1 })?.id).not.toBe(`tip:food:${city.id}`);
    v.turn += TIP_COOLDOWN.food;
    expect(strategyTip(v, { [`food:${city.id}`]: 20, '#food': 1 })?.id).toBe(`tip:food:${city.id}`);
    city.population = 1;
    expect(strategyTip(v, {})?.why).toBe(`${city.name} uses more Food than it makes.`);
    city.population = 2;
    detail.yields.total.food = 2 * city.population;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:food:${city.id}`);
    detail.yields.total.food = 0;
    detail.options = [];
    expect(strategyTip(v, {})?.id).not.toBe(`tip:food:${city.id}`);
  });

  it('goes by the real Food gain in a city that loses yields to corruption (#4755)', async () => {
    const v = await game();
    v.players.find((p) => p.id === v.me)!.faction = 'India';
    const city = mine(v), detail = city.detail!;
    const none = { food: 0, production: 0, gold: 0, science: 0 };
    const gain = (food: number) => ({ total: { ...none, food }, won_back: none, after: detail.yields });
    const granary = { ...detail.options.find((o) => itemKey(o.item) === 'b:Granary')!, gain: gain(0) };
    const office = { ...granary, item: { kind: 'Building' as const, building: 'Market' as const }, gain: gain(8) };
    const farm = { ...granary, gain: undefined, item: { kind: 'Improvement' as const, improvement: 'Farm' as const, tile: city.pos }, improvement: { gain: { ...none, food: 2 } } as never };
    city.population = 2;
    detail.producing = null;
    detail.corruption = { distance: 15, lost: { ...none, food: 12 }, at_minimum: true, at_limit: true, shares_food: false };
    detail.yields = { ...detail.yields, total: { ...detail.yields.total, food: 0 } };
    detail.options = [granary, farm, office];
    expect(strategyTip(v, {})).toMatchObject({ id: `tip:food:${city.id}`, steps: [{ instruction: `Click ${city.name}.` },
      { instruction: 'Build Revenue Office.', target: { kind: 'control', name: 'build', value: 'b:Market' } }] });
    // Once it is chosen there is nothing more to do.
    expect(strategyTip(v, {}, false, null, [{ type: 'SetProduction', city: city.id, item: office.item }])?.id).not.toBe(`tip:food:${city.id}`);
    // With nothing that helps, it names neither the Granary nor the Farm.
    const advice = () => strategyTip(v, {})?.steps?.map((s) => s.instruction);
    detail.options = [granary, farm];
    v.research.known = v.research.known.filter((t) => t !== 'Currency');
    expect(advice()).toEqual(['No building it can make now adds Food by itself. Research Currency for a Revenue Office, which halves the corruption rate here.']);
    v.research.known = [...v.research.known, 'Currency'];
    expect(advice()).toEqual(['No building it can make now adds Food by itself. If a road links it to your other cities, they can share Food with it.']);
    detail.corruption.shares_food = true;
    expect(advice()).toEqual(['No building it can make now adds Food by itself.']);
  });

  it('uses a pending build choice to detect both a new Food deficit and its recovery', async () => {
    const v = await game();
    const city = mine(v), detail = city.detail!;
    city.population = 2;
    detail.producing = null;
    const granary = detail.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Granary')!;
    const other = detail.options.find((o) => itemKey(o.item) !== itemKey(granary.item))!;
    detail.options = [granary, other];
    detail.yields = { ...detail.yields, total: { ...detail.yields.total, food: 4 } };
    granary.yields = { ...granary.yields, total: { ...granary.yields.total, food: 5 } };
    other.yields = { ...other.yields, total: { ...other.yields.total, food: 0 } };
    expect(strategyTip(v, {})?.id).not.toBe(`tip:food:${city.id}`);
    const losing: Order[] = [{ type: 'SetProduction', city: city.id, item: other.item }];
    expect(strategyTip(v, {}, false, null, losing)).toMatchObject({ id: `tip:food:${city.id}`,
      title: `${city.name} is starving`, why: `${city.name} loses 4 Food a turn.`,
      steps: [{ instruction: `Click ${city.name}.`, target: { kind: 'tile', hex: city.pos } },
        { instruction: 'Build Granary.', target: { kind: 'control', name: 'build', value: 'b:Granary' } }] });
    detail.yields.total.food = 0;
    const recovering: Order[] = [{ type: 'SetProduction', city: city.id, item: granary.item }];
    expect(strategyTip(v, {}, false, null, recovering)?.id).not.toBe(`tip:food:${city.id}`);
  });

  it('uses idle yields when a pending choice clears production', async () => {
    const v = await game();
    const city = mine(v), detail = city.detail!;
    city.population = 2;
    const granary = detail.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Granary')!;
    detail.producing = granary.item;
    detail.options = [granary];
    granary.yields = { ...granary.yields, total: { ...granary.yields.total, food: 5 } };
    detail.yields = granary.yields;
    detail.idle_yields = { ...detail.yields, total: { ...detail.yields.total, food: 0 } };
    const clear: Order[] = [{ type: 'SetProductionQueue', city: city.id, queue: [] }];
    expect(strategyTip(v, {})?.id).not.toBe(`tip:food:${city.id}`);
    expect(strategyTip(v, {}, false, null, clear)).toMatchObject({ id: `tip:food:${city.id}`,
      title: `${city.name} is starving`, why: `${city.name} loses 4 Food a turn.`,
      steps: [{ instruction: `Click ${city.name}.`, target: { kind: 'tile', hex: city.pos } },
        { instruction: 'Build Granary.', target: { kind: 'control', name: 'build', value: 'b:Granary' } }] });
    detail.yields.total.food = 0;
    detail.idle_yields.total.food = 4;
    expect(strategyTip(v, {}, false, null, clear)?.id).not.toBe(`tip:food:${city.id}`);
  });

  it('suggests Peace for two locked units, but only with a living rival still at War', async () => {
    const v = await game();
    const r = rival(v), city = mine(v), unit = v.units.find((u) => u.owner === v.me)!;
    v.diplomacy.relations = [{ ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' }];
    unit.pos = city.pos;
    unit.occupation_lock = r.id;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:garrison:${r.id}`);
    v.units.push({ ...unit, id: unit.id + 1000 });
    const people = ownerName(v, r.id);
    expect(strategyTip(v, {})).toEqual({ id: `tip:garrison:${r.id}`, title: 'Free your army',
      why: `A conquered city holds part of your army while you fight ${people}. Peace would free it.`,
      steps: [{ instruction: `Consider Peace with ${people} in Diplomacy.`, target: { kind: 'control', name: 'diplomacy', value: String(r.team) } }],
      current: 0, acknowledge: true, tip: true });
    const terms: Order[] = [{ type: 'ProposeSettlement', to: r.team, cities: [city.id], impose: true }];
    expect(strategyTip(v, {}, false, null, terms)?.id).not.toBe(`tip:garrison:${r.id}`);
    const second = { ...r, id: 92, team: 93 };
    v.players.push(second);
    v.diplomacy.relations.push({ ...v.diplomacy.relations[0], b: second.team });
    v.units.push({ ...unit, id: unit.id + 1001, occupation_lock: second.id });
    expect(strategyTip(v, {}, false, null, terms)?.id).toBe(`tip:garrison:${second.id}`);
    v.units.pop();
    v.diplomacy.relations[0].state = 'Peace';
    expect(strategyTip(v, {})?.id).not.toBe(`tip:garrison:${r.id}`);
    v.diplomacy.relations[0].state = 'War';
    r.alive = false;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:garrison:${r.id}`);
    r.alive = true;
    unit.occupation_lock = null;
    v.units.find((u) => u.id === unit.id + 1000)!.occupation_lock = null;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:garrison:${r.id}`);
  });

  it('suggests Peace after ten observed locked turns and rations repeat advice', async () => {
    const v = await game(30);
    const r = rival(v), unit = v.units.find((u) => u.owner === v.me)!;
    v.diplomacy.relations = [{ ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' }];
    unit.occupation_lock = r.id;
    const key = `${unit.id}:${r.id}`;
    expect(strategyTip(v, {}, false, null, [], null, { [key]: 21 })?.id).not.toBe(`tip:garrison:${r.id}`);
    expect(strategyTip(v, {}, false, null, [], null, { [key]: 20 })?.id).toBe(`tip:garrison:${r.id}`);
    const log = { [`garrison:${r.id}`]: 30, '#garrison': 1 };
    v.turn = 31;
    expect(strategyTip(v, log, false, null, [], null, { [key]: 20 })?.id).not.toBe(`tip:garrison:${r.id}`);
    v.turn = 30 + TIP_COOLDOWN.garrison;
    expect(strategyTip(v, log, false, null, [], null, { [key]: 20 })?.id).toBe(`tip:garrison:${r.id}`);
  });

  it('counts locked units across different wars toward the two-unit reminder', async () => {
    const v = await game();
    const r = rival(v), other = { ...r, id: 88, team: 88 };
    v.players.push(other);
    v.diplomacy.relations = [
      { ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' },
      { ...v.diplomacy.relations[0], a: v.team, b: other.team, state: 'War' },
    ];
    const unit = v.units.find((u) => u.owner === v.me)!;
    unit.occupation_lock = r.id;
    v.units.push({ ...unit, id: unit.id + 1000, occupation_lock: other.id });
    expect(strategyTip(v, {})?.id).toBe(`tip:garrison:${r.id}`);
  });
  it('Byzantium: a city it can afford to buy; the seller: what keeps its city', async () => {
    const v = await game();
    const r = rival(v);
    const city = mine(v);
    v.cities.push({ ...city, id: 7002, owner: r.id, name: 'Pylos', is_capital: false, pos: neighbors(neighbors(city.pos)[0])[0] });
    const breakdown = { total: 400, parts: [['Starting price', 400]] as [string, number][] };
    v.city_buys = [{ city: 7002, buyer: v.me, price: 400, breakdown }];
    expect(strategyTip(v, {})?.id).not.toBe('tip:buy');
    v.economy.gold = 450;
    const buy = strategyTip(v, {});
    expect(buy).toMatchObject({ id: 'tip:buy', title: 'You can buy Pylos', steps: [{ target: { kind: 'tile' } }, { target: { kind: 'control', name: 'buyCity' } }] });
    expect(buy!.why).toContain('costs 400 Gold');
    v.players.find((p) => p.id === r.id)!.faction = 'Mongols';
    expect(strategyTip(v, {})!.why).toMatch(/Mongols[^.]* get the Gold/);
    // A queued purchase, or a refusal, ends it.
    expect(strategyTip(v, {}, false, null, [{ type: 'BuyCity', city: 7002 }])?.id).not.toBe('tip:buy');
    // Refused, it is still in the city's panel with its Cancel, in the button's place (#5077).
    expect(pastDecisions(v, [], [])?.id).toBe('tip:buy');
    expect(pastDecisions(v, [{ type: 'BuyCity', city: 7002 }], [])?.id).not.toBe('tip:buy');
    v.city_buys = [{ city: 7002, buyer: v.me, price: 400, breakdown, blocker: 'One city purchase per turn' }];
    expect(strategyTip(v, {})?.id).not.toBe('tip:buy');
  });

  it('suggests a buy only when the Gold is free after the other queued orders', async () => {
    const v = await game();
    const city = mine(v);
    v.cities.push({ ...city, id: 7002, owner: rival(v).id, name: 'Pylos', is_capital: false, pos: neighbors(neighbors(city.pos)[0])[0] });
    v.city_buys = [{ city: 7002, buyer: v.me, price: 400, breakdown: { total: 400, parts: [['Starting price', 400]] } }];
    v.economy.gold = 450;
    expect(strategyTip(v, {})?.id).toBe('tip:buy');
    const gift: Order = { type: 'GiveGold', to: rival(v).id, amount: 100 } as unknown as Order;
    expect(strategyTip(v, {}, false, null, [gift])?.id).not.toBe('tip:buy');
  });

  it('stays quiet when nothing calls for advice, and in the first turns', async () => {
    const v = await game();
    expect(strategyTip(v, {})).toBeNull();
    v.turn = 2;
    v.economy.gold = 999;
    expect(strategyTip(v, {})).toBeNull();
  });

  it('warns that a much stronger neighbour may attack, with the numbers', async () => {
    const v = await game();
    const r = rival(v);
    v.diplomacy = { ...v.diplomacy, met: [r.team] };
    // Team totals: your ally has no army here.
    v.players = v.players.map((p) => p.id === v.me ? { ...p, army: 12 } : p.team === v.team ? { ...p, army: 0 } : p.id === r.id ? { ...p, army: 40 } : p);
    const city = mine(v);
    v.cities.push({ ...city, id: 7001, owner: r.id, name: 'Rival town', pos: neighbors(neighbors(city.pos)[0])[0] });
    const tip = strategyTip(v, {});
    expect(tip).toMatchObject({ id: 'tip:army', title: 'Build up your army', acknowledge: true, tip: true });
    expect(tip!.why).toContain(`Army points: 40 for ${headNameIfMet(v, r.team)}, 12 for you.`);
    expect(tip!.why).not.toContain('AI ');
    // Masonry is not known yet, so do not tell the player to build Walls (#5246).
    expect(tip!.steps[0].instruction).toBe('Build military units.');
    // Once Masonry is known, Walls are offered (except for Mongols, who never build Walls).
    v.research = { ...v.research, known: [...v.research.known, 'Masonry'] };
    expect(strategyTip(v, {})!.steps[0].instruction).toBe('Build military units, or Walls in your border cities.');
    const me = v.players.find((p) => p.id === v.me)!;
    const prevFaction = me.faction;
    me.faction = 'Mongols';
    expect(strategyTip(v, {})!.steps[0].instruction).toBe('Build military units.');
    me.faction = prevFaction;
    // The strength of an empire you have not met is unknown.
    const { diplomacy } = v;
    v.diplomacy = { ...diplomacy, met: [], relations: [] };
    expect(strategyTip(v, {})?.id).not.toBe('tip:army');
    v.diplomacy = diplomacy;
    // An ally's army counts as yours, so a strong team gets no warning.
    const ally = v.players.find((p) => p.id !== v.me && p.team === v.team);
    expect(ally).toBeTruthy();
    if (ally) {
      v.players = v.players.map((p) => (p.id === ally.id ? { ...p, army: 30 } : p));
      expect(strategyTip(v, {})?.id).not.toBe('tip:army');
    }
  });

  it('offers to buy a tile with the resource you lack, else to found a city by it', async () => {
    const v = await game();
    v.economy.gold = 100;
    const city = mine(v);
    const spot = v.tiles.map((t, i) => ({ t, pos: hexAt(i, v.width) })).find(({ t, pos }) => t.explored && t.owner === null && distance(pos, city.pos) === 3)!;
    v.tiles[tileIndex(spot.pos, v.width, v.height)] = { ...spot.t, resource: 'Iron' };
    v.stockpiles = [stockRow('Iron', 0)];
    city.detail = { ...city.detail!, buyable_tiles: [{ tile: spot.pos, ring: 3, price: 75 }] };
    const buy = strategyTip(v, {});
    expect(buy).toMatchObject({ id: 'tip:resource:Iron', title: `Buy the Iron tile near ${city.name}`, steps: [{ target: { kind: 'tile' } }, { target: { kind: 'control', name: 'buyTile' } }, { target: { kind: 'tile', hex: spot.pos } }] });
    // With Buy a tile open in that city, the last step rings the tile itself.
    expect(strategyTip(v, {}, false, { kind: 'city', id: city.id }, [], city.id)?.current).toBe(2);
    expect(buy!.why).toBe(`Once you research Iron Working, a Forge costs 10 Iron, and you don’t have enough. ${city.name} can buy the tile for 75 Gold; then improve it.`);
    v.market = [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 0 }];
    expect(strategyTip(v, {})?.why).toContain('and you don’t have enough; the world market sells it. ');
    delete v.market;
    expect(strategyTip(v, {}, false, { kind: 'city', id: city.id })?.current).toBe(1);
    // Not when the treasury is short, the city can't buy, or the tile is already ordered: then settle instead.
    v.economy.gold = 74;
    expect(strategyTip(v, {})?.title).toBe('Found a city near the Iron');
    v.economy.gold = 200;
    expect(strategyTip(v, {}, false, null, [{ type: 'BuyTile', city: city.id, tile: spot.pos }])).toBeNull();
    // A refused purchase still takes the city's one place, a tile's or an item's: Buy a tile isn't there (#5077).
    expect(strategyTip(v, {})?.title).toBe(`Buy the Iron tile near ${city.name}`);
    expect(pastDecisions(v, [], [])?.id).toBe('tip:resource:Iron');
    for (const held of [{ type: 'BuyTile', city: city.id, tile: spot.pos }, { type: 'BuyTile', city: city.id, tile: city.pos }, { type: 'BuyItem', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } }] as Order[]) {
      expect(pastDecisions(v, [held], [])?.title).toBe('Found a city near the Iron');
    }
    expect(strategyTip(v, {}, false, null, [{ type: 'BuyItem', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } }])?.title).toBe('Found a city near the Iron');
    city.detail = { ...city.detail!, buy_tile_blocker: 'Bought already this turn' };
    expect(strategyTip(v, {})?.title).toBe('Found a city near the Iron');
    city.detail = { ...city.detail!, buy_tile_blocker: null };
    city.detail = { ...city.detail!, buyable_tiles: [] };
    expect(strategyTip(v, {})).toMatchObject({ title: 'Found a city near the Iron', steps: [{ target: { kind: 'tile', hex: spot.pos } }] });
    const deposit = (left: number) => ({ hex: spot.pos, city: city.id, mined: true, supply: 1, to_come: left, ground: { size: 'Medium' as const, left }, turns_left: left });
    v.stockpiles = [stockRow('Iron', 0, { income: 1, deposits: [deposit(60)] })];
    expect(strategyTip(v, {})).toBeNull();
    // The last deposit is nearly empty: the next one is wanted, however much is in stock.
    v.stockpiles = [stockRow('Iron', 90, { income: 1, deposits: [deposit(8)] })];
    expect(strategyTip(v, {})).toMatchObject({ title: 'Found a city near the Iron' });
    expect(strategyTip(v, {})?.why).toBe(`Your last Iron deposit runs out in 8 turns. Another lies near ${city.name}.`);
    // Two tiles from the city no neighbouring tile is far enough to found on: only the market is left.
    const near = v.tiles.map((t, i) => ({ t, pos: hexAt(i, v.width) })).find(({ t, pos }) => t.explored && t.owner === null && distance(pos, city.pos) === 2)!;
    v.tiles[tileIndex(spot.pos, v.width, v.height)] = spot.t;
    v.tiles[tileIndex(near.pos, v.width, v.height)] = { ...near.t, resource: 'Iron' };
    const close = { ...v, market: undefined };
    expect(strategyTip(close, {})?.title ?? '').not.toMatch(/Iron/);
    expect(strategyTip({ ...v, market: [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 0 }] }, {})).toMatchObject({
      title: 'Find more Iron', why: 'Your last Iron deposit runs out in 8 turns. You can buy Iron at the world market.', steps: [{ target: { name: 'stockpile', value: 'Iron' } }] });
    v.stockpiles = [stockRow('Iron', 90, { income: 1, deposits: [deposit(8), deposit(60)] })];
    expect(strategyTip(v, {})).toBeNull();
  });

  it('names the earliest-era user, unlocking technology, or owned works in Industry mode (#5333)', async () => {
    const v = await game(20, true);
    v.economy.gold = 200;
    const city = mine(v);
    const spot = v.tiles.map((t, i) => ({ t, pos: hexAt(i, v.width) })).find(({ t, pos }) => t.explored && t.owner === null && distance(pos, city.pos) === 3)!;
    const tileAt = tileIndex(spot.pos, v.width, v.height);
    const setTile = (resource: 'Iron' | 'Coal' | 'Niter') => { v.tiles[tileAt] = { ...spot.t, resource }; };
    const baseOptions = city.detail!.options;
    city.detail = { ...city.detail!, buyable_tiles: [{ tile: spot.pos, ring: 3, price: 150 }], buildings: [] };
    v.market = [
      { kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 0 },
      { kind: 'Coal', q: 0, buy_price: 480, sell_price: 320, can_sell: 0 },
      { kind: 'Niter', q: 0, buy_price: 480, sell_price: 320, can_sell: 0 },
    ];

    // 1. Mining only (Ancient era): names Forge (Classical) with Iron Working, not Munitions Works (Renaissance).
    setTile('Iron');
    v.research.known = ['Mining'];
    v.stockpiles = [stockRow('Iron', 0)];
    expect(strategyTip(v, {})).toMatchObject({
      id: 'tip:resource:Iron',
      title: `Buy the Iron tile near ${city.name}`,
      why: `Once you research Iron Working, a Forge costs 40 Iron, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    });

    // 2. Iron Working known, city too small for a Forge: names Forge without the technology prefix.
    v.research.known = ['Mining', 'IronWorking'];
    expect(strategyTip(v, {})?.why).toBe(
      `A Forge costs 40 Iron, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    );

    // 3. A Forge in every city: cites ongoing per-turn recipe consumption (2 Iron a turn) and compares stock with it.
    city.detail = { ...city.detail!, buildings: ['Workshop', 'Forge'] };
    v.stockpiles = [stockRow('Iron', 1)];
    expect(strategyTip(v, {})?.why).toBe(
      `Your Forge uses 2 Iron a turn, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    );
    const savedMarket = v.market;
    delete v.market;
    expect(strategyTip(v, {})?.why).toBe(
      `Your Forge uses 2 Iron a turn, and you don’t have enough. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    );
    v.market = savedMarket;
    // With 2 Iron in stock, the Forge has enough for a turn; do not fall back to Renaissance Munitions Works.
    v.stockpiles = [stockRow('Iron', 2)];
    expect(strategyTip(v, {})).toBeNull();

    // 4. Gunpowder known and a city can start a Munitions Works: first choice picks the buildable Munitions Works.
    v.research.known = ['Mining', 'IronWorking', 'Gunpowder'];
    const munitionsOpt = { ...baseOptions[0]!, item: { kind: 'Building' as const, building: 'MunitionsWorks' as const }, resource_blocker: 'Needs 20 Iron: you have 10.' };
    city.detail = { ...city.detail!, options: [munitionsOpt, ...baseOptions] };
    v.stockpiles = [stockRow('Iron', 10)];
    expect(strategyTip(v, {})?.why).toBe(
      `A Munitions Works costs 20 Iron, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    );

    // 5. Coal with Iron Working known in a city too small for a Forge: names Forge, not Fertilizer Works.
    setTile('Coal');
    v.research.known = ['Mining', 'IronWorking'];
    city.detail = { ...city.detail!, buildings: [], options: baseOptions };
    v.stockpiles = [stockRow('Coal', 0)];
    expect(strategyTip(v, {})).toMatchObject({
      id: 'tip:resource:Coal',
      why: `A Forge costs 20 Coal, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    });

    // 6. Niter when no city is big enough to start a Munitions Works: names Munitions Works, not Fertilizer Works.
    setTile('Niter');
    v.research.known = ['Mining', 'IronWorking', 'Gunpowder'];
    v.stockpiles = [stockRow('Niter', 0)];
    expect(strategyTip(v, {})).toMatchObject({
      id: 'tip:resource:Niter',
      why: `A Munitions Works costs 40 Niter, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    });

    // 7. A Factory runs both Machines (1 Coal) and Steel (1 Coal) -> 2 Coal a turn at 0 and 1 Coal, none at 2 Coal.
    setTile('Coal');
    v.research.known = ['Mining', 'IronWorking', 'Industrialization'];
    city.detail = { ...city.detail!, buildings: ['Factory'], options: baseOptions, producing: null };
    for (const held of [0, 1]) {
      v.stockpiles = [stockRow('Coal', held)];
      expect(strategyTip(v, {})?.why).toBe(
        `Your Factory uses 2 Coal a turn, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
      );
    }
    v.stockpiles = [stockRow('Coal', 2)];
    expect(strategyTip(v, {})).toBeNull();

    // 8. A Factory building a Haber–Bosch Plant makes no Steel yet, so its total stays 1 Coal (0 -> tip, 1 -> none).
    v.research.known = ['Mining', 'IronWorking', 'Industrialization', 'MassMobilisation'];
    city.detail = { ...city.detail!, buildings: ['Factory'], producing: { kind: 'Building', building: 'HaberBoschPlant' } };
    v.stockpiles = [stockRow('Coal', 0)];
    expect(strategyTip(v, {})?.why).toBe(
      `Your Factory uses 1 Coal a turn, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    );
    v.stockpiles = [stockRow('Coal', 1)];
    expect(strategyTip(v, {})).toBeNull();

    // 9. A Factory with a finished Haber–Bosch Plant stays at 1 Coal (Machines only), while the plant itself uses 2 Coal (Niter).
    city.detail = { ...city.detail!, buildings: ['Factory', 'HaberBoschPlant'], producing: null };
    v.stockpiles = [stockRow('Coal', 0)];
    expect(strategyTip(v, {})?.why).toBe(
      `Your Factory uses 1 Coal a turn, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    );
    v.stockpiles = [stockRow('Coal', 1)];
    expect(strategyTip(v, {})?.why).toBe(
      `Your Haber–Bosch Plant uses 2 Coal a turn, and you don’t have enough; the world market sells it. ${city.name} can buy the tile for 150 Gold; then improve it.`,
    );
    v.stockpiles = [stockRow('Coal', 2)];
    expect(strategyTip(v, {})).toBeNull();
  });

  it('never repeats: cooldown per tip, a gap between tips, but holds for the rest of its own turn', async () => {
    const v = await game(30);
    v.economy.gold = 400;
    expect(strategyTip(v, {})).toMatchObject({ id: 'tip:gold', steps: [{ target: { kind: 'tile', hex: mine(v).pos } }, { target: null }] });
    expect(strategyTip(v, { gold: 30 })?.id).toBe('tip:gold');
    v.turn = 31;
    expect(strategyTip(v, { gold: 30 })).toBeNull();
    v.turn = 30 + TIP_COOLDOWN.gold;
    expect(strategyTip(v, { gold: 30 })?.id).toBe('tip:gold');
    expect(strategyTip(v, { gold: 30, army: v.turn - TIP_GAP + 1 })).toBeNull();
    // Advice not taken fades: each repeat of a kind doubles its wait.
    expect(strategyTip(v, { gold: 30, '#gold': 2 })).toBeNull();
    v.turn = 30 + 2 * TIP_COOLDOWN.gold;
    expect(strategyTip(v, { gold: 30, '#gold': 2 })?.id).toBe('tip:gold');
  });

  it('Limited wars: never sends your Gold to a city you only occupy', async () => {
    const v = await game(30);
    v.economy.gold = 400;
    const city = mine(v), rival = v.players.find((p) => p.team !== v.team)!.id;
    // An ordinary garrison lock changes nothing here.
    city.occupation_lock = rival;
    expect(strategyTip(v, {})?.id).toBe('tip:gold');
    // A queued market purchase already spends it.
    expect(strategyTip(v, {}, false, null, [{ type: 'MarketBuy', kind: 'Iron', amount: 10 }])?.id).not.toBe('tip:gold');
    city.occupied_from = rival;
    expect(strategyTip(v, {})?.id).not.toBe('tip:gold');
  });

  it('a log left by a longer earlier game does not silence the next one', async () => {
    const v = await game(30);
    v.economy.gold = 400;
    expect(strategyTip(v, { gold: 100, '#gold': 3, army: 95 })?.id).toBe('tip:gold');
  });

  it('never tells the Swiss to spend Gold that earns them interest, and names a rival the plural way', async () => {
    const v = await game(30);
    v.economy.gold = 400;
    v.players = v.players.map((p) => p.id === v.me ? { ...p, faction: 'Switzerland' } : p);
    expect(strategyTip(v, {})).toBeNull();
  });

  it('comes before routine decisions, never over a unit in hand, and Got it dismisses it for the turn', async () => {
    const v = await game(30);
    v.economy.gold = 400;
    const ctx = { view: v, orders: [], selection: null, humans: 1, touch: false, plan: [] };
    expect(advisorSuggestion(ctx, ['welcome', 'report', 'howToWin'], [])?.id).toBe('tip:gold');
    const unit = v.units.find((u) => u.owner === v.me)!;
    expect(advisorSuggestion({ ...ctx, selection: { kind: 'unit', id: unit.id } }, ['welcome', 'report', 'howToWin'], [])?.id).not.toBe('tip:gold');
    expect(advisorSuggestion(ctx, ['welcome', 'report', 'howToWin'], ['tip:gold'])?.id).not.toBe('tip:gold');
  });
});

describe('siege tip', () => {
  /** At war with a rival whose walled city stands 4 tiles from one of your land units. */
  async function besieging() {
    const v = await game(40);
    const r = rival(v), city = mine(v);
    v.diplomacy.relations = [{ ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' as const, declarers: [v.team] }];
    v.players.forEach((p) => { p.army = 20; });
    const unit = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    unit.pos = city.pos;
    const at = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 4)!;
    const walled = { ...city, id: city.id + 500, owner: r.id, name: 'Walledton', pos: at, walls: true, walls_level: 2, walls_breached: false, detail: null };
    v.cities.push(walled);
    v.research.known = v.research.known.filter((t) => t !== 'Mathematics');
    return { v, unit, walled, city };
  }

  it('names a Swiss target\'s Walls its own way, and says "it" for a single fort', async () => {
    const { v, walled } = await besieging();
    v.players = v.players.map((p) => p.id === walled.owner ? { ...p, faction: 'Switzerland' } : p);
    expect(strategyTip(v, {})!.why).toBe('Walledton has Alpine Redoubt II. Mathematics lets you equip Siege, which does more damage to Alpine Redoubt.');
    v.players = v.players.map((p) => p.id === walled.owner ? { ...p, faction: 'Rome' } : p);
    expect(strategyTip(v, {})!.why).not.toMatch(/Alpine/);
  });

  it('points at Mathematics first, then at the Siege button, and stops once a unit has Siege', async () => {
    const { v, unit, walled } = await besieging();
    v.research.current = null; v.research.queue = [];
    const research = strategyTip(v, {})!;
    expect(research.id).toBe(`tip:siege:${walled.owner}`);
    expect(research.title).toBe('Research Mathematics to break Walls');
    expect(research.why).toBe('Walledton has Walls II. Mathematics lets you equip Siege, which does more damage to Walls.');
    expect(strategyTip(v, {}, false, null, [], null, {}, [], null, undefined, [{ type: 'SetResearch', tech: 'Mathematics' }])?.id, 'refused (#5077)').not.toBe(research.id);
    expect(research.steps[0].target).toEqual({ kind: 'control', name: 'research' });
    // Already researching it: nothing to say.
    v.research.current = 'Mathematics';
    expect(strategyTip(v, {})?.id).not.toBe(`tip:siege:${walled.owner}`);
    v.research.current = null;
    v.research.known = [...v.research.known, 'Mathematics'];
    unit.siege_offer = { price: { total: 0, parts: [] }, blocker: null };
    v.stockpiles = [stockRow('Iron', 10)];
    const equip = strategyTip(v, {})!;
    expect(equip).toMatchObject({ title: 'Equip Siege to break Walls', current: 0,
      why: 'Walledton has Walls II. Siege lets a unit do more damage to them, and full damage to Walls up to level I.' });
    expect(equip.steps.map((s) => s.target)).toEqual([{ kind: 'tile', hex: unit.pos }, { kind: 'control', name: 'siege' }]);
    // The panel's Improve heading hides while a promotion waits, so the step names only the button.
    expect(equip.steps.at(-1)?.instruction).toBe('Click Siege.');
    expect(strategyTip(v, {}, false, { kind: 'unit', id: unit.id })!.current).toBe(1);
    // This turn's orders took the last 10 Iron, or the Gold: the unit's card blocks Siege, so the tip doesn't name it.
    const other = { ...unit, id: 9001, pos: { q: 0, r: 0 }, siege_offer: null, upgrade_cost: 60, upgrade_breakdown: null, upgrade_need: 'Iron' as const };
    v.units.push(other);
    const spent: Order[] = [{ type: 'UpgradeUnit', unit: other.id }];
    v.economy = { ...v.economy, gold: 100 };
    expect(strategyTip(v, {}, false, null, spent)?.title).not.toBe('Equip Siege to break Walls');
    v.stockpiles = [stockRow('Iron', 20)];
    expect(strategyTip(v, {}, false, null, spent)?.title).toBe('Equip Siege to break Walls');
    unit.siege_offer = { price: { total: 50, parts: [] }, blocker: null };
    expect(strategyTip(v, {}, false, null, spent)?.title).not.toBe('Equip Siege to break Walls');
    v.economy = { ...v.economy, gold: 110 };
    expect(strategyTip(v, {}, false, null, spent)?.title).toBe('Equip Siege to break Walls');
    // Nor when an offer promises that Gold (#4798).
    expect(strategyTip(v, {}, false, null, [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 61 }])?.title).not.toBe('Equip Siege to break Walls');
    v.units.pop();
    // A unit city fire destroys before anyone moves is offered no Siege (#1632).
    fire.lethal = true;
    expect(strategyTip(v, {})?.title).not.toBe('Equip Siege to break Walls');
    // Siege never saves it, even where an upgrade would.
    fire.saves = true;
    expect(strategyTip(v, {})?.title).not.toBe('Equip Siege to break Walls');
    fire.saves = false;
    fire.lethal = false;
    // Siege that reaches the city's level does full damage to it.
    v.research.known = [...v.research.known, 'Machinery'];
    expect(strategyTip(v, {})!.why).toBe('Walledton has Walls II. Siege lets a unit do full damage to them.');
    // Ordered this turn, or already equipped: the player knows.
    expect(strategyTip(v, {}, false, null, [{ type: 'UpgradeSiege', unit: unit.id }])?.id).not.toBe(`tip:siege:${walled.owner}`);
    expect(pastDecisions(v, [], [])?.id).toBe(`tip:siege:${walled.owner}`);
    expect(pastDecisions(v, [{ type: 'UpgradeSiege', unit: unit.id }], [])?.id, 'refused (#5077)').not.toBe(`tip:siege:${walled.owner}`);
    // Another unit that can take Siege is advised instead of the refused one.
    const second = { ...unit, id: 9002, pos: neighbors(unit.pos)[0]! };
    v.units.push(second);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], null, undefined, [{ type: 'UpgradeSiege', unit: unit.id }]))
      .toMatchObject({ title: 'Equip Siege to break Walls', steps: [{ target: { kind: 'tile', hex: second.pos } }, {}] });
    v.units.pop();
    unit.siege = true;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:siege:${walled.owner}`);
  });

  it('names the missing Iron or the trip home, and stays quiet at peace, far away or once the Walls fall', async () => {
    const { v, unit, walled, city } = await besieging();
    v.research.known = [...v.research.known, 'Mathematics'];
    unit.siege_offer = { price: { total: 0, parts: [] }, blocker: 'Siege: needs 10 Iron: you have 0. Bring an Iron deposit inside your borders.' };
    v.stockpiles = [stockRow('Iron', 0)];
    expect(strategyTip(v, {})).toMatchObject({ title: 'Get Iron to equip Siege', steps: [{ instruction: 'Needs 10 Iron: you have 0. Bring an Iron deposit inside your borders.' }] });
    // Outside your borders the engine names the territory, never the Iron: with too little the tip still asks
    // for Iron, instead of sending the unit home for nothing.
    unit.siege_offer = { price: { total: 0, parts: [] }, blocker: 'Siege is equipped only in your own territory' };
    v.stockpiles = [stockRow('Iron', 4, { income: 2 })];
    expect(strategyTip(v, {})).toMatchObject({ title: 'Get Iron to equip Siege', steps: [{ instruction: 'Needs 10 Iron: you have 4. +2\u00a0a\u00a0turn, ready in 3 turns. Wait for more Iron.' }] });
    v.diplomacy.deals = true;
    expect(strategyTip(v, {})?.steps[0].instruction).toBe('Needs 10 Iron: you have 4. +2\u00a0a\u00a0turn, ready in 3 turns. Wait, or buy Iron in a deal.');
    expect(strategyTip(v, {})?.steps[0].target).toEqual({ kind: 'control', name: 'stockpile', value: 'Iron' });
    v.market = [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 4 }];
    expect(strategyTip(v, {})?.steps[0].instruction).toContain('Wait, or buy Iron at the world market.');
    v.stockpiles = [stockRow('Iron', 4)];
    expect(strategyTip(v, {})?.steps[0].instruction).toMatch(/you have 4\. .*Or buy Iron at the world market\.$/);
    const me = v.players.find((p) => p.id === v.me)!, faction = me.faction;
    me.faction = 'Inca';
    expect(strategyTip(v, {})?.steps[0].instruction).toMatch(/Or trade for Iron in a deal\.$/);
    me.faction = faction;
    delete v.market;
    v.diplomacy.deals = false;
    v.stockpiles = [stockRow('Iron', 10)];
    expect(strategyTip(v, {})).toMatchObject({ title: 'Equip Siege at home', steps: [{ target: { kind: 'tile', hex: unit.pos } }, { target: { kind: 'tile', hex: city.pos } }] });
    // A nearer city that you only occupy refuses Siege.
    v.cities.push({ ...city, id: 990, name: 'Sardis', occupied_from: walled.owner, pos: unit.pos });
    city.pos = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, unit.pos) === 1)!;
    expect(strategyTip(v, {})!.steps[1].target).toEqual({ kind: 'tile', hex: city.pos });
    v.cities.at(-1)!.occupied_from = undefined;
    expect(strategyTip(v, {})!.steps[1].target).toEqual({ kind: 'tile', hex: unit.pos });
    city.pos = unit.pos;
    v.cities.pop();
    walled.walls_breached = true;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:siege:${walled.owner}`);
    walled.walls_breached = false;
    walled.pos = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 12)!;
    expect(strategyTip(v, {})?.id).not.toBe(`tip:siege:${walled.owner}`);
    walled.pos = v.tiles.map((_, i) => hexAt(i, v.width)).find((pos) => distance(pos, city.pos) === 4)!;
    v.diplomacy.relations = [];
    expect(strategyTip(v, {})?.id).not.toBe(`tip:siege:${walled.owner}`);
  });

  it('sends no unit home to equip Siege when city fire destroys it this turn', async () => {
    const { v, unit, walled, city } = await besieging();
    v.research.known = [...v.research.known, 'Mathematics'];
    v.stockpiles = [stockRow('Iron', 10)];
    unit.siege_offer = { price: { total: 0, parts: [] }, blocker: 'Siege is equipped only in your own territory' };
    // Nearer to the walled city than the other one, so it would be the one sent home.
    const doomed = { ...unit, id: 9001, pos: walled.pos };
    v.units.push(doomed);
    const spy = vi.spyOn(cityFire, 'cityFireIsLethal').mockReturnValue(false);
    try {
      expect(strategyTip(v, {})).toMatchObject({ title: 'Equip Siege at home', steps: [{ target: { hex: doomed.pos } }, { target: { hex: city.pos } }] });
      spy.mockImplementation((_v, u) => u.id === doomed.id);
      expect(strategyTip(v, {})).toMatchObject({ title: 'Equip Siege at home', steps: [{ target: { hex: unit.pos } }, { target: { hex: city.pos } }] });
      spy.mockReturnValue(true);
      expect(strategyTip(v, {})?.id).not.toBe(`tip:siege:${walled.owner}`);
    } finally { spy.mockRestore(); }
  });

  it("asks for Iron when this turn's orders use the last of it and the unit is outside your borders", async () => {
    const { v, unit } = await besieging();
    v.research.known = [...v.research.known, 'Mathematics'];
    v.economy = { ...v.economy, gold: 500 };
    v.stockpiles = [stockRow('Iron', 10)];
    unit.siege_offer = { price: { total: 0, parts: [] }, blocker: 'Siege is equipped only in your own territory' };
    const other = { ...unit, id: 9001, siege_offer: null, upgrade_cost: 60, upgrade_breakdown: null, upgrade_need: 'Iron' as const };
    v.units.push(other);
    expect(strategyTip(v, {})?.title).toBe('Equip Siege at home');
    expect(strategyTip(v, {}, false, null, [{ type: 'UpgradeUnit', unit: other.id }])?.title).toBe('Get Iron to equip Siege');
  });
});

describe('upgrade and buy tips follow the AI\'s plan', () => {
  it("counts the Gold and Iron this turn's orders already use, as the unit's card does", async () => {
    const v = await game(40);
    v.players.forEach((p) => { p.army = 20; });
    const first = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    first.pos = mine(v).pos;
    Object.assign(first, { kind: 'Spearman', upgrade_to: 'Phalangite', upgrade_cost: 60, upgrade_breakdown: null, upgrade_need: 'Iron', upgrade_supply_blocker: null });
    const second = { ...first, id: 9001 };
    v.units.push(second);
    v.research.known = [...v.research.known, 'Mathematics'];
    const plan: Order[] = [{ type: 'UpgradeUnit', unit: first.id }, { type: 'UpgradeUnit', unit: second.id }];
    const tip = (gold: number, iron: number, orders: Order[]) => {
      v.economy = { ...v.economy, gold };
      v.stockpiles = [stockRow('Iron', iron)];
      return strategyTip(v, {}, false, null, orders, null, {}, [], plan);
    };
    expect(tip(200, 20, [])?.why).toMatch(/for 60 Gold and 10 Iron\.$/);
    // One is ordered: the tip moves on to the other while there is Gold and Iron for it.
    expect(tip(120, 20, [plan[0]!])).toMatchObject({ id: 'tip:upgrade', steps: [{ target: { kind: 'tile', hex: second.pos } }, {}] });
    expect(tip(119, 20, [plan[0]!])?.id).not.toBe('tip:upgrade');
    expect(tip(120, 10, [plan[0]!])?.id).not.toBe('tip:upgrade');
  });

  it('gives no upgrade tip for a unit whose upgrade would take a material a queued sale needs (#4798)', async () => {
    const v = await game(40);
    v.players.forEach((p) => { p.army = 20; });
    const unit = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    unit.pos = mine(v).pos;
    Object.assign(unit, CAVALRY_TO_ROBOTS);
    v.research.known = treeTechs(true);
    v.industry = { works: [], corridors: [] } as never;
    v.stockpiles = [stockRow('Microchips', 30), stockRow('Machines', 30), stockRow('Oil', 20)];
    v.economy = { ...v.economy, gold: 500 };
    const plan: Order[] = [{ type: 'UpgradeUnit', unit: unit.id }];
    const tip = (orders: Order[]) => strategyTip(v, {}, false, null, orders, null, {}, [], plan);
    expect(tip([])).toMatchObject({ id: 'tip:upgrade', why: expect.stringContaining('can upgrade to Autonomous Armour for 480 Gold') });
    expect(tip([{ type: 'MarketSell', kind: 'Microchips', amount: 30 }])?.id).not.toBe('tip:upgrade');
    // The engine would still pick the newest unit, so the older Tank is no way round it.
    expect(tip([{ type: 'MarketSell', kind: 'Microchips', amount: 10 }])?.id).not.toBe('tip:upgrade');
  });

  it('names the unit that Steel from a removed Siege makes possible, and gives no tip once that Steel is for sale (#4798)', async () => {
    const v = await game(40);
    v.players.forEach((p) => { p.army = 20; });
    const unit = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    unit.pos = mine(v).pos;
    Object.assign(unit, ARCHER_WITHOUT_STEEL);
    v.units.push({ ...unit, id: 9001, kind: 'Spearman', siege: true });
    v.research.known = treeTechs(true);
    v.industry = { works: [], corridors: [] } as never;
    v.stockpiles = [stockRow('Steel', 0)];
    v.economy = { ...v.economy, gold: 300 };
    const plan: Order[] = [{ type: 'UpgradeUnit', unit: unit.id }], remove: Order = { type: 'RemoveSiege', unit: 9001 };
    const tip = (orders: Order[]) => strategyTip(v, {}, false, null, orders, null, {}, [], plan);
    expect(tip([])?.why).toMatch(/for 36 Gold\.$/);
    expect(tip([remove])?.why).toContain('can upgrade to Crossbowman for 96 Gold and 10 Steel');
    expect(tip([remove, { type: 'MarketSell', kind: 'Steel', amount: 10 }])?.id).not.toBe('tip:upgrade');
  });

  it('points at a unit the AI\'s plan upgrades, then the Upgrade button, only when it is affordable', async () => {
    const v = await game(40);
    v.players.forEach((p) => { p.army = 20; });
    const city = mine(v);
    const unit = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    unit.pos = city.pos;
    unit.kind = 'Spearman';
    const to = 'Phalangite' as const;
    Object.assign(unit, { upgrade_to: to, upgrade_cost: 60, upgrade_breakdown: null, upgrade_need: null, upgrade_supply_blocker: null });
    v.research.known = [...v.research.known, 'Mathematics'];
    v.economy = { ...v.economy, gold: 100 };
    const plan: Order[] = [{ type: 'UpgradeUnit', unit: unit.id }];
    const name = itemName({ kind: 'Unit', unit: unit.kind }, 'Athens'), next = itemName({ kind: 'Unit', unit: to }, 'Athens');
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)).toMatchObject({ id: 'tip:upgrade', title: `Upgrade your ${name}`,
      why: `Your ${name} can upgrade to ${next} for 60 Gold.`,
      steps: [{ target: { kind: 'tile', hex: unit.pos } }, { instruction: `Click Upgrade to ${next}.`, key: 'U', target: { kind: 'control', name: 'upgrade' } }] });
    // Not for a unit city fire destroys before anyone moves (#1632).
    fire.lethal = true;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe('tip:upgrade');
    // ...unless the upgrade itself saves it: it lands before the shot.
    fire.saves = true;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).toBe('tip:upgrade');
    fire.saves = false;
    fire.lethal = false;
    // Not when an offer promises the Gold (#4798).
    expect(strategyTip(v, {}, false, null, [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 41 }], null, {}, [], plan)?.id).not.toBe('tip:upgrade');
    // Not without the plan, not when already ordered, not when short of Gold.
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe('tip:upgrade');
    expect(strategyTip(v, {}, false, null, plan, null, {}, [], plan)?.id).not.toBe('tip:upgrade');
    // Nor when that order is refused: its button is already chosen (#5077).
    expect(pastDecisions(v, [], plan)?.id).toBe('tip:upgrade');
    expect(pastDecisions(v, plan, plan)?.id).not.toBe('tip:upgrade');
    v.economy = { ...v.economy, gold: 50 };
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe('tip:upgrade');
  });

  it('names what the AI\'s plan would buy when Gold piles up', async () => {
    const v = await game(40);
    v.players.forEach((p) => { p.army = 20; });
    const city = mine(v);
    v.economy = { ...v.economy, gold: 300 };
    const option = city.detail!.options.find((o) => o.item.kind === 'Building' && !o.resource_blocker)!;
    const plan: Order[] = [{ type: 'BuyItem', city: city.id, item: option.item }];
    const name = itemName(option.item, 'Athens');
    // The city can start it but not buy it: no purchase is named.
    option.buy_blocker = 'Needs 10 Iron: you have 4.';
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)).toMatchObject({ id: 'tip:gold', steps: [{}, { instruction: 'Buy what the city needs most.' }] });
    option.buy_blocker = null;
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)).toMatchObject({ id: 'tip:gold', title: 'Spend your Gold',
      why: `You have 300 Gold. Buy ${/^[AEIOU]/.test(name) ? 'an' : 'a'} ${name} in ${city.name} instead of saving it.`,
      steps: [{ target: { kind: 'tile', hex: city.pos } }, { instruction: `Click Buy beside ${name}.`, target: { kind: 'control', name: 'buyItem', value: itemKey(option.item) } }] });
    const rich = { ...v, economy: { ...v.economy, gold: 1250 } };
    expect(strategyTip(rich, {}, false, null, [], null, {}, [], [])?.why).toMatch(/^You have 1,250 Gold\. /);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])).toMatchObject({ id: 'tip:gold', steps: [{}, { instruction: 'Buy what the city needs most.' }] });
    // A purchase already ordered this turn: nothing to nag about.
    expect(strategyTip(v, {}, false, null, plan, null, {}, [], plan)?.id).not.toBe('tip:gold');
    // Nor when that purchase is refused: a click on Buy would only take it back (#5077).
    expect(pastDecisions(v, [], plan)?.id).toBe('tip:gold');
    expect(pastDecisions(v, plan, plan)?.id).not.toBe('tip:gold');
  });
});

describe('diplomacy tips from the AI\'s plan', () => {
  const others = (v: PlayerView) => [...new Set(v.players.filter((p) => p.team !== v.team).map((p) => p.team))];
  const setRelation = (v: PlayerView, team: number, state: 'War' | 'Peace' | 'Alliance', a = v.team) => {
    const base = v.diplomacy.relations[0];
    v.diplomacy.relations = [...v.diplomacy.relations.filter((r) => !((r.a === a && r.b === team) || (r.a === team && r.b === a))),
      { ...base, a, b: team, state }];
  };
  const lead = (v: PlayerView, team: number, vp: number) => {
    v.standings = v.standings.map((s) => (s.team === team ? { ...s, vp, target: 20 } : { ...s, vp: 1, target: 20 }));
    v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), team])];
  };

  it('suggests the Peace the AI\'s plan offers, with the army numbers when the war goes badly', async () => {
    const v = await game();
    const enemy = others(v)[0];
    setRelation(v, enemy, 'War');
    v.players = v.players.map((p) => (p.team === enemy ? { ...p, army: 40 } : p.team === v.team ? { ...p, army: 6 } : p));
    const plan: Order[] = [{ type: 'ProposeTreaty', to: enemy, kind: 'Peace' }];
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(tip).toMatchObject({ id: `tip:peace:${enemy}`, steps: [{ instruction: expect.stringMatching(/^Click .+ in the rivals list, then click Make a deal, then click Offer Peace\.$/), target: { kind: 'control', name: 'rivalRow', value: String(enemy) } }] });
    expect(tip.steps).toHaveLength(1);
    expect(tip.title).toMatch(/^Make Peace with /);
    expect(tip.why).toMatch(/^Army points: 40 for .+, \d+ for you\. They can't attack you at Peace, so you can rebuild\.$/);
    // Already offered, or no longer at War: no tip.
    expect(strategyTip(v, {}, false, null, plan, null, {}, [], plan)?.id).not.toBe(`tip:peace:${enemy}`);
    setRelation(v, enemy, 'Peace');
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe(`tip:peace:${enemy}`);
    // No Peace in the plan: no tip.
    setRelation(v, enemy, 'War');
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe(`tip:peace:${enemy}`);
  });

  it('Limited wars: settles cities, whatever Gold Peace would cost, while one is occupied', async () => {
    const v = await game();
    const enemy = others(v)[0], me = v.me, them = v.players.find((p) => p.team === enemy)!.id;
    setRelation(v, enemy, 'War');
    const tired = { total: 40, turns: 40, units: 0, cities: 0 };
    const settle = (holder: number) => {
      v.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0, wars: [{ enemy, mine: tired, theirs: tired, cities: [{ city: 9, name: 'Bern', legal: me, holder, points: 1 }] }] };
    };
    const plan: Order[] = [{ type: 'ProposeSettlement', to: enemy, cities: [] }];
    const tip = (orders: Order[] = []) => strategyTip(v, {}, false, null, orders, null, {}, [], plan, () => 'refused');
    settle(them);
    expect(tip()).toMatchObject({ id: `tip:peace:${enemy}`, steps: [{ instruction: expect.stringContaining('choose who keeps each city') }] });
    expect(tip(plan)?.id).not.toBe(`tip:peace:${enemy}`);
    // An imposed Peace needs no offer: an open one doesn't hide it, only the queued order does.
    const open = { id: 9, from: v.team, to: enemy, proposer: me, kind: 'Peace', created_turn: v.turn, respond_by: v.turn + 2, relation_version: 0 } as PeaceProposal;
    v.diplomacy.proposals = [open];
    expect(tip()?.id).not.toBe(`tip:peace:${enemy}`);
    const impose: Order[] = [{ type: 'ProposeSettlement', to: enemy, cities: [], impose: true }];
    const press = (orders: Order[] = [], touch = false) => strategyTip(v, {}, touch, null, orders, null, {}, [], impose, () => 'refused');
    for (const touch of [false, true]) {
      expect(press([], touch)).toMatchObject({ id: `tip:peace:${enemy}`, title: expect.stringMatching(/^Impose Peace on /), steps: [{ instruction: expect.stringMatching(/choose which cities to keep, then select Impose Peace\.$/) }] });
      expect(press(impose, touch)?.id).not.toBe(`tip:peace:${enemy}`);
    }
    v.diplomacy.proposals = [];
    // Nothing occupied: an ordinary Peace, at a price they refuse.
    settle(me);
    v.diplomacy.deals = true;
    expect(tip()?.id).not.toBe(`tip:peace:${enemy}`);
  });

  it('suggests the Alliance the AI\'s plan offers against the race leader', async () => {
    const v = await game();
    const [friend, leader] = others(v);
    expect(leader).toBeDefined();
    setRelation(v, friend, 'Peace');
    lead(v, leader, 12);
    const plan: Order[] = [{ type: 'ProposeTreaty', to: friend, kind: 'Alliance' }];
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(tip).toMatchObject({ id: `tip:ally:${friend}`, steps: [{ instruction: expect.stringMatching(/then click Make a deal and add Alliance if it isn’t already on the table\.$/), target: { kind: 'control', name: 'rivalRow', value: String(friend) } }] });
    expect(tip.steps).toHaveLength(1);
    expect(tip.why).toMatch(/^Ally with .+ to stop the race leader, .+ \(12 of 20 VP\)\./);
    // A leader you haven't met stays unnamed, as in the Victory race.
    v.diplomacy.met = v.diplomacy.met!.filter((t) => t !== leader);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)!.why).toMatch(/ would help you if you are attacked\./);
    v.diplomacy.met = [...v.diplomacy.met, leader];
    // `touch` chooses only the verb.
    expect(strategyTip(v, {}, true, null, [], null, {}, [], plan)!.steps[0].instruction).toMatch(/^Tap .+ in the rivals list, then tap Make a deal and add Alliance if it isn’t already on the table\.$/);
    // Below half the target there is no race leader to name.
    lead(v, leader, 9);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)!.why).toMatch(/ would help you if you are attacked\./);
  });

  it('suggests Gold for a partner at War with the race leader, as the AI\'s plan gives it', async () => {
    const v = await game();
    const [friend, leader] = others(v);
    setRelation(v, friend, 'Alliance');
    setRelation(v, leader, 'War', friend);
    lead(v, leader, 14);
    const to = v.players.find((p) => p.team === friend)!.id;
    const plan: Order[] = [{ type: 'GiveGold', to, amount: 30 }];
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(tip).toMatchObject({ id: 'tip:aid', steps: [{ instruction: expect.stringMatching(/then click Give Gold and send 30 Gold\.$/), target: { kind: 'control', name: 'rivalRow', value: String(friend) } }] });
    expect(tip.steps).toHaveLength(1);
    expect(tip.why).toMatch(/^Race leader: (.+), 14 of 20 VP\. 30 Gold helps .+ keep fighting (?:the )?\1\.$/);
    // A mission gift has no stated military purpose, even if the recipient is fighting the leader.
    const gift = missionTree('Celts')!.missions.find((m) => m.gift !== undefined)!;
    const missions = [{ chapter: gift.chapter, route: gift.route, player: v.me, status: 'active' as const,
      deeds: gift.deeds.map(() => ({ have: 0, need: 30, done: false })) }];
    const celts = v.players.map((p) => p.id === v.me ? { ...p, faction: 'Celts' as const } : p);
    expect(strategyTip({ ...v, players: celts, missions }, {}, false, null, [], null, {}, [], plan)?.id).not.toBe('tip:aid');
    // Not at War with the leader, or no leader yet: no tip.
    setRelation(v, leader, 'Peace', friend);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe('tip:aid');
    setRelation(v, leader, 'War', friend);
    lead(v, leader, 5);
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)?.id).not.toBe('tip:aid');
  });

  it('repeats no gift, Peace or Alliance that is queued and refused (#5077)', async () => {
    const v = await game();
    const [friend, leader] = others(v), to = v.players.find((p) => p.team === friend)!.id;
    lead(v, leader, 14);
    setRelation(v, leader, 'War', friend);
    const gift: Order = { type: 'GiveGold', to, amount: 30 }, peace: Order = { type: 'ProposeTreaty', to: friend, kind: 'Peace' }, alliance: Order = { type: 'ProposeTreaty', to: friend, kind: 'Alliance' };
    for (const [order, state, id] of [[gift, 'Alliance', 'tip:aid'], [peace, 'War', `tip:peace:${friend}`], [alliance, 'Peace', `tip:ally:${friend}`]] as const) {
      setRelation(v, friend, state);
      expect(pastDecisions(v, [], [order])?.id).toBe(id);
      expect(pastDecisions(v, [order], [order])?.id, `${id} refused`).not.toBe(id);
    }
  });
});

describe('a people in a tip (#2883)', () => {
  it('takes "the" in the Peace, Alliance and Gold tips', async () => {
    const v = await game();
    const [friend, leader] = [...new Set(v.players.filter((p) => p.team !== v.team).map((p) => p.team))];
    // Nobody else plays them, so neither name needs "· AI 2".
    v.players.forEach((p) => { p.faction = 'Rome'; });
    v.players.find((p) => p.team === friend)!.faction = 'Celts';
    v.players.find((p) => p.team === leader)!.faction = 'Mongols';
    v.players.filter((p) => p.team !== v.team).forEach((p) => { p.army = 0; });
    v.diplomacy.met = [friend, leader];
    v.standings = v.standings.map((s) => ({ ...s, vp: s.team === leader ? 12 : 1, target: 20 }));
    const base = v.diplomacy.relations[0];
    const tip = (state: 'War' | 'Peace', order: Order, theirs: 'War' | 'Peace' = 'Peace') => {
      v.diplomacy.relations = [{ ...base, a: v.team, b: friend, state }, { ...base, a: friend, b: leader, state: theirs }];
      return strategyTip(v, {}, false, null, [], null, {}, [], [order])!;
    };
    const peace = tip('War', { type: 'ProposeTreaty', to: friend, kind: 'Peace' });
    expect(peace.title).toBe('Make Peace with the Celts');
    expect(peace.why).toBe('Race leader: Mongols, 12 of 20 VP. Peace with the Celts frees your army to stop the Mongols.');
    expect(peace.steps[0].instruction).toMatch(/^Click the Celts in the rivals list/);
    const ally = tip('Peace', { type: 'ProposeTreaty', to: friend, kind: 'Alliance' });
    expect(ally.title).toBe('Ally with the Celts');
    expect(ally.why).toMatch(/^Ally with the Celts to stop the race leader, the Mongols \(12 of 20 VP\)\./);
    const aid = tip('Peace', { type: 'GiveGold', to: v.players.find((p) => p.team === friend)!.id, amount: 30 }, 'War');
    expect(aid.title).toBe('Give Gold to the Celts');
    expect(aid.why).toBe('Race leader: Mongols, 12 of 20 VP. 30 Gold helps the Celts keep fighting the Mongols.');
  });
});

describe('coalition tip', () => {
  it('points at Join the coalition when the AI\'s plan declares War on the race panel target and allies with its enemy', async () => {
    const v = await game();
    const teams = [...new Set(v.players.filter((p) => p.team !== v.team).map((p) => p.team))];
    const [leader, friend] = teams;
    v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), ...teams])];
    v.standings = v.standings.map((s) => ({ ...s, vp: s.team === leader ? 6 : 2, target: 10 }));
    const base = v.diplomacy.relations[0];
    const rel = (a: number, b: number, state: 'War' | 'Peace') => ({ ...base, a, b, state, security: null, guarantee_until: 0 });
    v.diplomacy.relations = [rel(v.team, leader, 'Peace'), rel(v.team, friend, 'Peace'), rel(leader, friend, 'War')];
    const act = (order: Order) => ({ order, effective_turn: v.turn + 1, cost: 0, blocked_reason: null });
    v.diplomacy.actions = [act({ type: 'DeclareWar', against: leader } as Order), act({ type: 'ProposeTreaty', to: friend, kind: 'Alliance' } as Order)];
    const plan: Order[] = [{ type: 'DeclareWar', against: leader } as Order, { type: 'ProposeTreaty', to: friend, kind: 'Alliance' }];
    // Without a pact open to you, the strip's button declares War and offers the Alliance, and the tip names that button.
    const plain = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(plain.title).toMatch(/^Declare War on .+ with allies$/);
    expect(plain.steps[0].instruction).toBe('Click Declare War and offer an Alliance under their row in the Victory race.');
    const pact = { target: leader, members: [friend], strength: 0, target_strength: 900, launch_percent: 100 };
    v.diplomacy.pact = { ...pact, members: [friend, v.team] };
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan)!.steps[0].instruction).toBe('Click Declare War and offer an Alliance under their row in the Victory race.');
    v.diplomacy.pact = pact;
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(tip).toMatchObject({ id: `tip:ally:coalition:${leader}`, steps: [{ instruction: 'Click Declare War and join under their row in the Victory race.', target: { kind: 'control', name: 'coalition' } }] });
    expect(tip.title).toMatch(/^Join the coalition against /);
    expect(tip.why).toMatch(/ the race by 4 VP\. Joining declares War on them and offers an Alliance to others already fighting them\.$/);
    // A leader you haven't met stays unnamed, as on the strip.
    const seen = v.diplomacy.met;
    v.diplomacy.met = [friend];
    const unmet = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(unmet.title).toBe('Join the coalition against an unknown empire');
    expect(unmet.why).toMatch(/^An unknown empire leads the race by 4 VP\./);
    v.diplomacy.met = seen;
    // The plan only allies: the ordinary Alliance tip, on the friend's row.
    expect(strategyTip(v, {}, false, null, [], null, {}, [], plan.slice(1))?.id).toBe(`tip:ally:${friend}`);
  });

  it('recommends no War with allies while the only possible ally still holds a refused Alliance offer (#5077)', async () => {
    const v = await game();
    const teams = [...new Set(v.players.filter((p) => p.team !== v.team).map((p) => p.team))];
    const [leader, friend] = teams;
    v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), ...teams])];
    v.standings = v.standings.map((s) => ({ ...s, vp: s.team === leader ? 6 : 2, target: 10 }));
    const base = v.diplomacy.relations[0];
    const rel = (a: number, b: number, state: 'War' | 'Peace') => ({ ...base, a, b, state, security: null, guarantee_until: 0 });
    v.diplomacy.relations = [rel(v.team, leader, 'Peace'), rel(v.team, friend, 'Peace'), rel(leader, friend, 'War')];
    const act = (order: Order) => ({ order, effective_turn: v.turn + 1, cost: 0, blocked_reason: null });
    const war: Order = { type: 'DeclareWar', against: leader }, offer: Order = { type: 'ProposeTreaty', to: friend, kind: 'Alliance' };
    v.diplomacy.actions = [act(war), act(offer)];
    const plan = [war, offer];
    expect(pastDecisions(v, [], plan)).toMatchObject({ id: `tip:ally:coalition:${leader}`, steps: [{ instruction: 'Click Declare War and offer an Alliance under their row in the Victory race.' }] });
    // Refused, it still holds that empire's place: the button there declares War alone.
    expect(joinButtonLabel(v, leader, unqueuedTeams(v, [offer], [friend]), [offer])).toMatch(/^Declare War on /);
    expect(pastDecisions(v, [offer], plan)?.id).not.toMatch(/^tip:ally/);
    // The War itself refused: the Victory race holds it with its Cancel, in the button's place.
    expect(pastDecisions(v, [war], plan)?.id).not.toBe(`tip:ally:coalition:${leader}`);
    // A refused pledge holds the coalition's place too, so the button offers the Alliance only.
    v.diplomacy.pact = { target: leader, members: [friend], strength: 0, target_strength: 900, launch_percent: 100 };
    expect(pastDecisions(v, [], plan)!.steps[0].instruction).toBe('Click Declare War and join under their row in the Victory race.');
    expect(pastDecisions(v, [{ type: 'Coalition', against: leader, join: true }], plan)!.steps[0].instruction).toBe('Click Declare War and offer an Alliance under their row in the Victory race.');
  });

  it('describes Inca upgrades as free instead of 0 Gold and never suggests spending Gold', async () => {
    const v = await game(40);
    v.players = v.players.map((p) => (p.id === v.me ? { ...p, faction: 'Inca', army: 20 } : { ...p, army: 20 }));
    const city = mine(v);
    const unit = v.units.find((u) => u.owner === v.me && u.military && u.kind !== 'Scout')!;
    unit.pos = city.pos;
    unit.kind = 'Spearman';
    Object.assign(unit, { upgrade_to: 'Phalangite', upgrade_cost: 0, upgrade_breakdown: null, upgrade_need: null, upgrade_supply_blocker: null });
    v.research.known = [...v.research.known, 'Mathematics'];
    v.economy = { ...v.economy, gold: 400 };
    const plan: Order[] = [{ type: 'UpgradeUnit', unit: unit.id }];
    const tip = strategyTip(v, {}, false, null, [], null, {}, [], plan)!;
    expect(tip.id).toBe('tip:upgrade');
    expect(tip.why).toContain('for free');
    expect(tip.why).not.toContain('0 Gold');
    // Without an upgrade plan, goldTip must not fire for moneyless Inca.
    expect(strategyTip(v, {}, false, null, [], null, {}, [], [])?.id).not.toBe('tip:gold');
  });

  it('teaches building a Fighter or Air Defence when struck from the air, or researching Air Power', async () => {
    const v = await game(40);
    const city = mine(v);
    const rival = v.players.find((p) => p.team !== v.team)!;
    v.players = v.players.map((p) => ({ ...p, army: 50 }));
    v.diplomacy.relations = v.diplomacy.relations.map((r) =>
      [r.a, r.b].includes(v.team) && [r.a, r.b].includes(rival.team) ? { ...r, state: 'War' } : r);
    const airStrike: Event = {
      type: 'Battle',
      attacker_owner: rival.id,
      defender: { owner: v.me, kind: 'City', city: city.id },
      at: city.pos,
      air_strike: true,
    } as unknown as Event;

    // 1. When Fighter is buildable in the city, tip points to the city and rings build:Unit:Fighter.
    const fighterOpt = { item: { kind: 'Unit', unit: 'Fighter' }, cost: 280, turns: 5, resource_blocker: null };
    city.detail = { ...city.detail!, options: [fighterOpt as never, ...city.detail!.options] };
    const buildTip = strategyTip(v, {}, false, null, [], null, {}, [airStrike], [])!;
    expect(buildTip.id).toBe(`tip:airDefense:${rival.id}`);
    expect(buildTip.title).toBe('Defend against air strikes');
    expect(buildTip.why).toContain('Fighters intercept air strikes within 5 tiles of their city.');
    expect(buildTip.steps[1].target).toEqual({ kind: 'control', name: 'build', value: 'u:Fighter' });
    // The distance is the picked aircraft's own guard range.
    const fighterDetail = city.detail!;
    city.detail = { ...fighterDetail, options: [{ ...fighterOpt, item: { kind: 'Unit', unit: 'Biplane' } } as never, ...fighterDetail.options.slice(1)] };
    expect(strategyTip(v, {}, false, null, [], null, {}, [airStrike], [])!.why).toContain('Biplanes intercept air strikes within 3 tiles of their city.');
    // With its hangar full the Fighter would only wait, so the tip names something else (#2838).
    city.detail = { ...fighterDetail, options: [{ ...fighterOpt, no_room: true } as never, ...fighterDetail.options.slice(1)] };
    expect(strategyTip(v, {}, false, null, [], null, {}, [airStrike], [])?.steps[1]?.target).not.toEqual({ kind: 'control', name: 'build', value: 'u:Fighter' });
    city.detail = fighterDetail;

    // 2. Suppressed when a Fighter is in slot 0, in a saved second queue slot, staged via
    //    SetProductionQueue, or owned; fires again if a pending order removes the Fighter.
    const queued: Order[] = [{ type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'Fighter' } }];
    expect(strategyTip(v, {}, false, null, queued, null, {}, [airStrike], [])?.id).not.toBe(`tip:airDefense:${rival.id}`);
    const prevProducing = city.detail!.producing;
    const prevQueue = city.detail!.production_queue;
    city.detail = {
      ...city.detail!,
      producing: { kind: 'Building', building: 'Granary' },
      production_queue: [{ kind: 'Unit', unit: 'Fighter' }],
    };
    expect(strategyTip(v, {}, false, null, [], null, {}, [airStrike], [])?.id).not.toBe(`tip:airDefense:${rival.id}`);
    // Replacing the saved queue with a queue that removes the Fighter lets the tip fire again.
    const dropFighter: Order[] = [{ type: 'SetProductionQueue', city: city.id, queue: [{ kind: 'Building', building: 'Granary' }] }];
    expect(strategyTip(v, {}, false, null, dropFighter, null, {}, [airStrike], [])?.id).toBe(`tip:airDefense:${rival.id}`);
    const dropViaSet: Order[] = [{ type: 'SetProduction', city: city.id, item: { kind: 'Building', building: 'Granary' } }];
    expect(strategyTip(v, {}, false, null, dropViaSet, null, {}, [airStrike], [])?.id).toBe(`tip:airDefense:${rival.id}`);
    // Staged SetProductionQueue containing Fighter in slot 2 suppresses the tip.
    city.detail = { ...city.detail!, producing: prevProducing, production_queue: prevQueue };
    const stagedQueue: Order[] = [{
      type: 'SetProductionQueue',
      city: city.id,
      queue: [{ kind: 'Building', building: 'Granary' }, { kind: 'Unit', unit: 'Fighter' }],
    }];
    expect(strategyTip(v, {}, false, null, stagedQueue, null, {}, [airStrike], [])?.id).not.toBe(`tip:airDefense:${rival.id}`);
    v.aircraft = [{ id: 99, owner: v.me, kind: 'Fighter', city: city.id, hp: 100 } as never];
    expect(strategyTip(v, {}, false, null, [], null, {}, [airStrike], [])?.id).not.toBe(`tip:airDefense:${rival.id}`);
    // One based too far from the city that was struck doesn't guard it, nor does another city's Air Defence.
    const far = { ...city, id: 9001, name: 'Farhold', pos: { ...city.pos, q: city.pos.q + 6 }, has_air_defence: true, detail: undefined } as unknown as typeof city;
    v.cities = [...v.cities, far];
    v.aircraft = [{ id: 99, owner: v.me, kind: 'Fighter', city: far.id, hp: 100 } as never];
    expect(strategyTip(v, {}, false, null, [], null, {}, [airStrike], [])?.id).toBe(`tip:airDefense:${rival.id}`);
    v.cities = v.cities.filter((c) => c !== far);
    v.aircraft = [];

    // 3. Without a buildable Fighter or Air Defence, points to Air Power research (quiet when already researching it).
    city.detail = { ...city.detail!, options: city.detail!.options.filter((o) => o.item.kind !== 'Unit' || o.item.unit !== 'Fighter') };
    v.research.known = v.research.known.filter((t) => t !== 'AirPower' && t !== 'GuidedMissiles');
    v.research.current = 'Masonry' as never;
    const resTip = strategyTip(v, {}, false, null, [], null, {}, [airStrike], [])!;
    expect(resTip.id).toBe(`tip:airDefense:${rival.id}`);
    expect(resTip.title).toContain('Air Power');
    expect(resTip.why).toContain('within 5 tiles');
    // Refused, it is already in the shown queue (#5077).
    expect(strategyTip(v, {}, false, null, [], null, {}, [airStrike], [], undefined, [{ type: 'SetResearchQueue', techs: ['AirPower'] }])?.id).not.toBe(`tip:airDefense:${rival.id}`);
    v.research.current = 'AirPower' as never;
    expect(strategyTip(v, {}, false, null, [], null, {}, [airStrike], [])?.id).not.toBe(`tip:airDefense:${rival.id}`);
  });

  it('against a rival seen with a Stealth Bomber, counts and suggests only a Stealth Fighter', async () => {
    const v = await game(40);
    const city = mine(v);
    const rival = v.players.find((p) => p.team !== v.team)!;
    v.players = v.players.map((p) => ({ ...p, army: 50 }));
    v.diplomacy.relations = v.diplomacy.relations.map((r) =>
      [r.a, r.b].includes(v.team) && [r.a, r.b].includes(rival.team) ? { ...r, state: 'War' } : r);
    const airStrike = { type: 'Battle', attacker_owner: rival.id, defender: { owner: v.me, kind: 'City', city: city.id }, at: city.pos, air_strike: true } as unknown as Event;
    const tip = (orders: Order[] = []) => strategyTip(v, {}, false, null, orders, null, {}, [airStrike], []);
    const id = `tip:airDefense:${rival.id}`;
    const option = (item: ProductionItem) => ({ item, cost: 280, turns: 5, resource_blocker: null }) as never;
    const jet = option({ kind: 'Unit', unit: 'JetFighter' }), airDefence = option({ kind: 'Building', building: 'AirDefence' }), stealth = option({ kind: 'Unit', unit: 'StealthFighter' });
    const base = city.detail!.options;
    const offer = (...options: never[]) => { city.detail = { ...city.detail!, options: [...options, ...base] }; };

    // The strike alone never names its aircraft, so the ordinary advice stands until its hangar is seen.
    offer(jet, airDefence, stealth);
    expect(tip()!.steps[1].target).toEqual({ kind: 'control', name: 'build', value: 'u:JetFighter' });
    v.air_contacts = [{ owner: rival.id, kind: null, turn: v.turn }, { owner: rival.id, kind: 'StealthBomber', turn: v.turn - 1 }];
    expect(tip()!.id).toBe(id);
    expect(tip()!.steps[1].target).toEqual({ kind: 'control', name: 'build', value: 'u:StealthFighter' });
    expect(tip()!.why).toContain('has Stealth Bombers. Only Stealth Fighters intercept them');

    // A Jet Fighter or an Air Defence doesn't stop it, so neither quiets the tip. A Stealth Fighter does.
    v.aircraft = [{ id: 99, owner: v.me, kind: 'JetFighter', city: city.id, hp: 100 } as never];
    city.has_air_defence = true;
    expect(tip()!.id).toBe(id);
    expect(tip([{ type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'StealthFighter' } }])?.id).not.toBe(id);
    expect(tip([{ type: 'UpgradeAircraft', plane: 99 }])?.id).not.toBe(id);
    v.aircraft = [{ id: 99, owner: v.me, kind: 'StealthFighter', city: city.id, hp: 100 } as never];
    expect(tip()?.id).not.toBe(id);

    // A Jet Fighter that can upgrade now comes before building one, and its card is one more click than the tile's units.
    v.aircraft = [{ id: 99, owner: v.me, kind: 'JetFighter', city: city.id, hp: 100, upgrade_options: [{ via: 'StealthFighter', to: 'StealthFighter', cost: 100 }] } as never];
    v.economy = { ...v.economy, gold: 500 };
    v.stockpiles = [stockRow('Silicon', 10)];
    expect(tip()!.id).toBe(id);
    expect(tip()!.title).toBe('Upgrade your Jet Fighter');
    // Refused, that plane's card has Cancel in the button's place, and nothing guards the sky yet (#5077): another Jet
    // Fighter to upgrade comes next, then a city that can build one, then no advice.
    const held: Order[] = [{ type: 'UpgradeAircraft', plane: 99 }], jets = v.aircraft!, options = city.detail!.options;
    const past = () => strategyTip(v, {}, false, null, [], null, {}, [airStrike], [], undefined, held);
    v.aircraft = [...jets, { ...jets[0]!, id: 97 }];
    expect(past()).toMatchObject({ id, title: 'Upgrade your Jet Fighter' });
    expect(strategyTip(v, {}, false, { kind: 'air', id: 97 }, [], null, {}, [airStrike], [], undefined, held)?.current).toBe(1);
    expect(strategyTip(v, {}, false, { kind: 'air', id: 99 }, [], null, {}, [airStrike], [], undefined, held)?.current).toBe(0);
    v.aircraft = jets;
    expect(past()).toMatchObject({ id, steps: [{}, { target: { name: 'build', value: 'u:StealthFighter' } }] });
    // That city's Stealth Fighter refused as well: the next city that can build one.
    const near: CityView = { ...city, id: 8801, name: 'Nearby', pos: neighbors(city.pos)[0]! };
    // Between them, one that can't pay its materials: the same search leaves it out too (#5098).
    const poor: CityView = { ...city, id: 8800, name: 'Poor', pos: neighbors(city.pos)[1]!, detail: { ...city.detail!, options: city.detail!.options.map((o) => ({ ...o, resource_blocker: 'Needs a working Factory' })) } };
    v.cities.push(poor, near);
    held.push({ type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'StealthFighter' } });
    expect(past()).toMatchObject({ id, steps: [{ target: { kind: 'tile', hex: near.pos } }, { target: { name: 'build', value: 'u:StealthFighter' } }] });
    v.cities.splice(-2); held.pop();
    city.detail = { ...city.detail!, options: base };
    expect(past()?.id).not.toBe(id);
    city.detail = { ...city.detail!, options };
    expect(tip()!.current).toBe(0);
    expect(tip()!.steps[0].target).toEqual({ kind: 'tile', hex: city.pos });
    expect(tip()!.steps[1]).toEqual({ instruction: 'Click Upgrade to Stealth Fighter.', target: { kind: 'control', name: 'upgrade' } });
    expect(strategyTip(v, {}, false, { kind: 'air', id: 99 }, [], null, {}, [airStrike], [])!.current).toBe(1);
    // Another plane first in the hangar: one more click reaches the Jet Fighter, and the tip stays on its first step.
    const [plane] = v.aircraft!;
    const before = Number(/ (\d+) times/.exec(tip()!.steps[0].instruction)?.[1] ?? 1);
    v.aircraft = [{ ...plane, id: 98, kind: 'Bomber', upgrade_options: [] }, plane];
    expect(tip()!.steps[0].instruction).toBe(`Click ${city.name} ${before + 1} times to select your Jet Fighter.`);
    expect(strategyTip(v, {}, false, { kind: 'air', id: 98 }, [], null, {}, [airStrike], [])!).toMatchObject({ current: 0, steps: [{ instruction: `Click ${city.name} to select your Jet Fighter.` }, {}] });
    // Two Jet Fighters: the one already selected is the one to upgrade.
    v.aircraft = [plane, { ...plane, id: 97 }];
    expect(strategyTip(v, {}, false, { kind: 'air', id: 97 }, [], null, {}, [airStrike], [])!.current).toBe(1);
    v.aircraft = [plane];
    // Without the Gold for it, building one is the advice.
    v.economy = { ...v.economy, gold: 50 };
    expect(tip()!.steps[1].target).toEqual({ kind: 'control', name: 'build', value: 'u:StealthFighter' });

    // Nothing that can stop it can be built: no tip, not even for research.
    v.aircraft = [];
    offer(jet, airDefence);
    v.research.known = v.research.known.filter((t) => t !== 'AirPower' && t !== 'GuidedMissiles');
    expect(tip()?.id).not.toBe(id);
  });
});

describe('tip rationing state machine', () => {
  it('classifies active-this-turn, cooling-down, gap-blocked, and ready states explicitly', () => {
    expect(effectiveTipLog({ gold: 25, '#gold': 1 }, 10)).toEqual({});
    expect(effectiveTipLog({ gold: 10, '#gold': 1 }, 10)).toEqual({ gold: 10, '#gold': 1 });

    expect(tipRationState({ gold: 10, '#gold': 1 }, 'gold', 'gold', 10)).toEqual({ status: 'active-this-turn' });
    expect(tipRationState({ gold: 10, '#gold': 1 }, 'gold', 'gold', 15)).toEqual({
      status: 'cooling-down',
      untilTurn: 10 + TIP_COOLDOWN.gold,
    });
    // Repeat count doubles the wait.
    expect(tipRationState({ gold: 10, '#gold': 2 }, 'gold', 'gold', 10 + TIP_COOLDOWN.gold)).toEqual({
      status: 'cooling-down',
      untilTurn: 10 + TIP_COOLDOWN.gold * 2,
    });
    // The inter-tip gap blocks other tips.
    expect(tipRationState({ army: 10, '#army': 1 }, 'gold', 'gold', 10 + TIP_GAP - 1)).toEqual({
      status: 'gap-blocked',
      untilTurn: 10 + TIP_GAP,
    });
    expect(tipRationState({ army: 10, '#army': 1 }, 'gold', 'gold', 10 + TIP_GAP)).toEqual({ status: 'ready' });
  });
});

describe('the Celts hire their soldiers (#5295)', () => {
  const celts = async (turn: number) => {
    const v = await game(turn), city = mine(v), at = neighbors(city.pos)[0];
    v.players.find((p) => p.id === v.me)!.faction = 'Celts';
    for (const c of v.cities) if (c.detail) c.detail.options = c.detail.options.filter((o) => o.item.kind !== 'Unit' || o.item.unit === 'Scout');
    v.hire = { sites: [{ at, soldier_at: neighbors(at)[0] }], soldiers: [{ unit: 'Spearman', gold: 20 }] };
    return { v, city, at, steps: [{ instruction: 'Click the barbarian camp.', target: { kind: 'tile', hex: at } }, { instruction: 'Click Hire on Spearman.', target: { kind: 'control', name: 'hire', value: 'Spearman' } }] };
  };
  const declared = (v: PlayerView): Event[] => {
    const relation = { ...v.diplomacy.relations[0], a: v.team, b: rival(v).team, state: 'War' as const, declarers: [rival(v).team] };
    v.diplomacy.relations = [relation];
    return [{ type: 'WarDeclared', relation }];
  };

  it('a War leads to the camp, never to a Scout or a city that trains no soldiers', async () => {
    for (const turn of [EARLY_WAR_TURNS - 10, EARLY_WAR_TURNS + 10]) {
      const { v, city, at, steps } = await celts(turn);
      const events = declared(v), tip = (orders: Order[] = [], selection: AdvisorContext['selection'] = null) => strategyTip(v, {}, false, selection, orders, null, {}, events, [])!;
      expect(tip()).toMatchObject({ steps, current: 0 });
      expect(tip([], { kind: 'camp', id: tileIndex(at, v.width, v.height) }).current).toBe(1);
      // With the camp's hire ordered, Walls are next, and no step ever asks for a Scout.
      const after = tip([{ type: 'HireUnit', camp: at, kind: 'Spearman' }]);
      expect(JSON.stringify(after.steps)).not.toMatch(/Scout|Build a military unit|"hire"/);
      v.hire!.sites = [{ at: city.pos, soldier_at: city.pos, capital: true }];
      expect(tip().steps[0].target).toEqual({ kind: 'tile', hex: city.pos });
    }
  });

  it('spare Gold hires a soldier, until one is hired this turn', async () => {
    const { v, at, steps } = await celts(20);
    v.economy.gold = 400;
    const gold = (orders: Order[]) => strategyTip(v, {}, false, null, orders, null, {}, [], [], undefined, orders, new Set(['gold']));
    expect(gold([])).toMatchObject({ title: 'Spend your Gold', steps });
    expect(gold([])!.why).toContain('Hire a Spearman instead of saving it.');
    expect(gold([{ type: 'HireUnit', camp: at, kind: 'Spearman' }])).toBeNull();
  });
});
