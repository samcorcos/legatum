import { describe, expect, it } from 'vitest';
import { FACTIONS, sameItem, siegeBonusOf } from '../../data';
import { nileYields } from '../../resources';
import type { CityView, Order, PlayerView, ProductionItem, ProductionOption, UnavailableOption } from '../../types';
import { buildCards, cityNow, detailFacts, nowNext, queueAfterStop, rateParts, shortBuyWhy, shortWhy, splitWallsName, waitReason } from './cityCards';

const yields = { total: { food: 6, production: 4, gold: 3, science: 2 }, sources: [], focus: 'Balanced', focus_reason: '' };
const opt = (item: ProductionOption['item'], cost: number, turns: number, extra: Partial<ProductionOption> = {}): ProductionOption =>
  ({ item, cost, turns, production_stored: 0, production_banked: 0, buy_cost: cost * 2, yields, ...extra }) as ProductionOption;
const notYet = (item: UnavailableOption['item'], reason: string, cost = 80): UnavailableOption => ({ item, reason, cost, production_banked: 0 }) as UnavailableOption;

function cityWith(detail: Record<string, unknown>, extra: Partial<CityView> = {}): CityView {
  return {
    id: 10, name: 'Bern', owner: 1, pos: { q: 0, r: 0 }, population: 3, visible: true,
    detail: {
      producing: null, production_queue: [], production_stored: 0, production_cost: null, turns_to_complete: null,
      food_stored: 4, growth_threshold: 20, yields, options: [], unavailable: [], buildings: [], ...detail,
    },
    ...extra,
  } as unknown as CityView;
}
const viewWith = (city: CityView): PlayerView => ({
  me: 1, team: 1, turn: 12, width: 20, height: 20, finished: false,
  players: [{ id: 1, faction: 'Switzerland', team: 1, era: 1 }],
  cities: [city], units: [], tiles: [], research: { known: [] },
}) as unknown as PlayerView;

const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
const settler = { kind: 'Unit', unit: 'Settler' } as const;
const granary = { kind: 'Building', building: 'Granary' } as const;
const swordsman = { kind: 'Unit', unit: 'Knight' } as const;
const gold = { kind: 'Project', project: 'Gold' } as const;
const farm = (q: number) => ({ kind: 'Improvement', improvement: 'Farm', tile: { q, r: 0 } }) as const;

describe('city tray cards', () => {
  const options = [
    opt(spearman, 40, 10),
    opt(swordsman, 70, 18, { resource_blocker: 'Needs 1 Iron to start', supply_need: 'Iron' }),
    opt(granary, 60, 15),
    opt(farm(2), 30, 8, { improvement: { gain: {}, resource: null, repair: false } as never }),
    opt(farm(1), 30, 8, { improvement: { gain: {}, resource: null, repair: false } as never }),
    opt(gold, 0, 0),
  ];
  const unavailable = [notYet(settler, 'Settler needs population 4 (currently 3)'), notYet({ kind: 'Building', building: 'Library' }, 'Already built')];

  it('leads with the advisor pick, then what can start (buildings, improvements, wonders, then units), then what waits for supply, then what is not yet; built items are left out', () => {
    const city = cityWith({ options, unavailable });
    const cards = buildCards({ view: viewWith(city), city, orders: [] }, 'b:Granary');
    expect(cards.map((c) => c.key)).toEqual(['b:Granary', 'i:Farm:1,0', 'u:Spearman', 'p:Gold', 'u:Knight', 'u:Settler']);
    expect(cards[0]).toMatchObject({ pick: true, state: 'ready', cost: 60, turns: 15, costUnit: 'Production' });
    expect(cards.find((c) => c.key === 'u:Knight')).toMatchObject({ state: 'blocked', why: 'Needs Iron' });
    expect(cards.find((c) => c.key === 'u:Settler')).toMatchObject({ state: 'notyet', why: 'Needs 4 population', cost: 80 });
    expect(cards.find((c) => c.key === 'p:Gold')).toMatchObject({ cost: null, turns: null });
  });

  it('shows one card per terrain improvement, on the nearest free tile, with every free tile behind Queue all', () => {
    const city = cityWith({ options, unavailable });
    const farmCard = buildCards({ view: viewWith(city), city, orders: [] }, null).find((c) => c.item.kind === 'Improvement')!;
    expect(farmCard.key).toBe('i:Farm:1,0');
    expect(farmCard.all.map((i) => (i as { tile: { q: number } }).tile.q)).toEqual([1, 2]);
    expect(farmCard).toMatchObject({ where: 'E of Bern', tiles: 2 });
    // A tile already queued is no longer free: the card moves on to the next, and one tile needs no Queue all.
    const queued: Order[] = [{ type: 'SetProductionQueue', city: 10, queue: [farm(1)] }];
    const next = buildCards({ view: viewWith(city), city, orders: queued }, null).filter((c) => c.item.kind === 'Improvement');
    expect(next.map((c) => c.key)).toEqual(['i:Farm:2,0']);
    expect(next[0]!.all).toEqual([]);
  });

  it('marks what is being made as active and a building already queued as a duplicate', () => {
    const city = cityWith({ options, unavailable, producing: granary, production_cost: 60, production_stored: 12, turns_to_complete: 12 });
    const cards = buildCards({ view: viewWith(city), city, orders: [] }, 'u:Spearman');
    // A city already building is not led by a suggestion: the pick only marks an idle city's card (advisorBuildPick).
    expect(cards[0]).toMatchObject({ key: 'u:Spearman', pick: true });
    expect(cards.find((c) => c.key === 'b:Granary')).toMatchObject({ state: 'active', duplicate: true });
  });
});

