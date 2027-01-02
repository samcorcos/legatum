import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, expect, it } from 'vitest';
import { explorationFixture, explorationCoreSave } from '../test/explorationFixture';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient, blankMap } from './fixtureEngine';
import { WasmClient } from '../wasmClient';

import { refreshVision, idxOf } from './fixtureEngine';
import { fromOffset, within, neighbors, distance } from '../hex';
import type { MState } from './fixtureState';
import type { Event } from '../types';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let core: WasmClient;
beforeAll(async () => {
  if (!available) return;
  const pkg = '../wasm-pkg/legatum.js'; const mod = await import(/* @vite-ignore */ pkg);
  await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
  core = new WasmClient(mod.Game);
});

function ruinCoreSave(s: MState): string {
  const save = JSON.parse(explorationCoreSave(s));
  s.players.forEach((p, i) => Object.assign(save.players[i], { science_stored: p.science, researching: p.research, research_queue: p.research_queue, techs: p.techs }));
  s.terrain.forEach((_, i) => Object.assign(save.map.tiles[i], { owner: s.owner[i] < 0 ? null : s.owner[i], city: s.tileCity[i] < 0 ? null : s.tileCity[i] }));
  save.cities = Object.fromEntries(s.cities.map((c) => [c.id, { id: c.id, owner: c.owner, founder: c.founder, name: c.name, pos: c.pos,
    population: c.population, food_stored: c.food, production_stored: c.prod, producing: c.producing, bought: c.bought,
    buildings: c.buildings, hp: c.hp, grown_tiles: c.grownTiles, tiles_claimed: c.tilesClaimed,
    is_capital: c.isCapital, founded_turn: c.foundedTurn, resistance: c.resistance }]));
  save.next_city_id = s.nextCityId;
  return JSON.stringify(save);
}

