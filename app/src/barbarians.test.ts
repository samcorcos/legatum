import { beforeAll, expect, it } from 'vitest';
import type { Event, Faction, PlayerView, UnitView } from './types';
import { BARBARIAN, campAt, CAMP_CLEAR_GOLD, ownerName } from './barbarians';
import { atWar } from './diplomacy';
import { enemyAt } from './commands';
import { neighbors } from './hex';
import { pointerIntent } from './map/intent';
import { contextFromViews, formatEvent, watcherContext, type ReportContext } from './format';
import { newLobby, buildSetup } from './lobby';
import { configFromLobby } from './staging';
import { playerColor, FACTION_PALETTE } from './theme';
import { bombardFixture } from './test/bombardFixture';
import { coreFixture } from './test/coreFixture';
import { FixtureClient, refreshVision } from './test/fixtureEngine';
import { loadWasmModule } from './wasmClient';

beforeAll(async () => { await loadWasmModule(); });

const unit = (id: number, owner: number, q: number, r: number, military = true) =>
  ({ id, owner, pos: { q, r }, military, kind: military ? 'Spearman' : 'Settler' }) as unknown as UnitView;
// Two empires at Peace, a barbarian Spearman and a remembered camp.
const view = {
  me: 0,
  team: 0,
  players: [{ id: 0, team: 0, name: 'Ana', faction: 'Byzantium' }, { id: 1, team: 1, name: 'Ben', faction: 'India' }],
  diplomacy: { legacy: false, relations: [{ a: 0, b: 1, state: 'Peace' }] },
  units: [unit(1, 0, 0, 0), unit(2, 1, 2, 0), unit(3, BARBARIAN, 4, 0)],
  cities: [],
  barbarian_camps: [{ pos: { q: 6, r: 0 }, visible: false }],
} as unknown as PlayerView;

it('barbarians are always at war, with no Declare War step, while a Peace neighbour is not', () => {
  expect(atWar(view, BARBARIAN)).toBe(true);
  expect(atWar(view, 1)).toBe(false);
  expect(enemyAt(view, { q: 4, r: 0 })).toEqual({ kind: 'unit', owner: BARBARIAN });
  expect(enemyAt(view, { q: 2, r: 0 })).toBeNull();
  expect(pointerIntent(view, view.units[0], { q: 4, r: 0 }, 'normal')).toBe('attack');
});

it('names and colors barbarians apart from every seat', () => {
  expect(ownerName(view, BARBARIAN)).toBe('Barbarians');
  expect(ownerName(view, 1)).toBe('India');
  expect(ownerName(view, 0)).toBe('You');
  expect(Object.values(FACTION_PALETTE).map((p) => p.color)).not.toContain(playerColor(BARBARIAN));
  expect(campAt(view, { q: 6, r: 0 })).toEqual({ pos: { q: 6, r: 0 }, visible: false });
  expect(campAt(view, { q: 5, r: 0 })).toBeNull();
});

it('pays the fixed Standard clearing reward', () => {
  expect(CAMP_CLEAR_GOLD).toBe(50);
});

const ctx: ReportContext = {
  me: 0,
  team: [0],
  playerName: (id) => (id === null ? 'nobody' : id === BARBARIAN ? 'Barbarians' : ['Ana', 'Ben'][id] ?? `E${id}`),
  unitKind: (id) => (id === 7 ? 'Spearman' : null),
  cityName: (id) => (id === 1 ? 'Tithe Station' : 'a city'),
  cityPos: (id) => (id === 1 ? { q: 2, r: 2 } : null),
};

