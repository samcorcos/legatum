import { fightLabel } from './losses';
import { FACTION_ADJECTIVE, GREAT_WORKS, itemName, pluralUnit } from '../data';
import { filmUrl } from './filmManifest';
import { worldWonderHistory } from '../wonderHistory';
import { beforeAll, describe, expect, it } from 'vitest';
import { meetEveryone } from '../test/meetEveryone';
import { FixtureClient } from '../test/fixtureEngine';
import { playAs } from '../test/playAs';
import { visible_events_json } from '../wasm-pkg/legatum.js';
import type { Event, Faction, Hex, PlayerView, RuinReward } from '../types';
import { momentsForTurn, planMoments, ruinText, type Moment } from './moments';
import { soundHooksForMoments } from './feedback';
import { celebrationFrame } from './mapEffect';
import { feedbackForTurn } from '../feel/turnFeedback';
import { contextFromViews, formatEvent, formatEvents } from '../format';
import { tileIndex } from '../hex';
import { empireOfPlayer, PEOPLE_NAME } from '../empires';
import { withThe } from '../resources';
import { withV2 } from '../test/vpV2Fixture';

const visibleEvents = (events: Event[], before: PlayerView, after: PlayerView): Event[] =>
  JSON.parse(visible_events_json(JSON.stringify(events), JSON.stringify(before), JSON.stringify(after)));

let view: PlayerView;
beforeAll(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  client.endTurn({});
  view = meetEveryone(client.view(0));
  view.economy.bankruptcy = null;
  view.units = view.units.filter((u) => u.owner === 0);
  for (const c of view.cities) if (c.detail) c.detail.yields.total.food = c.population * 2;
});
const gold: RuinReward = { kind: 'Gold', amount: 40, balance: 80, affordable: null };
const find = (reward: RuinReward = gold, owner = 0): Event => ({ type: 'RuinExplored', unit: 1, owner, at: { q: 2, r: 2 }, reward });
const map = (events: Event[], before = view) => momentsForTurn(events, 0, before, view);

describe('VP v2 moments', () => {
  it('announces a technology reveal once with nearby and owned explored deposits', () => {
    const after = structuredClone(view);
    const city = after.cities.find((c) => c.owner === 0)!;
    const index = tileIndex(city.pos, after.width, after.height);
    after.tiles[index] = { ...after.tiles[index], resource: 'Iron', owner: 0, explored: true };
    const events = [
      { type: 'TechResearched', player: 0, tech: 'IronWorking' },
      { type: 'ResourcesRevealed', player: 0, resource: 'Iron', city: city.id, sources: 1, supply: 2 },
      { type: 'ResourcesRevealed', player: 0, resource: 'Iron', city: null, sources: 0, supply: 0 },
    ] as Event[];
    const cards = momentsForTurn(events, 0, view, after).filter((m) => m.title === 'Iron revealed');
    expect(cards).toHaveLength(1);
    expect(cards[0].effect).toBe('1 deposit near you, 1 inside your borders');
    expect(momentsForTurn(events.slice(1), 0, view, after).some((m) => m.title === 'Iron revealed')).toBe(false);
  });
  const run = (events: Event[]) => momentsForTurn(events, 0, view, withV2(view, { era: 2, scored: [2] }));

  it('entering an era is your held era card that lists each open Age card; paying one is a major +1 VP moment with its takeover', () => {
    const [entered] = run([{ type: 'EraEntered', player: 0, era: 2, first: false }]);
    expect(entered).toMatchObject({ tier: 'major', title: 'The Classical era', kicker: 'A new era', effect: 'A new era begins' });
    // A rival's entry is a notable card for a teammate only; elsewhere it is the report line and the era notice.
    expect(run([{ type: 'EraEntered', player: 2, era: 2, first: true }])).toEqual([]);
    const [scored] = run([{ type: 'EraObjectiveScored', player: 0, era: 2, slot: 1, objective: 'Gain 4 cities' }]);
    expect(scored).toMatchObject({ tier: 'major', title: 'The Classical Age', effect: '+1 VP, kept for good', kicker: 'Age card paid', emblem: 'milestone' });
    expect(scored.deltas).toEqual([{ counter: 'vp', amount: 1 }]);
    expect(scored.vp).toMatchObject({ amount: 1, keep: 'Kept for good. Nobody can take it.' });
    // A rival's score is a report line, not your card.
    expect(run([{ type: 'EraObjectiveScored', player: 2, era: 2, slot: 1, objective: 'Gain 4 cities' }])).toEqual([]);
  });

  it('names the card and how it was paid, and counts the Age cards paid once several Ages have begun', () => {
    const after = withV2(view, { era: 2, scored: [2] });
    after.eras = after.eras!.filter((e) => e.era === 2);
    after.eras[0].objectives = [{ slot: 0, family: 'Fight', name: 'Breach', vp: 1, text: 'Breach: capture a walled city', target: 1, objective: { kind: 'Breach' } }];
    const score = (state: PlayerView) => momentsForTurn([{ type: 'EraObjectiveScored', player: 0, era: 2, slot: 0, objective: 'Breach: capture a walled city', vp: 1, how: 'Captured a city through the Walls' }], 0, view, state)[0];
    expect(score(after).details).toEqual(['Breach. You captured a city through the Walls.']);
    expect(score(after).vp).toMatchObject({ name: 'Breach', how: 'Classical Age card. You captured a city through the Walls.' });
    const more = structuredClone(after);
    more.eras = [...more.eras!, { ...structuredClone(more.eras![0]), era: 3, name: 'Medieval', scored_by: [] }];
    expect(score(more).details?.[1]).toBe('1 of 2 Age cards paid');
  });

  it('the era-up card says what changes: the era\'s units and buildings, and how your cities now look', () => {
    const entering: Event[] = [{ type: 'EraEntered', player: 0, era: 2, first: true }];
    const [entered] = run(entering);
    const card = entered.eraUp!;
    expect(card.first).toBe(true);
    // What this era's technologies open for this empire: each item once, units before buildings.
    expect(new Set(card.brings.map((b) => b.key)).size).toBe(card.brings.length);
    const kinds = card.brings.map((b) => b.kind);
    expect(kinds).toEqual([...kinds].sort((a, b) => ['Unit', 'Building', 'Improvement', 'Project'].indexOf(a) - ['Unit', 'Building', 'Improvement', 'Project'].indexOf(b)));
    // The board change: your cities from the Ancient to the Classical style, at your largest city's size.
    expect(card.cities.from).toEqual({ era: 0, name: 'Ancient' });
    expect(card.cities.to).toEqual({ era: 1, name: 'Classical' });
    expect(['hamlet', 'town', 'city', 'metropolis']).toContain(card.cities.tier);
    // Entering the first era has nothing to change from.
    expect(momentsForTurn([{ type: 'EraEntered', player: 0, era: 1, first: false }], 0, view, view)[0].eraUp!.cities.from).toBeNull();
    // Your own era-up takes the organic india sting (the legendary hook), not the tech pluck a plain tech earns.
    expect(soundHooksForMoments([entered], entering)).toEqual({ techComplete: 'fanfare.legendary' });
    // A teammate's or a rival's entry never takes it over.
    expect(soundHooksForMoments(run([{ type: 'EraEntered', player: 2, era: 2, first: true }]), [{ type: 'EraEntered', player: 2, era: 2, first: true }])).toEqual({});
  });

});