for (const withCity of [false, true]) it.skipIf(!available).each(['India', 'Byzantium', 'Athens'] as const)(`pays the seeded ruin reward and its consequences (city ${withCity}): %s`, (faction) => {
  // The seed fixes each ruin's reward. Population needs a city, so a finder without one gets Gold instead.
  const grows = withCity ? 'Population' : 'Gold';
  for (const [seed, kind] of [[0, 'Science'], [1, grows], [6, grows], [9, 'Science'], [16, 'FreeScout'], ['18446744073709551615', 'Gold']] as const) {
    const s = explorationFixture();
    s.setup.seed = String(seed); blankMap(s, 'Plains'); s.ruin.fill(0);
    s.players[0].faction = faction; s.setup.players[0].faction = faction;
    s.players[1].isHuman = true; s.setup.players[1].is_human = true;
    // One plain step, with the seeded finder fixed to id 0 in both saves.
    const at = fromOffset(4, 4); s.ruin[idxOf(s, at)] = 1;
    for (const p of s.players) p.explored.fill(0);
    s.knownOwner = {}; s.knownCities = {}; s.knownRuins = {};
    refreshVision(s);
    // Without a city the finder is eliminated at turn end, after the ruin pays out.
    if (!withCity) {
      const home = s.cities.find((c) => c.owner === 0)!;
      s.cities = s.cities.filter((c) => c !== home);
      s.owner[idxOf(s, home.pos)] = -1; s.tileCity[idxOf(s, home.pos)] = -1;
    }
    if (withCity) {
      const pos = fromOffset(2, 4);
      // Home replaces our keep-alive city on the same tile; the rival keeps its own.
      const id = s.cities.find((c) => c.owner === 0)!.id;
      s.cities = [{ id, owner: 0, founder: 0, name: 'Home', pos, population: 2, food: 0, prod: 0,
        producing: { kind: 'Unit', unit: 'Scout' }, bought: null, buildings: [], hp: 200, grownTiles: [],
        tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0 }, ...s.cities.filter((c) => c.owner !== 0)];
      for (const h of within(pos, 1)) { s.owner[idxOf(s, h)] = 0; s.tileCity[idxOf(s, h)] = id; }
      s.players[0].gold = 20; s.players[0].science = 20; s.players[0].research = 'BronzeWorking';
      refreshVision(s);
    }
    const fixtureClient = new FixtureClient(); fixtureClient.load(JSON.stringify(s));
    core.load(ruinCoreSave(s));
    const order = { type: 'MoveUnit', unit: 0, to: at } as const;
    const a = fixtureClient.endTurn({ 0: [order], 1: [] }); const b = core.endTurn({ 0: [order], 1: [] });
    const finds = (events: Event[]) => events.filter((e) => e.type === 'RuinExplored');
    expect(finds(a.events)).toEqual(finds(b.events));
    expect(finds(b.events)).toMatchObject([{ owner: 0, unit: 0, at, reward: { kind } }]);
    const found = finds(b.events)[0];
    expect(found.bonus_science).toBe(faction === 'Athens' ? 20 : undefined);
    const reward = found.reward;
    if (reward.kind === 'Gold') expect(reward).toMatchObject({ amount: 40, balance: s.players[0].gold + 40 });
    if (reward.kind === 'Population') expect(reward).toMatchObject({ city: s.cities[0].id, amount: 1, population: 3 });
    if (reward.kind === 'Science') {
      expect(reward.amount).toBe(25);
      expect(found.bonus_research).toBeUndefined();
      const r = reward.research;
      const gained = 25 + (found.bonus_science ?? 0);
      if (withCity) expect(r).toMatchObject({ tech: 'BronzeWorking', completes: r!.progress_before < r!.cost && r!.progress_before + gained >= r!.cost });
      else expect(r).toBeNull();
    } else if (faction === 'Athens' && withCity) {
      const r = found.bonus_research;
      expect(r).toMatchObject({ tech: 'BronzeWorking', completes: r!.progress_before < r!.cost && r!.progress_before + 20 >= r!.cost });
    } else {
      expect(found.bonus_research).toBeUndefined();
    }
    // The cityless finder is still paid, then eliminated at turn end with its free Scout.
    if (!withCity) for (const r of [a, b]) expect(r.events).toContainEqual(expect.objectContaining({ type: 'PlayerEliminated', player: 0 }));
    else if (reward.kind === 'FreeScout') {
      const id = reward.unit;
      const spawned = fixtureClient.view(0).units.find((u) => u.id === id)!;
      expect(distance(spawned.pos, at)).toBe(1);
      expect(core.view(0).units.find((u) => u.id === id)?.pos).toEqual(spawned.pos);
    }
  }
});

it.skipIf(!available)('pays Gold when Peace borders block every tile for a free Scout', () => {
  const s = explorationFixture();
  // Seed 15 fixes a free Scout in this ruin (rewards are set per ruin by the seed, rules 103).
  s.setup.seed = '15'; blankMap(s, 'Plains'); s.ruin.fill(0);
  s.players[1].isHuman = true; s.setup.players[1].is_human = true;
  const at = fromOffset(4, 4);
  s.ruin[idxOf(s, at)] = 1;
  for (const h of neighbors(at)) s.owner[idxOf(s, h)] = 1;
  refreshVision(s);
  const fixtureClient = new FixtureClient(); fixtureClient.load(JSON.stringify(s));
  core.load(coreFixture(s));
  const order = { type: 'MoveUnit', unit: 0, to: at } as const;
  const a = fixtureClient.endTurn({ 0: [order], 1: [] });
  const b = core.endTurn({ 0: [order], 1: [] });
  const finds = (events: Event[]) => events.filter((e) => e.type === 'RuinExplored');
  for (const r of [a, b]) expect(finds(r.events)).toMatchObject([{ reward: { kind: 'Gold', amount: 40 } }]);
  expect(fixtureClient.view(0).units.filter((u) => u.kind === 'Scout')).toHaveLength(1);
  expect(core.view(0).units.filter((u) => u.kind === 'Scout')).toHaveLength(1);
});
