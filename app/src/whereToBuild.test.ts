import { describe, expect, it } from 'vitest';
import { itemName } from './data';
import type { CityView, Order, PlayerView, ProductionItem, ProductionOption, TechUnlock, UnavailableOption } from './types';
import { blockerChip, shortReason, COSTLY_LISTED_COST, fastestSite, plainReason, showsWhereToBuild, siteOffers, sortSites, whereOrders, whereSummary, whereToBuild, type BuildSite } from './whereToBuild';

const GL: ProductionItem = { kind: 'Building', building: 'GreatLibrary' };
const MARKET: ProductionItem = { kind: 'Building', building: 'Market' };
const FACTORY: ProductionItem = { kind: 'Building', building: 'Factory' };
const SPEARMAN: ProductionItem = { kind: 'Unit', unit: 'Spearman' };

const option = (item: ProductionItem, cost: number, stored: number, turns: number): ProductionOption =>
  ({ item, cost, production_stored: stored, production_banked: stored, buy_cost: null, yields: {} as never, turns }) as ProductionOption;

interface CityOpts { id: number; name: string; options?: ProductionOption[]; unavailable?: UnavailableOption[]; producing?: ProductionItem | null; queue?: ProductionItem[]; turnsToComplete?: number | null }
const city = (o: CityOpts): CityView => ({
  id: o.id, owner: 0, name: o.name, pos: { q: o.id, r: 0 }, population: 4, hp: 200, max_hp: 200, strength: 20, is_capital: o.id === 1, walls: false, visible: true,
  detail: {
    options: o.options ?? [], unavailable: o.unavailable ?? [], producing: o.producing ?? null, production_queue: o.queue ?? [],
    turns_to_complete: o.turnsToComplete ?? null,
  },
}) as unknown as CityView;

const unlock = (item: ProductionItem, tech: string, cost: number, cities: Record<number, { blocker?: string; turns?: number }>): TechUnlock =>
  ({ tech, item, name: 'x', cost, cost_breakdown: { total: cost, parts: [['Listed cost', cost]] }, cities: Object.entries(cities).map(([id, c]) => ({ city: Number(id), blocker: c.blocker ?? null, build_turns: c.turns ?? null })) }) as unknown as TechUnlock;

function view(cities: CityView[], unlocks: TechUnlock[], known: string[] = ['Philosophy', 'Electricity', 'Currency']): PlayerView {
  return { me: 0, cities, players: [{ id: 0, faction: 'Switzerland' }], research: { known, unlocks } } as unknown as PlayerView;
}