describe('unit lines, queueing behind a prerequisite, rates and Walls names', () => {
  it('shows one card per unit line: the lead, a newer unit short of supply right after it, older ones folded under it', () => {
    const city = cityWith({ options: [
      opt({ kind: 'Unit', unit: 'Archer' }, 50, 5), opt({ kind: 'Unit', unit: 'Crossbowman' }, 80, 8),
      opt({ kind: 'Unit', unit: 'Musketman' }, 120, 12, { resource_blocker: 'Needs 1 Niter to start', supply_need: 'Niter' }),
      opt(granary, 60, 15),
    ] });
    const cards = buildCards({ view: viewWith(city), city, orders: [] }, null);
    const lead = cards.find((c) => c.key === 'u:Crossbowman')!;
    expect(cards.find((c) => c.key === 'u:Archer')).toMatchObject({ olderOf: 'u:Crossbowman' });
    expect(lead.olderOf).toBeNull();
    // Buildings come before units; the older Archer is only on the city page.
    expect(cards.filter((c) => !c.olderOf).map((c) => c.key).slice(0, 2)).toEqual(['b:Granary', 'u:Crossbowman']);
  });

  it('a build that cannot start gives its reason and no turns; an idle Forge is named, not the build’s own resource (#2650)', () => {
    const factory = { kind: 'Building', building: 'Factory' } as const;
    const show = (resource_blocker: string, queue: ProductionOption['item'][] = []) => {
      const city = cityWith({ options: [opt(spearman, 40, 10), opt(factory, 400, 36, { resource_blocker, supply_need: 'Oil' })], producing: queue.length ? spearman : null, production_queue: queue, production_cost: 40, turns_to_complete: 8 });
      return { card: buildCards({ view: viewWith(city), city, orders: [] }, null).find((c) => c.key === 'b:Factory')!, now: cityNow({ view: viewWith(city), city, orders: [] }), city };
    };
    const short = show('Needs 1 Oil: you have none yet.');
    expect(short.card).toMatchObject({ state: 'blocked', why: 'Needs Oil', turns: null });
    expect(detailFacts(short.card, viewWith(short.city), short.city).tiles.map((t) => t.key)).not.toContain('turns');
    const idle = show("This city's Forge is idle (no Iron). A Factory needs a working Forge", [factory]);
    expect(idle.card.why).toBe('Its Forge is idle (no Iron)');
    expect(idle.now.rows[0]!.note).toBe('Its Forge is idle (no Iron)');
    expect(waitReason(idle.city, factory)).toBe('its Forge is idle (no Iron)');
  });

  it('Walls work under attack gives no turns, on its card or in the queue, and nothing after it counts from it (#2650)', () => {
    const work = (['Walls', 'UpgradeWalls', 'WallsOfConstantinople'] as const).map((building) => ({ kind: 'Building', building }) as const);
    for (const walls of work) {
      const show = (walls_blocked: boolean, producing: ProductionItem, production_queue: ProductionItem[]) => {
        const city = cityWith({ walls_blocked, producing, production_queue, production_cost: 40, turns_to_complete: 8, options: [opt(spearman, 40, 10), opt(walls, 80, 13), opt(granary, 60, 15)] });
        return { city, card: buildCards({ view: viewWith(city), city, orders: [] }, null).find((c) => sameItem(c.item, walls))!, now: cityNow({ view: viewWith(city), city, orders: [] }) };
      };
      const queued = show(true, spearman, [walls, granary]);
      expect(queued.card, walls.building).toMatchObject({ why: 'Under attack', turns: null });
      expect(queued.now.rows.map((r) => r.note), walls.building).toEqual(['Under attack', '15 turns once started']);
      expect(waitReason(queued.city, walls)).toBe('under attack');
      const first = show(true, walls, [granary]).now;
      expect([first.status, first.rows[0]!.note], walls.building).toEqual(['Under attack', '15 turns once started']);
      expect([queued.card.underAttack, queued.now.underAttack, show(true, walls, []).now.underAttack, show(false, walls, []).now.underAttack], walls.building).toEqual([true, false, true, false]);
      // The one being built gives no turns either, on its card or its detail.
      const city = show(true, walls, []).city, active = show(true, walls, []).card;
      expect(active, walls.building).toMatchObject({ state: 'active', underAttack: true, turns: null });
      expect(detailFacts(active, viewWith(city), city).tiles.map((t) => t.key)).not.toContain('turns');
      // An old save's queue can name a building the game no longer has.
      expect(show(true, spearman, [{ kind: 'Building', building: 'College' } as unknown as ProductionItem]).now.rows).toHaveLength(1);
      // Clear of the attack, the turns are back.
      expect(show(false, spearman, [walls, granary]).now.rows.map((r) => r.note), walls.building).toEqual(['Done in 21 turns', 'Done in 36 turns']);
    }
  });

  it('several Walls upgrades in one queue each say what they bring the Walls to (#2650)', () => {
    const up = { kind: 'Building', building: 'UpgradeWalls' } as const;
    const notes = (queue: ProductionItem[]) => {
      const city = cityWith({ producing: spearman, production_queue: queue, production_cost: 40, turns_to_complete: 8, options: [opt(spearman, 40, 10), opt(up, 80, 13)] });
      return cityNow({ view: viewWith(city), city: { ...city, walls_level: 1, walls_upgrades: 1 }, orders: [] }).rows.map((r) => r.note.split(' · ')[0]);
    };
    expect(notes([up, up])).toEqual(['To +20% health', 'To +30% health']);
    expect(notes([up])).toEqual(['Done in 21 turns']);
    // The upgrade being built says its level too, and only when another waits behind it.
    const head = (queue: ProductionItem[]) => {
      const city = cityWith({ producing: up, production_queue: queue, production_cost: 80, turns_to_complete: 13, options: [opt(up, 80, 13)] });
      return cityNow({ view: viewWith(city), city: { ...city, walls_level: 1, walls_upgrades: 1 }, orders: [] });
    };
    expect([head([up]).level, head([up]).rows.map((r) => r.note.split(' · ')[0])]).toEqual(['To +20% health', ['To +30% health']]);
    expect(head([]).level).toBe('');
    // Under attack is said once: on the upgrade being built, else on the first one queued.
    const attacked = (producing: ProductionItem) => {
      const city = cityWith({ walls_blocked: true, producing, production_queue: [up, up], production_cost: 40, turns_to_complete: 8, options: [opt(spearman, 40, 10), opt(up, 80, 13)] });
      return cityNow({ view: viewWith(city), city: { ...city, walls_level: 1, walls_upgrades: 1 }, orders: [] });
    };
    expect(attacked(spearman).rows.map((r) => r.note)).toEqual(['To +20% health · Under attack', 'To +30% health']);
    expect([attacked(up).status, ...attacked(up).rows.map((r) => r.note)]).toEqual(['Under attack', 'To +30% health', 'To +40% health']);
  });

  it('a build that would never finish is marked, except while the Royal Tomb stops the city (#2650)', () => {
    const city = cityWith({ options: [opt(granary, 60, -1), opt(spearman, 40, 10), opt(gold, 0, 0)] });
    const marks = (tomb: boolean) => buildCards({ view: viewWith(city), city, orders: tomb ? [{ type: 'Action', action: { action: 'Tomb', build: true } }] : [] }, null).map((c) => [c.key, c.turns, c.noOutput]);
    expect(marks(false)).toEqual(expect.arrayContaining([['b:Granary', null, true], ['u:Spearman', 10, false], ['p:Gold', null, false]]));
    expect(marks(true)).toContainEqual(['b:Granary', null, false]);
  });

  it('queues an upgrade after its building: with the building when that can be built, alone once it is queued', () => {
    const mill = { kind: 'Building', building: 'Mill' } as const;
    const city = cityWith({ options: [opt(granary, 60, 15)], unavailable: [{ ...notYet(mill, 'Requires Granary'), prerequisite_building: 'Granary' }] });
    const free = buildCards({ view: viewWith(city), city, orders: [] }, null).find((c) => c.key === 'b:Mill')!;
    expect(free).toMatchObject({ state: 'notyet', queueable: true, why: 'Needs Granary', chain: [granary, mill], after: 'Granary' });
    const queued = buildCards({ view: viewWith(city), city, orders: [{ type: 'SetProductionQueue', city: 10, queue: [granary] }] }, null).find((c) => c.key === 'b:Mill')!;
    expect(queued).toMatchObject({ state: 'notyet', queueable: true, why: 'After Granary', chain: [mill] });
    // An upgrade of a building that is neither here nor buildable cannot be queued.
    const lone = cityWith({ options: [], unavailable: [{ ...notYet(mill, 'Requires Granary'), prerequisite_building: 'Granary' }] });
    expect(buildCards({ view: viewWith(lone), city: lone, orders: [] }, null).find((c) => c.key === 'b:Mill')).toMatchObject({ queueable: false, chain: [] });
  });

  it('offers unbuilt Walls with every upgrade left, worded for what it queues', () => {
    const walls = { kind: 'Building', building: 'Walls' } as const, up = { kind: 'Building', building: 'UpgradeWalls' } as const;
    const city = cityWith({ options: [opt(walls, 80, 8)], unavailable: [{ ...notYet(up, 'Requires Walls'), prerequisite_building: 'Walls' }] });
    const card = buildCards({ view: viewWith(city), city, orders: [] }, null).find((c) => c.key === 'b:Walls')!;
    expect(card.all).toEqual([walls, up, up, up, up, up]);
    expect(card.allLabel).toBe(`Queue ${card.name} + 5 upgrades`);
  });

  it('says a rate in words with "a turn" and gives a card its icon and number', () => {
    expect(rateParts('+5 Gold/turn')).toEqual({ text: '+5 Gold a turn', fig: { icon: 'gold', value: '+5' } });
    expect(rateParts('Grows in 4 turns')).toEqual({ text: 'Grows in 4 turns', fig: { icon: 'grow', value: '4' } });
    expect(rateParts('No surplus Food').fig).toBeNull();
  });

  it('keeps a Walls upgrade\'s percentage out of its name', () => {
    expect(splitWallsName('Upgrade Alpine Redoubt (+10%)')).toEqual({ name: 'Upgrade Alpine Redoubt', note: '+10% Alpine Redoubt health' });
    expect(splitWallsName('Upgrade Walls (+20%)')).toEqual({ name: 'Upgrade Walls', note: '+10% Walls health' });
    expect(splitWallsName('Repair Walls')).toEqual({ name: 'Repair Walls', note: null });
  });
});

