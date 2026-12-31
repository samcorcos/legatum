// Byzantium's Buy a city and the fall of Constantinople: the shared words (city panel, tile card, report).
import { describe, expect, it } from 'vitest';
import { decodeOrders } from './orderDecoding';
import { unseated } from './capitalMark';
import { buyChoice, capitalFallLine, cityBuyTileLines, priceLines, renameSeats, withBuy, withoutBuy } from './buyCity';
import { contextFromViews, formatEvents } from './format';
import { promisedGold } from './deals';
import { eventIcon } from './reportIcons';
import type { CityView, Event, PlayerView } from './types';

const players = [
  { id: 0, name: 'AI 1', faction: 'Byzantium', team: 0 },
  { id: 1, name: 'AI 2', faction: 'Sparta', team: 1 },
  { id: 2, name: 'AI 3', faction: 'India', team: 2 },
];
const cityOf = (id: number, owner: number, name: string, extra: Partial<CityView> = {}) => ({ id, owner, name, pos: { q: id, r: 0 }, is_capital: false, visible: true, population: 4, ...extra } as unknown as CityView);
const breakdown = { total: 600, parts: [['Starting price', 150], ['Population 4 x 60', 240], ['Buildings', 90], ['Walls level 0: +0%', 0], ['1 military unit in or next to it: +25%', 120]] as [string, number][] };
const view = (me: number, over: Partial<PlayerView> = {}) => ({
  me, team: me, turn: 12, players, economy: { gold: 1000 }, diplomacy: { relations: [], proposals: [], actions: [] },
  cities: [cityOf(1, 0, 'Constantinople', { is_capital: true }), cityOf(2, 0, 'Nicaea'), cityOf(3, 1, 'Pylos'), cityOf(4, 1, 'Sparta', { is_capital: true })],
  units: [], tiles: [], width: 1, height: 1,
  ...over,
}) as unknown as PlayerView;

describe('the price', () => {
  it('lists the lines that add something, in the player\'s figures', () => {
    expect(priceLines(breakdown)).toEqual([['Starting price', 150], ['Population 4 × 60', 240], ['Buildings', 90], ['1 military unit in or next to it: +25%', 120]]);
  });
  it('names players by their empire, never their seat', () => {
    expect(renameSeats(view(0), 'You are at War with AI 2')).toBe('You are at War with Sparta');
    // A guest is not sent the names of empires it has not met.
    const unnamed = { players: [...view(0).players, { ...view(0).players[0], id: 9, name: '' }] };
    expect(renameSeats(unnamed, 'Needs 100 Gold: you have 40')).toBe('Needs 100 Gold: you have 40');
    expect(renameSeats(view(0), 'War between AI 1 and AI 2')).toBe('War between Byzantium and Sparta');
  });
  it('queues one purchase per turn, decodes it from storage and counts its Gold as promised', () => {
    const orders = withBuy(withBuy([{ type: 'SkipUnit', unit: 4 }], 3), 2);
    expect(orders).toEqual([{ type: 'SkipUnit', unit: 4 }, { type: 'BuyCity', city: 2 }]);
    expect(withoutBuy(orders)).toEqual([{ type: 'SkipUnit', unit: 4 }]);
    expect(decodeOrders([{ type: 'BuyCity', city: 3 }])).toEqual([{ type: 'BuyCity', city: 3 }]);
    const v = view(0, { city_buys: [{ city: 3, buyer: 0, price: 600, breakdown }] });
    expect(promisedGold(v, [{ type: 'BuyCity', city: 3 }])).toBe(600);
  });
});

