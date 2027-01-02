import { describe, expect, it } from 'vitest';
import { copyIssuesIn } from './test/textArtifacts';
import { FixtureClient } from './test/fixtureEngine';
import { tileIndex } from './hex';
import type { Event, Faction, PlayerView, ProductionItem, UnitKind } from './types';
import { BUILDING_KINDS, itemName, TECHS, UNIT_KINDS } from './data';
import {
  keepTurns,
  contextFromViews,
  filterLines,
  formatBreakdown,
  formatEvent,
  formatEvents,
  lineSegments,
  MOVE_STOPPED_PREFIX,
  PEACE_BLOCK_PREFIX,
  PEACE_CITY_REASON,
  OUTMATCHED_PREFIX,
  ENEMIES_IN_THE_WAY,
  groupLines,
  movementPaths,
  plainOrderError,
  settlerSiteLines,
  upkeepText,
  type ReportContext,
} from './format';

const ctx: ReportContext = {
  me: 0,
  team: [0, 1],
  playerName: (id) => (id === null ? 'nobody' : ['Ana', 'Ben', 'Hollow Crown', 'Saint Veyra'][id] ?? `E${id}`),
  unitKind: (id) => (id === 7 ? 'Spearman' : id === 9 ? 'Scout' : null),
  cityName: (id) => (id === 1 ? 'Tithe Station' : 'Somewhere'),
  cityPos: (id) => (id === 1 ? { q: 2, r: 2 } : null),
};

it('makes the verb and the possessive agree with a people named in the plural', () => {
  const empireOf = (id: number) => (id === 2 ? 'Mongols' : 'Rome');
  const named = { ...ctx, empireOf };
  const text = (e: Event, c: ReportContext = named) => formatEvent(e, c).text;
  const raze = (owner: number): Event => ({ type: 'CityRazeTick', city: 1, owner, from: 0, at: { q: 2, r: 2 }, population_left: 2, gold: 0 });
  expect(text(raze(2))).toMatch(/^The Mongols are razing/);
  expect(text(raze(3))).toContain('Rome is razing');
  expect(text({ type: 'CapitalLost', player: 2, capital: 1, name: 'Karakorum' })).toBe('The Mongols no longer hold the original capital Karakorum: −1 VP');
  expect(text({ type: 'CapitalLost', player: 3, capital: 1, name: 'Roma' })).toBe('Rome no longer holds the original capital Roma: −1 VP');
  expect(text({ type: 'CapitalLost', player: 0, capital: 1, name: 'Roma' })).toBe('You no longer hold the original capital Roma: −1 VP');

  const war = { a: 1, b: 3, state: 'War' as const, effective_turn: 12, guarantee_until: 0, version: 2, security: null, war_id: 1, declarers: [1] };
  const teams = { ...ctx, teamId: 0, empireName: (t: number) => ({ 1: 'Mongols', 2: 'Athens', 3: 'Sparta' }[t] ?? `Team ${t}`) };
  expect(text({ type: 'WarJoined', team: 2, ally: 1, relation: { ...war, a: 2, declarers: [2] } }, teams)).toContain("Athens joined the Mongols' war on Sparta");
  expect(text({ type: 'WarJoined', team: 1, ally: 4, relation: war }, teams)).toContain("The Mongols joined Team 4's war on Sparta");
});