describe('the Now row and the queue', () => {
  it('an idle city with nothing queued asks for a choice, unless it is automated', () => {
    const city = cityWith({ options: [opt(spearman, 40, 10)] });
    expect(cityNow({ view: viewWith(city), city, orders: [] })).toMatchObject({ item: null, choose: true, rows: [] });
    expect(cityNow({ view: viewWith(city), city, orders: [] }, true).choose).toBe(false);
  });

  it('names what is being made with its turns, and the queue after it with each item\'s turns', () => {
    const city = cityWith({ options: [opt(spearman, 40, 10), opt(granary, 60, 15)], producing: spearman, production_queue: [granary], production_cost: 40, production_stored: 8, turns_to_complete: 8 });
    const now = cityNow({ view: viewWith(city), city, orders: [] });
    expect(now).toMatchObject({ name: 'Spearman', status: '8 turns', stored: 8, cost: 40, choose: false, changed: false });
    // A queued item is done after what is before it: 8 + 15.
    expect(now.rows).toEqual([expect.objectContaining({ index: 1, name: 'Granary', note: 'Done in 23 turns' })]);
    expect(now.next).toBe('then Granary');
  });

  it('the second line names what follows only when the strip does not, and counts when the name will not fit', () => {
    const forge = { kind: 'Building', building: 'Forge' } as const;
    const city = cityWith({ options: [opt(spearman, 40, 10), opt(granary, 60, 15), opt(forge, 60, 15)], producing: spearman, production_queue: [granary, forge], production_cost: 40, turns_to_complete: 8 });
    const now = cityNow({ view: viewWith(city), city, orders: [] });
    const on = (...items: ProductionItem[]) => (i: ProductionItem) => items.some((x) => sameItem(x, i));
    expect(nowNext(now, on())).toBe('then Granary and 1 more');
    expect(nowNext(now, on(), false)).toBe('2 more queued');
    // Every queued build has its Queued card: the line says nothing more.
    expect(nowNext(now, on(granary, forge))).toBeNull();
    // The next one has its card, a later one doesn't: a count, never a "then" that skips a build.
    expect(nowNext(now, on(granary))).toBe('2 more queued');
    expect(nowNext({ rows: [], next: null }, on())).toBeNull();
  });

  it('says why the head of the queue waits', () => {
    const city = cityWith({ options: [opt({ kind: 'Unit', unit: 'Knight' }, 70, 18, { resource_blocker: 'Needs 1 Iron to start', supply_need: 'Iron' }), opt(granary, 60, 15)],
      unavailable: [notYet({ kind: 'Building', building: 'Mill' }, 'Requires Granary')], production_queue: [{ kind: 'Unit', unit: 'Knight' }] });
    expect(cityNow({ view: viewWith(city), city, orders: [] }).status).toBe('Waiting: needs Iron');
    expect(waitReason(city, granary)).toBe('starts at turn end');
    expect(waitReason(city, { kind: 'Building', building: 'Mill' })).toBe('needs Granary');
    expect(waitReason(city, { kind: 'Building', building: 'Bank' })).toBe("can't be built here");
  });

  it('names a lost wonder race while the queue behind it waits, until you choose (#2883)', () => {
    const lost = { turn: 11, winner: 2, building: 'GrandCanal', production: 30, gold: 15 };
    const city = cityWith({ options: [opt(granary, 60, 15)], production_queue: [granary], wonder_lost: lost });
    const now = (orders: Order[]) => cityNow({ view: viewWith(city), city, orders });
    expect(now([])).toMatchObject({ waiting: true, name: 'Granary', raceLost: lost });
    // Resume, or any other choice for this city, answers it; another city's order does not.
    expect(now([{ type: 'SetProductionQueue', city: city.id, queue: [granary] }]).raceLost).toBeNull();
    expect(now([{ type: 'SetProductionQueue', city: city.id + 1, queue: [granary] }]).raceLost).toEqual(lost);
    // With nothing queued it is named too.
    const idle = cityWith({ wonder_lost: lost });
    expect(cityNow({ view: viewWith(idle), city: idle, orders: [] })).toMatchObject({ item: null, choose: true, raceLost: lost });
  });

  it('a waiting unit needs room only when the engine finds none, and starts by itself otherwise (#2799)', () => {
    const bomber = { kind: 'Unit', unit: 'Bomber' } as const;
    const waits = (item: ProductionItem, extra: Partial<ProductionOption> = {}) =>
      cityNow({ view: viewWith(city), city: cityWith({ options: [opt(item, 40, 10, extra)], production_queue: [item] }), orders: [] }).status;
    const city = cityWith({});
    expect(waits(spearman)).toBe('Waiting: starts at turn end');
    expect(waits(spearman, { buy_block: 'not_enough_gold' })).toBe('Waiting: starts at turn end');
    expect(waits(spearman, { no_room: true })).toBe('Waiting: needs room nearby');
    // The Inca buy nothing, and still need room.
    expect(waits(spearman, { buy_block: 'not_buyable', no_room: true })).toBe('Waiting: needs room nearby');
    expect(waits(bomber)).toBe('Waiting: starts at turn end');
    expect(waits(bomber, { no_room: true })).toBe('Waiting: hangar full');
    // Supply comes first: room can't help until the Iron is there.
    expect(waits(spearman, { no_room: true, resource_blocker: 'Needs 1 Iron to start', supply_need: 'Iron' })).toBe('Waiting: needs Iron');
  });

  it('a build changed this turn reads from its own option', () => {
    const city = cityWith({ options: [opt(spearman, 40, 10), opt(granary, 60, 15, { production_stored: 5 })], producing: spearman, production_cost: 40, turns_to_complete: 8 });
    const now = cityNow({ view: viewWith(city), city, orders: [{ type: 'SetProduction', city: 10, item: granary }] });
    expect(now).toMatchObject({ name: 'Granary', status: '15 turns', stored: 5, cost: 60, changed: true });
  });

  it('stopping the build moves up the next item that can start', () => {
    const city = cityWith({ population: 1, options: [opt(spearman, 40, 10), opt(settler, 80, 20), opt(granary, 60, 15)] }, { population: 1 });
    expect(queueAfterStop(city, [spearman, settler, granary])).toEqual([granary, settler]);
    expect(queueAfterStop(city, [spearman])).toEqual([]);
  });

  it('does not ask a province-managed idle city to choose a build and names its Seat', () => {
    const seat = cityWith({ province_seat: true }, { id: 1, name: 'Delhi' });
    const member = cityWith({ province_of: 1, province_scheduled_programmes: ['Develop'] }, { id: 2, name: 'Agra' });
    const view = {
      ...viewWith(member),
      rule_experiments: { provinces: true },
      cities: [seat, member],
      provinces: [{ seat: 1, name: 'Delhi', programme: 'Develop', members: [2], pattern: [], remaining_pattern_production: 0, estimated_turns: null, manual_overrides: [] }],
    } as PlayerView;
    const now = cityNow({ view, city: member, orders: [] });
    expect(now.choose).toBe(false);
    expect(now.provinceSeatName).toBe('Delhi');
  });
});