describe('where to build', () => {
  const bern = () => city({ id: 1, name: 'Bern', options: [option(GL, 600, 0, 37)] });
  const zurich = () => city({ id: 2, name: 'Zurich', options: [option(GL, 600, 120, 22)] });
  const basel = () => city({ id: 3, name: 'Basel' });
  const gl = unlock(GL, 'Philosophy', 600, { 1: {}, 2: {}, 3: { blocker: 'Build in a city with Library' } });

  it("takes each city's turns from the core's option, so banked progress counts, and names the fastest", () => {
    const w = whereToBuild(view([bern(), zurich(), basel()], [gl]), GL, []);
    expect(w.sites.map((s) => [s.name, s.state, s.turns])).toEqual([['Zurich', 'ready', 22], ['Bern', 'ready', 37], ['Basel', 'blocked', null]]);
    expect(w.fastest?.name).toBe('Zurich');
    expect(w.sites[0].stored).toBe(120);
    expect(whereSummary(w).text).toBe('Best city for this: Zurich, done in 22 turns.');
    expect(whereSummary(w, 1).text).toBe('Best city for this: Zurich, done in 22 turns. Here: 37 turns.');
    expect(whereSummary(w, 2).text).toBe('Best city for this: here, done in 22 turns.');
    expect(whereSummary(w, 3).text).toBe('Best city for this: Zurich, done in 22 turns. Not here yet: needs a Library first.');
  });

  it('calls a tie "fastest here" in the panel of a city that matches the best', () => {
    const tied = city({ id: 1, name: 'Bern', options: [option(GL, 600, 0, 22)] });
    const w = whereToBuild(view([tied, zurich()], [gl]), GL, []);
    expect(whereSummary(w, 1).text).toBe('Best city for this: here, done in 22 turns.');
    expect(whereSummary(w).text).toBe('Best city for this: Zurich, done in 22 turns.');
  });

  it('says plainly why a city cannot build it', () => {
    const w = whereToBuild(view([bern(), basel()], [gl]), GL, []);
    expect(w.sites.find((s) => s.name === 'Basel')).toMatchObject({ state: 'blocked', reason: 'Needs a Library first', turns: null });
  });

  it('breaks a tie on turns by the progress already made, then by name', () => {
    const a = city({ id: 1, name: 'Ur', options: [option(GL, 600, 0, 10)] });
    const b = city({ id: 2, name: 'Kish', options: [option(GL, 600, 50, 10)] });
    const c = city({ id: 3, name: 'Eridu', options: [option(GL, 600, 50, 10)] });
    expect(whereToBuild(view([a, b, c], [gl]), GL, []).sites.map((s) => s.name)).toEqual(['Eridu', 'Kish', 'Ur']);
  });

  it('tells a build\'s own progress from Production no build owns', () => {
    const over = option(GL, 600, 50, 10), own = { ...option(GL, 600, 50, 10), production_banked: 40 };
    const banked = (o: typeof over) => whereToBuild(view([city({ id: 1, name: 'Ur', options: [o] })], [gl]), GL, []).sites[0].banked;
    expect(banked({ ...over, production_banked: 0 })).toBe(0);
    expect(banked(own)).toBe(40);
  });

  it('never picks a city with no output as the fastest, and says so when none can build it', () => {
    const stuck = city({ id: 1, name: 'Ur', options: [option(GL, 600, 0, -1)] });
    const w = whereToBuild(view([stuck, basel()], [gl]), GL, []);
    expect(w.sites[0].turns).toBeNull();
    expect(w.fastest).toBeNull();
    expect(whereSummary(w).text).toBe('No city can build it now');
    // A reason is the answer only when every city shares it.
    const same = whereToBuild(view([basel(), city({ id: 4, name: 'Chur' })], [unlock(GL, 'Philosophy', 600, { 3: { blocker: 'Build in a city with Library' }, 4: { blocker: 'Build in a city with Library' } })]), GL, []);
    expect(whereSummary(same).text).toBe('No city can build it now: they need a Library first');
    const stands = { blocker: 'The Library already stands in this city' };
    const all = whereToBuild(view([basel(), city({ id: 4, name: 'Chur' })], [unlock(GL, 'Philosophy', 600, { 3: stands, 4: stands })]), GL, []);
    expect(whereSummary(all).text).toBe('Every city already has it');
    // A city that has it is no reason; the line speaks for the others.
    const some = (...blockers: string[]) => whereSummary(whereToBuild(view([basel(), city({ id: 4, name: 'Chur' }), city({ id: 5, name: 'Sion' })], [unlock(GL, 'Philosophy', 600, { 3: stands, 4: { blocker: blockers[0] }, 5: { blocker: blockers[1] } })]), GL, [])).text;
    expect(some('Build in a city with Library', 'Build in a city with Library')).toBe("The cities without it can't build it now: they need a Library first");
    // The same words wherever the list was opened.
    const from = (here: number) => whereSummary(whereToBuild(view([basel(), city({ id: 4, name: 'Chur' }), city({ id: 5, name: 'Sion' })], [unlock(GL, 'Philosophy', 600, { 3: stands, 4: { blocker: 'Build in a city with Library' }, 5: { blocker: 'Build in a city with Library' } })]), GL, []), here).text;
    expect(from(4)).toBe("The cities without it can't build it now: they need a Library first");
    expect(from(3)).toBe("The cities without it can't build it now: they need a Library first");
    // The subject fits the reason.
    const pop = 'Requires population 5 (currently 3)';
    expect(some(pop, pop)).toBe("The cities without it can't build it now: they need population 5 (each has 3)");
    const banks = 'Requires 2 owned Bank buildings (currently 1)';
    expect(some(banks, banks)).toBe("The cities without it can't build it now: you need 2 Banks (you have 1)");
    // One city without it: the line is about that city.
    const one = (blocker: string, here?: number) => whereSummary(whereToBuild(view([basel(), city({ id: 4, name: 'Chur' })], [unlock(GL, 'Philosophy', 600, { 3: stands, 4: { blocker } })]), GL, []), here).text;
    expect(one('Build in a city with Library')).toBe("Chur can't build it now: it needs a Library first");
    expect(one('Build in a city with Library', 4)).toBe("This city can't build it now: it needs a Library first");
    expect(one(pop, 3)).toBe("Chur can't build it now: it needs population 5 (has 3)");
    expect(one(banks)).toBe("Chur can't build it now: you need 2 Banks (you have 1)");
    expect(one('Resisting occupation')).toBe("Chur can't build it now: resisting occupation");
    expect(some('Build in a city with Library', 'Requires population 5 (currently 3)')).toBe("The cities without it can't build it now");
  });

  it('names the Royal Tomb when its work stops every city, and pauses nothing', () => {
    const working = (cities: CityView[]): PlayerView => ({ ...view(cities, [gl]), actions: { tomb: { working: true } } }) as unknown as PlayerView;
    const busy = city({ id: 1, name: 'Memphis', options: [option(GL, 600, 0, -1)], producing: MARKET });
    const w = whereToBuild(working([busy, basel()]), GL, []);
    expect(w.sites.find((s) => s.name === 'Memphis')).toMatchObject({ state: 'ready', turns: null, waits: true, replaces: null });
    expect(w.sites.find((s) => s.name === 'Basel')!.waits).toBeUndefined();
    expect(whereSummary(w).text).toBe('Your cities build nothing while you work on the Royal Tomb');
    const started = whereToBuild(working([city({ id: 1, name: 'Memphis', options: [option(GL, 600, 300, -1)], producing: GL }), basel()]), GL, []);
    expect(whereSummary(started).text).toBe('Queued in Memphis; waits for the Royal Tomb');
    expect(whereSummary(started, 1).text).toBe('Queued here; waits for the Royal Tomb');
    expect(started.sites.find((s) => s.name === 'Basel')!.reason).toBe('Already queued in Memphis; one per empire');
  });

  it('leaves a city short of the resource out of the fastest pick, and offers it Queue only behind another build', () => {
    const short = (o: ProductionOption): ProductionOption => ({ ...o, supply_need: 'Oil', resource_blocker: 'Needs 1 Oil: you have none yet.' });
    const idle = city({ id: 1, name: 'Bern', options: [short(option(FACTORY, 400, 0, 5))] });
    const busy = city({ id: 2, name: 'Zurich', options: [short(option(FACTORY, 400, 50, 8))], producing: MARKET });
    const waiting = city({ id: 3, name: 'Basel', options: [short(option(FACTORY, 400, 0, 9))], producing: MARKET, queue: [FACTORY] });
    const factory = unlock(FACTORY, 'Electricity', 400, { 1: {}, 2: {}, 3: {} });
    const w = whereToBuild(view([idle, busy, waiting], [factory]), FACTORY, []);
    const site = (name: string) => w.sites.find((s) => s.name === name)!;
    expect(w.fastest).toBeNull();
    expect(whereSummary(w).text).toBe('No city can build it now: you need Oil');
    expect(site('Bern')).toMatchObject({ state: 'blocked', reason: 'Needs Oil', turns: null });
    expect(site('Zurich')).toMatchObject({ state: 'blocked', reason: 'Needs Oil', turns: null, replaces: null });
    expect(site('Basel')).toMatchObject({ state: 'queued', position: 2, reason: 'Needs Oil', turns: null });
    expect(['Bern', 'Zurich', 'Basel'].map((n) => siteOffers(w, site(n)))).toEqual([{ build: false, queue: false }, { build: false, queue: true }, { build: false, queue: false }]);
    // The city already making it holds the supply: it is the answer, and the others say what they lack.
    const making = city({ id: 4, name: 'Chur', options: [option(FACTORY, 400, 200, 4)], producing: FACTORY, turnsToComplete: 4 });
    const m = whereToBuild(view([idle, making], [factory]), FACTORY, []);
    expect(m.fastest?.name).toBe('Chur');
    expect(whereSummary(m, 1).text).toBe('Best city for this: Chur, done in 4 turns. Not here yet: needs Oil.');
    expect(whereSummary(m, 1, false).text).toBe('Best city for this: Chur, done in 4 turns.');
    // An idle Forge stops a Factory too, for want of Iron, though the Factory itself uses Oil here.
    const idleForge = city({ id: 5, name: 'Sion', options: [{ ...option(FACTORY, 400, 0, 5), supply_need: 'Oil', resource_blocker: "This city's Forge is idle (no Iron). A Factory needs a working Forge" }] });
    expect(whereToBuild(view([idleForge, making], [factory]), FACTORY, []).sites.find((s) => s.name === 'Sion')).toMatchObject({ state: 'blocked', reason: 'Its Forge is idle (no Iron)', turns: null });
    // A reason every city shares speaks for them all.
    const other = { ...idleForge, id: 6, name: 'Thun' };
    expect(whereSummary(whereToBuild(view([idleForge, other], [factory]), FACTORY, [])).text).toBe('No city can build it now: every Forge is idle (no Iron)');
    const built = unlock(FACTORY, 'Electricity', 400, { 7: { blocker: 'The Factory already stands in this city' } });
    expect(whereSummary(whereToBuild(view([idleForge, other, city({ id: 7, name: 'Visp' })], [built]), FACTORY, [])).text).toBe("The cities without it can't build it now: their Forge is idle (no Iron)");
    // The tomb's work ends by itself; the shortage doesn't, so the row keeps naming the resource.
    const tomb = whereToBuild({ ...view([idle, waiting], [factory]), actions: { tomb: { working: true } } } as unknown as PlayerView, FACTORY, []);
    expect(tomb.sites.map((s) => [s.reason, !!s.waits])).toEqual([['Needs Oil', false], ['Needs Oil', false]]);
  });

  it('says where the one allowed Great Work is already being built, and the summary follows it', () => {
    const building = city({ id: 1, name: 'Bern', options: [option(GL, 600, 300, 8)], producing: GL, turnsToComplete: 8 });
    const other = city({ id: 2, name: 'Zurich', unavailable: [] });
    const w = whereToBuild(view([building, other], [gl]), GL, []);
    expect(w.sites.find((s) => s.name === 'Bern')).toMatchObject({ state: 'building', turns: 8 });
    expect(w.sites.find((s) => s.name === 'Zurich')).toMatchObject({ state: 'elsewhere', reason: 'Already building in Bern; one per empire' });
    expect(whereSummary(w).text).toBe('Building in Bern; 8 turns left');
    expect(whereSummary(w, 1).text).toBe('Building here; 8 turns left');
  });

  it('counts a choice made this turn (a pending order) as taken, before the core knows', () => {
    const orders: Order[] = [{ type: 'SetProduction', city: 2, item: GL }];
    const w = whereToBuild(view([bern(), zurich()], [gl]), GL, orders);
    expect(w.sites.find((s) => s.name === 'Zurich')).toMatchObject({ state: 'building', pending: true });
    expect(w.sites.find((s) => s.name === 'Bern')).toMatchObject({ state: 'elsewhere', reason: 'Already building in Zurich; one per empire' });
  });

  it('says what choosing it in a busy city would replace', () => {
    const busy = city({ id: 1, name: 'Bern', options: [option(GL, 600, 0, 37)], producing: MARKET });
    expect(whereToBuild(view([busy, zurich()], [gl]), GL, []).sites.find((s) => s.name === 'Bern')?.replaces).toBe(itemName(MARKET, 'Switzerland'));
    const idle = whereToBuild(view([bern(), zurich()], [gl]), GL, []).sites.find((s) => s.name === 'Bern')!;
    expect(idle).toMatchObject({ replaces: null, idle: true });
  });

  it('previews an item that is not researched yet from the research forecast, with no actions', () => {
    const later = unlock(GL, 'Philosophy', 600, { 1: { turns: 30 }, 2: { turns: 20 }, 3: { blocker: 'Build in a city with Library' } });
    const w = whereToBuild(view([city({ id: 1, name: 'Bern' }), city({ id: 2, name: 'Zurich' }), city({ id: 3, name: 'Basel' })], [later], []), GL, []);
    expect(w.researched).toBe(false);
    expect(w.sites.map((s) => [s.name, s.state, s.turns])).toEqual([['Zurich', 'later', 20], ['Bern', 'later', 30], ['Basel', 'blocked', null]]);
    expect(whereSummary(w).text).toBe('Best city for this once researched: Zurich, done in 20 turns.');
  });

  it('is worth showing for Great Works and costly buildings with two or more cities, and for nothing else', () => {
    const cheap = unlock(MARKET, 'Currency', 120, { 1: {}, 2: {} });
    const big = unlock(FACTORY, 'Industrialization', COSTLY_LISTED_COST, { 1: {}, 2: {} });
    const two = [city({ id: 1, name: 'A', options: [option(GL, 600, 0, 9), option(MARKET, 120, 0, 3), option(FACTORY, COSTLY_LISTED_COST, 0, 9), option(SPEARMAN, 60, 0, 2)] }),
      city({ id: 2, name: 'B', options: [option(GL, 600, 0, 9), option(MARKET, 120, 0, 3), option(FACTORY, COSTLY_LISTED_COST, 0, 9), option(SPEARMAN, 60, 0, 2)] })];
    const v = view(two, [gl, cheap, big]);
    expect(showsWhereToBuild(whereToBuild(v, GL, []))).toBe(true);
    expect(showsWhereToBuild(whereToBuild(v, FACTORY, []))).toBe(true);
    expect(showsWhereToBuild(whereToBuild(v, MARKET, []))).toBe(false);
    expect(showsWhereToBuild(whereToBuild(v, SPEARMAN, []))).toBe(false);
    expect(showsWhereToBuild(whereToBuild(view([two[0]], [gl]), GL, []))).toBe(false);
  });

  it('ignores cities that are not yours and cities you cannot see into', () => {
    const foreign = { ...bern(), id: 9, owner: 1 } as CityView;
    const unseen = { ...zurich(), id: 8, detail: null } as CityView;
    expect(whereToBuild(view([bern(), foreign, unseen], [gl]), GL, []).sites.map((s) => s.name)).toEqual(['Bern']);
  });
});

