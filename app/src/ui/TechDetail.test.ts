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
    expect(egypt).toContain('5 turns to build from zero Food');
    expect(egypt).not.toContain('Production');
    const rome = detail(empire('Rome'));
    expect(rome).toContain('50 Production');
    expect(rome).toContain('5 turns to build from zero Production');
    expect(rome).toContain('0 Production');
  });

  it('ends no yield list with a loose dot, and explains the Food surplus once', () => {
    const rome = detail(empire('Rome'));
    expect(rome).toContain('9 Food · 0 Production · 4 Gold · 3 Science');
    expect(rome).not.toMatch(/Science · *Food surplus/);
    expect(rome).toContain('Food surplus: 4.');
    expect(rome.split('after feeding the current population')).toHaveLength(2);
  });

  it('gives the Food surplus only for a building that changes Food, and says once what the growth counts leave out', () => {
    const grow = { ...granary, cities: granary.cities!.map((c) => ({ ...c, turns_to_six_after: 5, turns_to_eight_after: 9 })) } as TechUnlock;
    const show = (u: TechUnlock, faction = 'Rome') => renderToStaticMarkup(createElement(UnlockDetail, { view: empire(faction), unlock: u, turns: 3 })).replace(/<[^>]+>/g, '');
    expect(show(grow)).toContain('9 turns to population 8.');
    // Said once above the list, not for each city.
    const note = 'Turns to grow leave out research and building time, and count no new tiles.';
    expect(show(grow).split(note)).toHaveLength(2);
    expect(show({ ...granary } as TechUnlock)).not.toContain(note);
    const market = show({ ...grow, item: { kind: 'Building', building: 'Market' }, name: 'Market', yields: { gold: 3 } } as unknown as TechUnlock);
    expect(market).toContain('9 Food · 0 Production · 4 Gold · 3 Science');
    expect(market).not.toContain('Food surplus');
    // Germany's production buildings cost the city Food, which the unlock's own yields leave out.
    const workshop = { ...grow, item: { kind: 'Building', building: 'Workshop' }, name: 'Workshop', yields: { production: 2 } } as unknown as TechUnlock;
    expect(show(workshop, 'Germany')).toContain('Food surplus: 4.');
    expect(show(workshop)).not.toContain('Food surplus');
  });

  it('gives no build turns to a city short of the resource', () => {
    const option = { item: granary.item, cost: 50, turns: 7, production_stored: 0, resource_blocker: 'Needs Oil', supply_need: 'Oil' };
    const city = (id: number, name: string, options: object[]) => ({ id, name, owner: 0, detail: { options, unavailable: [], producing: null, production_queue: [] } });
    const text = detail(empire('Rome', [city(1, 'Roma', []), city(2, 'Capua', [option])]), null);
    expect(text).toContain('Capua: Needs Oil');
    expect(text).not.toContain('7 turns');
    expect(text).toContain('Roma: 5 turns to build from zero Production');
  });
});