describe('a bomber on the phone', () => {
  it.each(['Bomber', 'JetBomber', 'StealthBomber'] as const)('the %s detail gives its bonus against city health, which its summary leaves to the longer text', (unit) => {
    const facts = detailFacts({ item: { kind: 'Unit', unit }, name: unit, kind: 'unit', cost: 460, turns: 4, chain: [], reason: null, option: null } as unknown as Parameters<typeof detailFacts>[0],
      { me: 0, players: [{ id: 0, faction: 'Rome' }], cities: [] } as unknown as PlayerView, { id: 1, owner: 0 } as unknown as CityView);
    expect(facts.effect).toContain(`+${siegeBonusOf(unit)} against city health`);
  });
});

describe('short reasons', () => {
  it('puts a refusal in two to four words', () => {
    expect(shortWhy('Settler needs population 2 (currently 1)')).toBe('Needs 2 population');
    expect(shortWhy('The hangar is full: a city bases 2 aircraft')).toBe('Hangar full');
    expect(shortWhy('Requires Bronze Working')).toBe('Needs Bronze Working');
    expect(shortWhy('Requires Library', 'Build Library here first')).toBe('Needs Library');
    expect(shortWhy('Build Walls first.')).toBe('Needs Walls');
    expect(shortWhy('A very long sentence about something the player cannot do here')).toBe('Not available here');
    for (const r of ['No room for the new unit: move a unit away from the city', 'Walls are at maximum fortification (+50%).'])
      expect(shortWhy(r).split(' ').length).toBeLessThanOrEqual(4);
  });

  it('says why a purchase is refused, with the Gold still needed', () => {
    expect(shortBuyWhy('Costs 120 Gold. You have 60.', 120, 60)).toBe('Need 60 more Gold');
    expect(shortBuyWhy('One purchase per city per turn; cancel the current purchase first.', 40, 200)).toBe('Already bought this turn');
    expect(shortBuyWhy('World wonders cannot be bought', null, 200)).toBe("Can't be bought");
  });
});