describe('plain reasons', () => {
  it.each([
    ['Build in a city with Library', 'Needs a Library first'],
    ['Requires Market', 'Needs a Market first'],
    ['Requires University', 'Needs a University first'],
    ['Requires population 5 (currently 3)', 'Needs population 5 (has 3)'],
    ['Requires 2 owned Bank buildings (currently 1)', 'Needs 2 Banks (you have 1)'],
    ['The Stock Exchange already stands in this city', 'Already built'],
    ['Resisting occupation', 'Resisting occupation'],
    ['This empire has already completed its world wonder', 'Your empire has already finished its world wonder'],
  ])('%s', (core, plain) => expect(plainReason(core)).toBe(plain));
});

describe('ordering', () => {
  const site = (name: string, turns: number | null, stored = 0): BuildSite => ({ cityId: 1, name, state: 'ready', turns, stored, banked: 0, cost: 100, reason: null, replaces: null, idle: false, pending: false, position: null });
  it('puts the fastest first, cities with no answer last', () => {
    const sites = [site('C', null), site('B', 12), site('A', 5), site('D', 12, 30)];
    expect(sortSites(sites).map((s) => s.name)).toEqual(['A', 'D', 'B', 'C']);
    expect(fastestSite(sites)?.name).toBe('A');
    expect(fastestSite([site('X', null)])).toBeNull();
  });
});