it('says "the" before a people in diplomacy and victory lines, with the verb still plural', () => {
  const names: Record<number, string> = { 1: 'Mongols', 2: 'Rome', 3: 'Inca', 4: 'Celts & Rome' };
  const c: ReportContext = { ...ctx, teamId: 0, teamPlayers: (t) => [t], empireName: (t) => names[t], teamName: (t) => (t === 0 ? 'you' : names[t]) };
  const text = (e: Event) => formatEvent(e, c).text;
  const call = { id: 1, ally: 1, team: 0, target: 3, respond_by: 9 } as unknown as Extract<Event, { type: 'CallToArms' }>['call'];
  expect(text({ type: 'CallToArms', call })).toBe('The Mongols call you to arms against the Inca · answer by turn 9');
  expect(text({ type: 'CallToArms', call: { ...call, ally: 2 } })).toBe('Rome calls you to arms against the Inca · answer by turn 9');
  expect(text({ type: 'CallToArms', call: { ...call, ally: 4 } })).toBe('The Celts and Rome call you to arms against the Inca · answer by turn 9');
  expect(text({ type: 'GameWon', team: 1, reason: '' } as unknown as Event)).toMatch(/^The Mongols win/);
  expect(text({ type: 'GameWon', team: 2, reason: '' } as unknown as Event)).toMatch(/^Rome wins/);
  expect(text({ type: 'VictoryHoldBroken', team: 3, vp: 9, target: 10, turns_held: 1 } as unknown as Event)).toMatch(/^The Inca's hold on 10 VP/);
  const peace = { a: 0, b: 1, state: 'Peace', effective_turn: 5, guarantee_until: 15, version: 1, security: null, declarers: [] };
  expect(text({ type: 'PeaceEstablished', relation: peace } as unknown as Event)).toBe('Peace: you and the Mongols · begins turn 5');
  expect(text({ type: 'PeaceEstablished', relation: { ...peace, a: 4, b: 3 } } as unknown as Event)).toBe('Peace: the Celts and Rome, and the Inca · begins turn 5');
  const offer = { id: 7, kind: 'Trade', from: 1, to: 2, proposer: 1, created_turn: 2, respond_by: 4, relation_version: 0, gold: 40 };
  expect(text({ type: 'ProposalCreated', proposal: offer } as unknown as Event)).toContain('from the Mongols to Rome · the Mongols offer 40 Gold');
});

it('says what a world market trade cost or brought', () => {
  const c: ReportContext = { ...ctx, team: [0], empireOf: (id) => ['Switzerland', 'India'][id] };
  const text = (e: Event) => formatEvent(e, c).text;
  expect(text({ type: 'MarketBought', player: 1, kind: 'Iron', amount: 50, gold: 315 })).toBe('India bought 50 Iron for 315 Gold');
  expect(text({ type: 'MarketBought', player: 1, kind: 'Iron', amount: 50, gold: 315, standing: true })).toBe('India\'s every-turn purchase bought 50 Iron for 315 Gold');
  const sold = (standing: number) => text({ type: 'MarketSold', player: 0, kind: 'Iron', amount: 40, gold: 120, standing });
  expect(sold(0)).toBe('You sold 40 Iron for 120 Gold');
  expect(sold(40)).toBe('Your every-turn sale sold 40 Iron for 120 Gold');
  expect(sold(30)).toBe('You sold 40 Iron for 120 Gold. Your every-turn sale made up 30 of them.');
});

it('says "the" before a people in lines about its cities and units', () => {
  const c: ReportContext = { ...ctx, team: [0], empireOf: (id) => ['Switzerland', 'Mongols', 'Inca', 'Rome'][id] };
  const text = (e: Event) => formatEvent(e, c).text;
  const captured = { type: 'CityCaptured', city: 1, from: 1, to: 0 } as unknown as Event;
  expect(text(captured)).toMatch(/^You captured Tithe Station from the Mongols/);
  expect(text({ ...captured, from: 0, to: 2 } as Event)).toMatch(/^The Inca captured Tithe Station from you/);
  expect(text({ type: 'UnitDestroyed', unit: 7, owner: 1, unit_kind: 'Spearman', at: { q: 2, r: 2 } } as unknown as Event)).toMatch(/^The Mongols' Spearman was destroyed/);
  expect(text({ type: 'CityFounded', city: 1, owner: 3, name: 'Roma', at: { q: 2, r: 2 } } as unknown as Event)).toBe('Rome founded Roma');
});

it('gives a people named in the plural a plural verb when it is eliminated', () => {
  const empireOf = (id: number) => (id === 2 ? 'Aztecs' : 'Rome');
  expect(formatEvent({ type: 'PlayerEliminated', player: 2 }, { ...ctx, empireOf }).text).toBe('The Aztecs have been eliminated');
  expect(formatEvent({ type: 'PlayerEliminated', player: 3 }, { ...ctx, empireOf }).text).toBe('Rome has been eliminated');
  expect(formatEvent({ type: 'PlayerEliminated', player: 3, rebels: 3 }, { ...ctx, empireOf }).text).toBe('Rome has been eliminated and 3 of its units became barbarian rebels');
  expect(formatEvent({ type: 'PlayerEliminated', player: 2, rebels: 1 }, { ...ctx, empireOf }).text).toBe('The Aztecs have been eliminated and 1 of their units became a barbarian rebel');
});

it('reports the capture resistance', () => {
  const report = formatEvent({ type: 'CityCaptured', city: 1, from: 2, to: 0 }, ctx);
  expect(report.details.join(' ')).toContain('resists for 6 turns');
});

it('says a city retaken by its founder came home with its full population (#2105)', () => {
  const home = formatEvent({ type: 'CityCaptured', city: 1, from: 2, to: 0 }, { ...ctx, cityFounder: () => 0 });
  expect(home.text).toBe('You retook Tithe Station from Hollow Crown with its full population');
  expect(home.details.join(' ')).toBe('It resists for 6 turns (no output).');
  expect(home.details.join(' ')).not.toContain('loses half');
  const taken = formatEvent({ type: 'CityCaptured', city: 1, from: 2, to: 0 }, { ...ctx, cityFounder: () => 2 });
  expect(taken.text).not.toContain('full population');
  expect(taken.details.join(' ')).toContain('loses half its population');
});

it('says a city an army occupies makes nothing until Peace, not for a number of turns (#4547)', () => {
  const taken = formatEvent({ type: 'CityCaptured', city: 1, from: 2, to: 0 }, { ...ctx, cityFounder: () => 2, cityOccupied: () => true });
  expect(taken.details.join(' ')).toContain('It makes nothing until Peace.');
  expect(taken.details.join(' ')).not.toMatch(/6 turns/);
});

it('promises no resistance for a captured city that goes home the same turn (#4547)', () => {
  const capture = { type: 'CityCaptured', city: 1, from: 2, to: 0 } as Event;
  const settled = { type: 'WarSettled', ceded: [], returned: [{ city: 1 }] } as unknown as Event;
  const freed = { type: 'CityLiberated', city: 1, from: 0, to: 2, at: { q: 2, r: 2 } } as Event;
  for (const back of [settled, freed]) {
    expect(formatEvent(capture, { ...ctx, events: [capture, back] }).details.join(' ')).not.toMatch(/resists|makes nothing/);
  }
});

it('reports the Athenian capture reward as a public technology gain', () => {
  const report = formatEvent({ type: 'AthensCityCaptured', city: 1, from: 2, to: 0 },
    { ...ctx, cityName: () => 'Delphi' });
  expect(report).toMatchObject({ category: 'science', tone: 'good', text: 'Captured Delphi from Athens: you gain one free technology. Choose it.' });
  expect(report.details.join(' ')).toContain('The captor chooses any technology whose prerequisites it has met.');
});

it('reports a same-empire handoff as one city line with the tile count', () => {
  const context = { ...ctx, cityName: (id: number) => id === 27 ? 'Sparta Colony 11' : 'Shizuoka' };
  const report = formatEvent({ type: 'TilesReassigned', from: 11, to: 27, owner: 0,
    tiles: [{ q: 12, r: 11 }, { q: 11, r: 11 }] }, context);
  expect(report).toMatchObject({ category: 'cities', tone: 'good', at: { q: 12, r: 11 },
    text: 'Sparta Colony 11 took over 2 tiles from Shizuoka so it can work them' });
});

it('reports the Gold actually seized from a Swiss capture', () => {
  const report = formatEvent({ type: 'CityCaptured', city: 1, from: 2, to: 0, bounty: 168 }, ctx);
  expect(report.text).toContain('168 Gold');
});

it.each([
  ['Athens', { kind: 'Building', building: 'Library' }, 'Lyceum'],
  ['Germany', { kind: 'Building', building: 'Forge' }, 'Ruhr Foundry'],
  ['India', { kind: 'Building', building: 'Market' }, 'Revenue Office'],
  ['Mongols', { kind: 'Unit', unit: 'Knight' }, 'Keshig'],
  ['Mongols', { kind: 'Unit', unit: 'Horseman' }, 'Horseman'],
  ['Sparta', { kind: 'Unit', unit: 'Spearman' }, 'Spartan Hoplite'],
  ['Byzantium', { kind: 'Unit', unit: 'Pikeman' }, 'Tagmatic Soldier'],
] as [Faction, ProductionItem, string][])(
  'names %s production, purchases and losses for the event owner', (faction, item, name) => {
    const context = { ...ctx, playerFaction: (id: number): Faction => id === 2 ? faction : 'Switzerland' };
    for (const event of [
      { type: 'ProductionCompleted', city: 1, owner: 2, item },
      { type: 'ItemBought', city: 1, owner: 2, item, gold: 80 },
      item.kind === 'Unit'
        ? { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: item.unit, at: { q: 2, r: 2 } }
        : { type: 'BuildingDismantled', city: 1, owner: 2, building: item.kind === 'Building' ? item.building : 'Granary', reason: 'captured duplicate' },
    ] as Event[]) expect(formatEvent(event, context).text).toContain(name);
  },
);

it('names the tile an improvement was built on, by bearing, never coordinates', () => {
  const item: ProductionItem = { kind: 'Improvement', improvement: 'Mine', tile: { q: 3, r: 2 } };
  const completed = formatEvent({ type: 'ProductionCompleted', city: 1, owner: 0, item }, ctx);
  expect(completed.text).toMatch(/^Tithe Station completed Mine, 1\u00a0tile\u00a0(NE|E|SE|SW|W|NW|N|S)$/);
  expect(completed.text).not.toMatch(/\d,/);
  expect(formatEvent({ type: 'ItemBought', city: 1, owner: 0, item, gold: 80 }, ctx).text).toMatch(/bought Mine, 1\u00a0tile\u00a0.* for 80 Gold/);
});

it('reports Walls fortification upgrades by upgrade count and distinguishes repair at the cap', () => {
  const item: ProductionItem = { kind: 'Building', building: 'UpgradeWalls' };
  const firstUpgradeCtx: ReportContext = {
    ...ctx,
    cityWallsLevel: () => 5,
    cityWallsUpgrades: (_id, when) => (when === 'before' ? 0 : 1),
  };
  expect(formatEvent({ type: 'ProductionCompleted', city: 1, owner: 0, item }, firstUpgradeCtx).text)
    .toBe('Tithe Station fortified its Walls (+10%)');
  expect(formatEvent({ type: 'ItemBought', city: 1, owner: 0, item, gold: 480 }, firstUpgradeCtx).text)
    .toBe('Tithe Station bought Upgrade Walls (+10%) for 480 Gold');
  const repairCtx: ReportContext = {
    ...ctx,
    cityWallsLevel: () => 5,
    cityWallsUpgrades: () => 5,
  };
  expect(formatEvent({ type: 'ProductionCompleted', city: 1, owner: 0, item }, repairCtx).text)
    .toBe('Tithe Station repaired its Walls');
});

const battle: Event = {
  type: 'Battle',
  attacker: 7,
  attacker_owner: 0,
  defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Scout' },
  at: { q: 3, r: 1 },
  attacker_strength: { total: 20, parts: [['Spearman', 20]] },
  defender_strength: { total: 8, parts: [['Scout', 5], ['Hills terrain', 5], ['Wounded', -2]] },
  damage_to_attacker: 12,
  damage_to_defender: 55,
  attacker_roll: 104,
  defender_roll: 96,
  attacker_hp_after: 88,
  defender_hp_after: 0,
  ranged: false,
  meeting: false,
};

describe('victory reports', () => {
  const viewer: ReportContext = { ...ctx, teamId: 0, empireName: () => 'India' };

  it.each([
    ['AI 2 held 13 of 12 VP for 7 turns', 'India wins by holding 13 of 12 VP for 7 turns'],
    ['AI 2 is the last team standing', 'India wins as the last team standing'],
    ["AI 2 holds the last capital: every rival's capital has fallen", 'India wins by holding the last capital'],
    ['AI 2 has the most VP (8) at the turn limit', 'India wins with the most VP (8) at the turn limit'],
    ['AI 2 held 10 of 10 VP for 10 turns in another mode', 'India wins'],
  ])('names the winning empire once for %s', (reason, text) => {
    expect(formatEvent({ type: 'GameWon', team: 2, reason }, viewer)).toMatchObject({ text, tone: 'bad' });
  });

  it.each([['Mongols', 'The Mongols win'], ['Rome & Sparta', 'Rome and Sparta win'], ['Rome', 'Rome wins']])('the verb agrees with %s', (name, wins) => {
    expect(formatEvent({ type: 'GameWon', team: 2, reason: 'AI 2 is the last team standing' }, { ...viewer, empireName: () => name }).text)
      .toBe(`${wins} as the last team standing`);
  });

  it('addresses the viewer and their team without repeating seat names', () => {
    expect(formatEvent({ type: 'GameWon', team: 0, reason: 'Player 1 held 10 of 10 VP for 10 turns' }, viewer).text)
      .toBe('You win by holding 10 of 10 VP for 10 turns');
    const team = { ...viewer, teamPlayers: () => [0, 1] };
    expect(formatEvent({ type: 'GameWon', team: 0, reason: 'Ana B. & Ben is the last team standing' }, team).text)
      .toBe('Your team wins as the last team standing');
  });

  it('keeps the reason for a draw', () => {
    expect(formatEvent({ type: 'GameDrawn', reason: 'tied at the turn limit' }, viewer).text)
      .toBe('The game ends in a draw: tied at the turn limit');
  });
});

describe('Alliance reports', () => {
  // Team 0 is the viewer's (Ana & Ben); team 2 is Hollow Crown.
  const allianceCtx: ReportContext = { ...ctx, teamId: 0, treatyKind: () => 'Alliance',
    teamPlayers: (t) => (t === 0 ? [0, 1] : [t]), empireName: (t) => `Team ${t}`, allianceUpkeep: (t) => (t === 2 ? 4 : undefined) };
  const relation = { a: 0, b: 2, state: 'Alliance' as const, effective_turn: 3, guarantee_until: 0, version: 1,
    war_id: null, declarers: [], security: { id: 7, started_turn: 3, protected_until: 13 } };

  it('names the signing, upkeep and the protected window', () => {
    const event: Event = { type: 'TreatyActivated', relation };
    const report = formatEvent(event, allianceCtx);
    // Named by the other empire, never by the internal treaty id.
    expect(report.text).toBe('Alliance with Team 2 signed · begins turn 3');
    expect(formatEvent(event, { ...allianceCtx, teamId: 5 }).text).toBe('Alliance between Team 0 and Team 2 signed · begins turn 3');
    expect(report.details).toEqual([
      'Allies defend each other at once, and each ally chooses whether to join the other’s wars. They share sight and can cross each other’s borders.',
      'You pay 4 Gold a turn.',
      'Neither pays while either ally is at War with an empire close to winning.',
      'Protected until turn 13: leaving before then costs 120 Gold and is a betrayal.',
    ]);
    // The Inca use no Gold: they pay no upkeep, and can't buy their way out.
    expect(formatEvent(event, { ...allianceCtx, noGold: true }).details.slice(1)).toEqual([
      'You pay no upkeep.', 'Protected until turn 13: leaving is unavailable until then, and declaring War is a betrayal.']);
    // An Alliance between others costs you nothing, so no price is told.
    expect(formatEvent(event, { ...allianceCtx, teamId: 5 }).details.join(' ')).not.toMatch(/pay|Gold/);
  });

  it('reports Gold payments as a cost for the payer', () => {
    const payment: Event = { type: 'TreatyPayment', player: 0, gold: 30, cause: 'Alliance breach', treaty_id: 7, effective_turn: 3 };
    const mine = formatEvent(payment, allianceCtx);
    expect(mine.text).toBe('Paid 30 Gold: Alliance breach');
    expect(mine).toMatchObject({ category: 'economy', tone: 'bad', players: [0] });
    const teammate = formatEvent({ ...payment, player: 1, gold: 60 }, allianceCtx);
    expect(teammate.text).toBe('Ben paid 60 Gold: Alliance breach');
    expect(teammate.tone).toBe('bad');
  });

  it('names who left the Alliance, coloured from the viewer\'s side', () => {
    const ended = (reason: string): Event => ({ type: 'TreatyEnded', treaty_id: 7, a: 0, b: 2, effective_turn: 20, reason });
    const theyLeft = formatEvent(ended('Hollow Crown left the Alliance'), allianceCtx);
    expect(theyLeft.text).toBe('Team 2 left the Alliance with you · turn 20');
    expect(theyLeft.tone).toBe('bad');
    const youLeft = formatEvent(ended('Ana & Ben left the Alliance'), allianceCtx);
    expect(youLeft.text).toBe('You left the Alliance with Team 2 · turn 20');
    expect(youLeft.tone).toBe('neutral');
    expect(formatEvent(ended('Team eliminated'), allianceCtx).text).toBe('Alliance with Team 2 ended turn 20: Team eliminated');
  });

  it('reports leaving early with its Gold cost: bad for the leaver and for the one left', () => {
    const breach: Event = { type: 'TreatyBreached', treaty_id: 7, by: 0, with: 2, player: 0, cost: 60, effective_turn: 8 };
    const mine = formatEvent(breach, allianceCtx);
    expect(mine.text).toBe('You broke the Alliance with Team 2 early · 60 Gold · turn 8');
    expect(mine.tone).toBe('bad');
    expect(mine.details).toEqual(['Leaving within 10 turns of signing costs the leaver 60 Gold.']);
    // Broken against you: "with you", never the breaker's own name twice.
    const against = formatEvent({ ...breach, by: 2, with: 0, player: 2 }, allianceCtx);
    expect(against.text).toBe('Hollow Crown broke the Alliance with you early · 60 Gold · turn 8');
    expect(against.tone).toBe('bad');
    expect(formatEvent({ ...breach, by: 2, with: 3, player: 2 }, allianceCtx).tone).toBe('neutral');
  });

  it('reports a betrayal and how long the betrayed team refuses an Alliance', () => {
    const betrayed = (by: number, against: number): Event => ({ type: 'AllianceBetrayed', betrayal: { by, against, turn: 52, until: 72 } });
    const onYou = formatEvent(betrayed(2, 0), allianceCtx);
    expect(onYou.text).toBe("Team 2 betrayed you: you won't ally with them until turn 72");
    expect(onYou).toMatchObject({ category: 'diplomacy', tone: 'bad', empire: 2, weight: 2 });
    expect(onYou.details).toEqual(["Leaving an Alliance within 10 turns of signing or declaring war on an ally is a betrayal. So is choosing war against a former ally within 10 turns of leaving, or declaring war on an empire while paying it Gold each turn. The betrayed team won't ally with the betrayer for 20 turns."]);
    const byYou = formatEvent(betrayed(0, 2), allianceCtx);
    expect(byYou.text).toBe("You betrayed Team 2: Team 2 won't ally with you until turn 72");
    expect(byYou.tone).toBe('bad');
    const others = formatEvent(betrayed(2, 3), allianceCtx);
    expect(others.text).toBe("Team 2 betrayed Team 3: Team 3 won't ally with them until turn 72");
    expect(others.tone).toBe('neutral');
  });

  it('reports a bought tile with its Gold price', () => {
    const bought: Event = { type: 'TileBought', city: 1, owner: 0, tile: { q: 3, r: 2 }, gold: 40 };
    expect(formatEvent(bought, allianceCtx)).toMatchObject({ text: 'Tithe Station bought a tile for 40 Gold', category: 'economy', tone: 'neutral', at: { q: 3, r: 2 } });
    expect(formatEvent({ ...bought, owner: 2 }, allianceCtx).text).toBe("Hollow Crown's city Tithe Station bought a tile for 40 Gold");
  });

  it('tells the loser of a same-turn tile purchase who got the tile and the rule that decided it', () => {
    const lost: Event = { type: 'TileBuyLost', city: 1, owner: 0, tile: { q: 3, r: 2 }, winner: 2, winner_city: 9, rule: 'Closer' };
    expect(formatEvent(lost, allianceCtx)).toMatchObject({
      text: 'Your tile purchase near Tithe Station failed: Hollow Crown bought it the same turn, and its city is closer.',
      category: 'economy', tone: 'bad', weight: 2, at: { q: 3, r: 2 }, details: ['You keep your Gold and can buy another tile next turn.'],
    });
    expect(formatEvent({ ...lost, rule: 'Larger' }, allianceCtx).text).toMatch(/and its city is just as close but larger\.$/);
    expect(formatEvent({ ...lost, rule: 'Older' }, allianceCtx).text).toMatch(/and its city is just as close and as large, but older\.$/);
    expect(formatEvent({ ...lost, rule: 'Draw' }, allianceCtx).text).toMatch(/and a random draw broke an exact tie\.$/);
    // A teammate's loss to you: third person for them, "your city" for you, no advice.
    expect(formatEvent({ ...lost, owner: 1, winner: 0 }, allianceCtx)).toMatchObject({
      text: expect.stringMatching(/tile purchase near Tithe Station failed: you bought it the same turn, and your city is closer\.$/), details: [],
    });
  });
});

describe('split counterattack reports', () => {
  const at = { q: 2, r: 2 };
  const context: ReportContext = { ...ctx, place: () => 'Tessitura',
    unitKind: (id: number) => ([7, 8, 10].includes(id) ? 'Spearman' : id === 11 ? 'Pikeman' : id === 9 ? 'Spearman' : null),
    playerFaction: (id: number) => (id === 0 ? 'Sparta' : 'India') };
  const assault = (attackers: number[], taken: number[], hpAfter: number, defender: Extract<Event, { type: 'Battle' }>['defender']) =>
    attackers.map((attacker, i): Event => ({ ...battle, attacker, at, defender,
      damage_to_attacker: taken[i], damage_to_defender: 15, defender_hp_after: hpAfter, attacker_hp_after: 100 - taken[i] }));
  const spearman = { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Spearman' } as const;

  it('names the defender once, by place, and only that line says destroyed', () => {
    const events = [...assault([7, 8, 10], [7, 7, 7], 0, spearman),
      { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Spearman', at } as Event];
    const lines = formatEvents(events, context);
    expect(lines.map((l) => l.text)).toEqual([
      "Hollow Crown's Spearman was destroyed at Tessitura in a combined assault by your 3 Spartan Hoplites. The attackers shared its counterattack: −7 each",
    ]);
    expect(lines[0].tone).toBe('good');
    expect(lines[0].details).toHaveLength(3);
  });

  it('shows the remainder going to one attacker and a defender that held', () => {
    const lines = formatEvents(assault([7, 11], [11, 10], 12, spearman), context);
    expect(lines.map((l) => l.text)).toEqual([
      "Hollow Crown's Spearman held at Tessitura (12 health left) against a combined assault by your Spartan Hoplite and Pikeman. The attackers shared its counterattack: −11, −10",
    ]);
  });

  const city = { kind: 'City', city: 1, owner: 2 } as const;
  const capture: Event = { type: 'CityCaptured', city: 1, from: 2, to: 0 };

  it('counts only attackers who took damage, keeping both hits in the details (#5073)', () => {
    const [held] = formatEvents(assault([7, 11], [24, 0], 63, city), context);
    expect(held.text).toBe('Tithe Station held (63 health left) against a combined assault by your Spartan Hoplite and Pikeman. Only one attacker took the counterattack: −24');
    expect(held.details).toEqual(['Your Spartan Hoplite dealt 15 and took 24.', 'Your Pikeman dealt 15 and took 0.']);
    const [fell] = formatEvents([...assault([7, 8], [0, 24], 0, city), capture], context);
    expect(fell.text).toBe('Tithe Station fell to a combined assault by your 2 Spartan Hoplites; the city was captured. Only one attacker took the counterattack: −24');
  });

  it('names the number of attackers who shared a reply when others took no damage', () => {
    const [line] = formatEvents(assault([7, 8, 10], [11, 0, 12], 12, spearman), context);
    expect(line.text).toBe("Hollow Crown's Spearman held at Tessitura (12 health left) against a combined assault by your 3 Spartan Hoplites. 2 of the 3 attackers shared its counterattack: −12, −11");
  });

  it('omits the counterattack sentence when nobody took damage', () => {
    const [held] = formatEvents(assault([7, 8], [0, 0], 63, city), context);
    expect(held.text).toBe('Tithe Station held (63 health left) against a combined assault by your 2 Spartan Hoplites');
    const [fell] = formatEvents([...assault([7, 8], [0, 0], 0, city), capture], context);
    expect(fell.text).toBe('Tithe Station fell to a combined assault by your 2 Spartan Hoplites; the city was captured');
  });

  it('reports a city that fell with its garrison in one combined line', () => {
    const events: Event[] = [...assault([7, 8, 10], [5, 5, 5], 0, city),
      { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Spearman', at },
      { type: 'CityCaptured', city: 1, from: 2, to: 0 }];
    const lines = formatEvents(events, context);
    expect(lines.map((l) => l.text)).toEqual([
      'Tithe Station fell to a combined assault by your 3 Spartan Hoplites; its garrison was destroyed and the city captured. The attackers shared its counterattack: −5 each',
    ]);
    expect(lines.some((l) => /\d+,\s*\d+/.test(l.text))).toBe(false);
  });

  it('keeps a lone attacker\'s line unchanged', () => {
    const lines = formatEvents([battle], ctx);
    expect(lines[0].text).not.toContain('combined');
  });
});

describe('event formatting', () => {
  it('never exposes CamelCase identifiers in player-facing event messages', () => {
    const at = { q: 1, r: 1 };
    const events: Event[] = [
      ...UNIT_KINDS.flatMap((unit): Event[] => [
        { type: 'ProductionCompleted', city: 1, owner: 0, item: { kind: 'Unit', unit } },
        { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: unit, at },
        { type: 'UnitUpgraded', unit: 7, owner: 0, to: unit, gold: 40 },
        { type: 'UnitPromoted', unit: 7, owner: 0, unit_kind: unit, level: 2, healed: 0, at },
      ]),
      ...BUILDING_KINDS.map((building): Event => ({ type: 'ProductionCompleted', city: 1, owner: 0, item: { kind: 'Building', building } })),
      ...TECHS.map((tech): Event => ({ type: 'TechResearched', player: 0, tech })),
    ];
    for (const event of events) {
      const formatted = formatEvent(event, ctx);
      expect([formatted.text, ...formatted.details].join(' ')).not.toMatch(/[a-z][A-Z]/);
    }
  });
  it('reports a promotion with its level and strength bonus, on the map', () => {
    const line = formatEvent({ type: 'UnitPromoted', unit: 7, owner: 0, unit_kind: 'Musketman', level: 3, healed: 0, at: { q: 4, r: 2 } }, { ...ctx, playerFaction: () => 'Sparta' });
    expect(line.text).toBe('Your Musketman was promoted to level 3 (+30% strength)');
    expect(line).toMatchObject({ category: 'combat', tone: 'good', at: { q: 4, r: 2 }, promotion: { level: 3, faction: 'Sparta' } });
    const healed = formatEvent({ type: 'UnitPromoted', unit: 7, owner: 0, unit_kind: 'Musketman', level: 3, healed: 11, at: { q: 4, r: 2 } }, { ...ctx, playerFaction: () => 'Sparta' });
    expect(healed.text).toBe('Your Musketman was promoted to level 3 (+30% strength, +11 health)');
  });
  it('reports bankruptcy disbands with the treasury shortfall', () => {
    const line = formatEvent({ type: 'UnitDisbanded', unit: 7, owner: 0,
      reason: 'Treasury ran dry, 3 Gold short of upkeep' }, ctx);
    expect(line.text).toBe('Your Spearman was disbanded: Treasury ran dry, 3 Gold short of upkeep');
    expect(line.tone).toBe('bad');
    expect(filterLines([line], 'mine', ctx)).toEqual([line]);
    expect(formatEvent({ type: 'UnitDisbanded', unit: 7, owner: 0, reason: 'Disbanded by order' }, ctx).text).toBe('Your Spearman was disbanded');
  });

  it('headlines a stopped move under Orders with what blocks it; ordinary blocks stay movement detail', () => {
    const stopped = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 },
      reason: `${MOVE_STOPPED_PREFIX}blocked by Saint Veyra's Scout at 2,1` }, ctx);
    expect(stopped).toMatchObject({ category: 'orders', text: "Your Spearman stopped and needs orders: blocked by Saint Veyra's Scout", tone: 'neutral' });
    expect(stopped.weight).toBeGreaterThan(0);
    // Core's map coordinates never reach the player: the tile is named by the nearest city.
    const nobody = { type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: `${MOVE_STOPPED_PREFIX}blocked at 32,18` } as const;
    expect(formatEvent(nobody, { ...ctx, place: () => '2 tiles W of Bern' }).text).toBe('Your Spearman stopped and needs orders: blocked 2 tiles W of Bern');
    expect(formatEvent(nobody, { ...ctx, place: () => 'Bern' }).text).toBe('Your Spearman stopped and needs orders: blocked at Bern');
    const once = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: 'enemy in the way' }, ctx);
    expect(once.category).toBe('movement');
  });

  it('distinguishes a continuing support order from one that has stopped', () => {
    const quiet = (reason: string) => formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0,
      at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason }, { ...ctx, ownCityAt: () => 'Bern' });
    const block = "blocked by Ana's Spearman, which did not move";
    expect(quiet(block).details).toEqual(['One more turn without support ends the order.']);
    expect(quiet(MOVE_STOPPED_PREFIX + block).details).toEqual(['Order it again while enemies can reach the city.']);
  });

  it('names a blocked move that asks for orders at once, in one neutral line, and leaves a wait alone (#4132)', () => {
    const waits = { ...ctx, needsOrders: (id: number) => id === 7 };
    const block = (reason: string, unit = 7): Event => ({ type: 'MoveBlocked', unit, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason });
    const urgent = { kind: 'stopped', label: 'Spearman stopped moving' };
    for (const [reason, why] of [
      ['confirmed route is blocked', 'the route you gave it is blocked'],
      ["blocked by Saint Veyra's Spearman, which stayed to attack", "blocked by Saint Veyra's Spearman, which stayed to attack"],
      ["Allied units can pass through Lyon but can't stop there.", "Allied units can pass through Lyon but can't stop there"],
    ]) expect(formatEvent(block(reason), waits)).toMatchObject({ category: 'orders', tone: 'neutral', weight: 2, urgent, text: `Your Spearman stopped at this tile and needs orders: ${why}` });
    // The order is gone, so the unit waits for a new one.
    expect(formatEvent(block('no route to the destination'), ctx)).toMatchObject({ category: 'orders', urgent });
    // Still on its way: it tries again next turn.
    for (const reason of ['enemy in the way', "blocked by Saint Veyra's Spearman, which did not move"]) expect(formatEvent(block(reason), ctx).urgent).toBeUndefined();
    // The second blocked turn has one line, the stop.
    const second = formatEvents([block('confirmed route is blocked'), block(`${MOVE_STOPPED_PREFIX}blocked by Saint Veyra's Scout at 2,1`)], waits);
    expect(second.map((l) => [l.text, l.urgent])).toEqual([["Your Spearman stopped and needs orders: blocked by Saint Veyra's Scout", urgent]]);
    // A blocked attack and its missed target are one stop.
    const missed: Event = { type: 'AttackPursuit', unit: 7, owner: 0, at: { q: 1, r: 1 }, target: 9, target_owner: 3, target_kind: 'Scout', target_at: { q: 4, r: 1 }, outcome: 'OutOfReach' };
    expect(formatEvents([block('confirmed route is blocked'), missed], waits).filter((l) => l.urgent)).toHaveLength(1);
    // Two units that step onto one tile: the one on a confirmed route asks.
    const bounce: Event = { type: 'Bounce', units: [7, 9], tile: { q: 2, r: 1 } };
    expect(formatEvent(bounce, waits)).toMatchObject({ category: 'orders', urgent, text: '2 units tried to enter this tile at once, so all stayed where they were. Your Spearman needs orders.' });
    expect(formatEvent(bounce, ctx)).toMatchObject({ category: 'movement' });
  });

  it('says when an attacker held because going round the enemies in front would walk it away', () => {
    const l = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: ENEMIES_IN_THE_WAY },
      { ...ctx, place: () => 'Bern' });
    expect(l).toMatchObject({ category: 'orders', weight: 2, tone: 'neutral', text: 'Your Spearman held: enemies block the way to Bern. Needs orders.' });
    expect(l.details).toEqual(['An attack never walks away from its target. Attack the enemy in the way, or give a new order.']);
    const near = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: ENEMIES_IN_THE_WAY },
      { ...ctx, place: () => '2 tiles NE of Bern' });
    expect(near.text).toBe('Your Spearman held: enemies block the way to its target, 2 tiles NE of Bern. Needs orders.');
    const unknown = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: ENEMIES_IN_THE_WAY },
      { ...ctx, place: () => null });
    expect(unknown.text).toBe('Your Spearman held: enemies block the way to its target. Needs orders.');
    const theirs = formatEvent({ type: 'MoveBlocked', unit: 9, owner: 3, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: ENEMIES_IN_THE_WAY },
      { ...ctx, place: () => 'Bern' });
    expect(theirs.weight).toBe(0);
    expect(theirs.details).toEqual([]);
  });

  it('reports an Outrider escape as the order result', () => {
    const reason = 'The Swiss Horseman rode away before your Spearman reached it.';
    const result = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason }, ctx);
    expect(result).toMatchObject({ category: 'orders', text: reason, tone: 'neutral', weight: 2 });
  });

  it('reports a pursued civilian sheltering in a city as the order result', () => {
    const reason = 'The Swiss Settler took shelter in a city before your Spearman reached it.';
    const result = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason }, ctx);
    expect(result).toMatchObject({ category: 'orders', text: reason, tone: 'neutral', weight: 2 });
  });

  it('G2: a move onto a unit of a team at Peace is an Orders headline naming it, never hidden movement', () => {
    const l = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 },
      reason: `${PEACE_BLOCK_PREFIX}Saint Veyra's Scout` }, ctx);
    expect(l).toMatchObject({ category: 'orders', weight: 2, text: "Your Spearman couldn't enter this tile: Saint Veyra's Scout is there and you're at Peace" });
  });

  it('a move onto a city of a team at Peace names the city, not core\'s reason', () => {
    const l = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: PEACE_CITY_REASON },
      { ...ctx, place: () => 'Lyon' });
    expect(l).toMatchObject({ category: 'orders', weight: 2, text: "Your Spearman couldn't enter Lyon: you're at Peace with its owner" });
    expect(l.details).toEqual(['A move never attacks at Peace. Declare War to attack, or give this unit a new order.']);
  });

  it("a teammate's unit kept out by Peace carries no advice, since you can't order it", () => {
    const l = formatEvent({ type: 'MoveBlocked', unit: 8, owner: 1, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: PEACE_CITY_REASON },
      { ...ctx, place: () => 'Lyon' });
    expect(l.text).toContain("couldn't enter Lyon: they're at Peace with its owner");
    expect(l.details).toEqual([]);
  });

  it('a civilian kept out by Peace is not told to attack', () => {
    const l = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: PEACE_CITY_REASON },
      { ...ctx, unitKind: () => 'Settler' });
    expect(l.details).toEqual(['Give this unit a new order.']);
  });

  it('a tile no unit could enter is named as a tile beside the nearest city, not as a distance', () => {
    const near = { ...ctx, place: () => '2 tiles W of Bern' };
    const l = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 }, reason: `${PEACE_BLOCK_PREFIX}Saint Veyra's Scout` }, near);
    expect(l.text).toMatch(/^Your Spearman couldn't enter the tile 2 tiles W of Bern: /);
    expect(formatEvent({ type: 'Bounce', units: [7, 9], tile: { q: 2, r: 1 } }, near).text)
      .toBe('2 units tried to enter the tile 2 tiles W of Bern at once, so all stayed where they were');
  });

  it('a unit outmatched for a tile by a stronger unit at Peace says who moved in and both strengths', () => {
    const l = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 },
      reason: `${OUTMATCHED_PREFIX}Saint Veyra's Hoplite is stronger (28 against 20) and moved in` }, ctx);
    expect(l).toMatchObject({ category: 'orders', weight: 2, tone: 'neutral',
      text: "Your Spearman couldn't enter this tile: Saint Veyra's Hoplite is stronger (28 against 20) and moved in" });
    expect(l.details[0]).toContain('keeps its order');
  });

  it("a rival's outmatched unit gets no advice to re-route it", () => {
    const l = formatEvent({ type: 'MoveBlocked', unit: 9, owner: 3, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 },
      reason: `${OUTMATCHED_PREFIX}your Spearman is stronger (28 against 20) and moved in` }, ctx);
    expect(l.details[0]).not.toContain('new route');
  });

  it('negative strengths in outmatched reasons use a true minus sign', () => {
    const l = formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 1, r: 1 }, toward: { q: 2, r: 1 },
      reason: `${OUTMATCHED_PREFIX}Saint Veyra's Hoplite is stronger (22 against -3) and moved in` }, ctx);
    expect(l.text).toBe("Your Spearman couldn't enter this tile: Saint Veyra's Hoplite is stronger (22 against −3) and moved in");
  });

  it('G2: attack pursuit outcomes say plainly what happened', () => {
    const base = { type: 'AttackPursuit' as const, unit: 7, owner: 0, at: { q: 1, r: 1 }, target: 9, target_owner: 3, target_kind: 'Scout' as const };
    const followed = formatEvent({ ...base, target_at: { q: 3, r: 1 }, outcome: 'Followed' }, ctx);
    expect(followed).toMatchObject({ category: 'orders', weight: 2,
      text: "Saint Veyra's Scout slipped away; your Spearman followed but couldn't reach it this turn. Needs orders." });
    expect(followed.details[0]).toContain('lasts one turn');
    // G18: an attack on a target out of this turn's reach ends too.
    expect(formatEvent({ ...base, target_at: { q: 4, r: 1 }, outcome: 'OutOfReach' }, ctx))
      .toMatchObject({ category: 'orders', weight: 2, text: "Your Spearman couldn't reach Saint Veyra's Scout at this tile this turn. Needs orders." });
    expect(formatEvent({ ...base, target_at: null, outcome: 'LostSight' }, ctx))
      .toMatchObject({ category: 'orders', text: "Saint Veyra's Scout slipped away; your Spearman lost sight of it and needs orders" });
    expect(formatEvent({ ...base, target_at: null, outcome: 'ChasedOutOfSight' }, { ...ctx, unitKind: (id) => (id === 7 ? 'Horseman' : ctx.unitKind(id)) }))
      .toMatchObject({ category: 'orders', weight: 2, at: base.at, text: "Your Horseman chased Saint Veyra's Scout out of sight without catching it. Needs orders." });
    expect(formatEvent({ ...base, target_at: { q: 3, r: 1 }, outcome: 'Attacked' }, ctx).text)
      .toBe("Saint Veyra's Scout slipped away; your Spearman followed and attacked it at this tile");
    expect(formatEvent({ ...base, target_at: { q: 2, r: 1 }, outcome: 'AwaitingWar' }, ctx).text)
      .toBe("Your Spearman will attack Saint Veyra's Scout at this tile when War starts next turn");
  });

  it('says why an order failed in the line itself', () => {
    const line = formatEvent({ type: 'OrderFailed', player: 0, reason: 'The game ended before diplomacy could activate' }, ctx);
    expect(line.text).toBe('Order failed: The game ended before diplomacy could activate');
    expect(line.tone).toBe('bad');
  });

  it('reports fog crossings without inventing a destination or animating across hidden steps', () => {
    const events: Event[] = [
      { type: 'UnitMoved', unit: 9, owner: 2, from: { q: 6, r: 5 }, to: { q: 7, r: 5 } },
      { type: 'UnitMoved', unit: 9, owner: 2, from: { q: 7, r: 5 }, to: null },
      { type: 'UnitMoved', unit: 9, owner: 2, from: null, to: { q: 5, r: 7 } },
      { type: 'MoveBlocked', unit: 9, owner: 2, at: null, toward: { q: 5, r: 7 }, reason: 'movement blocked' },
    ];
    const lines = formatEvents(events, ctx);
    expect(lines.map((l) => l.text)).toEqual([
      "Hollow Crown's Scout moved 1 tile, now at this tile",
      "Hollow Crown's Scout left sight at this tile",
      "Hollow Crown's Scout entered sight at this tile",
      "Hollow Crown's Scout was blocked beyond sight",
    ]);
    expect(lines[1].at).toEqual({ q: 7, r: 5 });
    expect(lines[3].at).toBeNull();
    expect(movementPaths(events).has(9)).toBe(false);
  });

  it('explains battles with the numbers that decided them', () => {
    const l = formatEvent(battle, { ...ctx, unitHpBefore: (id) => (id === 9 ? 55 : 100) });
    expect(l.category).toBe('combat');
    expect(l.text).toBe("Your Spearman attacked Hollow Crown's Scout at this tile: the Scout −55 health, your Spearman −12 health. The Scout was destroyed.");
    expect(l.hp).toEqual([{ text: '−55 health', tone: 'good' }, { text: '−12 health', tone: 'bad' }]);
    expect(l.details[0]).toBe('Strength 20 (Spearman 20) vs 8 (Scout 5, Hills terrain +5, Wounded −2)');
    expect(l.details[1]).toContain('Dealt 55, took 12.');
    expect(l.tone).toBe('good');
    expect(l.weight).toBe(2);
    expect(l.at).toEqual({ q: 3, r: 1 });
  });

  it('cities fire back: a city shot names the city and the damage, for both sides, under Combat', () => {
    const shot = { ...battle, attacker: { city: 1 }, attacker_owner: 0, damage_to_attacker: 0, defender_roll: 0,
      damage_to_defender: 14, defender_hp_after: 66, attacker_hp_after: 200, ranged: true,
      attacker_strength: { total: 16, parts: [['City', 10], ['Population', 6]] } } as Event;
    const mine = formatEvent(shot, ctx);
    expect(mine.category).toBe('combat');
    expect(mine.text).toBe("Tithe Station fired on Hollow Crown's Scout: −14 health (66 left)");
    expect(mine.details[0]).toBe('Strength 16 (City 10, Population +6) vs 8 (Scout 5, Hills terrain +5, Wounded −2)');
    expect(mine.details.join(' ')).toContain('fires at the enemy military unit with the least health within 2 tiles');
    expect(mine.tone).toBe('good');
    const theirs = formatEvent({ ...shot, attacker_owner: 2, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Spearman' } } as Event, ctx);
    expect(theirs.text).toBe("Hollow Crown's city Tithe Station fired on your Spearman: −14 health (66 left)");
    expect(theirs.tone).toBe('bad');
    // The arrow starts at the city.
    expect(mine).toMatchObject({ at: battle.type === 'Battle' ? battle.at : null, from: { q: 2, r: 2 }, hp: [{ text: '−14 health', tone: 'good' }] });
    expect(theirs.hp).toEqual([{ text: '−14 health', tone: 'bad' }]);
  });

  it('distinguishes health lost to city fire from the full damage of the shot', () => {
    const shot = { ...battle, attacker: { city: 1 }, attacker_owner: 2, ranged: true, damage_to_attacker: 0,
      defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Spearman' }, damage_to_defender: 57, defender_hp_after: 0 } as Event;
    const hit = formatEvent(shot, { ...ctx, unitHpBefore: (id) => id === 7 ? 3 : null });
    expect(hit.text).toBe("Hollow Crown's city Tithe Station fired on your Spearman: −3 health, destroyed");
    expect(hit.hp).toEqual([{ text: '−3 health', tone: 'bad' }]);
    expect(hit.details).toContain("Dealt 57 damage. The target couldn't hit back.");
    const survived = formatEvent({ ...shot, damage_to_defender: 40, defender_hp_after: 60 } as Event, ctx);
    expect(survived.text).toContain('−40 health (60 left)');
  });

  it('omits an unknown loss on a kill, including when two cities hit the same unit', () => {
    const shot = { ...battle, attacker: { city: 1 }, attacker_owner: 0, ranged: true, damage_to_attacker: 0,
      damage_to_defender: 14, defender_hp_after: 0 } as Event;
    const known = { ...ctx, unitHpBefore: (id: number) => id === 9 ? 14 : null };
    expect(formatEvent(shot, known).text).toBe("Tithe Station fired on Hollow Crown's Scout: −14 health, destroyed");
    const unknown = formatEvent(shot, ctx);
    expect(unknown.text).toBe("Tithe Station fired on Hollow Crown's Scout: destroyed");
    expect(unknown.hp ?? []).toEqual([]);
    const events = [shot, { ...shot, attacker: { city: 2 } } as Event];
    for (const event of events) {
      const hit = formatEvent(event, { ...known, events });
      expect(hit.text).toMatch(/Scout: destroyed$/);
      expect(hit.hp ?? []).toEqual([]);
    }
  });

  it('G18: an attack whose defender survives says what happened and that the attacker needs orders', () => {
    const camp = { ...ctx, campAt: (h: { q: number; r: number }) => h.q === 3 && h.r === 1, place: () => '2 tiles NE of Levy Reach' };
    const barbarian: Event = { ...battle, defender: { kind: 'Unit', unit: 9, owner: 255, unit_kind: 'Spearman' },
      damage_to_defender: 20, damage_to_attacker: 32, attacker_hp_after: 68, defender_hp_after: 80 };
    expect(formatEvent(barbarian, camp)).toMatchObject({ category: 'combat', weight: 2,
      text: 'Your Spearman attacked the Barbarian Spearman at the camp 2 tiles NE of Levy Reach: the Barbarian Spearman −20 health, your Spearman −32 health (68 left). Needs orders.' });
    // The defender's side reads as before; a kill or a loss needs no "Needs orders".
    expect(formatEvent({ ...barbarian, attacker_owner: 3, defender: { kind: 'Unit', unit: 9, owner: 0, unit_kind: 'Spearman' } }, ctx).text)
      .not.toContain('Needs orders');
    // Your own loss is the last one, whoever attacked, so "health left" is plainly yours.
    expect(formatEvent({ ...battle, attacker_owner: 3, defender: { kind: 'Unit', unit: 9, owner: 0, unit_kind: 'Scout' }, defender_hp_after: 45 }, ctx).text)
      .toMatch(/, your Scout −55 health \(45 left\)\.$/);
    expect(formatEvent(battle, ctx).text).toContain('The Scout was destroyed.');
  });

  it('G21: a unit hit while pulling back says where it got to, for both sides', () => {
    const leaving: Event = { ...battle, attacker: 9, attacker_owner: 2, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' },
      damage_to_defender: 38, defender_hp_after: 20, attacker_hp_after: 80, defender_leaving: true };
    const moved: Event = { type: 'UnitMoved', unit: 7, owner: 0, from: { q: 3, r: 1 }, to: { q: 3, r: 0 } };
    const lines = formatEvents([leaving, moved], { ...ctx, place: () => 'Brasslock' });
    expect(lines[0]).toMatchObject({ text: "Your Archer was hit by Hollow Crown's Scout from out of sight while pulling back (−38 health) and reached Brasslock",
      at: { q: 3, r: 0 }, tone: 'bad', hp: [{ text: '−38 health', tone: 'bad' }] });
    expect(lines[0].details.join(' ')).toContain('no fortification');
    const theirs = formatEvents([{ ...leaving, attacker: 7, attacker_owner: 0, defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Archer' } },
      { ...moved, unit: 9, owner: 2 }], ctx);
    expect(theirs[0].text).toBe('Your Spearman hit the retreating Archer (−38 health). The Archer got away with 20 health.');
    expect(theirs[0].tone).toBe('good');
    const advanced = formatEvents([{ ...leaving, attacker: 7, attacker_owner: 0, defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Archer' } },
      { ...moved, unit: 9, owner: 2 }, { ...moved, unit: 7, owner: 0, from: { q: 2, r: 1 }, to: { q: 3, r: 1 } }], ctx);
    expect(advanced[0].text).toBe('Your Spearman hit the retreating Archer (−38 health) and took its tile. The Archer got away with 20 health.');
    expect(advanced[0].details.join(' ')).toContain('It finished its move, and the attacker took its old tile.');
    const stopped = formatEvents([{ ...leaving, attacker: 7, attacker_owner: 0, defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Archer' } }], ctx);
    expect(stopped[0].text).toBe('Your Spearman hit the retreating Archer (−38 health). The Archer was stopped and has 20 health left.');
    expect(stopped[0].details.join(' ')).toContain('Its way was blocked, so it kept its tile.');
    expect(formatEvents([{ ...leaving, attacker_at: { q: 4, r: 1 } }], ctx)[0].text)
      .toBe("Your Archer was hit by Hollow Crown's Scout from 1 tile E while pulling back (−38 health) and was stopped");
  });

  it('G20: a surprise war is reported as starting this turn, and the victim hears what hit it', () => {
    const relation = { a: 0, b: 2, state: 'War' as const, effective_turn: 12, guarantee_until: 0, version: 2, security: null, war_id: 1, declarers: [2] };
    const victim = { ...ctx, turn: 12, teamId: 0, teamPlayers: (t: number) => (t === 0 ? [0, 1] : [t]), empireName: (t: number) => (t === 2 ? 'Switzerland' : `Team ${t}`) };
    const captured: Event = { type: 'SettlerCaptured', unit: 5, from: 0, to: 2, at: { q: 4, r: 4 } };
    const lines = formatEvents([{ type: 'WarDeclared', relation }, captured], victim);
    expect(lines[0]).toMatchObject({ category: 'diplomacy', tone: 'bad', text: 'Switzerland declared war and captured your Settler at this tile' });
    const declarer = { ...victim, teamId: 2, teamName: (t: number) => (t === 2 ? 'you' : `Team ${t}`) };
    const report = formatEvents([{ type: 'WarDeclared', relation }], declarer)[0];
    expect(report.text).toBe('War: Team 0 and you · started this turn');
    expect(report.details).toContain('No treaty stood between you, so the war began at once.');
    expect(formatEvents([{ type: 'WarDeclared', relation }], { ...declarer, teamId: 3 })[0].details)
      .toContain('No treaty stood between them, so the war began at once.');
    // A breach still takes effect next turn.
    expect(formatEvents([{ type: 'WarDeclared', relation: { ...relation, effective_turn: 13 } }], declarer)[0].text).toContain('begins turn 13');
  });

  it('names a war joined through a newly signed Alliance', () => {
    const war = { a: 0, b: 2, state: 'War' as const, effective_turn: 12, guarantee_until: 0, version: 2, security: null, war_id: 1, declarers: [0] };
    const alliance = { ...war, a: 1, b: 2, state: 'Alliance' as const, declarers: [] };
    const events: Event[] = [
      { type: 'TreatyActivated', relation: alliance },
      { type: 'WarJoined', team: 2, ally: 1, relation: war },
    ];
    const victim = { ...ctx, teamId: 0, empireName: (t: number) => ({ 1: 'Athens', 2: 'Mongols' }[t] ?? `Team ${t}`), events };
    expect(formatEvent(events[1], victim).text).toBe('The Mongols allied with Athens and joined its war against you');
    const twin = { ...victim, empireName: () => 'Mongols · AI 7' };
    expect(formatEvent(events[1], twin).text).toMatch(/^The Mongols · AI 7 allied with the Mongols · AI 7 and joined their war against you/);
  });

  it('keeps other teams’ melee reports short and the attack origin on the map (#4194)', () => {
    const attacker_at = { q: 2, r: 1 };
    const clash = { ...battle, attacker: 42, attacker_owner: 2, attacker_at, meeting: true, defender_hp_after: 45,
      defender: { kind: 'Unit', unit: 9, owner: 3, unit_kind: 'Spearman' } } as const;
    const view: ReportContext = { ...ctx, empireOf: (p) => p === 2 ? 'Athens' : 'Aztecs',
      playerFaction: (p) => p === 3 ? 'Aztecs' : undefined, place: () => '10 tiles E of Karakorum' };
    const athens = formatEvent(clash, view);
    const camp = formatEvent({ ...clash, meeting: false, defender: { ...clash.defender, owner: 255 } },
      { ...view, empireOf: () => 'Mongols', campAt: () => true, place: () => '7 tiles S of Bern' });
    expect(athens.text).toBe("Athens' unit clashed with the Aztecs' Eagle Warrior 10 tiles E of Karakorum. Losses: the unit −12 health, the Eagle Warrior −55 health (88 vs 45 health left).");
    expect(camp.text).toBe("The Mongols' unit attacked the Barbarian Spearman at the camp 7 tiles S of Bern. Losses: the unit −12 health, the Spearman −55 health (88 vs 45 health left).");
    for (const report of [athens, camp]) {
      expect(copyIssuesIn(report.text)).toEqual([]);
      expect(report.from).toEqual(attacker_at);
    }
    expect(formatEvent(clash, { ...view, team: [0, 3] }).text).toContain(', from 1 tile W:');
  });

  it('keeps a clash between two units of one name short', () => {
    const clash = { ...battle, attacker_owner: 0, attacker_at: { q: 2, r: 1 }, meeting: true, defender_hp_after: 45,
      defender: { kind: 'Unit', unit: 9, owner: 3, unit_kind: 'MainBattleTank' } } as const;
    const { text } = formatEvent(clash, { ...ctx, unitKind: () => 'MainBattleTank', empireOf: () => 'Athens', place: () => '1 tile E of Sounion' });
    expect(text).toContain(': theirs −55 health, yours −12 health (');
    expect(copyIssuesIn(text)).toEqual([]);
  });

  it('marks ranged and meeting engagements', () => {
    const r = formatEvent({ ...battle, ranged: true, defender_hp_after: 40 }, ctx);
    expect(r.text).toContain('bombarded');
    expect(r.details[1]).toContain("couldn't hit back");
    const m = formatEvent({ ...battle, meeting: true, defender_hp_after: 40 }, ctx);
    expect(m.text).toContain('clashed with');
    expect(m.details.join(' ')).toContain('met head-on');
  });

  it('reports a unit that reached its own city first, and how the fight there ended', () => {
    const own = { type: 'CityReinforced', unit: 7, owner: 0, unit_kind: 'Spearman', city: 1, at: { q: 2, r: 2 } } as Event;
    const held = formatEvents([own], ctx).find((l) => l.text.includes('first'))!;
    expect(held.text).toBe('Your Spearman reached Tithe Station first and held it');
    expect([held.category, held.tone, held.weight]).toEqual(['combat', 'good', 2]);
    const lost = formatEvents([own, { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Spearman', at: { q: 2, r: 2 } } as Event], ctx)[0];
    expect(lost.text).toBe('Your Spearman reached Tithe Station first and fought as its garrison until it was destroyed');
    expect(lost.tone).toBe('bad');
    const fell = formatEvents([own, { type: 'CityCaptured', city: 1, from: 0, to: 2 } as Event], ctx)[0];
    expect(fell.text).toBe('Your Spearman reached Tithe Station first and fought as its garrison, but the city fell');
    const theirs = formatEvent({ ...own, owner: 2 } as Event, ctx);
    expect(theirs.text).toContain('reached Tithe Station first');
    expect(theirs.tone).toBe('neutral');
  });

  it('formats breakdowns with signs', () => {
    expect(formatBreakdown({ total: 3, parts: [['A', 5], ['B', -2]] })).toBe('3 (A 5, B −2)');
    expect(formatBreakdown({ total: 0, parts: [] })).toBe('0');
  });

  it('era events read naturally, with the era named by the core', () => {
    const named = { ...ctx, eraName: (era: number) => (era === 2 ? 'Classical' : undefined) };
    expect(formatEvent({ type: 'EraEntered', player: 0, era: 2, first: false }, named)).toMatchObject({
      text: 'You entered the Classical era', tone: 'good', category: 'victory',
    });
    // Your own era-up can be told again from its report line; a rival's cannot.
    expect(formatEvent({ type: 'EraEntered', player: 0, era: 2, first: true }, named).reopenEra).toEqual({ era: 2, first: true });
    expect(formatEvent({ type: 'EraEntered', player: 2, era: 2, first: true }, named).reopenEra).toBeUndefined();
    expect(formatEvent({ type: 'EraEntered', player: 2, era: 3, first: true }, named)).toMatchObject({
      text: 'Hollow Crown entered the Medieval era first', category: 'victory', weight: 2,
    });
    // The first empire's entry opens the Age for everyone.
    expect(formatEvent({ type: 'EraEntered', player: 2, era: 2, first: true }, named).text).toBe('Hollow Crown entered the Classical era first');
    expect(formatEvent({ type: 'AgeBegan', era: 2, first: 2 }, named)).toMatchObject({
      text: 'The Classical Age began: Hollow Crown entered the Classical era first.', category: 'victory',
    });
    expect(formatEvent({ type: 'AgeBegan', era: 2, first: 0 }, named)).toMatchObject({
      text: 'The Classical Age began: You entered the Classical era first.', reopenEra: { era: 2, first: true },
    });
    // One line about it: the first empire's own entry line folds into the Age line.
    const texts = (evs: Event[]) => formatEvents(evs, named).map((l) => l.text);
    expect(texts([{ type: 'EraEntered', player: 2, era: 2, first: true }, { type: 'AgeBegan', era: 2, first: 2 }])).toEqual([
      'The Classical Age began: Hollow Crown entered the Classical era first.']);
    expect(texts([{ type: 'EraEntered', player: 2, era: 2, first: false }, { type: 'AgeBegan', era: 2, first: 0 }])).toEqual([
      'Hollow Crown entered the Classical era', 'The Classical Age began: You entered the Classical era first.']);
    expect(formatEvent({ type: 'EraEntered', player: 2, era: 2, first: false }, named).text).toBe('Hollow Crown entered the Classical era');
  });

  it('cities read naturally', () => {
    expect(formatEvent({ type: 'CityGrew', city: 1, owner: 0, population: 3 }, ctx)).toMatchObject({
      text: 'Tithe Station grew to 3 population',
      at: { q: 2, r: 2 },
    });
    expect(formatEvent({ type: 'TechResearched', player: 0, tech: 'Philosophy' }, ctx).text).toBe('You researched Philosophy');
  });

  it('calls out fallen named veterans in the turn report', () => {
    const fallen = formatEvent(
      { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Spearman', at: { q: 2, r: 2 }, unit_name: '1st Legio' },
      ctx,
    );
    expect(fallen.text).toBe('1st Legio (your Spearman) was destroyed at this tile');
    expect(fallen.tone).toBe('bad');
  });

  it('collapses single-step moves into one line per unit and keeps paths for animation', () => {
    const ev: Event[] = [
      { type: 'UnitMoved', unit: 9, owner: 2, from: { q: 0, r: 0 }, to: { q: 1, r: 0 } },
      { type: 'UnitMoved', unit: 7, owner: 0, from: { q: 5, r: 5 }, to: { q: 5, r: 4 } },
      { type: 'UnitMoved', unit: 9, owner: 2, from: { q: 1, r: 0 }, to: { q: 2, r: 0 } },
      { type: 'UnitMoved', unit: 9, owner: 2, from: { q: 2, r: 0 }, to: { q: 2, r: 1 } },
    ];
    const lines = formatEvents(ev, ctx);
    expect(lines).toHaveLength(2);
    expect(lines[0].text).toBe("Hollow Crown's Scout moved 3 tiles, now at this tile");
    const paths = movementPaths(ev);
    expect(paths.get(9)).toEqual([
      { q: 0, r: 0 },
      { q: 1, r: 0 },
      { q: 2, r: 0 },
      { q: 2, r: 1 },
    ]);
    expect(paths.get(7)).toHaveLength(2);
  });

  it('filters by mine/team/all and groups by category', () => {
    const ev: Event[] = [
      battle,
      { type: 'CityFounded', city: 1, owner: 1, name: 'Harmonia', at: { q: 0, r: 0 } },
      { type: 'CityFounded', city: 2, owner: 3, name: 'Veyra', at: { q: 9, r: 9 } },
      { type: 'GameWon', team: 0, reason: 'VP target reached' },
    ];
    const lines = formatEvents(ev, ctx);
    expect(filterLines(lines, 'all', ctx)).toHaveLength(4);
    expect(filterLines(lines, 'team', ctx)).toHaveLength(3); // battle, Harmonia, GameWon (global)
    expect(filterLines(lines, 'mine', ctx)).toHaveLength(2); // battle, GameWon
    const groups = groupLines(lines);
    expect(groups.map((g) => g.category)).toEqual(['victory', 'combat', 'cities']);
  });
});

it('reports research advancement and a finished queue as the next decision', () => {
  expect(formatEvent({ type: 'RecursiveAiAgain', player: 0, percent: 20 }, ctx).text).toContain('researched Recursive AI again: cities now make 20% more Production');
  expect(formatEvent({ type: 'ResearchQueueAdvanced', player: 0, next: 'Writing' }, ctx).text).toBe('Next research: Writing');
  expect(formatEvent({ type: 'ResearchQueueAdvanced', player: 0, next: null }, ctx).text).toBe('Research queue finished: choose next');
});

it('scopes diplomacy reports to the involved teams and only announces arrivals to recipients', () => {
  const recipient: ReportContext = { ...ctx, teamId: 0, teamPlayers: (t) => t === 0 ? [0, 1] : [t + 1] };
  const offer: Event = { type: 'ProposalCreated', proposal: { id: 7, kind: 'Alliance', from: 1, to: 0, proposer: 2, created_turn: 2, respond_by: 4, relation_version: 0 } };
  expect(formatEvent(offer, recipient)).toMatchObject({ openInboxTeam: 1, players: [2, 0, 1] });
  expect(formatEvent(offer, recipient).text).toMatch(/ · answer by turn 4$/);
  // The line names the other empire by faction and seat, and carries it for the color mark.
  const named = formatEvent(offer, { ...recipient, playerFaction: () => 'Celts', playerName: (id) => `AI ${id}` });
  expect(named.text).toBe('Alliance offer from the Celts · answer by turn 4');
  expect(formatEvent({ type: 'ProposalRejected', proposal: offer.proposal, effective_turn: 5 }, recipient).text).toMatch(/ declined · turn 5$/);
  expect(formatEvent({ type: 'ProposalAccepted', proposal: offer.proposal, effective_turn: 5 }, { ...recipient, playerFaction: () => 'Celts', playerName: (id) => `AI ${id}` }).text)
    .toBe('Alliance offer from the Celts accepted · turn 5');
  expect(named.empire).toBe(1);
  const sent = formatEvent(offer, { ...recipient, me: 2, teamId: 1 });
  expect(sent.text).toMatch(/ · they answer by turn 4$/); expect(sent.openInboxTeam).toBeUndefined();
  const foreign: Event = { type: 'AllianceBetrayed', betrayal: { by: 1, against: 2, turn: 5, until: 25 } };
  const lines = formatEvents([foreign], recipient);
  expect(filterLines(lines, 'team', recipient)).toEqual([]);
  expect(filterLines(lines, 'all', recipient)).toHaveLength(1);
});

it('reports the pairwise Peace and the allied war that continues', () => {
  const reportCtx: ReportContext = { ...ctx, teamId: 0, teamPlayers: (team) => [team],
    empireName: (team) => ['Mongols', 'Byzantium', 'Sparta'][team],
    peaceContinuing: () => [[0, 2]] };
  const proposal = { id: 17, kind: 'Peace' as const, from: 1, to: 0, proposer: 1, created_turn: 86,
    respond_by: 88, relation_version: 2, required_teams: [0, 1] };
  const accepted = formatEvent({ type: 'ProposalAccepted', proposal, effective_turn: 87 }, reportCtx);
  expect(accepted.text).toContain('Peace with Byzantium');
  expect(accepted.details.join(' ')).toContain('Your war with Sparta continues.');
  expect(accepted.players).toEqual([0, 1]);
});

it.each([
  [0, 'Peace offer from Byzantium · answer by turn 88', 'Peace with Byzantium', 'your war with Byzantium', 'Your war with Sparta continues.'],
  [1, 'Peace offer to the Mongols · they answer by turn 88', 'Peace with the Mongols', 'your war with the Mongols', 'Your war with Sparta continues.'],
  [2, 'Peace offer from Byzantium to the Mongols · answer due by turn 88', 'Peace offer from Byzantium to the Mongols', 'the war between Byzantium and the Mongols', 'Your war with the Mongols continues.'],
  [3, 'Peace offer from Byzantium to the Mongols · answer due by turn 88', 'Peace offer from Byzantium to the Mongols', 'the war between Byzantium and the Mongols', 'The war between Byzantium and Sparta continues.'],
])('Peace report reads from viewer team %i', (viewer, createdText, offerText, warText, continued) => {
  const context: ReportContext = { ...ctx, teamId: viewer, teamPlayers: (team) => [team],
    empireName: (team) => ['Mongols', 'Byzantium', 'Sparta', 'Athens'][team],
    peaceContinuing: () => [[0, 2], [1, 2]] };
  const proposal = { id: 17, kind: 'Peace' as const, from: 1, to: 0, proposer: 1, created_turn: 86,
    respond_by: 88, relation_version: 2, required_teams: [0, 1] };
  const created = formatEvent({ type: 'ProposalCreated', proposal }, context);
  const accepted = formatEvent({ type: 'ProposalAccepted', proposal, effective_turn: 87 }, context);
  expect(created.text).toBe(createdText);
  expect(created.details.join(' ')).toContain(`Peace would end only ${warText}.`);
  expect(accepted.text).toContain(offerText);
  expect(accepted.text).toContain(`ended ${warText}`);
  expect(accepted.details.join(' ')).toContain(continued);
  expect(`${created.text} ${accepted.text} ${accepted.details.join(' ')}`).not.toMatch(/their war/);
});

it('names players as the rest of the UI does: You, or the empire, never a raw seat name', () => {
  const player = (id: number, name: string, faction: Faction) => ({ id, name, faction, team: id, is_human: id === 0, alive: true, vp: 0, vp_sources: [], cities: 1, faction_goal_done: false });
  const view = {
    me: 0, team: 0, units: [{ id: 9, kind: 'Scout', owner: 1, pos: { q: 3, r: 1 } }], cities: [],
    players: [player(0, 'Player 1', 'India'), player(1, 'Swiss envoy', 'Switzerland'), player(2, 'AI 3', 'Celts'), player(3, 'AI 4', 'Celts')],
    diplomacy: { relations: [] },
  } as unknown as PlayerView;
  const ctx = contextFromViews(null, view);
  expect(formatEvent({ type: 'TreatyPayment', player: 0, gold: 30, cause: 'Alliance breach', treaty_id: 1, effective_turn: 4 }, ctx).text)
    .toBe('Paid 30 Gold: Alliance breach');
  expect(formatEvent({ type: 'UnitMoved', unit: 9, owner: 1, from: { q: 2, r: 1 }, to: { q: 3, r: 1 } }, ctx).text).toBe("Switzerland's Scout moved 1 tile, now at this tile");
  // Two teams play Celts, so the player's name tells them apart.
  expect(formatEvent({ type: 'CityFounded', owner: 2, city: 4, name: 'Cairnhold', at: { q: 1, r: 1 } } as Event, ctx).text).toBe('The Celts · AI 3 founded Cairnhold');
  expect(formatEvent({ type: 'CityFounded', owner: 0, city: 5, name: 'Brasslock', at: { q: 1, r: 1 } } as Event, ctx).text).toBe('You founded Brasslock');
  expect(formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 2, r: 1 }, toward: { q: 3, r: 1 }, reason: `${PEACE_BLOCK_PREFIX}Swiss envoy's Scout` } as Event, { ...ctx, unitKind: () => 'Spearman' }).text)
    .toBe("Your Spearman couldn't enter this tile: Switzerland's Scout is there and you're at Peace");
  expect(ctx.renamePlayers!("blocked by Player 1's Spearman and AI 4's Scout")).toBe("blocked by your Spearman and the Celts · AI 4's Scout");
  // A fallen city's force contest names the winning side by its empire, never its seat label.
  const cityTie = (reason: string) => formatEvent({ type: 'MoveBlocked', unit: 7, owner: 0, at: { q: 2, r: 1 }, toward: { q: 3, r: 1 }, reason } as Event,
    { ...ctx, unitKind: () => 'Spearman' }).details?.[0];
  expect(cityTie('AI 4 brought equal force (30 each) and won the draw for the city')).toContain('Celts · AI 4 brought equal force (30 each)');
  expect(cityTie('AI 4 took the city with force 40 against your 30')).toContain('Celts · AI 4 took the city');
  expect(cityTie('Player 1 brought equal force (30 each) and won the draw for the city')).toBe('You brought equal force (30 each) and won the draw for the city');
  // The reason is written for the losing unit's owner: a rival's loss names that rival, never "your".
  const rivalLoss = (reason: string) => formatEvent({ type: 'MoveBlocked', unit: 9, owner: 1, at: { q: 2, r: 1 }, toward: { q: 3, r: 1 }, reason } as Event,
    { ...ctx, unitKind: () => 'Spearman' }).details?.[0];
  expect(rivalLoss('Player 1 took the city with force 40 against your 30')).toBe("You took the city with force 40 against Switzerland's 30");
});

it('renames leading player subjects in invalidation reasons, including elimination and regex characters', () => {
  const view = {
    me: 0, team: 0, units: [], cities: [], diplomacy: { relations: [] },
    players: [
      { id: 0, name: 'Player 1', faction: 'India', team: 0 },
      { id: 1, name: 'AI 2', faction: 'Mongols', team: 1 },
      { id: 2, name: 'A.[3]+ (Kin)', faction: 'Celts', team: 2 },
      { id: 3, name: 'Player 10', faction: 'Byzantium', team: 0 },
    ],
  } as unknown as PlayerView;
  const ctx = contextFromViews(null, view);
  const invalidated = (reason: string) => formatEvent({ type: 'ProposalInvalidated',
    proposal: { id: 1, from: 1, to: 0, proposer: 1, kind: 'Alliance', created_turn: 9, respond_by: 11, relation_version: 0 },
    effective_turn: 11, reason }, ctx).text;
  expect(invalidated('Player 1 were eliminated')).toContain('ended: you were eliminated');
  expect(invalidated('AI 2 was eliminated')).toContain('ended: the Mongols were eliminated');
  expect(invalidated('A.[3]+ (Kin) were eliminated')).toContain('ended: the Celts were eliminated');
  expect(invalidated('Player 10 was eliminated')).toContain('ended: Byzantium was eliminated');
  for (const reason of ['Relationship changed', 'Unknown was eliminated', 'A team was eliminated',
    'Player 100 was eliminated', 'The report said Player 1 was eliminated', 'Ax33 Kin were eliminated']) {
    expect(invalidated(reason)).toContain(`ended: ${reason}`);
  }
  expect(formatEvent({ type: 'OrderFailed', player: 0, reason: 'Player 1 was eliminated' }, ctx).text)
    .toBe('Order failed: you were eliminated');
});

it.each([
  [0, 'Alex', 'Alex was eliminated'],
  [1, 'Alex', 'Alex was eliminated'],
  [0, 'Blake', 'you were eliminated'],
  [1, 'Blake', 'India was eliminated'],
] as const)('only renames a unique leading subject (viewer %i, other name %s)', (me, otherName, expected) => {
  const view = {
    me, team: me, units: [], cities: [], diplomacy: { relations: [] },
    players: [
      { id: 0, name: 'Alex', faction: 'India', team: 0 },
      { id: 1, name: otherName, faction: 'Mongols', team: 1 },
    ],
  } as unknown as PlayerView;
  const ctx = contextFromViews(null, view);
  const reason = 'Alex was eliminated';
  expect(formatEvent({ type: 'ProposalInvalidated',
    proposal: { id: 1, from: 1, to: 0, proposer: 1, kind: 'Alliance', created_turn: 9, respond_by: 11, relation_version: 0 },
    effective_turn: 11, reason }, ctx).text).toContain(`ended: ${expected}`);
  expect(formatEvent({ type: 'OrderFailed', player: me, reason }, ctx).text).toBe(`Order failed: ${expected}`);
});

it('says where by the nearest known city even when it is far away', () => {
  const view = {
    me: 0, team: 0, units: [], diplomacy: { relations: [] },
    players: [{ id: 0, name: 'Player 1', faction: 'India', team: 0, is_human: true, alive: true, vp: 0, vp_sources: [], cities: 1, faction_goal_done: false }],
    cities: [{ id: 5, owner: 0, name: 'Brasslock', pos: { q: 1, r: 1 } }],
  } as unknown as PlayerView;
  const ctx = contextFromViews(null, view);
  expect(formatEvent({ type: 'BarbarianCampDiscovered', camp: 0, team: 0, at: { q: 3, r: 1 } }, ctx).text).toBe('Barbarian camp sighted 2 tiles E of Brasslock');
  expect(formatEvent({ type: 'BarbarianCampSpawned', camp: 0, at: { q: 30, r: 20 } } as Event, ctx).text).toBe('A barbarian camp appeared 48 tiles SE of Brasslock');
});

it('suggests a retry only for your own failed move, without guessing what stopped it', () => {
  const move = { type: 'OrderFailed', player: 0, reason: 'Move of unit 7 failed' } as const;
  const placed = { ...ctx, unitPos: () => ({ q: 3, r: 2 }), place: () => '1 tile E of Brasslock' };
  const line = formatEvent(move, placed);
  expect(line.text).toBe("Your Spearman 1 tile E of Brasslock couldn't reach its destination. Try a nearer explored tile.");
  expect(line.urgent?.label).toBe('Spearman’s order failed');
  expect(formatEvent(move, ctx).text).toBe("Your Spearman couldn't reach its destination. Try a nearer explored tile.");
  expect(formatEvent({ ...move, player: 1 }, ctx).text).toBe("Ben's Spearman couldn't reach its destination.");
});

it('names a failed Settler by kind and place, never by its id, and pluralizes nothing it should not', () => {
  const named: ReportContext = { ...ctx, unitKind: (id) => (id === 62 ? 'Settler' : null), unitPos: (id) => (id === 62 ? { q: 3, r: 2 } : null),
    place: (hex) => (hex.q === 3 ? '1 tile E of Brasslock' : null) };
  expect(formatEvent({ type: 'OrderFailed', player: 0, reason: 'Settler 62 could not found a city: Too close to Brasslock (1 hex; cities need at least 4)' }, named).text)
    .toBe('Your Settler 1 tile E of Brasslock could not found a city: Too close to Brasslock (1 hex; cities need at least 4)');
  // Core wording, and an id in the middle of a reason.
  expect(formatEvent({ type: 'OrderFailed', player: 0, reason: 'Settler 62: another city is being founded within 3 hexes; neither is founded.' }, named).text)
    .toBe('Your Settler 1 tile E of Brasslock: another city is being founded within 3 hexes; neither is founded.');
  expect(formatEvent({ type: 'OrderFailed', player: 0, reason: 'Ranged attack by unit 62 failed: no target' }, named).text)
    .toBe('Order failed: Ranged attack by your Settler 1 tile E of Brasslock failed: no target');
});

it('words a refused build in about 12 words, the population gate shortest (#2131)', () => {
  expect(plainOrderError('Bern cannot produce Field Cannon: Field Cannon needs population 4 (currently 2)')).toBe('Bern needs 4 population for Field Cannon (has 2).');
  expect(plainOrderError('Queue item 2: Bern cannot produce Settler: Requires population 2 (currently 1)')).toBe('Bern needs 2 population for Settler (has 1).');
  expect(plainOrderError("Thun cannot produce Castle: Build Upgrade Walls instead.")).toBe("Thun can't build Castle: build Upgrade Walls instead.");
  expect(plainOrderError('War with Sparta starts next turn. You can attack then.')).toBe('War with Sparta starts next turn. You can attack then.');
  expect(plainOrderError('destination is impassable')).toBe('Destination is impassable');
  expect(plainOrderError('destination cannot be reached with the current borders')).toBe('Destination cannot be reached with the current borders');
});

it('reads a city that had to stop or skip a build as city news with what happens next, never "Order failed"', () => {
  const cities: ReportContext = { ...ctx, cityNamed: (name) => (name === 'Hymnal' ? { q: 4, r: 4 } : null) };
  const stopped = formatEvent({ type: 'OrderFailed', player: 0, reason: 'Hymnal can no longer produce Settler: Settler needs population 2 (currently 1); its 38 Production stays banked' }, cities);
  expect(stopped).toMatchObject({ category: 'cities', at: { q: 4, r: 4 }, tone: 'bad',
    text: 'Hymnal can no longer build Settler: it needs 2 population and the city has 1. Its 38 Production is kept for the Settler. Choose a new build.' });
  expect(formatEvent({ type: 'OrderFailed', player: 0, reason: 'Hymnal skipped queued Settler: Settler needs population 2 (currently 1)' }, cities).text)
    .toBe('Hymnal dropped Settler from its plan: it needs 2 population and the city has 1.');
  expect(formatEvent({ type: 'OrderFailed', player: 0, reason: 'Hymnal skipped queued Spearman: No room for the new unit: move a unit away from the city; kept in queue' }, cities).text)
    .toBe("Hymnal's queued Spearman is waiting: no room for the new unit. It stays in the queue and starts by itself once it can.");
  expect(formatEvent({ type: 'OrderFailed', player: 0, reason: 'Hymnal skipped queued Pikeman: Needs 10 Iron: you have 6. +2 a turn, ready in 2 turns; kept in queue' }, cities).text)
    .toBe("Hymnal's queued Pikeman is waiting: needs 10 Iron: you have 6. +2 a turn, ready in 2 turns. It stays in the queue and starts by itself once it can.");
});

it('says what a revealed resource brings in each turn, or that you have no deposit', () => {
  const found = formatEvent({ type: 'ResourcesRevealed', player: 0, resource: 'Iron', city: 1, sources: 1, supply: 2 }, ctx);
  expect(found.text).toMatch(/^Iron found near .+: \+2 Iron a turn$/);
  expect(found.icon).toBe('resource-iron');
  expect(formatEvent({ type: 'ResourcesRevealed', player: 0, resource: 'Iron', city: 1, sources: 1, supply: 0 }, ctx).text)
    .toMatch(/^Iron found near .+\. Build a Mine on it to get Iron\.$/);
  // With no deposit there is nothing to build a Mine on, and the fix doesn't repeat the sentence before it.
  expect(formatEvent({ type: 'ResourcesRevealed', player: 0, resource: 'Iron', city: null, sources: 0, supply: 0 }, ctx).text)
    .toBe('Iron Working reveals Iron: you have no Iron deposit inside your borders yet. Bring one inside to get Iron.');
  expect(formatEvent({ type: 'ResourcesRevealed', player: 0, resource: 'Oil', city: null, sources: 0, supply: 0 }, { ...ctx, industry: true })).toMatchObject({
    text: 'Combustion reveals Oil: you have no Oil deposit inside your borders yet. Tanks and aircraft cost Oil. Buy some at the World Market or claim a deposit.',
    findResource: 'Oil',
  });
});

it('warns before a deposit runs out, and says when it has', () => {
  const at = { q: 0, r: 0 };
  expect(formatEvent({ type: 'DepositLow', player: 0, resource: 'Iron', city: 1, at, left: 20, turns: 10 }, ctx).text).toMatch(/^The Iron near .+ runs out in 10 turns \(20 left\)$/);
  expect(formatEvent({ type: 'DepositEmpty', player: 0, resource: 'Coal', city: null, at }, ctx).text).toBe('The Coal in your land has run out');
  const rep = formatEvent({ type: 'DepositsReplenished', player: 0, tech: 'Metallurgy', resource: 'Iron', deposits: 2, revived: 1, amount: 50 }, ctx);
  expect(rep.text).toBe('Metallurgy added 50 Iron to each of 2 Iron deposits in your borders (1 was empty)');
  expect(rep.icon).toBe('resource-iron');
  expect(formatEvent({ type: 'DepositsReplenished', player: 0, tech: 'Metallurgy', resource: 'Iron', deposits: 2, revived: 2, amount: 50 }, ctx).text)
    .toBe('Metallurgy added 50 Iron to each of 2 Iron deposits in your borders (2 were empty)');
  expect(formatEvent({ type: 'DepositsReplenished', player: 0, tech: 'SteamPower', resource: 'Coal', deposits: 1, revived: 0, amount: 50 }, ctx).text)
    .toBe('Steam Power added 50 Coal to 1 Coal deposit in your borders');
  expect(formatEvent({ type: 'DepositsReplenished', player: 0, tech: 'Electricity', resource: 'Iron', deposits: 1, revived: 1, amount: 50 }, ctx).text)
    .toBe('Electricity added 50 Iron to 1 Iron deposit in your borders (was empty)');
});

it('explains a Settler whose destination can no longer hold a city, from what the player knows', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  await client.endTurn({});
  const before: PlayerView = structuredClone(client.view(0));
  const capital = before.cities.find((c) => c.owner === before.me)!;
  const dest = { q: capital.pos.q + 5, r: capital.pos.r };
  const di = tileIndex(dest, before.width, before.height);
  before.tiles[di] = { ...before.tiles[di], terrain: 'Plains', explored: true, owner: null };
  const spearman = before.units.find((u) => u.owner === before.me && u.kind === 'Spearman')!;
  const settler = { ...spearman, kind: 'Settler' as const, military: false, pos: { q: capital.pos.q + 1, r: capital.pos.r }, goto: dest };
  before.units = before.units.map((u) => (u.id === settler.id ? settler : u));
  // A rival founds Brasslock two tiles past the destination.
  const after: PlayerView = structuredClone(before);
  after.cities = [...after.cities, { ...capital, id: 99, owner: 1, name: 'Brasslock', pos: { q: dest.q + 2, r: dest.r } }];
  const moved = { ...settler, pos: { q: capital.pos.q + 2, r: capital.pos.r } };
  after.units = after.units.map((u) => (u.id === settler.id ? moved : u));
  const [line] = settlerSiteLines(before, after, contextFromViews(before, after));
  expect(line.text).toMatch(/^Your Settler .+ is heading for a site where no city can be founded now: Too close to Brasslock: cities must be at least 3 tiles apart\.$/);
  expect(line).toMatchObject({ category: 'orders', weight: 2, at: dest });
  // Arrived: it stopped there. Nothing when the site was already bad, or is still fine.
  after.units = after.units.map((u) => (u.id === settler.id ? { ...moved, pos: dest, goto: null } : u));
  expect(settlerSiteLines(before, after, contextFromViews(before, after))[0].text).toMatch(/stopped at its destination, but no city can be founded there now: Too close to Brasslock/);
  expect(settlerSiteLines(after, after, contextFromViews(after, after))).toEqual([]);
  expect(settlerSiteLines(before, before, contextFromViews(before, before))).toEqual([]);
});

describe('upkeepText', () => {
  it('says a civilian (no upkeep field) has no upkeep', () => {
    expect(upkeepText(undefined)).toBe('No upkeep');
    expect(upkeepText(null)).toBe('No upkeep');
  });

  it('says a unit is free while free units remain, naming how many more', () => {
    expect(upkeepText({ free: true, free_slots_left: 1, rate: 1, gold_per_turn_after: 5 }))
      .toBe('Upkeep: free (1 more free unit)');
    expect(upkeepText({ free: true, free_slots_left: 2, rate: 1, gold_per_turn_after: 5 }))
      .toBe('Upkeep: free (2 more free units)');
  });

  it('shows the paid rate once free slots run out', () => {
    expect(upkeepText({ free: false, free_slots_left: 0, rate: 1, gold_per_turn_after: 4 }))
      .toBe('Upkeep: −1 Gold/turn');
  });

  it('shows Switzerland\' higher rate', () => {
    expect(upkeepText({ free: false, free_slots_left: 0, rate: 3, gold_per_turn_after: 2 }))
      .toBe('Upkeep: −3 Gold/turn');
  });
});

describe('razed cities in the report', () => {
  it('reports a Celtic sack and the Gold carried off', () => {
    const event: Event = { type: 'CityRazed', city: 1, from: 2, by: 0, at: { q: 2, r: 2 }, sack_gold: 175 };
    expect(formatEvent(event, ctx).text).toContain("sacked Hollow Crown's city at this tile and carried off 175 Gold");
  });

  it('reports Inca Food for each raze tick and a Swiss capture', () => {
    const at = { q: 2, r: 2 };
    const cases: [Event, string][] = [
      [{ type: 'CityRazeTick', city: 1, owner: 0, from: 2, at, population_left: 2, food: 10 }, '(+10 Food)'],
      [{ type: 'CityRazed', city: 1, from: 2, by: 0, at, ordered: true, food: 10 }, 'and gained 10 Food'],
      [{ type: 'CityCaptured', city: 1, from: 2, to: 0, food: 80 }, 'and gained 80 Food'],
    ];
    for (const [event, reward] of cases) {
      const line = formatEvent(event, ctx);
      expect(line.text).toContain(reward);
      expect(line.text).not.toContain('Gold');
    }
  });

  it('reports an ordered raze and its private Gold without calling it a Celtic sack', () => {
    const event: Event = { type: 'CityRazed', city: 1, from: 2, by: 0, at: { q: 2, r: 2 }, sack_gold: 30, ordered: true };
    expect(formatEvent(event, ctx).text).toBe('You razed at this tile and gained 30 Gold');
  });
  it('names whose city an occupier razed, and files it as a loss for its owner', () => {
    const event: Event = { type: 'CityRazed', city: 1, from: 2, by: 0, at: { q: 2, r: 2 }, sack_gold: 10, ordered: true, occupied: true };
    const mine = formatEvent(event, ctx);
    expect(mine.text).toBe("You razed Hollow Crown's city at this tile and gained 10 Gold");
    expect(mine.details[0]).toContain('count it as a conquest');
    const lost = formatEvent({ ...event, from: 0, by: 2 }, ctx);
    expect(lost).toMatchObject({ category: 'losses', tone: 'bad', weight: 2 });
    expect(lost.text).toContain('razed your city at this tile');
  });
  it('reports a gradual raze tick with remaining population, countdown, Gold, and owner-only stop guidance', () => {
    const tick: Event = { type: 'CityRazeTick', city: 1, owner: 0, from: 2, at: { q: 2, r: 2 }, population_left: 2, gold: 10 };
    const ownLine = formatEvent(tick, ctx);
    expect(ownLine.text).toContain('You are razing');
    expect(ownLine.text).toContain('−1 population (2 left, 2 turns left) (+10 Gold)');
    expect(ownLine.details[0]).toContain('Turn Raze off in the city panel');

    const noGoldTick: Event = { type: 'CityRazeTick', city: 1, owner: 0, from: 2, at: { q: 2, r: 2 }, population_left: 1, gold: 0 };
    expect(formatEvent(noGoldTick, ctx).text).toContain('−1 population (1 left, 1 turn left)');
    expect(formatEvent(noGoldTick, ctx).text).not.toContain('Gold');

    // Teammate (player 1 is on player 0's team in ctx) must not receive owner-only stop instructions.
    const allyTick: Event = { type: 'CityRazeTick', city: 1, owner: 1, from: 2, at: { q: 2, r: 2 }, population_left: 2, gold: 10 };
    const allyLine = formatEvent(allyTick, ctx);
    expect(allyLine.text).toContain('Ben is razing');
    expect(allyLine.details[0]).not.toContain('Turn Raze off');
    expect(allyLine.details[0]).toContain('Capturing the city clears razing');

    // Rival sees accurate capture wording without promising full remaining population after capture.
    const rivalTick: Event = { type: 'CityRazeTick', city: 1, owner: 2, from: 0, at: { q: 2, r: 2 }, population_left: 2, gold: 10 };
    const rivalLine = formatEvent(rivalTick, ctx);
    expect(rivalLine.text).toContain('Hollow Crown is razing');
    expect(rivalLine.details[0]).toBe('Capturing the city clears razing and cancels that turn’s raze loss.');
  });

  it('adds the warband camp to a sack line, only when present, and names no technology', () => {
    const event: Event = { type: 'CityRazed', city: 1, from: 2, by: 0, at: { q: 2, r: 2 }, sack_gold: 180, camp: { q: 3, r: 2 } };
    expect(formatEvent(event, ctx).text).toBe("You sacked Hollow Crown's city at this tile and carried off 180 Gold and raised a warband camp near the ruins");
    const victim: Event = { type: 'CityRazed', city: 1, from: 0, by: 2, at: { q: 2, r: 2 }, sack_gold: 180 };
    expect(formatEvent(victim, ctx).details.join(' ')).not.toMatch(/technolog/);
    const rival: Event = { type: 'CityRazed', city: 1, from: 2, by: 1, at: { q: 2, r: 2 }, camp: { q: 3, r: 2 } };
    expect(formatEvent(rival, ctx).text).toBe("Ben sacked Hollow Crown's city at this tile and raised a warband camp near the ruins");
    const bare: Event = { type: 'CityRazed', city: 1, from: 2, by: 0, at: { q: 2, r: 2 } };
    expect(formatEvent(bare, ctx).text).toBe("You sacked Hollow Crown's city at this tile");
  });
});

it('isolates a fallen veteran unit name as a literal segment so Names like "1 Gold" are not rewritten by Amounts', () => {
  const line = formatEvent(
    { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Spearman', at: { q: 2, r: 2 }, unit_name: '1 Gold' },
    ctx,
  )!;
  expect(line.literalPrefix).toBe('1 Gold');
  const segs = lineSegments(line);
  expect(segs[0]).toEqual({ text: '1 Gold', literal: true });
  expect(segs.map((s) => s.text).join('')).toBe(line.text);
  expect(segs.slice(1).every((s) => !s.literal)).toBe(true);
});

it('preserves a fallen veteran name as a single literal loss line during a combined assault and never mutates player-authored casing', () => {
  const atHex = { q: 2, r: 2 };
  const battleBase = {
    type: 'Battle' as const,
    attacker_owner: 1,
    attacker_at: { q: 2, r: 1 },
    defender: { kind: 'Unit' as const, unit: 7, owner: 0, unit_kind: 'Spearman' as const },
    at: atHex,
    ranged: false,
    meeting: false,
    damage_to_defender: 60,
    damage_to_attacker: 15,
    defender_hp_after: 0,
    attacker_hp_after: 85,
    attacker_strength: { total: 10, parts: [] },
    defender_strength: { total: 10, parts: [] },
    attacker_roll: 0,
    defender_roll: 0,
  };
  const lines = formatEvents([
    { ...battleBase, attacker: 21, defender_hp_after: 40 },
    { ...battleBase, attacker: 22, attacker_at: { q: 3, r: 2 }, defender_hp_after: 0 },
    { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Spearman', at: atHex, unit_name: '1 Gold' },
  ], ctx);
  const combat = lines.filter((l) => l.category === 'combat');
  expect(combat).toHaveLength(1);
  expect(combat[0].literalPrefix).toBe('1 Gold');
  expect(combat[0].text).toContain('1 Gold (your Spearman) was destroyed');
  expect(combat[0].text).toContain('combined assault');
  expect(lineSegments(combat[0])[0]).toEqual({ text: '1 Gold', literal: true });

  // A player-authored name starting with "an unknown empire" must not be capitalized by line().
  const literalLine = formatEvent(
    { type: 'UnitDestroyed', unit: 8, owner: 0, unit_kind: 'Spearman', at: atHex, unit_name: 'an unknown empire guard' },
    ctx,
  )!;
  expect(literalLine.text.startsWith('an unknown empire guard (')).toBe(true);
  expect(literalLine.literalPrefix).toBe('an unknown empire guard');
});

describe('upgrade report', () => {
  const player = (id: number, faction: Faction) => ({ id, name: `P${id}`, faction, team: id, is_human: id === 0, alive: true, vp: 0, vp_sources: [], cities: 1, faction_goal_done: false });
  const viewWith = (faction: Faction, units: { id: number; kind: string }[], aircraft: { id: number; kind: string }[] = []) => ({
    me: 0, team: 0, cities: [], diplomacy: { relations: [] }, players: [player(0, faction)],
    units: units.map((u) => ({ ...u, owner: 0, pos: { q: 1, r: 1 } })),
    aircraft: aircraft.map((a) => ({ ...a, owner: 0 })),
  } as unknown as PlayerView);
  const upgrade = (to: UnitKind, unit = 7): Event => ({ type: 'UnitUpgraded', unit, owner: 0, to, gold: 210 });

  it('names the unit it was before the upgrade, never the new kind twice', () => {
    const ctx = contextFromViews(viewWith('Switzerland', [{ id: 7, kind: 'Spearman' }]), viewWith('Switzerland', [{ id: 7, kind: 'Rifleman' }]));
    expect(formatEvent(upgrade('Rifleman'), ctx).text).toBe('Your Spearman upgraded to Rifleman for 210 Gold');
  });
  it("uses the faction's own unit names on both sides", () => {
    const ctx = contextFromViews(viewWith('Sparta', [{ id: 7, kind: 'Spearman' }]), viewWith('Sparta', [{ id: 7, kind: 'Pikeman' }]));
    const from = itemName({ kind: 'Unit', unit: 'Spearman' }, 'Sparta');
    const to = itemName({ kind: 'Unit', unit: 'Pikeman' }, 'Sparta');
    expect(formatEvent(upgrade('Pikeman'), ctx).text).toBe(`Your ${from} upgraded to ${to} for 210 Gold`);
  });
  it('names no source when the earlier view is unknown', () => {
    const ctx = contextFromViews(null, viewWith('Switzerland', [{ id: 7, kind: 'Rifleman' }]));
    expect(formatEvent(upgrade('Rifleman'), ctx).text).toBe('Your unit upgraded to Rifleman for 210 Gold');
  });
  it('names an upgraded aircraft by its old kind', () => {
    const ctx = contextFromViews(viewWith('Germany', [], [{ id: 40, kind: 'Biplane' }]), viewWith('Germany', [], [{ id: 40, kind: 'Fighter' }]));
    expect(formatEvent(upgrade('Fighter', 40), ctx).text).toBe('Your Biplane upgraded to Fighter for 210 Gold');
  });
});

describe('air strike volleys and bombardment (#1719)', () => {
  const b = (total: number) => ({ total, parts: [] });
  const strike = (attacker: number, damage: number, hpAfter: number): Event => ({
    type: 'Battle',
    attacker,
    attacker_owner: 0,
    defender: { kind: 'Unit', unit: 90, owner: 2, unit_kind: 'Tank' },
    at: { q: 2, r: 2 },
    attacker_at: { q: 0, r: 0 },
    attacker_strength: b(90),
    defender_strength: b(50),
    attacker_roll: 0,
    defender_roll: 0,
    meeting: false,
    damage_to_attacker: 0,
    damage_to_defender: damage,
    attacker_hp_after: 100,
    defender_hp_after: hpAfter,
    ranged: true,
    air_strike: true,
  });

  it('groups six air strikes against a 32-HP garrison into one line capped at 32 health and one destruction', () => {
    const bomberCtx: ReportContext = {
      ...ctx,
      unitKind: (id) => (id >= 10 && id <= 15 ? 'Bomber' : ctx.unitKind(id)),
      unitHpBefore: (id) => (id === 90 ? 32 : null),
    };
    const damages = [222, 155, 108, 95, 88, 74];
    const events: Event[] = [
      ...damages.map((d, i) => strike(10 + i, d, 0)),
      { type: 'UnitDestroyed', unit: 90, owner: 2, unit_kind: 'Tank', at: { q: 2, r: 2 } },
    ];
    const lines = formatEvents(events, bomberCtx).filter((l) => l.category === 'combat');
    expect(lines).toHaveLength(1);
    expect(lines[0].text).toBe("Your 6 Bombers struck Hollow Crown's Tank at this tile: −32 health, destroyed");
    expect(lines[0].details).toHaveLength(6);
    expect(lines[0].details[0]).toContain('222 damage');
    expect(lines[0].details[0]).not.toContain('raw damage');
  });

  it('omits raw overkill damage on a volley kill when starting HP is unknown or a same-turn upgrade intervened', () => {
    const bomberCtx: ReportContext = {
      ...ctx,
      unitKind: (id) => (id >= 10 && id <= 11 ? 'Bomber' : ctx.unitKind(id)),
      unitHpBefore: () => null,
    };
    const lines = formatEvents([strike(10, 222, 0), strike(11, 155, 0)], bomberCtx).filter((l) => l.category === 'combat');
    expect(lines).toHaveLength(1);
    expect(lines[0].text).toBe("Your 2 Bombers struck Hollow Crown's Tank at this tile: destroyed");

    // If a Castrum upgrade intervened on the same turn, turn-start HP (32) is stale and must not be printed as the loss.
    const upgradedCtx: ReportContext = { ...bomberCtx, unitHpBefore: (id) => (id === 90 ? 32 : null) };
    const upgradedLines = formatEvents([
      { type: 'UnitUpgraded', unit: 90, owner: 2, to: 'Tank', gold: 100 },
      strike(10, 222, 0),
      strike(11, 155, 0),
    ], upgradedCtx).filter((l) => l.category === 'combat');
    expect(upgradedLines).toHaveLength(1);
    expect(upgradedLines[0].text).toBe("Your 2 Bombers struck Hollow Crown's Tank at this tile: destroyed");

    // A single lethal ranged hit after a same-turn UnitUpgraded also omits the HP debit and keeps damage in details.
    const singleUpgraded = formatEvents([
      { type: 'UnitUpgraded', unit: 90, owner: 2, to: 'Tank', gold: 100 },
      strike(10, 222, 0),
    ], upgradedCtx).filter((l) => l.category === 'combat');
    expect(singleUpgraded).toHaveLength(1);
    expect(singleUpgraded[0].text).toBe("Your Bomber bombarded Hollow Crown's Tank at this tile, from 4 tiles NW: destroyed");
    expect(singleUpgraded[0].details.join(' ')).toContain('Dealt 222 damage');
  });

  it('reports city volley total damage separately from remaining city health, including already-fallen cities', () => {
    const cityStrike = (attacker: number, damage: number, hpAfter: number): Event => ({
      type: 'Battle',
      attacker,
      attacker_owner: 0,
      defender: { kind: 'City', city: 1, owner: 2 },
      at: { q: 2, r: 2 },
      attacker_at: { q: 0, r: 0 },
      attacker_strength: b(90),
      defender_strength: b(40),
      attacker_roll: 0,
      defender_roll: 0,
      meeting: false,
      damage_to_attacker: 0,
      damage_to_defender: damage,
      attacker_hp_after: 100,
      defender_hp_after: hpAfter,
      ranged: true,
      air_strike: true,
    });
    const bomberCtx: ReportContext = {
      ...ctx,
      unitKind: (id) => (id >= 10 && id <= 11 ? 'Bomber' : ctx.unitKind(id)),
      cityHpBefore: (id) => (id === 1 ? 5 : null),
    };
    const fellLines = formatEvents([cityStrike(10, 60, 0), cityStrike(11, 50, 0)], bomberCtx).filter((l) => l.category === 'combat');
    expect(fellLines).toHaveLength(1);
    expect(fellLines[0].text).toBe("Your 2 Bombers struck Hollow Crown's city Tithe Station at this tile: 110 total damage, the city fell to 0 health");

    const alreadyZeroCtx: ReportContext = { ...bomberCtx, cityHpBefore: (id) => (id === 1 ? 0 : null) };
    const alreadyZeroLines = formatEvents([cityStrike(10, 40, 0), cityStrike(11, 35, 0)], alreadyZeroCtx).filter((l) => l.category === 'combat');
    expect(alreadyZeroLines).toHaveLength(1);
    expect(alreadyZeroLines[0].text).toBe("Your 2 Bombers struck Hollow Crown's city Tithe Station at this tile: 75 total damage (0 health left)");

    const unknownCityCtx: ReportContext = { ...bomberCtx, cityHpBefore: () => null };
    const unknownCityLines = formatEvents([cityStrike(10, 40, 0), cityStrike(11, 35, 0)], unknownCityCtx).filter((l) => l.category === 'combat');
    expect(unknownCityLines).toHaveLength(1);
    expect(unknownCityLines[0].text).toBe("Your 2 Bombers struck Hollow Crown's city Tithe Station at this tile: 75 total damage (0 health left)");
  });

  it('reports bombardment losses, killing-strike overkill, and a shot at the last population', () => {
    const surviving: Event[] = [
      { type: 'CityBombarded', city: 1, owner: 2, by: 0, at: { q: 2, r: 2 }, population_lost: 1, population_left: 2, overkill: 1 },
    ];
    const survivingLines = formatEvents(surviving, ctx);
    expect(survivingLines).toHaveLength(1);
    expect(survivingLines[0].text).toBe("Hollow Crown's city Tithe Station lost 1 population to your air strikes spilling past its garrison: 2 left");
    expect(survivingLines[0].details[0]).toContain('damage to spare');

    const last = formatEvent({ type: 'CityBombarded', city: 1, owner: 2, by: 0, at: { q: 2, r: 2 }, population_lost: 0, population_left: 1 }, ctx);
    expect(last.text).toBe("Hollow Crown's city Tithe Station lost no population to your bombardment: ranged attacks can't kill the last one");
    expect(last.details[0]).toBe('Move a melee unit in to take it.');
    const ours = formatEvent({ type: 'CityBombarded', city: 1, owner: 0, by: 2, at: { q: 2, r: 2 }, population_lost: 0, population_left: 1 }, ctx);
    expect(ours.details[0]).toBe('An enemy melee unit can capture it. Move a unit in.');
    const watched = formatEvent({ type: 'CityBombarded', city: 1, owner: 2, by: 3, at: { q: 2, r: 2 }, population_lost: 0, population_left: 1 }, ctx);
    expect(watched.details[0]).toBe('Only a melee unit can take it.');
    // A shot that did nothing gets no line of its own; without the city's line, it takes no health off.
    const wasted: Event = { type: 'Battle', attacker: 10, attacker_owner: 0, defender: { kind: 'City', city: 1, owner: 2 }, at: { q: 2, r: 2 }, attacker_at: { q: 0, r: 0 },
      attacker_strength: { total: 30, parts: [] }, defender_strength: { total: 20, parts: [] }, attacker_roll: 0, defender_roll: 0, meeting: false,
      damage_to_attacker: 0, damage_to_defender: 0, attacker_hp_after: 100, defender_hp_after: 0, ranged: true };
    const lines = formatEvents([wasted, { type: 'CityBombarded', city: 1, owner: 2, by: 0, at: { q: 2, r: 2 }, population_lost: 0, population_left: 1 }], { ...ctx, cityHpBefore: () => 0 });
    expect(lines.map((l) => l.text)).toEqual([last.text]);
    const alone = formatEvents([wasted], { ...ctx, cityHpBefore: () => 0 })[0];
    expect(alone.text).toMatch(/: no damage \(already at 0 health\)$/);
    expect(alone.hp).toBeUndefined();
    expect(alone.tone).toBe('neutral');

    // A sack the same turn is its own line.
    const sack: Event[] = [
      { type: 'CityBombarded', city: 1, owner: 2, by: 0, at: { q: 2, r: 2 }, population_lost: 1, population_left: 1 },
      { type: 'CityRazed', city: 1, from: 2, by: 0, at: { q: 2, r: 2 }, sack_gold: 100 },
    ];
    expect(formatEvents(sack, ctx)).toHaveLength(2);
  });
});

describe('your losses (#2097)', () => {
  const bd = (total: number) => ({ total, parts: [['Base', total]] as [string, number][] });
  const hit = (over: Partial<Extract<Event, { type: 'Battle' }>> = {}): Event => ({
    type: 'Battle', attacker: 50, attacker_owner: 2, defender: { kind: 'Unit', unit: 9, owner: 0, unit_kind: 'Scout' }, at: { q: 2, r: 2 },
    attacker_strength: bd(60), defender_strength: bd(10), attacker_roll: 0, defender_roll: 0, meeting: false,
    damage_to_attacker: 0, damage_to_defender: 100, attacker_hp_after: 100, defender_hp_after: 0, ranged: true, air_strike: true, ...over,
  } as Event);
  const destroyed: Event = { type: 'UnitDestroyed', unit: 9, owner: 0, unit_kind: 'Scout', at: { q: 2, r: 2 } };

  it('is one line under Losses: the air strike that destroyed your unit, never a second "destroyed" line', () => {
    const lines = formatEvents([hit(), destroyed], { ...ctx, unitHpBefore: (id) => (id === 9 ? 100 : null) });
    const losses = lines.filter((l) => l.category === 'losses');
    expect(losses).toHaveLength(1);
    expect(lines.filter((l) => l.category === 'combat')).toHaveLength(0);
    expect(losses[0].text).toMatch(/^Hollow Crown's air strike destroyed your Scout .*\(from out of sight\)\.$/);
    expect(losses[0].text).not.toContain('health');
    expect(losses[0].text).not.toContain('unit');
    expect(losses[0].weight).toBe(2);
  });

  it('keeps the destroyed line, under Losses, when no battle was seen', () => {
    const lines = formatEvents([destroyed], ctx);
    expect(lines.map((l) => [l.category, l.weight])).toEqual([['losses', 2]]);
  });
});

describe('single death and tile per fight (#2153)', () => {
  const bd = (total: number) => ({ total, parts: [['Base', total]] as [string, number][] });
  const atkTile = { q: 6, r: 2 };
  const defTile = { q: 7, r: 2 };
  const withPlace: ReportContext = {
    ...ctx,
    place: (h) => `${h.q - 2} tiles E of Agra`,
  };

  it('drops the duplicate death sentence and matches the battle tile when a named veteran attacker falls', () => {
    const fight: Event = {
      type: 'Battle', attacker: 11, attacker_owner: 0, attacker_at: atkTile,
      defender: { kind: 'Unit', unit: 22, owner: 2, unit_kind: 'Spearman' }, at: defTile,
      attacker_strength: bd(20), defender_strength: bd(35), attacker_roll: 0, defender_roll: 0,
      meeting: false, damage_to_attacker: 40, damage_to_defender: 20,
      attacker_hp_after: 0, defender_hp_after: 80, ranged: false,
    } as Event;
    const fell: Event = {
      type: 'UnitDestroyed', unit: 11, owner: 0, unit_kind: 'Pikeman', at: atkTile, unit_name: '1st Legio',
    };
    const lines = formatEvents([fight, fell], withPlace);
    expect(lines).toHaveLength(2);
    expect(lines[0].text).not.toContain('was destroyed');
    expect(lines[0].text).toContain('5 tiles E of Agra');
    expect(lines[1].text).toContain('1st Legio');
    expect(lines[1].text).toContain('5 tiles E of Agra');
    expect(lines[1].text).not.toContain('4 tiles E of Agra');
    expect(lines[1].at).toEqual(defTile);
  });

  it('drops the duplicate death sentence when a rival unit dies in melee and a UnitDestroyed line follows', () => {
    const fight: Event = {
      type: 'Battle', attacker: 11, attacker_owner: 0, attacker_at: atkTile,
      defender: { kind: 'Unit', unit: 22, owner: 2, unit_kind: 'Scout' }, at: defTile,
      attacker_strength: bd(35), defender_strength: bd(10), attacker_roll: 0, defender_roll: 0,
      meeting: false, damage_to_attacker: 12, damage_to_defender: 55,
      attacker_hp_after: 88, defender_hp_after: 0, ranged: false,
    } as Event;
    const fell: Event = {
      type: 'UnitDestroyed', unit: 22, owner: 2, unit_kind: 'Scout', at: defTile,
    };
    const lines = formatEvents([fight, fell], withPlace);
    expect(lines).toHaveLength(2);
    expect(lines[0].text).not.toContain('was destroyed');
    expect(lines[1].text).toContain('was destroyed');
    expect(lines[1].text).toContain('5 tiles E of Agra');
  });

  it('keeps the death sentence on the single line when an unnamed own unit dies in melee (UnitDestroyed suppressed)', () => {
    const fight: Event = {
      type: 'Battle', attacker: 11, attacker_owner: 0, attacker_at: atkTile,
      defender: { kind: 'Unit', unit: 22, owner: 2, unit_kind: 'Spearman' }, at: defTile,
      attacker_strength: bd(20), defender_strength: bd(35), attacker_roll: 0, defender_roll: 0,
      meeting: false, damage_to_attacker: 40, damage_to_defender: 20,
      attacker_hp_after: 0, defender_hp_after: 80, ranged: false,
    } as Event;
    const fell: Event = {
      type: 'UnitDestroyed', unit: 11, owner: 0, unit_kind: 'Pikeman', at: atkTile,
    };
    const lines = formatEvents([fight, fell], withPlace);
    expect(lines).toHaveLength(1);
    expect(lines[0].text).toMatch(/ Your .+ was destroyed\.$/);
  });
});

it('keeps a count, a turn and a dot with its neighbour on one line', () => {
  expect(keepTurns('The Swiss are 2 VP from victory: 8 of 10 · turn 18')).toBe('The Swiss are 2 VP from victory: 8\u00a0of\u00a010\u00a0· turn\u00a018');
  expect(keepTurns('Peace of 1648')).toBe('Peace of 1648');
});

describe('supported defence report details (#5148)', () => {
  const bd = (total: number) => ({ total, parts: [['Base', total]] as [string, number][] });
  const at = { q: 5, r: 4 };
  const baseCtx: ReportContext = {
    ...ctx,
    me: 0,
    team: [0, 1],
    playerName: (id) => (id === null ? 'nobody' : ['Byzantium', 'Ally', 'Rome', 'Athens'][id] ?? `E${id}`),
    empireOf: (id) => ['Byzantium', 'Ally', 'Rome', 'Athens'][id] ?? `E${id}`,
    unitKind: (id) => (id === 7 ? 'Spearman' : id === 8 ? 'Spearman' : id === 9 ? 'Spearman' : null),
    cityName: () => 'Thessalonica',
    cityPos: () => at,
    place: () => 'Thessalonica',
  };
  const supportedHit = (over: Partial<Extract<Event, { type: 'Battle' }>> = {}): Extract<Event, { type: 'Battle' }> => ({
    type: 'Battle',
    attacker: 7,
    attacker_owner: 0,
    defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Spearman' },
    at,
    attacker_at: { q: 6, r: 3 },
    attacker_strength: bd(20),
    defender_strength: bd(24),
    damage_to_attacker: 69,
    damage_to_defender: 13,
    attacker_roll: 100,
    defender_roll: 100,
    attacker_hp_after: 31,
    defender_hp_after: 12,
    ranged: false,
    meeting: false,
    ...over,
  });

  it('adds one support detail line to a single attack while keeping the headline unchanged', () => {
    const plain = formatEvent(supportedHit(), baseCtx);
    const withSupport = formatEvent(supportedHit({ support_shared: 1, support_reply: 34 }), baseCtx);
    expect(withSupport.text).toBe(plain.text);
    expect(withSupport.details).toEqual([
      ...plain.details,
      '1 supporting unit shared the damage. Support dealt 34 of the 69 damage taken.',
    ]);
  });

  it('shows each half only when above zero, handles plural, and handles all-support reply', () => {
    const plural = formatEvent(supportedHit({ support_shared: 2, support_reply: 48 }), baseCtx);
    expect(plural.details.at(-1)).toBe('2 supporting units shared the damage. Support dealt 48 of the 69 damage taken.');

    const shareOnly = formatEvent(supportedHit({ support_shared: 1 }), baseCtx);
    expect(shareOnly.details.at(-1)).toBe('1 supporting unit shared the damage.');

    const replyOnly = formatEvent(supportedHit({ support_reply: 34 }), baseCtx);
    expect(replyOnly.details.at(-1)).toBe('Support dealt 34 of the 69 damage taken.');

    const allSupport = formatEvent(supportedHit({ damage_to_attacker: 34, support_reply: 34 }), baseCtx);
    expect(allSupport.details.at(-1)).toBe('Support dealt all 34 damage taken.');

    // Unsupported or older event without the fields keeps exact current text.
    const legacy = formatEvent(supportedHit(), baseCtx);
    expect(legacy.details.join(' ')).not.toMatch(/support/i);
  });

  it('says damage taken when a dead attacker took more damage than its remaining health, alone and in a combined assault', () => {
    const woundedCtx: ReportContext = { ...baseCtx, unitHpBefore: (id) => (id === 7 ? 59 : id === 8 ? 20 : null) };
    const deadSolo = formatEvent(
      supportedHit({ damage_to_defender: 40, damage_to_attacker: 63, attacker_hp_after: 0, support_reply: 40 }),
      woundedCtx,
    );
    expect(deadSolo.text).toContain('−59 health');
    expect(deadSolo.details.at(-1)).toBe('Support dealt 40 of the 63 damage taken.');

    const deadCombined = formatEvents([
      supportedHit({ attacker: 7, damage_to_attacker: 32, attacker_hp_after: 27, support_shared: 1, support_reply: 20 }),
      supportedHit({ attacker: 8, damage_to_attacker: 31, attacker_hp_after: 0, support_shared: 1, support_reply: 20 }),
    ], woundedCtx);
    expect(deadCombined[0].details.at(-1)).toBe(
      '1 supporting unit shared the damage. Support dealt 40 of the 63 damage taken.',
    );
  });

  it('shows the support line across attacker, defender and onlooker on Mine, Team and Everyone filters', () => {
    const ev = supportedHit({ support_shared: 1, support_reply: 34 });
    const views: { label: string; context: ReportContext; filters: ('mine' | 'team' | 'all')[] }[] = [
      { label: 'attacker', context: { ...baseCtx, me: 0, team: [0, 1] }, filters: ['mine', 'team', 'all'] },
      { label: 'teammate', context: { ...baseCtx, me: 1, team: [0, 1] }, filters: ['team', 'all'] },
      { label: 'defender', context: { ...baseCtx, me: 2, team: [2] }, filters: ['mine', 'team', 'all'] },
      { label: 'onlooker', context: { ...baseCtx, me: 3, team: [3] }, filters: ['all'] },
    ];
    for (const v of views) {
      const lines = formatEvents([ev], v.context);
      for (const f of v.filters) {
        const shown = filterLines(lines, f, v.context);
        expect(shown, `${v.label}/${f}`).toHaveLength(1);
        expect(shown[0].details.at(-1), `${v.label}/${f}`).toBe(
          '1 supporting unit shared the damage. Support dealt 34 of the 69 damage taken.',
        );
      }
    }
  });

  it('adds one summary support line to a combined assault while keeping the headline unchanged', () => {
    const plainGroup = [
      supportedHit({ attacker: 7, damage_to_attacker: 35, attacker_hp_after: 65 }),
      supportedHit({ attacker: 8, damage_to_attacker: 34, attacker_hp_after: 66 }),
    ];
    const supGroup = [
      supportedHit({ attacker: 7, damage_to_attacker: 35, attacker_hp_after: 65, support_shared: 1, support_reply: 17 }),
      supportedHit({ attacker: 8, damage_to_attacker: 34, attacker_hp_after: 66, support_shared: 1, support_reply: 17 }),
    ];
    const [plainLine] = formatEvents(plainGroup, baseCtx);
    const [supLine] = formatEvents(supGroup, baseCtx);
    expect(supLine.text).toBe(plainLine.text);
    expect(supLine.details).toEqual([
      ...plainLine.details,
      '1 supporting unit shared the damage. Support dealt 34 of the 69 damage taken.',
    ]);
  });
});

describe('city hit garrison loss wording (#5155)', () => {
  const bd = (total: number) => ({ total, parts: [['Base', total]] as [string, number][] });
  const at = { q: 13, r: 24 };
  const cityDef = { kind: 'City' as const, city: 1, owner: 2 };
  const alesiaCtx: ReportContext = {
    ...ctx,
    me: 0,
    team: [0],
    playerFaction: (id) => (id === 0 ? 'Aztecs' : 'Celts'),
    empireOf: (id) => (id === 0 ? 'Aztecs' : 'Celts'),
    unitKind: (id) => (id === 1 ? 'Scout' : id === 2 ? 'Spearman' : id === 3 ? 'Archer' : id === 4 ? 'Archer' : null),
    cityName: () => 'Alesia',
    cityPos: () => at,
    place: () => 'Alesia',
    cityHpBefore: () => 57,
    cityWallsBefore: () => 0,
  };
  const cityHit = (over: Partial<Extract<Event, { type: 'Battle' }>>): Extract<Event, { type: 'Battle' }> => ({
    type: 'Battle',
    attacker: 2,
    attacker_owner: 0,
    defender: cityDef,
    at,
    attacker_at: { q: 14, r: 23 },
    attacker_strength: bd(24),
    defender_strength: bd(16),
    damage_to_attacker: 8,
    damage_to_defender: 45,
    attacker_roll: 100,
    defender_roll: 100,
    attacker_hp_after: 92,
    defender_hp_after: 0,
    ranged: false,
    meeting: false,
    ...over,
  });

  it('1. combined assault: shows city health and garrison loss in one shared phrasing, keeping headline unchanged', () => {
    const scout = cityHit({ attacker: 1, damage_to_defender: 27, damage_to_attacker: 8 });
    const eagle = cityHit({ attacker: 2, damage_to_defender: 45, damage_to_attacker: 8, garrison_loss: 11 });
    const [legacy] = formatEvents([scout, cityHit({ attacker: 2, damage_to_defender: 45, damage_to_attacker: 8 })], alesiaCtx);
    const [line] = formatEvents([scout, eagle], alesiaCtx);
    expect(line.text).toBe(legacy.text);
    expect(line.details).toEqual([
      'Your Scout dealt 27 and took 8.',
      'Your Eagle Warrior dealt 30 to city health and 11 to its garrison, and took 8.',
    ]);
    // Legacy event without garrison_loss keeps exact existing text.
    expect(legacy.details).toEqual([
      'Your Scout dealt 27 and took 8.',
      'Your Eagle Warrior dealt 30 to city health and took 8.',
    ]);
  });

  it('2. single attack: replaces "(N carried past 0 health)" with garrison loss, and preserves legacy events', () => {
    const singleCtx = { ...alesiaCtx, cityHpBefore: () => 30 };
    const legacy = formatEvent(cityHit({ damage_to_defender: 45, damage_to_attacker: 8 }), singleCtx);
    expect(legacy.details[1]).toBe('Dealt 30 to city health (15 carried past 0 health), took 8.');

    const withGarrison = formatEvent(cityHit({ damage_to_defender: 45, damage_to_attacker: 8, garrison_loss: 11 }), singleCtx);
    expect(withGarrison.text).toBe(legacy.text);
    expect(withGarrison.details[1]).toBe('Your Eagle Warrior dealt 30 to city health and 11 to its garrison, and took 8.');
    expect(withGarrison.details[1]).not.toContain('carried past');

    const rangedWithGarrison = formatEvent(
      cityHit({ attacker: 3, ranged: true, damage_to_defender: 45, damage_to_attacker: 0, garrison_loss: 11 }),
      singleCtx,
    );
    expect(rangedWithGarrison.details[1]).toBe(
      "Your Archer dealt 30 to city health and 11 to its garrison. A ranged attack, so the target couldn't hit back.",
    );
  });

  it('3. capture details: uses shared wording only with garrison_loss and keeps legacy capture lines identical', () => {
    const scout = cityHit({ attacker: 1, damage_to_defender: 27, damage_to_attacker: 8 });
    const eagle = cityHit({ attacker: 2, damage_to_defender: 45, damage_to_attacker: 8, garrison_loss: 11 });
    const capEv: Event = { type: 'CityCaptured', city: 1, from: 2, to: 0 };
    const [captured] = formatEvents([scout, eagle, capEv], alesiaCtx);
    expect(captured.details[0]).toBe('Your Scout dealt 27 and took 8.');
    expect(captured.details[1]).toBe('Your Eagle Warrior dealt 30 to city health and 11 to its garrison, and took 8.');

    // Legacy captures (no garrison_loss) keep exact prior text with known health, Walls, or 0 health.
    const plainEagle = cityHit({ attacker: 2, damage_to_defender: 45, damage_to_attacker: 8 });
    const [legacyKnownHp] = formatEvents([scout, plainEagle, capEv], alesiaCtx);
    expect(legacyKnownHp.details.slice(0, 2)).toEqual([
      'Your Scout dealt 27 and took 8.',
      'Your Eagle Warrior dealt 45 and took 8.',
    ]);

    const wallsCtx = { ...alesiaCtx, cityHpBefore: () => 30, cityWallsBefore: () => 20 };
    const [legacyWalls] = formatEvents([scout, plainEagle, capEv], wallsCtx);
    expect(legacyWalls.details.slice(0, 2)).toEqual([
      'Your Scout dealt 27 and took 8.',
      'Your Eagle Warrior dealt 45 and took 8.',
    ]);

    const zeroCtx = { ...alesiaCtx, cityHpBefore: () => 0, cityWallsBefore: () => 0 };
    const [legacyZero] = formatEvents([scout, plainEagle, capEv], zeroCtx);
    expect(legacyZero.details.slice(0, 2)).toEqual([
      'Your Scout dealt 27 and took 8.',
      'Your Eagle Warrior dealt 45 and took 8.',
    ]);

    const oldCtx = { ...alesiaCtx, cityHpBefore: undefined, cityWallsBefore: undefined };
    const [legacyUnknown] = formatEvents([scout, plainEagle, capEv], oldCtx);
    expect(legacyUnknown.details.slice(0, 2)).toEqual([
      'Your Scout dealt 27 and took 8.',
      'Your Eagle Warrior dealt 45 and took 8.',
    ]);
  });

  it('4. ranged volley details: uses the shared city-hit wording with garrison loss', () => {
    const shot1 = cityHit({ attacker: 3, ranged: true, damage_to_defender: 27, damage_to_attacker: 0 });
    const shot2 = cityHit({ attacker: 4, ranged: true, damage_to_defender: 45, damage_to_attacker: 0, garrison_loss: 11 });
    const [volley] = formatEvents([shot1, shot2], alesiaCtx);
    expect(volley.details[0]).toBe('Your Archer: 27 damage (strength 24 (Base 24) vs 16 (Base 16)).');
    expect(volley.details[1]).toBe(
      'Your Archer dealt 30 to city health and 11 to its garrison (strength 24 (Base 24) vs 16 (Base 16)).',
    );

    // Older volley without garrison_loss keeps exact existing text.
    const [legacyVolley] = formatEvents(
      [shot1, cityHit({ attacker: 4, ranged: true, damage_to_defender: 45, damage_to_attacker: 0 })],
      alesiaCtx,
    );
    expect(legacyVolley.details[1]).toBe('Your Archer: 45 damage (strength 24 (Base 24) vs 16 (Base 16)).');
  });

  it('keeps the plain total with a separate garrison-loss sentence when city starting health is unknown or stale', () => {
    const unknownCtx: ReportContext = { ...alesiaCtx, cityHpBefore: undefined, cityWallsBefore: undefined };
    // Stale remembered fog health (200 HP) makes allocateCityDamage produce past === 0 for a 45-damage hit.
    const staleCtx: ReportContext = { ...alesiaCtx, cityHpBefore: () => 200, cityWallsBefore: () => 0 };

    for (const [label, c] of [['unknown', unknownCtx], ['stale', staleCtx]] as const) {
      const scout = cityHit({ attacker: 1, damage_to_defender: 27, damage_to_attacker: 8 });
      const eagle = cityHit({ attacker: 2, damage_to_defender: 45, damage_to_attacker: 8, garrison_loss: 11 });
      const capEv: Event = { type: 'CityCaptured', city: 1, from: 2, to: 0 };

      // Combined assault
      const [combined] = formatEvents([scout, eagle], c);
      expect(combined.details[1], `${label} combined`).toBe(
        'Your Eagle Warrior dealt 45 and took 8. The garrison lost 11 health.',
      );

      // Capture details
      const [captured] = formatEvents([scout, eagle, capEv], c);
      expect(captured.details[1], `${label} capture`).toBe(
        'Your Eagle Warrior dealt 45 and took 8. The garrison lost 11 health.',
      );

      // Single melee attack
      const singleMelee = formatEvent(eagle, c);
      expect(singleMelee.details[1], `${label} single melee`).toBe(
        'Your Eagle Warrior dealt 45 and took 8. The garrison lost 11 health.',
      );

      // Single ranged attack
      const singleRanged = formatEvent(
        cityHit({ attacker: 3, ranged: true, damage_to_defender: 45, damage_to_attacker: 0, garrison_loss: 11 }),
        c,
      );
      expect(singleRanged.details[1], `${label} single ranged`).toBe(
        "Your Archer dealt 45 damage. The garrison lost 11 health. A ranged attack, so the target couldn't hit back.",
      );

      // Ranged volley
      const shot1 = cityHit({ attacker: 3, ranged: true, damage_to_defender: 27, damage_to_attacker: 0 });
      const shot2 = cityHit({ attacker: 4, ranged: true, damage_to_defender: 45, damage_to_attacker: 0, garrison_loss: 11 });
      const [volley] = formatEvents([shot1, shot2], c);
      expect(volley.details[1], `${label} volley`).toBe(
        'Your Archer: 45 damage (strength 24 (Base 24) vs 16 (Base 16)). The garrison lost 11 health.',
      );
    }
  });

  it('handles a second hit reaching the garrison after the city is already at 0 health', () => {
    const lowCtx = { ...alesiaCtx, cityHpBefore: () => 20 };
    const hit1 = cityHit({ attacker: 1, damage_to_defender: 27, damage_to_attacker: 8, garrison_loss: 5 });
    const hit2 = cityHit({ attacker: 2, damage_to_defender: 45, damage_to_attacker: 8, garrison_loss: 22 });
    const [line] = formatEvents([hit1, hit2], lowCtx);
    expect(line.details).toEqual([
      'Your Scout dealt 20 to city health and 5 to its garrison, and took 8.',
      'Your Eagle Warrior dealt 22 to its garrison and took 8.',
    ]);
  });
});