describe('kept progress', () => {
  const forge = { kind: 'Building', building: 'Forge' } as const;
  const market = { kind: 'Building', building: 'Market' } as const;
  const settler = { kind: 'Unit', unit: 'Settler' } as const;
  const spear = { kind: 'Unit', unit: 'Spearman' } as const;
  it('names banked progress on its card, its queue row, or the page\'s Kept for later line, and what a switch sets aside', () => {
    const city = cityWith({
      producing: spear, production_stored: 12, production_cost: 40, turns_to_complete: 3, production_queue: [market],
      options: [opt(spear, 40, 3), opt(forge, 320, 20, { production_stored: 45, production_banked: 45 }), opt(market, 200, 12, { production_stored: 30, production_banked: 30 })],
      unavailable: [{ ...notYet(settler, 'Settler needs population 4 (currently 3)'), production_banked: 20 }],
      production_banked: [{ item: forge, progress: 45 }, { item: market, progress: 30 }, { item: settler, progress: 20 }],
    });
    const cards = buildCards({ view: viewWith(city), city, orders: [] }, null);
    expect(cards.find((c) => c.key === 'b:Forge')!.kept).toBe(45);
    expect(cards.find((c) => c.key === 'u:Settler')!.kept).toBe(20);
    expect(cards.find((c) => c.key === 'u:Spearman')!.kept).toBe(0);
    const now = cityNow({ view: viewWith(city), city, orders: [] });
    expect(now.rows[0]!.note).toMatch(/^30 of 200 kept · /);
    expect(now.banked.map((b) => [b.name, b.progress, b.cost, b.why])).toEqual([['Forge', 45, 320, null], ['Settler', 20, 80, 'Needs 4 population']]);
    expect(now.setAside).toBeNull();
    // Building the Forge now sets the Spearman's 12 aside.
    const switched = cityNow({ view: viewWith(city), city, orders: [{ type: 'SetProductionQueue', city: 10, queue: [forge, market] }] });
    expect(switched.setAside).toEqual({ name: 'Spearman', progress: 12 });
    expect(switched.banked.map((b) => b.name)).toEqual(['Settler']);
  });
  it('a world wonder\'s card stands for the tile that holds its progress, until another tile is chosen', () => {
    const dam = (q: number) => ({ kind: 'Wonder', building: 'MaribDam', tile: { q, r: 0 } }) as const;
    const city = cityWith({
      producing: spear, production_queue: [],
      options: [opt(dam(1), 360, 30), opt(dam(2), 360, 25, { production_stored: 60, production_banked: 60 }), opt(dam(3), 360, 30)],
    });
    const wonder = (orders: Order[]) => buildCards({ view: viewWith(city), city, orders }, null).filter((c) => c.kind === 'wonder');
    expect(wonder([]).map((c) => [c.item, c.kept, c.unplaced])).toEqual([[dam(2), 60, true]]);
    expect(wonder([{ type: 'SetProductionQueue', city: 10, queue: [spear, dam(3)] }]).map((c) => [c.item, c.unplaced])).toEqual([[dam(3), false]]);
  });
});

