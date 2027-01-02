import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { PlayerView, TechUnlock } from '../types';
import { UnlockDetail } from './TechDetail';

const unlock = {
  item: { kind: 'Unit', unit: 'StealthFighter' }, name: 'Stealth Fighter', cost: 600, buy_cost: 1050, upgrade_cost: null, upgrade_from: null, yields: {},
  cities: [{ city: 1, blocker: null, build_turns: 5 }],
} as unknown as TechUnlock;
const view = { me: 0, turn: 100, turn_limit: 300, players: [{ id: 0, faction: 'Rome' }], cities: [{ id: 1, name: 'Roma', owner: 0 }], research: { unlocks: [], known: [] } } as unknown as PlayerView;
const text = (turns: number) => renderToStaticMarkup(createElement(UnlockDetail, { view, unlock, turns })).replace(/<[^>]+>/g, '');

describe('research forecast', () => {
  it('names the turn of the first build, and never one after the last turn', () => {
    expect(text(10)).toContain('First Stealth Fighter ≈ turn 114 in Roma');
    // The last turn itself still counts.
    expect(text(196)).toContain('≈ turn 300 in Roma');
    expect(text(197)).toContain('First Stealth Fighter: after the game ends');
    expect(text(197)).not.toContain('turn 301');
  });
});

describe('a great work', () => {
  it('goes within 3 tiles of a city, and 5 of Byzantium’s capital', () => {
    const work = { ...unlock, item: { kind: 'Building', building: 'SuezCanal' }, name: 'Suez Canal', cities: [] } as unknown as TechUnlock;
    const words = (faction: string, ruleOff = false) => renderToStaticMarkup(createElement(UnlockDetail, {
      view: { ...view, players: [{ id: 0, faction }], rule_experiments: ruleOff ? { faction_rules_off: ['byzantium_capital_supply'] } : {} } as unknown as PlayerView, unlock: work, turns: null,
    })).replace(/<[^>]+>/g, '');
    expect(words('Byzantium', false)).toContain('within 3 tiles of the city (5 for your capital).');
    for (const [faction, ruleOff] of [['Byzantium', true], ['Rome', false]] as const) expect(words(faction, ruleOff)).toContain('within 3 tiles of the city.');
  });
});