describe('truthful ruin moments', () => {
  it('uses the owner faction for production, captured buildings and ruin purchases', () => {
    const after = structuredClone(view);
    after.players.find((p) => p.id === 0)!.faction = 'Athens';
    const city = after.cities.find((c) => c.owner === 0)!;
    city.detail!.buildings = ['Library'];
    const item = { kind: 'Building' as const, building: 'Library' as const };
    const events: Event[] = [
      { type: 'ProductionCompleted', city: city.id, owner: 0, item },
      { type: 'CityCaptured', city: city.id, from: 2, to: 0 },
      find({ ...gold, affordable: { city: city.id, item, cost: 80 } }),
    ];
    const moments = momentsForTurn(events, 0, view, after);
    expect(moments.find((m) => m.eventIndex === 0)?.title).toBe('Lyceum');
    expect(moments.find((m) => m.eventIndex === 1)?.details.join(' ')).toContain('Buildings kept: Lyceum');
    expect(moments.find((m) => m.eventIndex === 2)?.details.join(' ')).toContain('Made affordable: Lyceum');
  });
  it('ordinary finds are notable and get their own Discoveries report with exact numbers', () => {
    const [m] = map([find()]);
    expect(m.tier).toBe('notable'); expect(m.effect).toBe('+40 Gold');
    expect(m.at).toEqual({ q: 2, r: 2 }); expect(m.deltas).toEqual([{ counter: 'gold', amount: 40 }]);
    expect(formatEvent(find(), contextFromViews(null, view))).toMatchObject({ category: 'discoveries', details: ruinText(gold, () => 'Home').details });
  });
  it('tiers an actual Buy crossing, population level, rare Scout and completing Science as major', () => {
    const rewards: RuinReward[] = [
      { ...gold, affordable: { city: 1, item: { kind: 'Unit', unit: 'Scout' }, cost: 60 } },
      { kind: 'Population', city: 1, amount: 1, population: 4, yields: { food: 2, production: 0, science: 1, gold: 0 } },
      { kind: 'FreeScout', unit: 9 },
      { kind: 'Science', amount: 25, research: { tech: 'BronzeWorking', cost: 40, progress_before: 20, income: 2, turns_saved: 10, completes: true } },
    ];
    for (const reward of rewards) expect(map([find(reward)])[0].tier).toBe('major');
    expect(map([find(rewards[0])])[0].details.join(' ')).toContain('60 Gold');
  });
  it('does not infer a pivotal ruin from unrelated income or a completed tech elsewhere in the turn', () => {
    const science: RuinReward = { kind: 'Science', amount: 25, research: { tech: 'BronzeWorking', cost: 40, progress_before: 40, income: 5, turns_saved: 0, completes: false } };
    expect(map([find(science), { type: 'TechResearched', player: 0, tech: 'BronzeWorking' }]).find((m) => m.eventIndex === 0)?.tier).toBe('notable');
  });
  it('says a find that the bank had already covered carries over, not "0 turns saved"', () => {
    // A playtest: 49 stored toward a 26-Science tech, then +25 from ruins.
    const science: RuinReward = { kind: 'Science', amount: 25, research: { tech: 'BronzeWorking', cost: 26, progress_before: 49, income: 3, turns_saved: 0, completes: false } };
    const details = ruinText(science, () => 'Home').details;
    expect(details).toEqual([
      'Bronze Working completed this turn with Science you had stored.',
      'The +25 is kept: 48 Science stored toward your next research.',
    ]);
    expect(details.join(' ')).not.toContain('turns saved');
  });
  it('cannot turn even a visible rival ruin into a reward or disclose its private numbers', () => {
    const rival = find(gold, 2);
    expect(map([rival])).toEqual([]);
    expect(visibleEvents([rival], view, view)).toEqual([]);
  });
  it('partner cards are smaller, have no private-counter flight and no haptic', () => {
    const partner = find(gold, 1), moments = map([partner]);
    expect(moments[0]).toMatchObject({ partner: true, deltas: [] });
    expect(feedbackForTurn([partner, { type: 'EraObjectiveScored', player: 1, era: 2, slot: 1, objective: 'Gain 4 cities' }], view)).toEqual(['turnResolved']);
    expect(soundHooksForMoments(moments, [partner])).toEqual({});
  });
  it('is pure, orders by tier, caps at three and retains every collapsed event for the report', () => {
    const events = [find(), find({ kind: 'FreeScout', unit: 9 }), find(), find(), find()];
    const original = structuredClone(events);
    const moments = map(events), plan = planMoments(moments);
    expect(events).toEqual(original);
    expect(plan.shown.map((m) => m.eventIndex)).toEqual([1, 0, 2]);
    expect(plan.collapsed.map((m) => m.eventIndex)).toEqual([3, 4]);
    expect(planMoments([])).toEqual({ shown: [], collapsed: [] });
  });
  it('deduplicates discovery haptics and attaches the highest applicable sound tier to the same call', () => {
    const events = [find(), find({ kind: 'FreeScout', unit: 9 }), find()];
    expect(feedbackForTurn(events, view)).toEqual(['turnResolved', 'discovery']);
    expect(soundHooksForMoments(map(events), events)).toEqual({ discovery: 'sting.major' });
  });
  it('keeps lore free of fabricated numerical effects', () => {
    expect(ruinText(gold, () => 'Home').lore).not.toMatch(/\d/);
  });
});

describe('barbarian camp clearing', () => {
  const campAt: Hex = { q: 5, r: 5 };
  const cleared = (owner = 0, gold = 50): Event => ({ type: 'BarbarianCampCleared', camp: 1, at: campAt, by: owner, unit: 3, gold });

  it('celebrates like a ruin: Gold as a delta, the place named, Show on map', () => {
    const [m] = map([cleared()]);
    expect(m).toMatchObject({ tier: 'notable', title: 'The raiders’ camp falls', effect: '+50 Gold', at: campAt });
    expect(m.deltas).toEqual([{ counter: 'gold', amount: 50 }]);
    expect(m.details[0]).toMatch(/^Cleared /);
    expect(m.lore).not.toMatch(/\d/);
  });

  it('every clearer, Byzantium too, sees only Gold, in the card and the report line', () => {
    const events = [cleared()];
    const after = structuredClone(view);
    after.players.find((p) => p.id === 0)!.faction = 'Byzantium';
    for (const [m] of [map(events), momentsForTurn(events, 0, view, after)]) expect(m.effect).toBe('+50 Gold');
    const lines = formatEvents(events, contextFromViews(view, after));
    expect(lines).toHaveLength(1);
    expect(lines[0].text).toContain('+50 Gold');
    expect(lines[0].text).not.toContain('Science');
  });

  it('the Inca, with no Gold, see the Food and the city it went to, never +0 Gold', () => {
    const city = view.cities.find((c) => c.owner === 0)!;
    const events: Event[] = [{ ...cleared(0, 0), food: { city: city.id, food: 50 } } as Event];
    const [m] = map(events);
    expect(m.effect).toBe(`+50 Food in ${city.name}`);
    expect(m.gains).toEqual([{ icon: 'yield-food', text: `+50 Food in ${city.name}` }]);
    expect(m.deltas).toEqual([]);
    const lines = formatEvents(events, contextFromViews(view, view));
    expect(lines[0].text).toContain(`+50 Food in ${city.name}`);
    expect(lines[0].text).not.toContain('Gold');
  });

  it('borders growing over an empty camp pays nothing and earns no celebration', () => {
    const dispersed: Event = { type: 'BarbarianCampCleared', camp: 1, at: campAt, by: 0, unit: null, gold: 0 };
    expect(map([dispersed])).toEqual([]);
  });

  it('a partner clearing a camp is a smaller card with no private counter flight', () => {
    const [m] = map([cleared(1)]);
    expect(m).toMatchObject({ partner: true, deltas: [] });
  });
});

it('reuses every tier for city growth/founding, research and Great Works', () => {
  const city = view.cities.find((c) => c.owner === 0)!;
  const events: Event[] = [
    { type: 'CityGrew', owner: 0, city: city.id, population: 3 },
    { type: 'CityFounded', owner: 0, city: 99, name: 'New Home', at: city.pos },
    { type: 'ProductionCompleted', city: city.id, owner: 0, item: { kind: 'Building', building: 'HighlandParkFordPlant' } },
  ];
  expect(map(events).map((m) => m.tier)).toEqual(['legendary', 'notable', 'minor']);
  const before = structuredClone(view); before.players[0].cities = 0;
  expect(map([events[1]], before)[0].tier).toBe('major');
  const research: Event = { type: 'TechResearched', player: 0, tech: 'BronzeWorking' };
  // Every technology you finish earns the unlock card, the first of its era or not.
  for (const known of [[], ['Irrigation']] as const) {
    before.research.known = [...known];
    const [card] = map([research], before);
    expect(card.tier).toBe('major');
    expect(card.unlock?.tech).toBe('BronzeWorking');
    expect(card.lore).toBe(card.unlock?.quote);
  }
  // A partner's technology stays a small card with no unlock card of its own.
  const partner = momentsForTurn([{ type: 'TechResearched', player: 1, tech: 'BronzeWorking' }], 0, before, { ...view, players: view.players.map((p) => ({ ...p, team: 0 })) })[0];
  expect(partner.tier).toBe('notable'); expect(partner.unlock).toBeUndefined();
});

it('has identical reduced-motion spatial frames at all times, with no particles or flights', () => {
  expect(celebrationFrame(20, true)).toEqual(celebrationFrame(500, true));
  expect(celebrationFrame(200, true)).toMatchObject({ particles: false, flight: null, radius: 1 });
  expect(celebrationFrame(100, false)).not.toEqual(celebrationFrame(500, false));
});

it('sorts unsorted caller moments before applying the cap', () => {
  const moments = ['minor', 'major', 'notable', 'legendary'].map((tier, eventIndex) => ({ ...map([find()])[0], tier, eventIndex }) as Moment);
  expect(planMoments(moments).shown.map((m) => m.tier)).toEqual(['legendary', 'major', 'notable']);
});


it('never counts minor report-only moments in the overflow chip', () => {
  const moments = ['major', 'notable', 'notable', 'notable', 'minor', 'minor'].map((tier, eventIndex) => ({ ...map([find()])[0], tier, eventIndex }) as Moment);
  expect(planMoments(moments).collapsed.map((m) => m.tier)).toEqual(['notable']);
});