describe('the price on the tile card', () => {
  it('Byzantium reads the price and the refusal; a capital shows no price', () => {
    const v = view(0, { city_buys: [{ city: 3, buyer: 0, price: 600, breakdown }, { city: 4, buyer: 0, price: 900, breakdown, blocker: 'Sparta is a capital' }] });
    expect(cityBuyTileLines(v, v.cities[2])[0].text).toBe('Buy for 600 Gold. Select the city to buy it.');
    const war = view(0, { city_buys: [{ city: 3, buyer: 0, price: 600, breakdown, blocker: 'You are at War with AI 2' }] });
    expect(cityBuyTileLines(war, war.cities[2])[0].text).toBe('Make Peace with Sparta to buy it.');
    // A plural people takes "the".
    const mongols = { ...war, players: players.map((p) => (p.id === 1 ? { ...p, faction: 'Mongols' as const } : p)) } as PlayerView;
    expect(cityBuyTileLines(mongols, mongols.cities[2])[0].text).toBe('Make Peace with the Mongols to buy it.');
    expect(cityBuyTileLines(v, v.cities[3])).toEqual([]);
  });
  it('the city of an empire you have not met has no price or refusal: both would name its owner', () => {
    const buys = { city_buys: [{ city: 3, buyer: 0, price: 600, breakdown, blocker: 'You have not met AI 2' }] };
    const stranger = view(0, { ...buys, diplomacy: { met: [], relations: [], proposals: [], actions: [] } as unknown as PlayerView['diplomacy'] });
    expect(cityBuyTileLines(stranger, stranger.cities[2])).toEqual([]);
    expect(buyChoice(stranger, stranger.cities[2], [])).toBeNull();
    const met = view(0, { city_buys: [{ city: 3, buyer: 0, price: 600, breakdown }], diplomacy: { met: [1], relations: [], proposals: [], actions: [] } as unknown as PlayerView['diplomacy'] });
    expect(buyChoice(met, met.cities[2], [])).toMatchObject({ price: 600, reason: null });
  });
  it('the owner reads what Byzantium would pay and how to raise it', () => {
    const v = view(1, { city_buys: [{ city: 3, buyer: 0, price: 600, breakdown }] });
    expect(cityBuyTileLines(v, v.cities[2])[0].text).toBe('Byzantium can buy this city for 600 Gold. Military units and Walls raise the price.');
  });
});

describe('the fall of Constantinople', () => {
  it('is public on the capital only', () => {
    const fall = { byzantine_capitals: [{ player: 0, capital: 1, towns: 3, camps: true }] };
    expect(capitalFallLine(view(1, fall), 1)).toBe('Take it and Byzantium falls: 3 other cities become barbarian camps and raid you.');
    const one = { byzantine_capitals: [{ player: 0, capital: 1, towns: 1, camps: true }] };
    expect(capitalFallLine(view(1, one), 1)).toBe('Take it and Byzantium falls: 1 other city becomes a barbarian camp and raids you.');
    expect(capitalFallLine(view(1, { byzantine_capitals: [{ player: 0, capital: 1 }] }), 1)).toBe('Take it and Byzantium falls.');
    // Cities you have not seen are only a bound: Byzantium may merely occupy them.
    const say = (more: object, spared = false) => { const v = view(1, { byzantine_capitals: [{ player: 0, capital: 1, ...more }] }); if (spared) v.players = v.players.map((p) => (p.id === 1 ? { ...p, faction: 'Celts' } : p)); return capitalFallLine(v, 1); };
    expect(say({ towns: 3, unseen: 2, camps: true })).toBe('Take it and Byzantium falls: 3 other cities become barbarian camps and raid you, and 2 you have not seen may too.');
    expect(say({ unseen: 1, camps: true })).toBe('Take it and Byzantium falls: 1 city you have not seen may become a barbarian camp and raid you.');
    expect(say({ unseen: 2, camps: true }, true)).toBe('Take it and Byzantium falls: 2 cities you have not seen may become barbarian camps.');
    // With barbarians off nothing rises on the ruins.
    expect(say({ towns: 2 })).toBe('Take it and Byzantium falls: 2 other cities are destroyed.');
    expect(say({ towns: 1, unseen: 1 })).toBe('Take it and Byzantium falls: 1 other city is destroyed, and 1 you have not seen may be too.');
    expect(say({ unseen: 1 })).toBe('Take it and Byzantium falls: 1 city you have not seen may be destroyed.');
    // Barbarians never raid the Celts.
    const celts = view(1, fall);
    celts.players = celts.players.map((p) => (p.id === 1 ? { ...p, faction: 'Celts' } : p));
    expect(capitalFallLine(celts, 1)).toBe('Take it and Byzantium falls: 3 other cities become barbarian camps.');
    // A teammate's capital is yours to defend.
    const ally = view(1, fall);
    ally.players = ally.players.map((p) => (p.id === 0 ? { ...p, team: ally.team } : p));
    expect(capitalFallLine(ally, 1)).toBe('Lose this city and Byzantium falls.');
    expect(capitalFallLine(view(0, fall), 1)).toBe('Lose this city and your empire falls.');
    expect(capitalFallLine(view(-1, fall), 1)).toBe('Whoever takes it ends Byzantium. Armies keep the cities they hold. The rest become barbarian camps.');
    expect(capitalFallLine(view(1, fall), 2)).toBeNull();
    // Watching through one empire's eyes, it waits for that empire's contact; the whole map counts everyone as met (#4553).
    const watched = (met: number[]) => unseated(view(1, { ...fall, diplomacy: { met, relations: [], proposals: [], actions: [] } as unknown as PlayerView['diplomacy'] }));
    expect(capitalFallLine(watched([]), 1)).toBeNull();
    expect(capitalFallLine(watched([0]), 1)).toMatch(/^Whoever takes it ends Byzantium\./);
    // Not before you have met Byzantium: the line names it. Someone who only watches still reads it.
    const diplomacy = { met: [], relations: [], proposals: [], actions: [] } as unknown as PlayerView['diplomacy'];
    expect(capitalFallLine(view(1, { ...fall, diplomacy }), 1)).toBeNull();
    expect(capitalFallLine(view(0, { ...fall, diplomacy }), 1)).toBe('Lose this city and your empire falls.');
    expect(capitalFallLine(view(-1, { ...fall, diplomacy }), 1)).toBe('Whoever takes it ends Byzantium. Armies keep the cities they hold. The rest become barbarian camps.');
  });
});