describe('city forecasts', () => {
  const yields = { total: { food: 9, production: 0, gold: 4, science: 3 } };
  const granary = {
    item: { kind: 'Building', building: 'Granary' }, name: 'Royal Granary', tech: 'Pottery', cost: 50, buy_cost: 100, upgrade_cost: null, upgrade_from: null, yields: { food: 3 },
    cities: [{ city: 1, blocker: null, build_turns: 5, yields_after: yields, food_surplus_after: 4 }, { city: 2, blocker: null, build_turns: 7, yields_after: yields, food_surplus_after: 2 }],
  } as unknown as TechUnlock;
  const empire = (faction: string, cities: object[] = [{ id: 1, name: 'Thebes', owner: 0 }, { id: 2, name: 'Memphis', owner: 0 }]) =>
    ({ me: 0, turn: 100, turn_limit: 300, players: [{ id: 0, faction }], cities, research: { unlocks: [granary], known: ['Pottery'] } }) as unknown as PlayerView;
  const detail = (v: PlayerView, turns: number | null = 3) => renderToStaticMarkup(createElement(UnlockDetail, { view: v, unlock: granary, turns })).replace(/<[^>]+>/g, '');

  it('says Food, not Production, for Egypt', () => {
    const egypt = detail(empire('Egypt'));
    expect(egypt).toContain('50 Food');
    expect(egypt).toContain('Thebes: 5 turns to build from scratch');
    expect(egypt).not.toContain('Production');
    const rome = detail(empire('Rome'));
    expect(rome).toContain('50 Production');
    expect(rome).toContain('0 Production');
  });

  it('ends no yield list with a loose dot, and names surplus Food', () => {
    const rome = detail(empire('Rome'));
    expect(rome).toContain('9 Food · 0 Production · 4 Gold · 3 Science');
    expect(rome).not.toMatch(/Science · *Surplus Food/);
    expect(rome).toContain('Surplus Food: 4');
  });

  it('gives surplus Food only for a building that changes Food', () => {
    const grow = { ...granary, cities: granary.cities!.map((c) => ({ ...c, turns_to_six_after: 5, turns_to_eight_after: 9 })) } as TechUnlock;
    const show = (u: TechUnlock, faction = 'Rome') => renderToStaticMarkup(createElement(UnlockDetail, { view: empire(faction), unlock: u, turns: 3 })).replace(/<[^>]+>/g, '');
    expect(show(grow)).toContain('Population 8 in 9 turns');
    const market = show({ ...grow, item: { kind: 'Building', building: 'Market' }, name: 'Market', yields: { gold: 3 } } as unknown as TechUnlock);
    expect(market).toContain('9 Food · 0 Production · 4 Gold · 3 Science');
    expect(market).not.toContain('Surplus Food');
    // Germany's production buildings cost the city Food, which the unlock's own yields leave out.
    const workshop = { ...grow, item: { kind: 'Building', building: 'Workshop' }, name: 'Workshop', yields: { production: 2 } } as unknown as TechUnlock;
    expect(show(workshop, 'Germany')).toContain('Surplus Food: 4');
    expect(show(workshop)).not.toContain('Surplus Food');
  });

  it('gives no build turns to a city short of the resource', () => {
    const option = { item: granary.item, cost: 50, turns: 7, production_stored: 0, resource_blocker: 'Needs Oil', supply_need: 'Oil' };
    const city = (id: number, name: string, options: object[]) => ({ id, name, owner: 0, detail: { options, unavailable: [], producing: null, production_queue: [] } });
    const text = detail(empire('Rome', [city(1, 'Roma', []), city(2, 'Capua', [option])]), null);
    expect(text).toContain('Capua: Needs Oil');
    expect(text).not.toContain('7 turns');
    expect(text).toContain('Roma: 5 turns to build from scratch');
  });

  it('gives no figures for a building that changes no yields', () => {
    const own = (id: number, name: string) => ({ id, name, owner: 0, detail: { buildings: [], options: [], unavailable: [], producing: null, production_queue: [], idle_yields: yields,
      // Making Gold now: the forecast is of the city with nothing in production.
      yields: { total: { ...yields.total, gold: 7 } } } });
    const show = (listed: number, after: object = yields) => {
      const plain = { ...granary, item: { kind: 'Building', building: 'AirDefence' }, name: 'Air Defence', yields: {}, cost_breakdown: { total: listed, parts: [['Listed cost', listed]] }, cities: granary.cities!.map((c) => ({ ...c, yields_after: after })) } as unknown as TechUnlock;
      const v = { ...empire('Rome', [own(1, 'Roma'), own(2, 'Capua')]), research: { unlocks: [plain], known: [] } } as unknown as PlayerView;
      return renderToStaticMarkup(createElement(UnlockDetail, { view: v, unlock: plain, turns: 3 })).replace(/<[^>]+>/g, '');
    };
    // With a Where to build list, that leaves nothing for the section to say.
    expect(show(600)).not.toContain('City forecasts');
    // It has no yield to name, so it says its short rule.
    expect(show(600)).toContain('Air Defence · Stops one enemy air strike on this city each turn. Stealth Bombers pass it.');
    expect(show(600, { total: { ...yields.total, gold: 9 } })).toMatch(/City forecasts.*9 Food · 0 Production · 9 Gold \(\+5\) · 3 Science/);
    expect(show(600, { total: { ...yields.total, gold: 3 } })).toContain('3 Gold (−1)');
    // A cheap one keeps its build turns.
    expect(show(50)).toContain('Roma: 5 turns to build from scratch');
    expect(show(50)).not.toContain('9 Food');
  });

  it('says what the figures mean once, however many cities there are', () => {
    expect(detail(empire('Rome')).split('what it makes once this is built')).toHaveLength(2);
  });

  it('says "1 turn", and nothing about reaching a population the city already has', () => {
    const grow = { ...granary, cities: granary.cities!.map((c) => ({ ...c, build_turns: 1, turns_to_six_after: c.city === 1 ? 1 : 0, turns_to_eight_after: c.city === 1 ? null : 0 })) } as TechUnlock;
    const show = (population: number) => renderToStaticMarkup(createElement(UnlockDetail, { view: empire('Rome', [{ id: 1, name: 'Thebes', owner: 0, population: 3 }, { id: 2, name: 'Memphis', owner: 0, population }]), unlock: grow, turns: 3 })).replace(/<[^>]+>/g, ' ');
    const text = show(8);
    expect(text).toMatch(/Population 6 in 1 turn +Population 8 needs more Food/);
    expect(text).not.toContain('1 turns');
    expect(text).not.toContain('0 turns');
  });

  it('says a building stands already, and names the one it is built on', () => {
    const show = (...blockers: (string | null)[]) => renderToStaticMarkup(createElement(UnlockDetail, { view: empire('Rome'), unlock: { ...granary, item: { kind: 'Building', building: 'Mill' }, name: 'Mill', predecessor: 'Granary', cities: granary.cities!.map((c, i) => ({ ...c, blocker: blockers[i], build_turns: blockers[i] ? null : 5 })) } as unknown as TechUnlock, turns: 3 })).replace(/<[^>]+>/g, '');
    const stands = 'The Mill already stands in this city';
    expect(show(stands, null)).toContain('Thebes: Already built');
    expect(show(stands, null)).toContain('Needs a Granary first.');
    expect(show(stands, stands)).toContain('Every city already has it');
    expect(show(stands, stands)).not.toContain('No city can build it yet');
    expect(show(stands, 'Requires Granary')).toContain('Memphis can&#x27;t build it yet');
    expect(show('Requires Granary', 'Requires Granary')).toContain('No city can build it yet');
    const three = { ...granary, cities: [stands, 'Requires Granary', 'Requires Granary'].map((blocker, i) => ({ ...granary.cities![0], city: i + 1, blocker, build_turns: null })) } as unknown as TechUnlock;
    expect(renderToStaticMarkup(createElement(UnlockDetail, { view: empire('Rome'), unlock: three, turns: 3 }))).toContain('The cities without it can&#x27;t build it yet');
  });

  it('words a missing building as Where to build does, and says only once that no city can build it', () => {
    const missing = (building: string) => ({ ...granary, item: { kind: 'Building', building }, name: building, yields: { gold: 9 }, cost_breakdown: { total: 600, parts: [['Listed cost', 600]] }, cities: granary.cities!.map((c) => ({ ...c, blocker: 'Requires Market', build_turns: null })) }) as unknown as TechUnlock;
    const bank = missing('Bank');
    const city = (id: number, name: string) => ({ id, name, owner: 0, detail: { buildings: [], options: [], unavailable: [], producing: null, production_queue: [] } });
    const v = { ...empire('Rome', [city(1, 'Roma'), city(2, 'Capua')]), research: { unlocks: [bank], known: [] } } as unknown as PlayerView;
    const show = (u: TechUnlock, view: PlayerView) => renderToStaticMarkup(createElement(UnlockDetail, { view, unlock: u, turns: 3 })).replace(/<[^>]+>/g, '');
    // When no city can build it, "Compare all cities" lists the reasons, whether or not they differ.
    const oneShort = { ...bank, cities: bank.cities!.map((c, i) => (i ? c : { ...c, blocker: 'The Bank already stands in this city' })) } as TechUnlock;
    expect(show(oneShort, { ...v, research: { unlocks: [oneShort], known: [] } } as unknown as PlayerView)).not.toContain('City forecasts');
    expect(show(bank, v)).not.toContain('City forecasts');
    expect(show(bank, v)).not.toContain('Requires Market');
    // A reason the Where to build line gives is not said again under it.
    const onMarket = { ...bank, predecessor: 'Market' } as TechUnlock;
    const text = show(onMarket, { ...v, research: { unlocks: [onMarket], known: [] } } as unknown as PlayerView);
    expect(text).not.toContain('Needs a Market first.');
    // Nor is it said at all when every city has the Market, whatever else stops them.
    const hungry = { ...onMarket, cities: bank.cities!.map((c) => ({ ...c, blocker: 'Requires population 5 (currently 3)' })) } as TechUnlock;
    const markets = (...built: string[][]) => ({ ...v, cities: v.cities.map((c, i) => ({ ...c, detail: { ...c.detail, buildings: built[i] } })), research: { unlocks: [hungry], known: [] } }) as unknown as PlayerView;
    expect(show(hungry, markets(['Market'], []))).toContain('Needs a Market first.');
    expect(show(hungry, markets(['Market'], ['Market']))).not.toContain('Needs a Market first.');
    // The Where to build line says it (it reads the store, so it is not drawn here).
    expect(show(bank, v)).not.toContain('No city can build it yet');
    // No Production is a reason that line does not give.
    const idle = { ...bank, cities: bank.cities!.map((c) => ({ ...c, blocker: null, yields_after: yields })) } as TechUnlock;
    expect(show(idle, { ...v, research: { unlocks: [idle], known: [] } } as unknown as PlayerView)).toContain('No city has Production to build it now');
    // One city has no Where to build line, so the forecast says it.
    const one = { ...bank, cities: bank.cities!.slice(0, 1) } as TechUnlock;
    expect(show(one, { ...v, cities: v.cities.slice(0, 1), research: { unlocks: [one], known: [] } } as unknown as PlayerView)).toContain('No city can build it yet');
  });

  it('leaves build turns and reasons to the Where to build list when there is one', () => {
    // A Bank is costly, so with two cities "Compare all cities" lists each city's turns or reason above the forecasts.
    const bank = { ...granary, item: { kind: 'Building', building: 'Bank' }, name: 'Bank', yields: { gold: 9 }, cost_breakdown: { total: 600, parts: [['Listed cost', 600]] } } as unknown as TechUnlock;
    const city = (id: number, name: string) => ({ id, name, owner: 0, detail: { buildings: [], options: [], unavailable: [], producing: null, production_queue: [] } });
    const show = (u: TechUnlock) => renderToStaticMarkup(createElement(UnlockDetail, { view: { ...empire('Rome', [city(1, 'Roma'), city(2, 'Capua')]), research: { unlocks: [u], known: [] } } as unknown as PlayerView, unlock: u, turns: 3 })).replace(/<[^>]+>/g, ' ');
    const forecasts = (u: TechUnlock) => show(u).split('City forecasts')[1]!;
    const both = forecasts(bank);
    expect(both).toContain('What each city makes once this is built');
    expect(both).toMatch(/Roma\s+9\s+Food/);
    expect(both).toContain('Capua');
    expect(both).not.toMatch(/turns|from scratch/);
    // In the list's order, fastest first: Capua is second in the view and quicker here.
    const quickCapua = forecasts({ ...bank, cities: bank.cities!.map((c) => ({ ...c, build_turns: c.city === 2 ? 3 : 9 })) } as TechUnlock);
    expect(quickCapua.indexOf('Capua')).toBeLessThan(quickCapua.indexOf('Roma'));
    // Only one city builds a Great Work.
    expect(forecasts({ ...bank, item: { kind: 'Building', building: 'GrandCanal' }, name: 'Grand Canal' } as unknown as TechUnlock)).toContain('What a city would make with this built, at today');
    // A city that can't build it has no forecast, and the list above gives its reason.
    const oneBlocked = { ...bank, cities: bank.cities!.map((c, i) => (i ? { ...c, blocker: 'Requires Market', build_turns: null } : c)) } as TechUnlock;
    expect(forecasts(oneBlocked)).toContain('Roma');
    expect(forecasts(oneBlocked)).not.toMatch(/Capua|Market/);
    // A cheap building has no list, so its forecasts still say both.
    expect(detail(empire('Rome'))).toContain('Thebes: 5 turns to build from scratch');
  });
});