it('keeps a lost faction goal on its consequential feedback channel instead of a triumphant tier hook', () => {
  const events: Event[] = [{ type: 'FactionGoalLost', player: 0, faction: 'Switzerland', vp: 2 }];
  expect(soundHooksForMoments(map(events), events)).toEqual({});
  expect(feedbackForTurn(events, view)).toContain('vpLost');
});

it('the capital fall card counts only additional cities and omits an empty transfer', () => {
  const capital = view.cities.find((c) => c.owner === 0)!;
  const rival = view.players.find((p) => p.team !== view.team)!;
  const empire = empireOfPlayer(view, rival.id);
  const fall = (cities: number[], player = rival.id, captor = 0) =>
    map([{ type: 'CapitalFell', player, captor, capital: capital.id, cities }])[0];
  expect(fall([])).toMatchObject({ title: capital.name, effect: `Taken from ${empire}`, details: [] });
  expect(fall([], 0, rival.id)).toMatchObject({ effect: `Taken by ${empire}`, details: [], loss: true });
  expect(fall([101]).effect).toBe(`Taken from ${empire} with 1 more city`);
  expect(fall([101, 102]).effect).toBe(`Taken from ${empire} with 2 more cities`);
});

it('a captured city is a major card with what you gain; a lost city is a sober loss card', () => {
  const city = view.cities.find((c) => c.owner === 0)!;
  const rival = view.players.find((p) => p.team !== view.team)!;
  const taken: Event = { type: 'CityCaptured', city: city.id, from: rival.id, to: 0 };
  const founder = city.founder;
  city.founder = rival.id;
  const [gain] = map([taken]);
  expect(gain).toMatchObject({ tier: 'major', title: city.name, effect: `Captured from ${empireOfPlayer(view, rival.id)}`, kicker: 'A city taken', at: city.pos });
  expect(gain.loss).toBeUndefined();
  expect(gain.details.join(' ')).not.toMatch(/Population|resistance/);
  // Resistance is in the effect, which every window shows; the detail lines are hidden on short windows and phones.
  const resisting = structuredClone(view);
  resisting.cities.find((c) => c.id === city.id)!.detail!.resistance = 3;
  const [held] = momentsForTurn([taken], 0, view, resisting);
  expect(held.effect).toBe(`Captured from ${empireOfPlayer(view, rival.id)} · Makes\u00a0nothing\u00a0for\u00a03\u00a0turns`);
  expect(soundHooksForMoments([gain], [taken])).toEqual({ cityCaptured: 'sting.major' });
  const lost: Event = { type: 'CityCaptured', city: city.id, from: 0, to: rival.id };
  const [loss] = map([lost]);
  expect(loss).toMatchObject({ tier: 'major', effect: `Taken by ${empireOfPlayer(view, rival.id)}`, kicker: 'A city is lost', loss: true });
  const of = (event: Event, faction: Faction) => momentsForTurn([event], 0, view, playAs(view, rival.id, faction))[0].effect;
  expect([of(taken, 'Mongols'), of(lost, 'Mongols')]).toEqual(['Captured from the Mongols', 'Taken by the Mongols']);
  // No triumphant hook: the consequential cityLost feedback stays in charge.
  expect(soundHooksForMoments([loss], [lost])).toEqual({});
  // A city you founded is retaken, not captured (#2105).
  city.founder = 0;
  expect(map([taken])[0].effect).toBe(`Retaken from ${empireOfPlayer(view, rival.id)}`);
  city.founder = founder;
  // Captures between two other empires are not ours to celebrate.
  expect(map([{ type: 'CityCaptured', city: city.id, from: rival.id, to: rival.id + 1 }])).toEqual([]);
});

it('an original-capital capture is one Tier A point card for the captor and every rival', () => {
  const city = view.cities.find((c) => c.owner === 0)!;
  const rival = view.players.find((p) => p.team !== view.team)!;
  const events: Event[] = [
    { type: 'CapitalTaken', captor: rival.id, capital: city.id, name: city.name },
    { type: 'CityCaptured', city: city.id, from: 0, to: rival.id },
  ];
  const after = structuredClone(view);
  after.cities = after.cities.map((c) => c.id === city.id ? { ...c, owner: rival.id } : c);
  const rivalCard = momentsForTurn(events, 0, view, after).find((m) => m.owner === rival.id);
  expect(rivalCard).toMatchObject({ tier: 'major', title: city.name, kicker: `Original capital taken from ${empireOfPlayer(after, 0)}`, effect: `${empireOfPlayer(after, rival.id)} scores 1 VP while holding it`, loss: true, seal: 1, frame: view.players.find((p) => p.id === 0)!.faction });
  expect(rivalCard!.details[0]).toBe('The point is lost if anyone takes the city.');
  const rivalAfter = structuredClone(after);
  rivalAfter.team = rival.team;
  const ownCards = momentsForTurn(events, rival.id, view, rivalAfter).filter((m) => m.owner === rival.id);
  expect(ownCards).toHaveLength(1);
  expect(ownCards[0].deltas).toEqual([{ counter: 'vp', amount: 1 }]);
  expect(ownCards[0]).toMatchObject({ tier: 'legendary', effect: '+1 VP while you hold it', lore: `${city.name}’s gates are yours.`, seal: 1 });
  expect(ownCards[0].loss).toBeUndefined();
});

it('a capital taken with a world wonder tells both point gains on one card', () => {
  const city = view.cities.find((c) => c.owner === 0)!;
  const rival = view.players.find((p) => p.team !== view.team)!;
  const after = structuredClone(view);
  const tile = tileIndex(city.pos, after.width, after.height);
  after.tiles[tile] = { ...after.tiles[tile], landmark: { building: 'MaribDam', city: city.id, of: rival.id } };
  const events: Event[] = [
    { type: 'CapitalTaken', captor: 0, capital: city.id, name: city.name },
    { type: 'CityCaptured', city: city.id, from: rival.id, to: 0 },
    { type: 'GreatWorkCompleted', player: 0, of: rival.id, building: 'MaribDam', vp: 2, again: true },
  ];
  const cards = momentsForTurn(events, 0, view, after);
  expect(cards).toHaveLength(1);
  expect(cards[0].effect).toContain('+2 held VP from Marib Dam');
  expect(cards[0].deltas).toEqual([{ counter: 'vp', amount: 3 }]);
});

it('a sacked city gives the raider a report-backed card and the victim a sober loss card', () => {
  const city = view.cities.find((c) => c.owner === 0)!;
  const victim = view.players.find((p) => p.id === 0)!;
  const raider = view.players.find((p) => p.team !== view.team)!;
  const event: Event = { type: 'CityRazed', city: city.id, from: victim.id, by: raider.id, at: city.pos,
    sack_gold: 180, camp: { q: city.pos.q + 1, r: city.pos.r } };
  const after = structuredClone(view);
  after.cities = after.cities.filter((c) => c.id !== city.id);
  const [loss] = momentsForTurn([event], victim.id, view, after);
  expect(loss).toMatchObject({ tier: 'major', owner: victim.id, title: city.name, at: city.pos,
    kicker: 'A city is lost', effect: `Sacked by ${empireOfPlayer(view, raider.id)}`,
    lore: 'Nothing is left to retake.', loss: true, emblem: 'captured',
    details: ['The city is destroyed and cannot be retaken.'] });

  const raiderAfter = structuredClone(after);
  raiderAfter.team = raider.team;
  meetEveryone(raiderAfter);
  const [sack] = momentsForTurn([event], raider.id, view, raiderAfter);
  expect(sack).toMatchObject({ tier: 'major', owner: raider.id, title: city.name, at: city.pos,
    kicker: 'A city sacked', effect: `Sacked from ${empireOfPlayer(view, victim.id)}`, emblem: 'captured' });
  expect(sack.details).toEqual(['Gold taken: 180.', 'A warband camp was raised among the ruins.']);

  const thirdParty = { ...raider, id: 99, name: 'Third party', team: 99 };
  const thirdAfter = structuredClone(after);
  thirdAfter.players.push(thirdParty);
  thirdAfter.team = thirdParty.team;
  expect(momentsForTurn([event], thirdParty.id, view, thirdAfter)).toEqual([]);
});