describe('report lines', () => {
  const lines = (me: number, events: Event[]) => formatEvents(events, contextFromViews(null, view(me))).map((l) => l.text);
  it('reports a city purchase to buyer, seller, and third parties', () => {
    expect(lines(0, [{ type: 'CityBought', city: 3, buyer: 0, seller: 1, paid: 600 }]))
      .toEqual(['You bought Pylos from Sparta for 600 Gold']);
    expect(lines(1, [{ type: 'CityBought', city: 3, buyer: 0, seller: 1, paid: 600 }]))
      .toEqual(['Byzantium bought Pylos from you: you get 600 Gold']);
    expect(lines(2, [{ type: 'CityBought', city: 3, buyer: 0, seller: 1, paid: 600 }]))
      .toEqual(['Byzantium bought Pylos from Sparta for 600 Gold']);
  });
  it('the fall', () => {
    expect(lines(1, [{ type: 'CapitalFell', player: 0, captor: 1, capital: 1, cities: [2], camps: true }]))
      .toEqual(['You took Constantinople and Byzantium fell: 1 other city became a barbarian camp']);
    // The towns' own ruin is on that line.
    expect(lines(1, [
      { type: 'CapitalFell', player: 0, captor: 1, capital: 1, cities: [2], camps: true },
      { type: 'CityRazed', city: 2, from: 0, by: 255, at: { q: 1, r: 1 } },
    ])).toEqual(['You took Constantinople and Byzantium fell: 1 other city became a barbarian camp']);
  });
  it('the fall with barbarians off, and the cities it settles', () => {
    expect(lines(1, [{ type: 'CapitalFell', player: 0, captor: 1, capital: 1, cities: [2] }]))
      .toEqual(['You took Constantinople and Byzantium fell: 1 other city was destroyed']);
    const row = { city: 2, name: 'Nicaea', legal: 0, holder: 1, to: 1 };
    const settled = { type: 'WarSettled' as const, ceded: [row], returned: [], forced: false, fallen: 0 };
    expect(lines(1, [settled])).toEqual(['After Byzantium fell: Nicaea now belongs to you']);
    expect(lines(0, [settled])).toEqual(['After your empire fell: Nicaea now belongs to Sparta']);
    expect(eventIcon(settled)).toBe('emblem-captured');
  });
  it('the fall, read by someone who has not met Byzantium, never names it', () => {
    const fall: Event[] = [{ type: 'CapitalFell', player: 0, captor: 1, capital: 1, cities: [2], camps: true }];
    const read = (met: number[]) => formatEvents(fall, contextFromViews(null, view(2, { diplomacy: { met, relations: [], proposals: [], actions: [] } as unknown as PlayerView['diplomacy'] })))[0];
    expect(read([1]).text).toBe('Sparta took Constantinople and an unknown empire fell: 1 other city became a barbarian camp');
    expect(read([1]).details).toEqual(['Now barbarian camps: Nicaea.']);
    expect(read([0, 1]).details).toEqual(['Now barbarian camps: Nicaea.', 'When Byzantium’s capital falls, armies keep the Byzantine cities they hold. The rest become barbarian camps.']);
  });
});