describe('an improvement\'s yields', () => {
  it('match the tile\'s own text for every people, so Egypt sees the Nile\'s Food and no Production', () => {
    const gain = { food: 2, production: 1, gold: 1, science: 0 };
    const city = cityWith({ options: [opt(farm(1), 30, 8, { improvement: { gain, resource: null, repair: false } as never })] });
    for (const faction of FACTIONS) {
      const view = viewWith(city);
      view.players[0].faction = faction;
      const shown = detailFacts(buildCards({ view, city, orders: [] }, null)[0], view, city).tiles.filter((t) => t.key in gain).map((t) => [t.key, t.value]);
      expect(shown, faction).toEqual(Object.entries(nileYields(faction, gain)).filter(([, n]) => n > 0).map(([k, n]) => [k, `+${n}`]));
      if (faction === 'Egypt') expect(shown).toEqual([['food', '+3'], ['gold', '+1']]);
    }
  });
});

describe('a Settler\'s city upkeep', () => {
  it('gives a land unit its moves, and an aircraft only its range', async () => {
    const { detailFacts } = await import('./cityCards');
    const city = cityWith({ options: [opt(spearman, 40, 10), opt({ kind: 'Unit', unit: 'Fighter' }, 400, 40)] });
    const view = viewWith(city), cards = buildCards({ view, city, orders: [] }, null);
    const keys = (key: string) => detailFacts(cards.find((c) => c.key === key)!, view, city).tiles.map((t) => t.key);
    expect(keys('u:Spearman')).toContain('moves');
    expect(keys('u:Fighter')).toContain('ranged');
    expect(keys('u:Fighter')).not.toContain('moves');
  });

  it('says a build\'s progress as the city panel does: so far, kept or carried over', async () => {
    const { detailFacts } = await import('./cityCards');
    const tip = (banked: number, over = {}) => {
      const city = cityWith({ ...over, options: [opt(spearman, 40, 10, { production_stored: 12, production_banked: banked })] });
      const view = viewWith(city);
      return detailFacts(buildCards({ view, city, orders: [] }, null)[0], view, city).tiles.find((t) => t.key === 'cost')!.tip;
    };
    expect(tip(0, { producing: spearman })).toBe('Costs 40 Production. 12 so far.');
    expect(tip(0)).toBe('Costs 40 Production. 12 carried over.');
    expect(tip(12)).toBe('Costs 40 Production. 12 kept.');
  });

  it('gives a Stealth Bomber the whole map, never a range in tiles', async () => {
    const { detailFacts } = await import('./cityCards');
    const city = cityWith({ options: [opt({ kind: 'Unit', unit: 'StealthBomber' }, 636, 60)] });
    const view = viewWith(city), cards = buildCards({ view, city, orders: [] }, null);
    const tile = detailFacts(cards.find((c) => c.key === 'u:StealthBomber')!, view, city).tiles.find((t) => t.key === 'ranged')!;
    expect(tile).toMatchObject({ word: 'map range', tip: 'Ranged strength 95. Strikes anywhere on the map.' });
  });

  it('adds the next city\'s upkeep as a tile, and none when cities cost nothing or the empire has no Gold', async () => {
    const { detailFacts } = await import('./cityCards');
    const city = cityWith({ options: [opt(settler, 80, 10)] });
    const view = { ...viewWith(city), added_city_upkeep: 3 } as PlayerView;
    const card = buildCards({ view, city, orders: [] }, null).find((c) => c.key === 'u:Settler')!;
    expect(detailFacts(card, view, city).tiles.find((t) => t.key === 'city-upkeep')).toMatchObject({ value: '−3', word: 'city upkeep', bad: true, tip: 'Your 2nd city would cost 3 Gold a turn in upkeep.' });
    expect(detailFacts(card, viewWith(city), city).tiles.some((t) => t.key === 'city-upkeep')).toBe(false);
  });

  it('ignores rejected orders when computing live strategic-supply blockers across cities (#3347)', () => {
    const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
    const makeCity = (id: number, name: string) => cityWith(
      { options: [opt(musket, 120, 12, { supply_need: 'Niter', resource_blocker: null }), opt(granary, 60, 10)] },
      { id, name, pos: { q: id, r: 0 } },
    );
    const c1 = makeCity(10, 'Bern');
    const c2 = makeCity(11, 'Zurich');
    const c3 = makeCity(12, 'Geneva');
    const view = {
      ...viewWith(c1),
      cities: [c1, c2, c3],
      economy: { gold: 500, gold_per_turn: { total: 10, parts: [] }, science_per_turn: { total: 10, parts: [] } },
      supply: [{
        resource: 'Niter', revealed: true, revealed_by: 'Gunpowder',
        supplied: { total: 2, parts: [['Niter near Bern', 2]] },
        used: { total: 0, parts: [] }, idle: [], held: [], spare: 2,
      }],
    } as unknown as PlayerView;
    const orders: Order[] = [
      { type: 'SetProductionQueue', city: 10, queue: [musket] },
      { type: 'SetProductionQueue', city: 11, queue: [musket] },
    ];
    // With both queued builds valid, all 2 Niter are committed and the 3rd city's Musketman is blocked.
    const blocked = buildCards({ view, city: c3, orders, errors: [] }, null).find((c) => c.key === 'u:Musketman')!;
    expect(blocked.state).toBe('blocked');
    // When order index 1 is rejected, 1 Niter remains spare and the 3rd city's Musketman stays ready (matching SupplyRail 1/2).
    const ready = buildCards({ view, city: c3, orders, errors: [{ index: 1, message: 'No Niter to spare' }] }, null).find((c) => c.key === 'u:Musketman')!;
    expect(ready.state).toBe('ready');
    expect(ready.why).toBeNull();
  });
});