describe('barbarian raids on your cities', () => {
  const BARB = 255;
  it('a looted capital gives its owner a loss card, after the raid film', () => {
    const city = view.cities.find((c) => c.owner === 0 && c.is_capital)!;
    const event: Event = { type: 'CityLooted', city: city.id, owner: 0, at: city.pos, gold: 60, population_lost: 1 };
    const [film, card] = momentsForTurn([event], 0, view, view);
    expect(film).toMatchObject({ raid: true, owner: 0, eventIndex: 0 });
    expect(card).toMatchObject({ tier: 'major', title: city.name, kicker: 'Looted by Barbarians', effect: 'Lost 60 Gold and 1 population', loss: true,
      deltas: [{ counter: 'gold', amount: -60 }] });
    expect(card.details).toEqual(['Barbarians leave it alone for 20 turns.']);
    // The film stays ahead of its card however the turn is planned.
    expect(planMoments([card, film]).shown).toEqual([film, card]);
    expect(planMoments(momentsForTurn([event], 0, view, view)).shown.map((m) => !!m.raid)).toEqual([true, false]);
  });

  it.each([0, 1, 2])('keeps the raid pair in one slot after an era-up and score check with %i wonders', (extra) => {
    const city = view.cities.find((c) => c.owner === 0 && c.is_capital)!;
    const wonders = (['MaribDam', 'GrandCanal'] as const).slice(0, extra);
    const events: Event[] = [
      { type: 'EraEntered', player: 0, era: 2, first: true },
      { type: 'AgeBegan', era: 2, first: 0 },
      ...wonders.map((building): Event => ({
        type: 'ProductionCompleted', city: city.id, owner: 0,
        item: { kind: 'Wonder', building, tile: city.pos },
      })),
      { type: 'CityLooted', city: city.id, owner: 0, at: city.pos, gold: 60, population_lost: 1 },
    ];
    const { shown, collapsed } = planMoments(momentsForTurn(events, 0, view, view));
    expect(shown.map((m) => m.eventIndex)).toEqual([0, 1, events.length - 1, events.length - 1]);
    expect(shown[2].raid).toBe(true);
    expect(shown[3]).toMatchObject({ loss: true, kicker: 'Looted by Barbarians' });
    expect(collapsed.map((m) => m.eventIndex)).toEqual(wonders.map((_, index) => index + 2));
  });

  it('a burned city names the Barbarians, and one film covers every raid in the turn', () => {
    const [a, b] = view.cities.filter((c) => c.owner === 0);
    const burn = (c: typeof a): Event => ({ type: 'CityRazed', city: c.id, from: 0, by: BARB, at: c.pos, sack_gold: 30 });
    const events = [burn(a), ...(b ? [burn(b)] : []), { type: 'CityLooted', city: a.id, owner: 0, at: a.pos, gold: 0, population_lost: 0 } as Event];
    const cards = momentsForTurn(events, 0, view, view);
    expect(cards.filter((m) => m.raid)).toHaveLength(1);
    expect(cards.find((m) => !m.raid)).toMatchObject({ kicker: 'A city is lost', effect: 'Burned by Barbarians' });
  });

  it('no film for a teammate\'s city, a rival\'s city or a sack by an empire', () => {
    const city = view.cities.find((c) => c.owner === 0)!;
    const rival = view.players.find((p) => p.team !== view.team)!;
    expect(momentsForTurn([{ type: 'CityLooted', city: 99, owner: rival.id, at: city.pos, gold: 10, population_lost: 0 }], 0, view, view)).toEqual([]);
    const sacked = momentsForTurn([{ type: 'CityRazed', city: city.id, from: 0, by: rival.id, at: city.pos }], 0, view, view);
    expect(sacked.some((m) => m.raid)).toBe(false);
    const ally = structuredClone(view);
    ally.players.push({ ...ally.players.find((p) => p.id === 0)!, id: 7, name: 'Teammate' });
    expect(momentsForTurn([{ type: 'CityLooted', city: city.id, owner: 7, at: city.pos, gold: 10, population_lost: 0 }], 0, ally, ally).some((m) => m.raid)).toBe(false);
  });
});

it('an ordered raze is named as razing, not a fresh loss for the former owner', () => {
  const city = view.cities.find((c) => c.owner === 0)!;
  const former = view.players.find((p) => p.id === 0)!;
  const holder = view.players.find((p) => p.team !== view.team)!;
  const event: Event = { type: 'CityRazed', city: city.id, from: former.id, by: holder.id,
    at: city.pos, sack_gold: 30, ordered: true };
  const after = structuredClone(view);
  after.cities = after.cities.filter((c) => c.id !== city.id);
  expect(momentsForTurn([event], former.id, view, after)[0]).toMatchObject({ kicker: 'A former city razed', loss: false });
  after.team = holder.team;
  expect(momentsForTurn([event], holder.id, view, after)[0]).toMatchObject({ kicker: 'A city razed', effect: 'Razed by order', details: ['Gold gained: 30.'] });
});

describe('growth and border milestones', () => {
  it('a growth that unlocks the Settler earns a card naming it; other growth stays a light slip', () => {
    const after = structuredClone(view);
    const city = after.cities.find((c) => c.owner === 0)!;
    city.population = 2;
    const grew: Event = { type: 'CityGrew', owner: 0, city: city.id, population: 2 };
    const [card] = momentsForTurn([grew], 0, view, after);
    expect(card).toMatchObject({ tier: 'notable', title: `${city.name} grew to 2`, effect: 'Unlocks Settler', at: city.pos });
    expect(formatEvent(grew, contextFromViews(view, after))).toMatchObject({ text: `${city.name} grew to 2 population · unlocks Settler`, tone: 'good', weight: 2 });
    city.population = 3;
    const plain: Event = { ...grew, population: 3 };
    expect(momentsForTurn([plain], 0, view, after)[0]).toMatchObject({ tier: 'minor', effect: 'Population 3' });
    expect(formatEvent(plain, contextFromViews(view, after)).text).toBe(`${city.name} grew to 3 population`);
  });

  it('a claimed border tile names its terrain and what it adds', () => {
    const after = structuredClone(view);
    const city = after.cities.find((c) => c.owner === 0)!;
    const tile = city.detail!.next_claim!.tile;
    const i = tileIndex(tile, after.width, after.height);
    after.tiles[i] = { ...after.tiles[i], terrain: 'Hills', resource: null };
    const claimed: Event = { type: 'TileClaimed', city: city.id, owner: 0, tile };
    const line = formatEvent(claimed, contextFromViews(view, after));
    expect(line.text).toMatch(new RegExp(`^${city.name} claimed a Hills tile \\(\\+\\d+ (Food|Production)`));
    expect(line.tone).toBe('good');
    const [slip] = momentsForTurn([claimed], 0, view, after);
    expect(slip).toMatchObject({ tier: 'minor', at: tile });
    expect(slip.effect).toMatch(/^Hills \+/);
    // A rival's claim is not ours to celebrate.
    expect(momentsForTurn([{ ...claimed, owner: 3 }], 0, view, after)).toEqual([]);
  });
});