describe('Build here and Queue here', () => {
  it('queues at the back, or builds now and keeps the rest of the queue after it', () => {
    const c = city({ id: 2, name: 'Bern', producing: SPEARMAN, queue: [FACTORY] });
    const view = { me: 0, cities: [c] } as unknown as PlayerView;
    const queueOf = (orders: Order[]) => (orders.find((o) => o.type === 'SetProductionQueue') as { queue: ProductionItem[] }).queue;
    expect(queueOf(whereOrders([], view, 2, MARKET, 'queue'))).toEqual([SPEARMAN, FACTORY, MARKET]);
    expect(queueOf(whereOrders([], view, 2, MARKET, 'build'))).toEqual([MARKET, FACTORY]);
    // A city the viewer cannot see into gives no order.
    expect(whereOrders([], view, 9, MARKET, 'queue')).toEqual([]);
  });
});

it.each([
  ['Needs 1 spare Niter and 1 spare Coal', 'Niter and Coal', 'Niter'],
  ['Needs 1 spare Coal', 'Coal', 'Coal'],
  ['Needs 1 spare Niter', 'Niter', 'Niter'],
  ['Needs 1 spare Silicon', 'Silicon', 'Silicon'],
  ['Needs 1 spare Oil for Machines', 'Oil', 'Oil'],
  ['Needs 2 spare Oil, 1 for Machines and 1 for the Chip Fab', 'Oil', 'Oil'],
  ['Needs spare Machines from a working Factory with Steel', 'Machines', 'Machines'],
])('names the processor input for %s', (reason, label, chip) => {
  expect(shortReason(reason, null)).toBe(`Needs ${label}`);
  expect(blockerChip(reason, null)).toBe(chip);
});