it('drops the chase from a scout sighting when that scout died the same turn', () => {
  const spotted: Event = { type: 'BarbarianScoutSpotted', unit: 9, city: 1, owner: 0, at: { q: 4, r: 2 } };
  const killed = (unit: number): Event => ({ type: 'UnitDestroyed', unit, owner: BARBARIAN, unit_kind: 'Scout', at: { q: 4, r: 3 } });
  const dead = formatEvent(spotted, { ...ctx, events: [spotted, killed(9)] });
  expect(dead.text).toBe('A barbarian scout spotted Tithe Station but was destroyed before it got home.');
  expect(dead.weight).toBe(1);
  expect(dead.tone).not.toBe('bad');
  // Another scout died; this one is still on its way home.
  expect(formatEvent(spotted, { ...ctx, events: [spotted, killed(12)] })).toMatchObject({
    tone: 'bad', weight: 2, text: expect.stringContaining('Kill it before it reaches its camp'),
  });
});

it('reports camps, scouts, raids and clearing in the turn report', () => {
  expect(formatEvent({ type: 'BarbarianCampDiscovered', camp: 0, team: 0, at: { q: 6, r: 0 } }, ctx)).toMatchObject({
    category: 'discoveries', text: expect.stringContaining('Barbarian camp sighted'), details: [expect.stringContaining('50 Gold')],
  });
  expect(formatEvent({ type: 'BarbarianCampDiscovered', camp: 0, team: 0, at: { q: 6, r: 0 } }, { ...ctx, noGold: true }).details?.[0])
    .toContain('for 50 Food if you have an unoccupied city');
  // Discovery report uses campPrize through contextFromViews for Rome, Celtic teams, Inca and ordinary empires.
  const discovered = (faction: Faction, { teammate, illegal = false }: { teammate?: Faction; illegal?: boolean } = {}) => {
    const fx = bombardFixture();
    fx.fixture.setup.players[0].faction = faction;
    fx.fixture.players[0].faction = faction;
    if (teammate) {
      fx.fixture.setup.players[1].faction = teammate;
      fx.fixture.setup.players[1].team = 0;
      fx.fixture.players[1].faction = teammate;
      fx.fixture.players[1].team = 0;
      if (fx.fixture.diplomacy) {
        fx.fixture.diplomacy.relations = fx.fixture.diplomacy.relations.filter((r) => r.a !== 1 && r.b !== 1);
        if (fx.fixture.diplomacy.contacts) fx.fixture.diplomacy.contacts = fx.fixture.diplomacy.contacts.filter(([a, b]) => a !== 1 && b !== 1);
      }
    }
    refreshVision(fx.fixture);
    const client = new FixtureClient();
    client.load(coreFixture(fx.fixture));
    const v = client.view(0);
    const at = illegal ? neighbors(fx.ownPos)[0] : fx.campAt;
    return {
      v,
      at,
      detail: formatEvent({ type: 'BarbarianCampDiscovered', camp: 0, team: 0, at }, contextFromViews(null, v)).details[0],
    };
  };
  expect(discovered('Rome').detail).toBe(
    'Destroy its guard, then move any military unit except a Scout onto the camp to found a city there. Its scouts bring raiders to cities they find.',
  );
  expect(discovered('Rome', { illegal: true }).detail).toBe(
    'Destroy its guard, then move a military unit onto the camp for 50 Gold. Its scouts bring raiders to cities they find.',
  );
  expect(discovered('Celts').detail).toBe(
    "Destroy its guard, then move a military unit onto the camp to clear it. Barbarians don't attack you.",
  );
  expect(discovered('Rome', { teammate: 'Celts' }).detail).toBe(
    'Destroy its guard, then move a military unit onto the camp to clear it. Its scouts bring raiders to cities they find.',
  );
  expect(discovered('Inca').detail).toBe(
    'Destroy its guard, then move a military unit onto the camp for 50 Food if you have an unoccupied city. Its scouts bring raiders to cities they find.',
  );
  expect(discovered('India').detail).toBe(
    'Destroy its guard, then move a military unit onto the camp for 50 Gold. Its scouts bring raiders to cities they find.',
  );
  // A spectator still sees the neutral 50 Gold wording even when watching Rome.
  const romeWatch = discovered('Rome');
  expect(formatEvent({ type: 'BarbarianCampDiscovered', camp: 0, team: 0, at: romeWatch.at }, watcherContext(null, romeWatch.v)).details[0])
    .toBe('A military unit that moves onto the camp after its guard falls earns 50 Gold. Its scouts bring raiders to cities they find.');
  // A rival's reward whose city is out of sight: the amount, no city.
  expect(formatEvent({ type: 'BarbarianCampCleared', camp: 0, at: { q: 6, r: 0 }, by: 1, unit: 7, gold: 0, food: { food: 50 } }, ctx).text)
    .toMatch(/cleared a barbarian camp at this tile: \+50 Food$/);
  expect(formatEvent({ type: 'BarbarianScoutSpotted', unit: 9, city: 1, owner: 0, at: { q: 4, r: 2 } }, ctx)).toMatchObject({
    tone: 'bad', weight: 2, text: expect.stringContaining('Kill it before it reaches its camp'),
  });
  expect(formatEvent({ type: 'BarbarianRaidLaunched', camp: 0, city: 1, owner: 0, direction: 'north-east' }, ctx)).toMatchObject({
    at: { q: 2, r: 2 }, text: 'Barbarians from a camp to the north-east are set to raid Tithe Station',
  });
  expect(formatEvent({ type: 'BarbarianCampCleared', camp: 0, at: { q: 6, r: 0 }, by: 0, unit: 7, gold: 50 }, ctx).text)
    .toBe('Your Spearman cleared a barbarian camp at this tile: +50 Gold');
  expect(formatEvent({ type: 'BarbarianCampCleared', camp: 0, at: { q: 6, r: 0 }, by: 0, unit: 7, gold: 0, food: { city: 1, food: 50 } }, ctx).text)
    .toBe('Your Spearman cleared a barbarian camp at this tile: +50 Food in Tithe Station');
  expect(formatEvent({ type: 'BarbarianCampCleared', camp: 0, at: { q: 6, r: 0 }, by: 1, unit: null, gold: 0 }, ctx).text)
    .toBe("Ben's borders dispersed a barbarian camp at this tile");
  expect(formatEvent({ type: 'TilePillaged', raider: 0, unit: 7, unit_kind: 'Horseman', owner: 1, city: null, at: { q: 6, r: 0 }, improvement: 'Mine', gold: 0, healed: 0, food: { city: 1, food: 25 } }, ctx).text)
    .toContain('(+25 Food in Tithe Station)');
  expect(formatEvent({ type: 'SettlerCaptured', unit: 4, from: 0, to: BARBARIAN, at: { q: 1, r: 1 } }, ctx)).toMatchObject({
    text: 'Barbarians captured your Settler at this tile', tone: 'bad',
  });
  expect(formatEvent({ type: 'SettlerCaptured', unit: 4, from: BARBARIAN, to: 0, at: { q: 1, r: 1 } }, ctx).text)
    .toBe('You freed a captive Settler from the barbarians at this tile');
  const battle = formatEvent({
    type: 'Battle', attacker: 11, attacker_owner: BARBARIAN, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Spearman' }, at: { q: 1, r: 0 },
    attacker_strength: { total: 20, parts: [['Spearman', 20]] }, defender_strength: { total: 20, parts: [['Spearman', 20]] },
    damage_to_attacker: 30, damage_to_defender: 30, attacker_roll: 100, defender_roll: 100, attacker_hp_after: 70, defender_hp_after: 70, ranged: false, meeting: false,
  }, { ...ctx, unitKind: (id) => (id === 11 ? 'Spearman' : id === 7 ? 'Spearman' : null) });
  expect(battle.text.startsWith('Barbarian Spearman attacked your Spearman')).toBe(true);
  expect(battle.tone).toBe('bad');
});

it('every new game has barbarians on: no setting, and default rooms keep their old shape', () => {
  expect(buildSetup(newLobby('solo', '42')).barbarians).toBe(true);
  expect(buildSetup(newLobby('host', '42')).barbarians).toBe(true);
  expect('barbarians' in configFromLobby(newLobby('host', '42'))).toBe(false);
});