describe('reward emblems and gain lists', () => {
  const at: Hex = { q: 5, r: 5 };
  const city = () => view.cities.find((c) => c.owner === 0)!;
  it('a cleared camp wears the camp emblem and lists each gain with its icon', () => {
    const [m] = map([{ type: 'BarbarianCampCleared', camp: 1, at, by: 0, unit: 3, gold: 50 }]);
    expect(m.emblem).toBe('camp');
    expect(m.gains).toEqual([{ icon: 'yield-gold', text: '+50 Gold' }]);
  });
  it('every ruin reward wears the ruin emblem and names its gain', () => {
    const rewards: RuinReward[] = [gold, { kind: 'Science', amount: 30, research: null }, { kind: 'FreeScout', unit: 1 },
      { kind: 'Population', amount: 1, city: city().id, population: 2, yields: { food: 1, production: 0, gold: 0, science: 0 } }];
    for (const reward of rewards) {
      const [m] = map([find(reward)]);
      expect(m.emblem).toBe('ruin');
      expect(m.gains?.length).toBe(1);
    }
    expect(map([find()])[0].gains).toEqual([{ icon: 'yield-gold', text: '+40 Gold' }]);
  });

  it('shows Athens normal ruin reward plus its Science bonus', () => {
    const text = ruinText(gold, () => 'Home', 'Athens');
    expect(text.effect).toContain('+40 Gold · +20 Science (Athens)');
    expect(text.details).toContain('+20 Science (Athens).');
    expect(text.gains).toContainEqual({ icon: 'yield-science', text: '+20 Science (Athens)' });
  });
  it('each other reward kind maps to its own emblem; the faction goal keeps the crest', () => {
    const c = city();
    const kinds: [Event, string | undefined][] = [
      [{ type: 'CityCaptured', city: c.id, from: 2, to: 0 }, 'captured'],
      [{ type: 'CityFounded', city: c.id, owner: 0, name: c.name, at: c.pos }, 'founded'],
      [{ type: 'EraObjectiveScored', player: 0, era: 2, slot: 0, objective: 'Learn 9 technologies' }, 'milestone'],
      [{ type: 'ProductionCompleted', city: c.id, owner: 0, item: { kind: 'Building', building: 'HighlandParkFordPlant' } }, 'greatwork'],
      [{ type: 'FactionGoalCompleted', player: 0, faction: 'India', vp: 3 }, undefined],
    ];
    // A Live goal met again is a point gained, so it is told like any other; one lost is a sober card, never only a report line.
    expect(map([{ type: 'FactionGoalCompleted', player: 0, faction: 'Switzerland', vp: 2, again: true }])[0]).toMatchObject({ kicker: 'Faction goal met again', effect: '+2 VP while it stays met', vp: { amount: 2 } });
    expect(map([{ type: 'FactionGoalLost', player: 0, faction: 'Switzerland', vp: 2 }])[0]).toMatchObject({ kicker: 'A loss', loss: true, vpLost: 2, effect: '−2 VP · the faction goal is no longer met' });
    expect(map([{ type: 'FactionGoalCompleted', player: 0, faction: 'Celts', vp: 2, again: true }])[0]).toMatchObject({ kicker: 'Faction goal met again', vp: { amount: 2 } });
    for (const [event, emblem] of kinds) expect(map([event])[0]?.emblem, event.type).toBe(emblem);
  });

  it('a generic goal card shows the faction’s own goal building where one is painted', () => {
    expect(map([{ type: 'FactionGoalCompleted', player: 0, faction: 'Athens', vp: 2 }])[0]).toMatchObject({ title: 'An inheritance fulfilled', building: 'Library' });
    expect(map([{ type: 'FactionGoalCompleted', player: 0, faction: 'Switzerland', vp: 2 }])[0]).toMatchObject({ title: 'An inheritance fulfilled', artSlug: 'goal-reserve' });
  });

  describe('India’s Imperial Diwan', () => {
    it('holding the Diwan the first time is a legendary card and regaining it is told as points gained', () => {
      expect(map([{ type: 'FactionGoalCompleted', player: 0, faction: 'India', vp: 2 }]).map((m) => [m.tier, m.title, m.building])).toEqual([['legendary', 'The Imperial Diwan', 'ImperialDiwan']]);
      expect(map([{ type: 'FactionGoalCompleted', player: 0, faction: 'India', vp: 2, again: true }])[0]).toMatchObject({ kicker: 'Faction goal met again', vp: { amount: 2 } });
      // Losing it is a sober card of its own, never only a report line.
      expect(map([{ type: 'FactionGoalLost', player: 0, faction: 'India', vp: 2 }])[0]).toMatchObject({ kicker: 'A loss', loss: true, vpLost: 2 });
    });
  });

  describe('Sparta’s and the Celts’ goals', () => {
    it('the last retirement is the goal’s legendary card, earlier ones are major cards, and a rival’s retirement is no moment of yours', () => {
      const retired = (n: number): Event => ({ type: 'VeteranRetired', player: 0, unit: 3, kind: 'Spearman', city: 1, retired: n, of: 3 });
      expect(map([retired(1)]).map((m) => [m.tier, m.title, m.effect])).toEqual([['major', 'A veteran retires with honour', '1 of 3 retired']]);
      expect(map([retired(3), { type: 'FactionGoalCompleted', player: 0, faction: 'Sparta', vp: 2 }]).map((m) => [m.tier, m.title, m.building])).toEqual([['legendary', 'The veterans are honoured', 'Agoge']]);
    });
    it('the Celts’ first call is legendary, a lost camp names confirmed clearances and stays neutral otherwise', () => {
      expect(map([{ type: 'FactionGoalCompleted', player: 0, faction: 'Celts', vp: 2 }]).map((m) => [m.tier, m.title])).toEqual([['legendary', 'The warbands gather']]);
      // Hidden or non-clearance coverage loss stays neutral and does not blame a rival.
      const lost = map([{ type: 'FactionGoalLost', player: 0, faction: 'Celts', vp: 2 }]);
      expect(lost.map((m) => [m.tier, m.title, m.effect, m.loss])).toEqual([['major', 'Warbands coverage lost', '−2 VP · not every city has a warband camp', true]]);
      // Founding a new uncovered city stays neutral and does not blame a rival.
      const ownCity = view.cities.find((c) => c.owner === 0)!;
      const founded = map([
        { type: 'CityFounded', city: 99, owner: 0, name: 'Emain Macha', at: { q: ownCity.pos.q + 4, r: ownCity.pos.r } },
        { type: 'FactionGoalLost', player: 0, faction: 'Celts', vp: 2 },
      ]).find((m) => m.loss)!;
      expect([founded.title, founded.effect]).toEqual(['Warbands coverage lost', '−2 VP · not every city has a warband camp']);
      // A neutral camp cleared before founding claims that tile is not blamed on a rival.
      const foreignIdx = view.tiles.findIndex((t) => t.owner !== 0);
      const foreignAt = { q: (foreignIdx % view.width) - Math.floor(Math.floor(foreignIdx / view.width) / 2), r: Math.floor(foreignIdx / view.width) };
      const afterClaim = structuredClone(view);
      afterClaim.tiles[foreignIdx] = { ...afterClaim.tiles[foreignIdx], owner: 0 };
      const claimedAfter = momentsForTurn([
        { type: 'BarbarianCampCleared', camp: 1, at: foreignAt, by: 2, unit: null, gold: 0 },
        { type: 'CityFounded', city: 99, owner: 0, name: 'Emain Macha', at: { q: foreignAt.q + 1, r: foreignAt.r } },
        { type: 'FactionGoalLost', player: 0, faction: 'Celts', vp: 2 },
      ], 0, view, afterClaim).find((m) => m.loss)!;
      expect([claimedAfter.title, claimedAfter.effect]).toEqual(['Warbands coverage lost', '−2 VP · not every city has a warband camp']);
      // An unrelated camp clearance outside Celtic borders is ignored.
      const unrelated = map([
        { type: 'BarbarianCampCleared', camp: 1, at: foreignAt, by: 2, unit: null, gold: 0 },
        { type: 'FactionGoalLost', player: 0, faction: 'Celts', vp: 2 },
      ]).find((m) => m.loss)!;
      expect([unrelated.title, unrelated.effect]).toEqual(['Warbands coverage lost', '−2 VP · not every city has a warband camp']);
      // A confirmed rival clearance on a tile inside Celtic borders before the turn names the empire and nearest city.
      const named = map([
        { type: 'BarbarianCampCleared', camp: 1, at: ownCity.pos, by: 2, unit: null, gold: 0 },
        { type: 'FactionGoalLost', player: 0, faction: 'Celts', vp: 2 },
      ]).find((m) => m.loss)!;
      expect(named.title).toBe('A warband camp is cleared');
      expect(named.effect).toMatch(/^−2 VP · .+ cleared the camp near /);
      expect(named.emblem).toBe('camp');
    });
  });

  describe('Byzantium’s live goal (the Walls of Constantinople)', () => {
    const lost = (player: number): Event => ({ type: 'FactionGoalLost', player, faction: 'Byzantium', vp: 2 });
    const got = (player: number, again?: boolean): Event => ({ type: 'FactionGoalCompleted', player, faction: 'Byzantium', vp: 2, ...(again ? { again } : {}) });
    it('building them is the legendary moment; a rebuild is told as points gained; losing them is a sober card', () => {
      expect(map([got(1)])[0]).toMatchObject({ tier: 'legendary', title: 'Bo · The Walls of Constantinople', building: 'WallsOfConstantinople' });
      expect(map([got(1, true)])[0]).toMatchObject({ kicker: 'Faction goal met again', vp: { amount: 2, teammate: 'Bo' } });
      expect(map([lost(1)])[0]).toMatchObject({ tier: 'major', title: 'Bo · The Walls of Constantinople are destroyed', loss: true });
    });
    it('a rival’s Walls are no moment of ours', () => {
      expect(map([got(2), lost(3)])).toEqual([]);
    });
  });
});

describe('the Mongols’ Yam Relay Station moments', () => {
  const lost = (player: number): Event => ({ type: 'FactionGoalLost', player, faction: 'Mongols', vp: 2 });
  const got = (player: number, again?: boolean): Event => ({ type: 'FactionGoalCompleted', player, faction: 'Mongols', vp: 2, ...(again ? { again } : {}) });
  it('building it is the legendary moment, rebuilding a major card', () => {
    expect(map([got(0)])[0]).toMatchObject({ tier: 'legendary', title: 'The Yam Network', deltas: [{ counter: 'vp', amount: 2 }], building: 'YamRelayStation' });
    expect(map([got(0, true)])[0]).toMatchObject({ tier: 'major', title: 'The Yam Relay Station stands again' });
  });
  it('capturing it is a major card for the captor and a sober loss for the loser', () => {
    const mine = map([got(0), lost(2)]);
    expect(mine).toHaveLength(1);
    expect(mine[0]).toMatchObject({ tier: 'major', title: 'The Yam Relay Station is taken', emblem: 'hall' });
    expect(mine[0].details.join(' ')).toContain('cross all of your land');
    const theirs = map([got(2), lost(1)]);
    expect(theirs).toHaveLength(1);
    expect(theirs[0]).toMatchObject({ tier: 'major', loss: true, partner: true, owner: 1 });
    expect(theirs[0].effect).toContain('−2 VP');
  });
  it('a sacked Station is a loss that says it can be built again; a rival-to-rival hand-over shows nothing', () => {
    const razed = map([{ type: 'CityRazed', city: 1, from: 0, by: 3, at: { q: 2, r: 2 } }, lost(0)]);
    expect(razed.find((m) => m.loss)).toMatchObject({ title: 'The Yam Relay Station is sacked', building: 'YamRelayStation' });
    expect(razed.find((m) => m.loss)!.details.join(' ')).toContain('built again');
    expect(map([got(2), lost(3)])).toEqual([]);
  });
  it('a captured Station city has one card, not the Station’s and a plain capture', () => {
    const after = structuredClone(view);
    const city = after.cities.find((c) => c.owner === 0)!;
    after.courier_halls = [{ of: 2, holder: 0, city: city.id }];
    const moments = momentsForTurn([{ type: 'CityCaptured', city: city.id, from: 2, to: 0 }, lost(2), got(0)], 0, view, after);
    expect(moments.map((m) => m.title)).toEqual(['The Yam Relay Station is taken']);
    expect(moments[0].details[1]).toMatch(/^[A-Z].* lost the points and the road\./);
    const from = momentsForTurn([lost(2), got(0)], 0, view, playAs(after, 2, 'Mongols'));
    expect(from[0].details[1]).toMatch(/^The Mongols lost the points and the road\./);
  });
});

it('Flower Wars creates a named population popup at the receiving city', () => {
  const city = view.cities.find((c) => c.owner === 0)!;
  const moments = map([{ type: 'FlowerWars', city: city.id, owner: 0, population: city.population + 1 }]);
  expect(moments).toContainEqual(expect.objectContaining({
    tier: 'notable', kicker: 'Flower Wars', at: city.pos, effect: `Population ${city.population} → ${city.population + 1}`,
    title: `${city.name} gains 1 population`, deltas: [{ counter: 'population', amount: 1 }], emblem: 'growth',
  }));
});

describe('world wonder moments', () => {
  const city = () => view.cities.find((c) => c.owner === 0)!;
  const rival = () => view.players.find((p) => p.team !== view.team)!;
  const withWonder = (cityId: number, of: number) => {
    const after = structuredClone(view);
    const c = after.cities.find((x) => x.id === cityId)!;
    const index = tileIndex({ q: c.pos.q + 1, r: c.pos.r }, after.width, after.height);
    after.tiles[index] = { ...after.tiles[index], landmark: { building: 'MaribDam', city: cityId, of } };
    return after;
  };

  it('a completed wonder carries its VP, its yield and that only one exists', () => {
    const c = city();
    const [card] = momentsForTurn([
      { type: 'ProductionCompleted', city: c.id, owner: 0, item: { kind: 'Wonder', building: 'MaribDam', tile: { q: c.pos.q + 1, r: c.pos.r } } },
      { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', vp: 2, again: false },
    ], 0, view, view);
    expect(card).toMatchObject({ wonder: 'MaribDam', tier: 'legendary', title: 'Marib Dam', kicker: 'World wonder built', place: c.name, emblem: 'greatwork', deltas: [{ counter: 'vp', amount: 2 }] });
    expect(card.effect).toBe(`+2 VP while you hold it · +1 Food in ${c.name} · only one in the world`);
    expect(card.details).toEqual([]);
  });

  it.each(GREAT_WORKS)('%s completion keeps its own film and historical subject', (building) => {
    const c = city();
    const [card] = momentsForTurn([
      { type: 'ProductionCompleted', city: c.id, owner: 0, item: { kind: 'Wonder', building, tile: c.pos } },
      { type: 'GreatWorkCompleted', player: 0, of: 0, building, vp: 1, again: false },
    ], 0, view, view);
    expect(card.wonder).toBe(building);
    expect(filmUrl(`wonders/${card.wonder}`)).toContain(`/wonders/${building}/`);
    expect(worldWonderHistory(building)?.title).toBe(card.title);
    expect(card.vp?.keep).toBe(`Held, not kept. Lose ${c.name} and you lose the point.`);
  });

  it('regaining your own wonder city is one card naming the wonder and the 1 VP regained', () => {
    const c = city(), r = rival();
    const moments = momentsForTurn([
      { type: 'CityCaptured', city: c.id, from: r.id, to: 0 },
      { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', vp: 1, again: true },
    ], 0, view, withWonder(c.id, 0));
    expect(moments).toHaveLength(1);
    expect(moments[0]).toMatchObject({ tier: 'legendary', title: 'Marib Dam', kicker: 'World wonder regained', place: c.name, effect: `+1 VP · regained from ${empireOfPlayer(view, r.id)}`, deltas: [{ counter: 'vp', amount: 1 }] });
    expect(moments[0].details).toContain(`Hold ${c.name} to keep your builder point.`);
    expect(moments[0].vp?.keep).toBe(`Held, not kept. Lose ${c.name} and you lose the point.`);
    expect(moments[0].loss).toBeFalsy();
  });

  it('a point won with a captured city says the city makes nothing for now: the takeover replaces the city-taken card', () => {
    const c = city(), r = rival();
    const after = withWonder(c.id, 0);
    after.cities.find((x) => x.id === c.id)!.detail!.resistance = 6;
    const won = (...scored: Event[]) => momentsForTurn([{ type: 'CityCaptured', city: c.id, from: r.id, to: 0 }, ...scored], 0, view, after).find((m) => m.vp)!.vp!;
    const how = (...scored: Event[]) => won(...scored).how;
    const idle = ' The city makes nothing for 6\u00a0turns.';
    expect(how({ type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', vp: 1, again: true })).toBe(`You regained ${c.name}, where the Marib Dam stands.${idle}`);
    expect(how({ type: 'CapitalTaken', captor: 0, capital: c.id, name: c.name })).toBe(`You took ${c.name}, the original capital of ${empireOfPlayer(view, r.id)}.${idle}`);
    expect(how({ type: 'CapitalTaken', captor: 0, capital: c.id, name: c.name }, { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', vp: 1, again: true })).toBe(`You took ${c.name}, the original capital of ${empireOfPlayer(view, r.id)}, with the Marib Dam.${idle}`);
    // What losing the city costs. Not what its captor gains: the founder scores nothing for taking its own capital back.
    expect(won({ type: 'CapitalTaken', captor: 0, capital: c.id, name: c.name })).toMatchObject({ amount: 1, keep: `Held, not kept. Lose ${c.name} and you lose the point.` });
    expect(won({ type: 'CapitalTaken', captor: 0, capital: c.id, name: c.name }, { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', vp: 1, again: true })).toMatchObject({ amount: 2, keep: `Held, not kept. Lose ${c.name} and you lose both points.` });
    after.colonias = [{ holder: 0, city: c.id, name: c.name, at: c.pos }] as typeof after.colonias;
    expect(how({ type: 'FactionGoalCompleted', player: 0, faction: 'Rome', vp: 2, again: true })).toBe(`You took ${c.name}, where the Colonia Victrix stands.${idle}`);
    // Founded on the turn another city was captured: it was not taken.
    after.colonias = [{ holder: 0, city: 999, name: 'Nova', at: c.pos }] as typeof after.colonias;
    expect(how({ type: 'FactionGoalCompleted', player: 0, faction: 'Rome', vp: 2, again: false })).toBe('You founded the Colonia Victrix at Nova.');
    after.courier_halls = [{ holder: 0, city: c.id }] as typeof after.courier_halls;
    expect(how({ type: 'FactionGoalLost', player: r.id, faction: 'Mongols', vp: 2 }, { type: 'FactionGoalCompleted', player: 0, faction: 'Mongols', vp: 2, again: true })).toBe(`You took the Yam Relay Station in ${c.name}.${idle}`);
  });

  it('capturing a rival wonder city denies their VP and awards the captor no wonder VP', () => {
    const c = city(), r = rival();
    const moments = momentsForTurn([
      { type: 'CityCaptured', city: c.id, from: r.id, to: 0 },
      { type: 'GreatWorkLost', player: r.id, of: r.id, building: 'MaribDam', vp: 1 },
    ], 0, view, withWonder(c.id, r.id));
    expect(moments).toHaveLength(1);
    expect(moments[0]).toMatchObject({ tier: 'major', title: c.name, kicker: 'A city taken', deltas: [] });
  });

  it('a wonder regained with a city names that city even when its tile is out of sight', () => {
    const c = city(), r = rival();
    const [card] = momentsForTurn([
      { type: 'CityCaptured', city: c.id, from: r.id, to: 0 },
      { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', vp: 1, again: true },
    ], 0, view, view);
    expect(card).toMatchObject({ kicker: 'World wonder regained', title: 'Marib Dam', place: c.name });
    expect(card.vp?.keep).toBe(`Held, not kept. Lose ${c.name} and you lose the point.`);
  });

  it('losing your own wonder city is one loss card with the signed 1 VP', () => {
    const c = city(), r = rival();
    const moments = momentsForTurn([
      { type: 'CityCaptured', city: c.id, from: 0, to: r.id },
      { type: 'GreatWorkLost', player: 0, of: 0, building: 'MaribDam', vp: 1 },
    ], 0, view, withWonder(c.id, 0));
    expect(moments).toHaveLength(1);
    expect(moments[0]).toMatchObject({ tier: 'major', loss: true, title: 'Marib Dam', kicker: 'World wonder lost', place: c.name, effect: `−1 VP · taken by ${empireOfPlayer(view, r.id)}`, deltas: [{ counter: 'vp', amount: -1 }] });
    expect(moments[0].details).toContain(`Retake ${c.name} to restore your builder point.`);
  });

  it('a wonder destroyed with a razed city is a loss card that says it cannot be built again', () => {
    const c = city();
    const [loss] = momentsForTurn([
      { type: 'CityRazed', city: c.id, from: 0, by: rival().id, at: c.pos, ordered: true },
      { type: 'GreatWorkLost', player: 0, of: 0, building: 'MaribDam', vp: 1 },
    ], 0, view, view).filter((m) => m.title === 'Marib Dam');
    expect(loss).toMatchObject({ tier: 'major', loss: true, kicker: 'World wonder destroyed', effect: '−1 VP · destroyed with its city' });
    expect(loss.details).toContain('It can never be built again.');
  });
});

describe('goal city moments', () => {
  it('a rival starting the Royal Tomb wears the tomb mark and says where it will stand', () => {
    const after = structuredClone(view);
    const me = after.players.find((p) => p.id === 0)!;
    const rival = after.players.find((p) => p.team !== me.team)!;
    rival.faction = 'Egypt';
    after.tomb_sites = [{ of: rival.id, holder: rival.id, city: 99, at: { q: 3, r: 3 }, name: 'Thebes' }];
    const [card] = momentsForTurn([{ type: 'TombStarted', player: rival.id, turns: 6 }], 0, view, after);
    expect(card).toMatchObject({ goalMark: 'goal-royal-tomb', at: { q: 3, r: 3 } });
    expect(card.effect).toMatch(/is building its Royal Tomb in Thebes: 2 VP to whoever holds the city\. 9 turns of work left\.$/);
  });

  it('Egypt’s own tomb-stands card shows the tomb painting', () => {
    const after = structuredClone(view);
    after.players[0].faction = 'Egypt';
    const [card] = momentsForTurn([{ type: 'FactionGoalCompleted', player: 0, faction: 'Egypt', vp: 2 }], 0, view, after);
    expect(card).toMatchObject({ tier: 'legendary', title: 'The Royal Tomb', goalMark: 'emblem-tomb', artSlug: 'goal-royaltomb' });
  });

  it('a rival’s Royal Tomb standing wears the engraved tomb emblem', () => {
    const after = structuredClone(view);
    const me = after.players.find((p) => p.id === 0)!;
    const rival = after.players.find((p) => p.team !== me.team)!;
    rival.faction = 'Egypt';
    after.tomb_sites = [{ of: rival.id, holder: rival.id, city: 99, at: { q: 3, r: 3 }, name: 'Thebes' }];
    const [card] = momentsForTurn([{ type: 'FactionGoalCompleted', player: rival.id, faction: 'Egypt', vp: 2 }], 0, view, after);
    expect(card).toMatchObject({ tier: 'major', goalMark: 'emblem-tomb' });
  });

  it('the owner’s own Colonia Victrix card wears the laurel', () => {
    const after = structuredClone(view);
    after.players[0].faction = 'Rome';
    const [card] = momentsForTurn([{ type: 'FactionGoalCompleted', player: 0, faction: 'Rome', vp: 2 }], 0, view, after);
    expect(card).toMatchObject({ tier: 'legendary', title: 'Colonia Victrix', goalMark: 'goal-colonia' });
  });
});

it('a teammate’s lost wonder race says the Gold went to their empire, not to you', () => {
  const mate = view.players.find((p) => p.team === view.team && p.id !== view.me)!;
  const lost = { type: 'WonderRaceLost', owner: mate.id, winner: view.players.find((p) => p.team !== view.team)!.id, building: 'MaribDam', city: 99, production: 30, gold: 15, active: true } as Event;
  const theirs = `${withThe(empireOfPlayer(view, mate.id)!)} got 15 Gold back, half the 30 Production`;
  const expected = theirs.charAt(0).toUpperCase() + theirs.slice(1);
  const [card] = momentsForTurn([lost], view.me, view, view);
  expect(card.details[0]).toContain(expected);
  const line = formatEvent(lost, contextFromViews(view, view)).text;
  expect(line).toContain(expected);
  expect(line).not.toContain('You got');
});

it('a public card about an empire you have not met calls it "an unknown empire" and wears no crest', () => {
  const rival = view.players.find((p) => p.team !== view.team)!;
  const after = structuredClone(view);
  after.diplomacy.met = after.diplomacy.met!.filter((t) => t !== rival.team);
  after.diplomacy.relations = after.diplomacy.relations.filter((r) => r.state !== 'War');
  const [card] = momentsForTurn([{ type: 'TombStarted', player: rival.id, turns: 0 } as Event], view.me, view, after);
  expect(card).toMatchObject({ unknown: true, kicker: 'An unknown empire' });
  expect(card.effect).toMatch(/^An unknown empire is building its Royal Tomb/);
  expect(JSON.stringify({ ...card, faction: undefined })).not.toContain(empireOfPlayer(view, rival.id));
});

it('the turn report names an empire you have not met as "an unknown empire", capitalised at the start of a line', async () => {
  const { contextFromViews, formatEvent } = await import('../format');
  const rival = view.players.find((p) => p.team !== view.team)!;
  const city = view.cities.find((c) => c.owner === view.me)!;
  const after = structuredClone(view);
  after.diplomacy.met = after.diplomacy.met!.filter((t) => t !== rival.team);
  after.diplomacy.relations = after.diplomacy.relations.filter((r) => r.state !== 'War');
  const ctx = contextFromViews(view, after);
  const text = formatEvent({ type: 'WonderRaceLost', owner: view.me, winner: rival.id, building: 'MaribDam', city: city.id, production: 0, gold: 0 } as Event, ctx).text;
  expect(text).toMatch(/^An unknown empire completed the Marib Dam first/);
  expect(ctx.playerFaction?.(rival.id)).toBeUndefined();
});

describe('a lost same-turn tile purchase', () => {
  it('gets a card naming the empire that got the tile and the rule that decided it, for the loser only', () => {
    const city = view.cities.find((c) => c.owner === 0)!;
    const lost: Event = { type: 'TileBuyLost', city: city.id, owner: 0, tile: { q: 3, r: 3 }, winner: 1, winner_city: 99, rule: 'Closer' };
    const [card] = map([lost]);
    expect(card).toMatchObject({ tier: 'notable', loss: true, at: { q: 3, r: 3 }, title: `${city.name} did not get the tile`,
      effect: `${empireOfPlayer(view, 1)} bought it the same turn, and its city is closer. You keep your Gold and can buy another tile next turn.`, details: [] });
    expect(map([{ ...lost, owner: 1, winner: 0 }])).toEqual([]);
  });
});

it('an accepted standalone Trade deal keeps borders and relations unchanged instead of claiming Open Borders', () => {
  const rival = view.players.find((p) => p.team !== view.team)!;
  const accepted: Event = {
    type: 'ProposalAccepted',
    proposal: {
      id: 42,
      kind: 'Trade',
      from: rival.team,
      to: view.team,
      proposer: rival.id,
      gold: 0,
      gold_per_turn: -5,
      resources: [{ resource: 'Iron', amount: 1 }],
      created_turn: view.turn - 1,
      respond_by: view.turn + 1,
      relation_version: 0,
      required_teams: [view.team],
      consents: [rival.team, view.team],
    },
    effective_turn: view.turn,
  };
  const [card] = map([accepted]);
  expect(card).toMatchObject({
    tier: 'notable',
    effect: 'Trade terms are now active; borders and relations are unchanged.',
    treaty: { kind: 'Trade' },
  });
  expect(card.title).toMatch(/^Trade deal with /);
  expect(card.effect).not.toContain('enter each other');
});

describe('the Losses card (#2097)', () => {
  const rivalOf = () => view.players.find((p) => p.team !== view.team)!;
  const destroyed = (unit: number, unit_kind: string, at: Hex): Event => ({ type: 'UnitDestroyed', unit, owner: 0, unit_kind, at } as Event);
  const strike = (unit: number, owner: number, at: Hex): Event => ({ type: 'Battle', attacker: 500 + unit, attacker_owner: owner, defender: { kind: 'Unit', unit, owner: 0, unit_kind: 'Tank' }, at,
    damage_to_attacker: 0, damage_to_defender: 100, attacker_hp_after: 100, defender_hp_after: 0, ranged: true, air_strike: true, meeting: false } as unknown as Event);
  const name = (k: string) => itemName({ kind: 'Unit', unit: k as never }, view.players.find((p) => p.id === 0)!.faction);

  it('sums up the units and the city you lost and who did it, pans to the first and lists each', () => {
    const rival = rivalOf();
    const city = view.cities.find((c) => c.owner === 0)!;
    const a = { q: 4, r: 4 }, b = { q: 5, r: 4 };
    const events = [strike(31, rival.id, a), destroyed(31, 'Tank', a), strike(32, rival.id, b), destroyed(32, 'Tank', b),
      { type: 'CityCaptured', city: city.id, from: 0, to: rival.id } as Event];
    const moments = map(events);
    const card = moments.find((m) => m.losses)!;
    expect(card).toMatchObject({ tier: 'major', kicker: 'Losses', loss: true, at: a, eventIndex: 1,
      title: `Lost 2 ${pluralUnit(name('Tank'))} and ${city.name} to ${FACTION_ADJECTIVE[rival.faction]} air strikes` });
    expect(card.title.split(' ').length).toBeLessThanOrEqual(15);
    expect(card.losses!.map((l) => l.at)).toEqual([a, b, city.pos]);
    // The city's own plain loss card is folded into it, and the story never queues or folds the Losses card.
    expect(moments.some((m) => m.kicker === 'A city is lost')).toBe(false);
    const plan = planMoments(moments);
    expect([...plan.shown, ...plan.collapsed].some((m) => m.losses)).toBe(false);
  });

  it('never names an empire you have not met, and a loss with no battle still counts', () => {
    const rival = rivalOf();
    const after = structuredClone(view);
    after.diplomacy.met = after.diplomacy.met!.filter((t) => t !== rival.team);
    const a = { q: 4, r: 4 };
    const [card] = momentsForTurn([strike(31, rival.id, a), destroyed(31, 'Tank', a)], 0, view, after).filter((m) => m.losses);
    expect(card.title).toBe(`Lost ${/^[aeiou]/i.test(name('Tank')) ? 'an' : 'a'} ${name('Tank')} to an air strike`);
    expect(JSON.stringify(card)).not.toContain(FACTION_ADJECTIVE[rival.faction]);
    const [quiet] = map([destroyed(33, 'Settler', a)]).filter((m) => m.losses);
    expect(quiet.title).toBe(`Lost a ${name('Settler')}`);
  });

  it('names what is hitting you for the playback strip, never an empire you have not met', () => {
    const rival = rivalOf();
    const a = { q: 4, r: 4 }, b = { q: 5, r: 4 };
    const adj = FACTION_ADJECTIVE[rival.faction];
    expect(fightLabel([strike(31, rival.id, a), destroyed(31, 'Tank', a), strike(32, rival.id, b), destroyed(32, 'Tank', b)], 0, view, view))
      .toBe(`Lost 2 ${pluralUnit(name('Tank'))} to ${adj} air strikes`);
    const after = structuredClone(view);
    after.diplomacy.met = after.diplomacy.met!.filter((t) => t !== rival.team);
    expect(fightLabel([strike(31, rival.id, a)], 0, view, after)).toBe('Hit by an air strike');
  });

  it('says which empire when another team plays the same people (#2454)', () => {
    const rival = rivalOf();
    const twins = structuredClone(view);
    twins.players.find((p) => p.team !== view.team && p.team !== rival.team)!.faction = rival.faction;
    twins.diplomacy.met = twins.players.map((p) => p.team);
    const who = `the ${PEOPLE_NAME[rival.faction]} · ${rival.name}`;
    const a = { q: 4, r: 4 }, b = { q: 5, r: 4 };
    const [card] = momentsForTurn([strike(31, rival.id, a), destroyed(31, 'Tank', a), strike(32, rival.id, b), destroyed(32, 'Tank', b)], 0, twins, twins).filter((m) => m.losses);
    expect(card.title).toBe(`Lost 2 ${pluralUnit(name('Tank'))} to air strikes from ${who}`);
    // Two kinds lost: the empire alone, never nobody, so the phone's two lines still hold it.
    const [two] = momentsForTurn([strike(31, rival.id, a), destroyed(31, 'Tank', a), strike(32, rival.id, a), destroyed(32, 'Tank', a),
      strike(33, rival.id, b), destroyed(33, 'RocketArtillery', b), strike(34, rival.id, b), destroyed(34, 'RocketArtillery', b)], 0, twins, twins).filter((m) => m.losses);
    expect(two.title).toBe(`Lost 2 ${pluralUnit(name('Tank'))} and 2 ${pluralUnit(name('RocketArtillery'))} to ${withThe(empireOfPlayer(twins, rival.id))}`);
    expect(fightLabel([strike(31, rival.id, a)], 0, twins, twins)).toBe(`Hit by an air strike from ${who}`);
    const fire = { ...strike(31, rival.id, a), attacker: { City: 9 }, air_strike: false } as unknown as Event;
    expect(fightLabel([fire], 0, twins, twins)).toBe(`Hit by city fire from ${who}`);
    const mine = { type: 'Battle', attacker: 31, attacker_owner: 0, defender: { kind: 'Unit', unit: 90, owner: rival.id, unit_kind: 'Scout' }, at: a } as unknown as Event;
    expect(fightLabel([mine], 0, twins, twins)).toMatch(new RegExp(`^Your attack on an? .+ from ${who}$`));
  });

  it('says "the" before a people that took a city (#2883)', () => {
    const rival = rivalOf();
    const celts = structuredClone(view);
    celts.players.forEach((p) => { p.faction = p.id === rival.id ? 'Celts' : 'Rome'; });
    const home = celts.cities.find((c) => c.owner === 0)!;
    const taken = { type: 'CityCaptured', city: home.id, from: 0, to: rival.id, bounty: null } as unknown as Event;
    const [card] = momentsForTurn([destroyed(31, 'Tank', home.pos), taken], 0, celts, celts).filter((m) => m.losses);
    expect(card.losses!.map((e) => e.text)).toContain(`${home.name}, taken by the Celts`);
  });

  it('is not made for a rival’s losses or a turn with none', () => {
    expect(map([{ ...destroyed(31, 'Tank', { q: 4, r: 4 }), owner: rivalOf().id } as Event]).some((m) => m.losses)).toBe(false);
    expect(map([]).some((m) => m.losses)).toBe(false);
  });
});

it("a razed goal city's loss card names its people only once you have met them (#2805)", () => {
  const events = [
    { type: 'FactionGoalLost', player: 0, faction: 'Egypt', vp: 2 },
    { type: 'CityRazed', city: 900, from: 0, by: 1, at: { q: 2, r: 2 } },
  ] as Event[];
  const after = structuredClone(view);
  const other = after.players.find((p) => p.team !== after.team)!;
  other.faction = 'Egypt';
  const card = () => momentsForTurn(events, 0, view, after).find((m) => m.title === 'The Royal Tomb is razed')!;
  expect(card().details).toEqual(['Egypt may build another, from the start.']);
  after.diplomacy = { ...after.diplomacy!, met: [], relations: [] };
  expect(card().details).toEqual(['Its empire may build another, from the start.']);
});

describe('a rival your team knocks out (#3700)', () => {
  const taken = (city: number, to: number): Event => ({ type: 'CityCaptured', city, from: 2, to });
  const out: Event = { type: 'PlayerEliminated', player: 2 };
  const scene = (events: Event[]) => {
    const seen = visibleEvents(events, view, view);
    return { seen, falls: momentsForTurn(seen, 0, view, view).filter((m) => m.eliminated) };
  };
  it('is credited from the full log, never from what this player saw', () => {
    const rival = view.players.find((p) => p.team !== view.team)!.id;
    const own = view.cities.find((c) => c.owner === 0)!.id;
    const by = (events: Event[]) => events.map((e) => JSON.parse(JSON.stringify(e).replaceAll('"from":2', `"from":${rival}`).replace('"player":2', `"player":${rival}`)) as Event);
    const won = scene(by([taken(own, 0), out]));
    expect(won.falls).toHaveLength(1);
    expect(won.seen[0]).toMatchObject({ type: 'CityCaptured', decisive: true });
    // Someone else takes the last city out of our sight: our report has our capture and the elimination, and no credit.
    const stranger = view.players.find((p) => p.team !== view.team && p.id !== rival)?.id ?? 99;
    const lost = scene(by([taken(own, 0), taken(9999, stranger), out]));
    expect(lost.seen.map((e) => e.type)).toEqual(['CityCaptured', 'PlayerEliminated']);
    expect(lost.falls).toEqual([]);
  });
});
