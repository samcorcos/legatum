import { beforeAll, describe, expect, it } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import type { Event, PeaceProposal, PlayerView, Relation, TreatyKind } from '../types';
import { alarmFacts, closestCities, alarmFocus, fellAtPeace, alarmHeadline, alarmKicker, alarmsForTurn, holdAlarm, holdSubline, peaceOfferFacts, threatFrom, type Alarm } from './alarms';
import { momentsForTurn, planStory } from './moments';
import { FACTIONS } from '../data';
import { nearRule, victoryNearLine } from '../format';
import { empireTitle } from '../empires';
import { upperFirst } from '../plural';
import { withThe } from '../resources';
import { holdFacts, nearFacts } from './HoldDetail';
import { formatEvent, contextFromViews } from '../format';
import { feedbackForTurn } from '../feel/turnFeedback';
import { meetEveryone } from '../test/meetEveryone';
import { UNKNOWN_EMPIRE, unmetTeam } from '../empires';

// Ada (0) and Bo (1) are team 0; the AI empires 2..7 are teams 1..6.
let view: PlayerView;
let prev: PlayerView;
beforeAll(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  prev = meetEveryone(client.view(0));
  client.endTurn({ 0: [], 1: [] });
  view = meetEveryone(client.view(0));
  expect(view.turn).toBe(prev.turn + 1);
});

const relation = (a: number, b: number, declarers: number[], effective: number, state: Relation['state'] = 'War'): Relation =>
  ({ a, b, state, security: null, effective_turn: effective, guarantee_until: 0, version: 1, war_id: 1, declarers });
const war = (a: number, b: number, declarers: number[], effective = view.turn - 1): Event => ({ type: 'WarDeclared', relation: relation(a, b, declarers, effective) });
/** An Alliance carried `team` into `ally`'s war on `enemy`. */
const joined = (team: number, enemy: number, ally: number, declarers: number[]): Event => ({ type: 'WarJoined', team, ally, relation: relation(Math.min(team, enemy), Math.max(team, enemy), declarers, view.turn - 1) });
const betrayed = (by: number, against: number): Event => ({ type: 'AllianceBetrayed', betrayal: { by, against, turn: view.turn - 1, until: view.turn + 19 } });
const named = (team: number) => view.players.find((p) => p.team === team)!;

describe('alarmsForTurn', () => {
  it('raises a war moment for either side of a declaration involving you', () => {
    const [alarm] = alarmsForTurn([war(0, 1, [1])], prev, view);
    expect(alarm).toMatchObject({ kind: 'war', team: 1, surprise: true, events: [0] });
    expect(alarm.line.tone).toBe('bad');
    expect(alarmsForTurn([war(0, 1, [0])], prev, view)).toMatchObject([{ kind: 'warByYou', team: 1 }]);
    expect(alarmsForTurn([war(1, 2, [1])], prev, view)).toEqual([]); // Between others.
  });

  it('a broken Alliance and new War each have a moment; the war starts the turn being planned', () => {
    const events: Event[] = [
      { type: 'TreatyBreached', treaty_id: 4, by: 1, with: 0, player: 2, cost: 120, effective_turn: view.turn - 1 },
      betrayed(1, 0),
      war(0, 1, [1], view.turn),
    ];
    const alarms = alarmsForTurn(events, prev, view);
    expect(alarms).toHaveLength(2);
    expect(alarms[0]).toMatchObject({ kind: 'war', surprise: false, effectiveTurn: view.turn, events: [2] });
    expect(alarms[1].broke?.text).toContain('120');
    // Leaving an Alliance early without war is its own, lighter alarm, one per betrayer.
    const left = alarmsForTurn(events.slice(0, 2), prev, view);
    expect(left).toMatchObject([{ kind: 'breach', team: 1, events: [0, 1] }]);
    expect(alarmHeadline(view, left)).toMatch(/ break their Alliance with you$/);
  });

  it('war on an ally after its protected window (a betrayal with no payment) still names the broken Alliance', () => {
    const alarms = alarmsForTurn([betrayed(1, 0), war(0, 1, [1], view.turn)], prev, view);
    expect(alarms).toHaveLength(2);
    expect(alarms[0]).toMatchObject({ kind: 'war', team: 1, events: [1] });
    expect(alarms[1].broke).toBeDefined();
    // Someone else's betrayal is not yours to be alarmed by.
    expect(alarmsForTurn([betrayed(1, 2)], prev, view)).toEqual([]);
    // A GPT war-default betrayal without an Alliance break uses a generic betrayal headline.
    const defaultBetrayal = alarmsForTurn([betrayed(1, 0)], prev, view);
    expect(defaultBetrayal).toMatchObject([{ kind: 'breach', team: 1, allianceBreach: false }]);
    expect(alarmHeadline(view, defaultBetrayal)).toMatch(/ betrayed you$/);
  });

  it('every declaration on you shares one screen', () => {
    const alarms = alarmsForTurn([war(0, 1, [1]), war(0, 2, [2])], prev, view);
    expect(alarms.map((a) => [a.kind, a.team])).toEqual([['war', 1], ['war', 2]]);
    expect(alarmHeadline(view, alarms)).toMatch(/^The \w[\w ]* and the \w[\w ]* declare war on you$/);
    expect(alarmsForTurn([war(0, 1, [1]), war(0, 2, [2]), war(0, 3, [3])], prev, view).length).toBe(3);
    expect(alarmHeadline(view, alarmsForTurn([war(0, 1, [1]), war(0, 2, [2]), war(0, 3, [3])], prev, view))).toBe('3 empires declare war on you');
  });

  it('the coalition launching on you is one card naming every member', () => {
    const launch: Event = { type: 'Coalition', target: 0, change: { kind: 'Launched', reason: 'Strength' } };
    const alarms = alarmsForTurn([war(0, 1, [1]), war(0, 2, [2]), launch], prev, view);
    expect(alarms).toHaveLength(1);
    expect(alarms[0]).toMatchObject({ kind: 'war', team: 1, events: [0, 1], coalition: [{ kind: 'war', team: 2 }] });
    expect(alarmHeadline(view, [alarms[0], ...alarms[0].coalition!])).toMatch(/^The coalition declares War on you: the \w[\w ]* and the \w[\w ]*$/);
    // A launch against someone else merges nothing.
    expect(alarmsForTurn([war(0, 1, [1]), war(0, 2, [2]), { ...launch, target: 3 } as Event], prev, view)).toHaveLength(2);
  });

  it('headline: the faction as a people, always "declare"', () => {
    const faction = ({ Switzerland: 'Swiss', India: 'Indians', Byzantium: 'Byzantines', Germany: 'Germans', Celts: 'Celts', Mongols: 'Mongols', Sparta: 'Spartans', Athens: 'Athenians', Aztecs: 'Aztecs', Egypt: 'Egyptians', Rome: 'Romans', Russia: 'Russians', Inca: 'Inca', Mali: 'Malians' } as const)[named(1).faction];
    expect(alarmHeadline(view, alarmsForTurn([war(0, 1, [1])], prev, view))).toBe(`The ${faction} declare war on you`);
  });

  it('allies defend each other: your ally is attacked and you are in it; the attacker\'s ally joins a war on you', () => {
    const allied = structuredClone(view);
    allied.diplomacy!.relations = allied.diplomacy!.relations.map((r) => (r.a === 0 && r.b === 2) || (r.a === 2 && r.b === 0) ? { ...r, state: 'Alliance' } : r);
    // Team 1 attacked team 2; the Alliance carried us in. Only the join is yours to notice.
    const together = alarmsForTurn([war(1, 2, [1]), joined(0, 1, 2, [1])], allied, allied);
    expect(together).toMatchObject([{ kind: 'allyWar', team: 2, enemy: 1, events: [1] }]);
    expect(alarmHeadline(allied, together)).toBe(`${upperFirst(withThe(empireTitle(allied, 1)))} attacked your ally ${withThe(empireTitle(allied, 2))}`);
    // Joining an ally's war by answering its call to arms is your own choice: no alarm.
    expect(alarmsForTurn([war(1, 2, [2]), joined(0, 1, 2, [0])], allied, allied)).toEqual([]);
    // Team 1 declared on us; its ally, team 3, joined.
    const against = alarmsForTurn([war(0, 1, [1]), joined(3, 0, 1, [1])], prev, view);
    expect(against).toMatchObject([{ kind: 'war', team: 1, surprise: true }, { kind: 'war', team: 3, joined: true }]);
    expect(alarmHeadline(view, against)).toMatch(/ declare war on you, and .+ join them$/);
    expect(alarmHeadline(view, [against[1]])).toMatch(/ join the war against you$/);
    const newlyAllied: Event = { type: 'TreatyActivated', relation: relation(1, 3, [], view.turn - 1, 'Alliance') };
    const alliedWar = alarmsForTurn([newlyAllied, joined(3, 0, 1, [1])], prev, view);
    expect(alliedWar[0].line.text).toMatch(/allied with .* and joined (its|their) war against you/);
    expect(alarmHeadline(view, alliedWar)).toBe(alliedWar[0].line.text.replace(/ · started turn \d+$/, ''));
    const city = structuredClone(view);
    city.cities.push({ ...structuredClone(city.cities[0] ?? { id: 0, owner: 1, name: 'Home', pos: { q: 3, r: 3 } } as never), id: 77, owner: 1, name: 'Brasslock', pos: { q: 3, r: 3 } });
    const lost = alarmsForTurn([{ type: 'CityCaptured', city: 77, from: 1, to: 2 }], city, city);
    expect(lost).toMatchObject([{ kind: 'cityLost', team: 1, city: { name: 'Brasslock', owner: 1 } }]);
    expect(alarmHeadline(city, lost)).toBe('Brasslock has fallen');
    expect(alarmFocus(city, lost)).toEqual({ q: 3, r: 3 });
  });

  describe('an ally is attacked', () => {
    const city = (id: number, owner: number, name: string, q: number, r = 0) => ({ id, owner, name, pos: { q, r } }) as unknown as PlayerView['cities'][number];
    const seat = (team: number) => named(team).id;
    // Team 1 attacks team 2, our ally. We hold Home, far from both.
    const world = (cities: PlayerView['cities']): PlayerView => ({ ...structuredClone(view), cities });
    const attack = () => [war(1, 2, [1]), joined(0, 1, 2, [1])];
    const known = () => world([city(1, 0, 'Home', 30), city(2, seat(1), 'Laconia', 0), city(3, seat(1), 'Tenochtitlan', 9), city(4, seat(2), 'Rome', 24), city(5, seat(2), 'Ostia', 18)]);
    /** The card's facts without its closing rules. */
    const texts = (v: PlayerView, events: Event[] = attack()) => {
      const alarm = alarmsForTurn(events, v, v)[0], rules = [...alarm.line.details, 'At War, both sides can attack and enter each other’s territory.'];
      return alarmFacts(v, alarm).map((f) => f.text).filter((t) => !rules.includes(t));
    };
    const enemy = () => withThe(empireTitle(view, 1));

    it('says you are at War too, that your cities are untouched, and the closest cities with who holds them', () => {
      const v = known();
      expect(texts(v)).toEqual([`You are now at War with ${enemy()} too.`, 'None of your cities was attacked.',
        `Closest known cities: Tenochtitlan (${empireTitle(v, 1)}) and Ostia (${empireTitle(v, 2)}), 9 tiles apart.`]);
      const alarm = alarmsForTurn(attack(), v, v)[0];
      expect(alarmKicker(alarm)).toBe('You join the war');
      // Good news reads as good news, and Show on map goes to the ally's city.
      const facts = alarmFacts(v, alarm);
      expect(facts.find((f) => f.text.startsWith('None of your cities'))).toMatchObject({ tone: 'good' });
      expect(facts.filter((f) => f.at)).toMatchObject([{ text: expect.stringMatching(/^Closest/), at: { q: 18, r: 0 } }]);
    });

    it('never says your cities are untouched on a turn one was attacked, by anyone', () => {
      const v = known(), at = { q: 30, r: 0 };
      const battle = (defender: object, where = at) => ({ type: 'Battle', attacker: 90, attacker_owner: 255, defender, at: where }) as unknown as Event;
      const plain = `You are now at War with ${enemy()} too.`;
      const safe = 'None of your cities was attacked.';
      for (const hit of [battle({ kind: 'City', city: 1, owner: 0 }), battle({ kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' }),
        { type: 'CityLooted', city: 1, owner: 0, at, gold: 5, population_lost: 1 } as Event]) {
        expect(texts(v, [...attack(), hit])[0]).toBe(plain);
        expect(texts(v, [...attack(), hit])).not.toContain(safe);
      }
      // A fight in the field, or at someone else's city, leaves the line true.
      for (const other of [battle({ kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Archer' }, { q: 27, r: 0 }), battle({ kind: 'City', city: 5, owner: seat(2) }, { q: 18, r: 0 })])
        expect(texts(v, [...attack(), other]).slice(0, 2)).toEqual([plain, safe]);
    });

    it('leaves the place out when you know no city of one side, and names only cities you know', () => {
      const v = known();
      for (const team of [1, 2]) {
        const blind = world(v.cities.filter((c) => c.owner !== seat(team)));
        expect(closestCities(blind, 1, 2)).toBeNull();
        expect(texts(blind)).toHaveLength(2);
      }
      // Ostia not explored: the closest pair is among the cities on the map, and Ostia is never named.
      const partly = world(v.cities.filter((c) => c.name !== 'Ostia'));
      expect(closestCities(partly, 1, 2)?.text).toMatch(/^Closest known cities: Tenochtitlan \(.+\) and Rome \(.+\), 15 tiles apart\.$/);
      expect(texts(partly).join(' ')).not.toContain('Ostia');
    });

    it('names who holds a city only when its name does not say so', () => {
      const [a, b] = [1, 2].map((t) => empireTitle(view, t));
      const v = world([city(1, 0, 'Home', 30), city(2, seat(1), a, 0), city(3, seat(2), b, 7)]);
      expect(closestCities(v, 1, 2)?.text).toBe(`Closest known cities: ${a} and ${b}, 7 tiles apart.`);
      // Taken by the attacker, the ally's old capital needs its holder said.
      const taken = world([city(1, 0, 'Home', 30), city(2, seat(1), b, 0), city(3, seat(2), 'Ostia', 7)]);
      expect(closestCities(taken, 1, 2)?.text).toBe(`Closest known cities: ${b} (${a}) and Ostia (${b}), 7 tiles apart.`);
    });
  });

  it('nothing for a finished game or an eliminated viewer', () => {
    expect(alarmsForTurn([war(0, 1, [1])], prev, { ...view, finished: true })).toEqual([]);
  });

  it('an Alliance alarm names the upkeep as a cost only while it is due', () => {
    const signed: Event = { type: 'TreatyActivated', relation: relation(0, 2, [], view.turn, 'Alliance') };
    const facts = (waivers: [number, number][], me = view.team) => {
      const after = structuredClone(view);
      const partner = me === 0 ? 2 : 0;
      after.team = me;
      after.diplomacy.actions = [{ order: { type: 'ProposeTreaty', to: partner, kind: 'Alliance' }, cost: 0, upkeep: 4, effective_turn: after.turn + 1, blocked_reason: 'Already allied' }];
      after.diplomacy.upkeep_waivers = waivers;
      expect(formatEvent(signed, contextFromViews(prev, after)).details.join(' ')).toContain(waivers.some(([t]) => t === partner) ? 'No upkeep for now.' : 'You pay 4 Gold a turn.');
      return alarmFacts(after, alarmsForTurn([signed], prev, after)[0]!).filter((f) => /4 Gold/.test(f.text));
    };
    expect(facts([])).toMatchObject([{ tone: 'bad', text: 'You pay 4 Gold a turn.' }]);
    // Waived for this ally, on either side of the Alliance: nothing is due now.
    for (const [me, partner] of [[0, 2], [2, 0]] as const)
      expect(facts([[partner, 3]], me)).toMatchObject([{ tone: 'neutral', text: 'No upkeep for now. Later, you pay 4 Gold a turn.' }]);
    // Another ally's waiver changes nothing here.
    expect(facts([[1, 3]])).toMatchObject([{ tone: 'bad' }]);
  });

  it('queues peace, Alliance changes, and call answers by importance', () => {
    const peace: Event = { type: 'PeaceEstablished', relation: relation(0, 1, [], view.turn, 'Peace') };
    const alliance: Event = { type: 'TreatyActivated', relation: relation(0, 2, [], view.turn, 'Alliance') };
    const ended: Event = { type: 'TreatyEnded', treaty_id: 9, a: 0, b: 2, effective_turn: view.turn, reason: 'Alliance ended' };
    const call: Event = { type: 'CallAnswered', joined: true, effective_turn: view.turn,
      call: { id: 7, team: 2, ally: 0, target: 1, created_turn: view.turn - 1, respond_by: view.turn, alliance_version: 1, war_version: 1 } };
    const alarms = alarmsForTurn([peace, alliance, ended, call], prev, view);
    expect(alarms.map((a) => [a.kind, a.team])).toEqual([
      ['callJoined', 2], ['allianceEnded', 2], ['peace', 1], ['alliance', 2],
    ]);
    expect(alarmHeadline(view, [alarms[2]])).toContain('Peace');
    expect(alarmsForTurn([{ ...call, joined: false }], prev, view)[0].kind).toBe('callDeclined');
  });
});

describe('threatFrom', () => {
  it('lists their units in sight, fighting units before Scouts, and where they are', () => {
    const v = structuredClone(view);
    v.players.find((p) => p.id === 2)!.faction = 'Byzantium';
    const mine = v.units.find((u) => u.owner === 0)!;
    const base = { ...mine, owner: 2, military: true };
    v.cities = [];
    v.units = [mine,
      { ...base, id: 900, kind: 'Scout', pos: { q: mine.pos.q + 1, r: mine.pos.r } },
      { ...base, id: 901, kind: 'Pikeman', pos: { q: mine.pos.q + 3, r: mine.pos.r } },
      { ...base, id: 902, kind: 'Pikeman', pos: { q: mine.pos.q + 4, r: mine.pos.r } }];
    const t = threatFrom(v, 1);
    expect(t.summary).toBe('2 Tagmatic Soldiers, 1 Scout');
    expect(t.nearest?.at).toEqual({ q: mine.pos.q + 3, r: mine.pos.r });
    expect(t.nearest?.text).toMatch(/^Nearest: Tagmatic Soldier, 3 tiles E of your /);
    expect(t.city).toBeNull();
  });
});

describe('turn feedback', () => {
  it('plays warDeclared for a war declared on your team, not one you declared', () => {
    expect(feedbackForTurn([war(0, 1, [1])], view)).toContain('warDeclared');
    expect(feedbackForTurn([war(0, 1, [0])], view)).not.toContain('warDeclared');
    expect(feedbackForTurn([war(1, 2, [1])], view)).not.toContain('warDeclared');
  });
});

describe('victory hold alarm', () => {
  const started = (team: number, target = 10, needed = 10): Event => ({ type: 'VictoryHoldStarted', team, vp: target, target, turns_needed: needed });
  const withHold = (team: number, held = 1, needed = 10): PlayerView => {
    const v = structuredClone(view);
    v.standings = v.standings.map((s) => s.team === team ? { ...s, vp: s.target, victory_hold: { turns_held: held, turns_needed: needed } } : s);
    return v;
  };
  const faction = (team: number) => {
    const f = named(team).faction;
    return ({ Switzerland: 'Swiss', India: 'Indians', Byzantium: 'Byzantines', Germany: 'Germans', Celts: 'Celts', Mongols: 'Mongols', Sparta: 'Spartans', Athens: 'Athenians', Aztecs: 'Aztecs', Egypt: 'Egyptians', Rome: 'Romans', Russia: 'Russians', Inca: 'Inca', Mali: 'Malians' } as const)[f];
  };

  it('every viewer gets one: yours, your ally\'s and a rival\'s, each worded from their side', () => {
    const mine = alarmsForTurn([started(0)], prev, withHold(0));
    expect(mine).toMatchObject([{ kind: 'victoryHold', team: 0, hold: { stance: 'self', held: 1, needed: 10, target: 10 } }]);
    expect(alarmHeadline(view, mine)).toMatch(/^Your team has 10 VP$|^You have 10 VP$/);
    expect(holdSubline(mine[0])).toBe('Hold it for 10 turns to win. Your rivals will try to stop you.');

    const rival = alarmsForTurn([started(1)], prev, withHold(1));
    expect(rival[0].hold!.stance).toBe('rival');
    expect(alarmHeadline(view, rival)).toBe(`The ${faction(1)} have 10 VP`);
    const stranger = { ...view, diplomacy: { ...view.diplomacy, met: view.diplomacy.met!.filter((t) => t !== 1), relations: view.diplomacy.relations.filter((r) => r.state !== 'War') } };
    expect(alarmHeadline(stranger, rival)).toBe('An unknown empire has 10 VP');
    expect(holdSubline(rival[0])).toBe('They must hold it for 10 turns unless someone stops them.');

    const allied = withHold(2);
    allied.diplomacy!.relations = allied.diplomacy!.relations.map((r) => (r.a === 0 && r.b === 2) || (r.a === 2 && r.b === 0) ? { ...r, state: 'Alliance' } : r);
    const ally = alarmsForTurn([started(2)], allied, allied);
    expect(ally[0].hold!.stance).toBe('ally');
    expect(alarmHeadline(allied, ally)).toBe(`The ${faction(2)}, your allies, have 10 VP`);
    expect(holdSubline(ally[0])).toContain('an Alliance does not share victory');
  });

  it('a war declared on you still leads, and the hold waits on the same screen; the counts come from the event', () => {
    const alarms = alarmsForTurn([started(1, 10, 5), war(0, 2, [2])], prev, withHold(1, 1, 5));
    expect(alarms.map((a) => a.kind)).toEqual(['war', 'victoryHold']);
    expect(alarms[1].hold).toMatchObject({ needed: 5, held: 1 });
    expect(holdSubline(alarms[1])).toBe('They must hold it for 5 turns unless someone stops them.');
  });

  it('two teams reaching their targets together share one headline; an eliminated team raises none', () => {
    const both = alarmsForTurn([started(1), started(2)], prev, view);
    expect(both.map((a) => a.team)).toEqual([1, 2]);
    expect(alarmHeadline(view, both)).toBe('2 empires have reached their VP target');
    const dead = structuredClone(view);
    dead.players = dead.players.map((p) => p.team === 1 ? { ...p, alive: false } : p);
    expect(alarmsForTurn([started(1)], prev, dead)).toEqual([]);
  });

  it('the report line reopens the same card from its event numbers, and a broken hold says so', () => {
    const line = formatEvent(started(1), contextFromViews(prev, view));
    expect(line.reopenHold).toEqual({ team: 1, vp: 10, target: 10, turnsNeeded: 10 });
    const live = holdAlarm(withHold(1, 4), line.reopenHold!, line);
    expect(live.hold).toMatchObject({ stance: 'rival', held: 4 });
    const ended = holdAlarm(view, line.reopenHold!, line);
    expect(ended.hold).toMatchObject({ held: 0, vp: view.standings.find((s) => s.team === 1)!.vp });
    expect(holdFacts(ended).map((f) => f.text)).toEqual(['Their VP fell below 10.']);
    expect([live, ended].map(alarmKicker)).toEqual(['A rival reached the VP target', 'Hold ended']);
    // A holder eliminated at the target never fell below it.
    expect(holdFacts({ ...ended, hold: { ...ended.hold!, vp: 10 } }).map((f) => f.text)).toEqual(['This hold has ended.']);
    // The headline and the line under it no longer speak of a hold that is still running.
    expect(alarmHeadline(view, [live])).toMatch(/ (has|have) 10 VP$/);
    expect(alarmHeadline(view, [ended])).toMatch(/ reached 10 VP$/);
    expect(holdSubline(ended)).toBeNull();
    expect(alarmHeadline(view, [holdAlarm(view, { ...line.reopenHold!, team: view.team }, line)])).toMatch(/^You(r team)? reached 10 VP$/);
  });

  it('facts state the rule, never a route: who wins at what count, what adds, what resets', () => {
    const [rival] = alarmsForTurn([started(1)], prev, withHold(1));
    const facts = holdFacts(rival);
    expect(facts.map((f) => f.text)).toEqual([
      'They win the game when the count reaches 10 turns.',
      'Each turn end at or above 10 VP adds one turn to the count, once the team has fought a rival.',
      'Below 10 VP at any turn end, the count goes back to zero.',
    ]);
    expect(facts[0].tone).toBe('bad');
    const [mine] = alarmsForTurn([started(0)], prev, withHold(0));
    expect(holdFacts(mine)[0]).toMatchObject({ tone: 'good', text: 'You win the game when the count reaches 10 turns.' });
  });
});

describe('victory hold feedback', () => {
  it('your own hold is a triumph; a rival\'s is an alarm; a broken one hurts its team and allies', () => {
    expect(feedbackForTurn([{ type: 'VictoryHoldStarted', team: 0, vp: 10, target: 10, turns_needed: 10 }], view)).toContain('greatWork');
    expect(feedbackForTurn([{ type: 'VictoryHoldStarted', team: 1, vp: 10, target: 10, turns_needed: 10 }], view)).toContain('warDeclared');
    expect(feedbackForTurn([{ type: 'VictoryHoldBroken', team: 0, turns_held: 3, vp: 9, target: 10 }], view)).toContain('vpLost');
    expect(feedbackForTurn([{ type: 'VictoryHoldBroken', team: 1, turns_held: 3, vp: 9, target: 10 }], view)).toContain('vpGained');
  });
});

describe('near-victory alarm', () => {
  const at = (team: number, vp: number, base: PlayerView = view): PlayerView => {
    const v = structuredClone(base);
    v.standings = v.standings.map((s) => s.team === team ? { ...s, vp, target: 10, victory_hold: vp >= 10 ? { turns_held: 1, turns_needed: 10 } : null } : s);
    return v;
  };
  const near = (before: PlayerView | null, after: PlayerView, events: Event[] = []) => alarmsForTurn(events, before, after).filter((a) => a.kind === 'victoryNear');

  it('fires once when a team crosses to within two VP, for a rival, an ally and your own team', () => {
    const rival = near(at(1, 7), at(1, 8));
    expect(rival).toHaveLength(1);
    expect(rival[0]).toMatchObject({ team: 1, near: { stance: 'rival', vp: 8, target: 10 } });
    expect(rival[0].line).toMatchObject({ tone: 'bad', icon: 'vp', reopenHold: { team: 1, vp: 8, target: 10, near: true } });
    expect(alarmHeadline(view, rival)).toMatch(/ 2 VP from victory: 8 of 10$/);
    expect(near(at(0, 6), at(0, 9))[0]).toMatchObject({ near: { stance: 'self', vp: 9 } });
    expect(near(at(0, 6), at(0, 9))[0].line.tone).toBe('good');
    const allied = at(2, 8);
    allied.diplomacy!.relations = allied.diplomacy!.relations.map((r) => (r.a === 0 && r.b === 2) || (r.a === 2 && r.b === 0) ? { ...r, state: 'Alliance' } : r);
    expect(near(at(2, 7), allied)[0].near!.stance).toBe('ally');
    // Only a rival's VP are yours to take: the card and the report's details say so for a rival alone.
    const advice = (after: PlayerView, alarm: Alarm) => [nearFacts(alarm, after).at(-1)!.text, ...alarm.line.details];
    const own = 'If you lose a city that holds VP, you lose that VP.';
    const ally = 'If they lose a city that holds VP, they lose that VP.';
    expect(advice(at(0, 9), near(at(0, 6), at(0, 9))[0])).toEqual([own, own]);
    expect(advice(allied, near(at(2, 7), allied)[0])).toEqual([ally, ally]);
    expect(advice(at(1, 8), rival[0])).toEqual([nearRule('rival'), nearRule('rival')]);
  });

  it('does not repeat while it stays at 8 or 9, and fires again after dropping below and coming back', () => {
    expect(near(at(1, 8), at(1, 9))).toEqual([]);
    expect(near(at(1, 8), at(1, 8))).toEqual([]);
    expect(near(at(1, 8), at(1, 6))).toEqual([]);
    expect(near(at(1, 6), at(1, 8))).toHaveLength(1);
  });

  it('is suppressed when the hold starts the same turn, and with no before view', () => {
    const hold = at(1, 10);
    const started: Event = { type: 'VictoryHoldStarted', team: 1, vp: 10, target: 10, turns_needed: 10 };
    const alarms = alarmsForTurn([started], at(1, 7), hold);
    expect(alarms.map((a) => a.kind)).toEqual(['victoryHold']);
    expect(near(null, at(1, 8))).toEqual([]);
  });

  it('ranks just below the hold, names what scored, and states the rule', () => {
    const after = at(1, 8);
    const hold = at(2, 10, after);
    const scored: Event = { type: 'MissionCompleted', player: named(1).id, chapter: 1, route: 1, city: 1, name: 'Tver', vp: 1 };
    const alarms = alarmsForTurn([{ type: 'VictoryHoldStarted', team: 2, vp: 10, target: 10, turns_needed: 10 }, scored], at(2, 9, at(1, 7)), hold);
    expect(alarms.map((a) => a.kind)).toEqual(['victoryHold', 'victoryNear']);
    const facts = nearFacts(alarms[1], hold).map((f) => f.text);
    expect(facts.some((t) => /completed a mission/.test(t))).toBe(true);
    expect(facts.at(-1)).toBe('Capture a city to deny its VP. Keep a rival capital at Peace to score it yourself.');
  });

  it('lists VP as yours on your own alarm and as theirs on a rival\'s, when nothing scored this turn', () => {
    for (const [team, whose] of [[0, 'Your'], [1, 'Their']] as const) {
      const after = at(team, 8);
      after.players = after.players.map((p) => (p.team === team ? { ...p, vp_sources: [[{ kind: 'Mission', chapter: 1, route: 1 }, 5]] as unknown as typeof p.vp_sources } : p));
      const own = nearFacts(near(at(team, 7), after)[0], after).map((f) => f.text).find((t) => t.includes(' VP: '));
      expect(own).toMatch(new RegExp(`^${whose} VP: \\d+ from missions\\.$`));
    }
  });

  it('Peace signed after War with an unmet enemy treats them as met and names them instead of an unknown empire (#521)', () => {
    const truceRel: Relation = {
      a: 0,
      b: 1,
      state: 'Peace',
      security: null,
      effective_turn: view.turn,
      guarantee_until: view.turn + 10,
      version: 2,
      war_id: null,
      declarers: [],
    };
    const afterPeace = structuredClone(view);
    afterPeace.diplomacy!.met = afterPeace.diplomacy!.met!.filter((t) => t !== 1);
    afterPeace.diplomacy!.relations = afterPeace.diplomacy!.relations.map((r) =>
      (r.a === 0 && r.b === 1) || (r.a === 1 && r.b === 0) ? truceRel : r,
    );
    expect(unmetTeam(afterPeace, 1)).toBe(false);
    const ev: Event = { type: 'PeaceEstablished', relation: truceRel };
    const line = formatEvent(ev, contextFromViews(prev, afterPeace));
    expect(line.text).not.toContain(UNKNOWN_EMPIRE);
    const [alarm] = alarmsForTurn([ev], prev, afterPeace);
    expect(alarm.kind).toBe('peace');
    expect(alarm.line.text).not.toContain(UNKNOWN_EMPIRE);
  });
});

describe('peace refusal alarm', () => {
  const offer = (overrides: Partial<PeaceProposal> = {}): PeaceProposal => ({
    id: 41, kind: 'Peace', from: 0, to: 1, proposer: 0,
    created_turn: view.turn - 1, respond_by: view.turn, relation_version: 1,
    ...overrides,
  });
  const warView = (opts: { retryTurn?: number; blockedReason?: string | null; kind?: TreatyKind; from?: number; to?: number } = {}): PlayerView => {
    const { retryTurn, blockedReason = null, kind = 'Peace', from = 0, to = 1 } = opts;
    const v = structuredClone(view);
    const rel = v.diplomacy.relations.find((r) => (r.a === from && r.b === to) || (r.a === to && r.b === from));
    if (rel) rel.state = 'War';
    let found = false;
    for (const act of v.diplomacy.actions) {
      if (act.order.type === 'ProposeTreaty' && act.order.to === to && (act.order.kind ?? 'Peace') === 'Peace') {
        act.blocked_reason = blockedReason;
        found = true;
      }
    }
    if (!found) {
      v.diplomacy.actions.push({ order: { type: 'ProposeTreaty', to, kind: 'Peace' }, effective_turn: v.turn, cost: 0, blocked_reason: blockedReason });
    }
    if (retryTurn !== undefined) v.diplomacy.peace_cooldowns = [{ from, to, retry_turn: retryTurn, kind }];
    return v;
  };

  it('declined Peace offer with retry metadata but no engine blocker omits any cooldown line', () => {
    const after = warView({ retryTurn: view.turn + 5, blockedReason: null });
    const rejected: Event = { type: 'ProposalRejected', proposal: offer({ gold: 50 }), effective_turn: view.turn };
    const alarms = alarmsForTurn([rejected], prev, after);
    expect(alarms).toHaveLength(1);
    expect(alarms[0]).toMatchObject({
      kind: 'peaceDeclined', team: 1, events: [0], effectiveTurn: view.turn,
      peaceOffer: { proposalId: 41, gold: 50, proposer: 0 },
    });
    expect(alarmHeadline(after, alarms)).toMatch(/^The .+ declined your Peace offer$/);
    expect(peaceOfferFacts(after, alarms[0]).map((f) => f.text)).toEqual([
      expect.stringMatching(/^The war with .+ continues\.$/),
      'You offered 50 Gold for Peace.',
    ]);
  });

  it('calls refused demands demands', () => {
    const after = warView(), settlement = { cities: [9], claims: [{ city: 9, legal: view.players.find((p) => p.team === 1)!.id, holder: 0 }] };
    const alarms = alarmsForTurn([{ type: 'ProposalRejected', proposal: offer({ settlement }), effective_turn: view.turn }], prev, after);
    expect(alarmHeadline(after, alarms)).toMatch(/^The .+ declined your demands$/);
    expect(alarmKicker(alarms[0])).toBe('Demands declined');
    expect(peaceOfferFacts(after, alarms[0]).map((f) => f.text)).toEqual([expect.stringMatching(/^The war with .+ continues\.$/)]);
  });

  it('shows the engine blocked_reason when Peace is blocked alongside retry metadata', () => {
    const reason = 'Another Peace offer is already pending.';
    const after = warView({ retryTurn: view.turn + 5, blockedReason: reason });
    const rejected: Event = { type: 'ProposalRejected', proposal: offer({ id: 45, gold: 50, proposer: 1 }), effective_turn: view.turn };
    const [alarm] = alarmsForTurn([rejected], prev, after);
    expect(peaceOfferFacts(after, alarm).map((f) => f.text)).toEqual([
      expect.stringMatching(/^The war with .+ continues\.$/),
      'Bo offered 50 Gold for Peace.',
      reason,
    ]);
  });

  it('shows asked Gold direction and even Peace terms', () => {
    const after = warView();
    const demanded: Event = { type: 'ProposalRejected', proposal: offer({ id: 42, gold: -35 }), effective_turn: view.turn };
    const [a1] = alarmsForTurn([demanded], prev, after);
    expect(a1.peaceOffer).toEqual({ proposalId: 42, gold: -35, proposer: 0 });
    expect(peaceOfferFacts(after, a1).map((f) => f.text)).toEqual([
      expect.stringMatching(/^The war with .+ continues\.$/),
      'You asked for 35 Gold for Peace.',
    ]);

    const even: Event = { type: 'ProposalRejected', proposal: offer({ id: 43, gold: 0 }), effective_turn: view.turn };
    const [a2] = alarmsForTurn([even], prev, after);
    expect(peaceOfferFacts(after, a2)[1].text).toBe('You offered Peace (no Gold).');
  });

  it('expired Peace offer sent by your team raises an unanswered alarm', () => {
    const after = warView({ retryTurn: view.turn + 5, blockedReason: null });
    const expired: Event = { type: 'ProposalExpired', proposal: offer({ id: 44, gold: 25 }), effective_turn: view.turn };
    const alarms = alarmsForTurn([expired], prev, after);
    expect(alarms).toHaveLength(1);
    expect(alarms[0]).toMatchObject({
      kind: 'peaceExpired', team: 1, events: [0], effectiveTurn: view.turn,
      peaceOffer: { proposalId: 44, gold: 25, proposer: 0 },
    });
    expect(alarmHeadline(after, alarms)).toMatch(/^The .+ did not answer your Peace offer$/);
    expect(peaceOfferFacts(after, alarms[0]).map((f) => f.text)).toEqual([
      expect.stringMatching(/^The war with .+ continues\.$/),
      'You offered 25 Gold for Peace.',
    ]);
  });

  it('ignores non-Peace offers, AI-to-AI offers, incoming offers, and duplicates by proposal id', () => {
    const events: Event[] = [
      { type: 'ProposalRejected', proposal: offer({ id: 50, kind: 'OpenBorders' }), effective_turn: view.turn },
      { type: 'ProposalExpired', proposal: offer({ id: 51, kind: 'Alliance' }), effective_turn: view.turn },
      { type: 'ProposalRejected', proposal: offer({ id: 52, from: 1, to: 2 }), effective_turn: view.turn },
      { type: 'ProposalExpired', proposal: offer({ id: 53, from: 1, to: 2 }), effective_turn: view.turn },
      { type: 'ProposalRejected', proposal: offer({ id: 54, from: 1, to: 0 }), effective_turn: view.turn },
      { type: 'ProposalExpired', proposal: offer({ id: 55, from: 1, to: 0 }), effective_turn: view.turn },
    ];
    expect(alarmsForTurn(events, prev, view)).toEqual([]);

    const dup: Event = { type: 'ProposalRejected', proposal: offer({ id: 56 }), effective_turn: view.turn };
    expect(alarmsForTurn([dup, dup], prev, view)).toHaveLength(1);
  });

  it('ranks below war declarations and victory holds', () => {
    const rejected: Event = { type: 'ProposalRejected', proposal: offer({ id: 60 }), effective_turn: view.turn };
    const alarms = alarmsForTurn([rejected, war(0, 2, [2])], prev, view);
    expect(alarms.map((a) => a.kind)).toEqual(['war', 'peaceDeclined']);
  });
});

it('a lost city in a combined assault lists the assault and its battles, and says "retake" once', () => {
  const city = structuredClone(view);
  city.cities.push({ ...structuredClone(city.cities[0] ?? { id: 0, owner: 1, name: 'Home', pos: { q: 3, r: 3 } } as never), id: 77, owner: 1, name: 'Brasslock', pos: { q: 3, r: 3 } });
  const hit = (attacker: number, damage: number): Event => ({ type: 'Battle', attacker, attacker_owner: 2, defender: { kind: 'City', city: 77, owner: 1 }, at: { q: 3, r: 3 },
    attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 15, parts: [] }, damage_to_attacker: 7, damage_to_defender: damage,
    attacker_roll: 100, defender_roll: 100, attacker_hp_after: 93, defender_hp_after: 0, ranged: false, meeting: false } as Event);
  const events: Event[] = [hit(901, 30), hit(902, 25), hit(903, 20), { type: 'CityCaptured', city: 77, from: 1, to: 2 }, { type: 'CapitalLost', player: 1, capital: 77, name: 'Brasslock' }];
  const lost = alarmsForTurn(events, city, city).find((a) => a.kind === 'cityLost')!;
  // The report's own words: one assault line, its battles, then the capture rule.
  expect(lost.line.text).toMatch(/fell to a combined assault by .*The attackers shared its counterattack: −7 each$/);
  expect(lost.line.details).toHaveLength(4);
  expect(lost.vpLost).toMatch(/^You lose 1 VP: it was a rival capital you held\. Retake the city/);
  const facts = alarmFacts(city, lost).map((f) => f.text);
  expect(facts).toContain(lost.line.text);
  expect(facts.filter((t) => / dealt \d+ and took /.test(t))).toHaveLength(3);
  expect(facts.filter((t) => /retake/i.test(t))).toHaveLength(1);
});

it('the near-victory headline names the people, the report line names the empire, and an unmet empire stays unnamed', () => {
  const at = (vp: number) => ({ ...view, standings: view.standings.map((s) => (s.team === 1 ? { ...s, vp, target: 10, victory_hold: null } : s)) });
  const near = alarmsForTurn([], at(7), at(8));
  const plural = ['Mongols', 'Celts', 'Aztecs', 'Inca'];
  for (const f of FACTIONS) {
    const v = structuredClone(view);
    // Team 1 alone, led by this people.
    const [lead, ...rest] = v.players.filter((p) => p.team === 1);
    lead.faction = f;
    for (const p of rest) p.team = 99;
    const who = plural.includes(f) ? `The ${empireTitle(v, 1)}` : empireTitle(v, 1);
    expect(alarmHeadline(v, near)).toMatch(/^The .+ are 2 VP from victory: 8 of 10$/);
    expect(victoryNearLine({ team: 1, vp: 8, target: 10, turnsNeeded: 10 }, contextFromViews(null, v)).text).toBe(`${who} ${plural.includes(f) ? 'are' : 'is'} 2 VP from victory: 8 of 10`);
  }
  // An empire you haven't met stays unnamed, and the kickers say which race alarm it is.
  const hidden = { ...view, diplomacy: { ...view.diplomacy!, met: [], relations: [] } };
  expect(alarmHeadline(hidden, alarmsForTurn([], { ...hidden, standings: at(7).standings }, { ...hidden, standings: at(8).standings }))).toBe('An unknown empire is 2 VP from victory: 8 of 10');
  const [hold] = alarmsForTurn([{ type: 'VictoryHoldStarted', team: 1, vp: 10, target: 10, turns_needed: 10 }], prev, view);
  expect([near[0], hold].map(alarmKicker)).toEqual(['A rival is close to victory', 'A rival reached the VP target']);
});

describe('Limited Wars garrison losses', () => {
  const at = { q: 3, r: 3 };
  const returned: Event = { type: 'CityLiberated', city: 77, from: 1, to: 2, at };
  const cityView = () => {
    const v = structuredClone(view);
    v.cities.push({ ...v.cities[0]!, id: 77, owner: 1, name: 'Brasslock', pos: at });
    return v;
  };

  it('names a teammate’s returned capital and says which point went with it', () => {
    const v = cityView();
    const alarms = alarmsForTurn([returned, { type: 'CapitalLost', player: 1, capital: 77, name: 'Brasslock' }], v, v);
    expect(alarms).toMatchObject([{ kind: 'cityLost', city: { owner: 1, name: 'Brasslock' }, vpLost: expect.stringMatching(/^You lose 1 VP: it was a rival capital/) }]);
    expect(alarmHeadline(v, alarms)).toBe('You lost Brasslock');
    const facts = alarmFacts(v, alarms[0]!).map((f) => f.text).join(' ');
    expect(facts).toContain('Brasslock returned to');
    expect(facts).not.toMatch(/Taken by|half their population/i);
  });

  it('attributes mission points only when one city was lost', () => {
    const v = cityView();
    const mission: Event = { type: 'MissionLost', player: 1, chapter: 1, route: 0, name: 'Hold', vp: 2 };
    expect(alarmsForTurn([returned, mission], v, v)[0]?.vpLost).toContain('You lose 2 VP');
    expect(alarmsForTurn([returned, mission, { type: 'CityCaptured', city: 88, from: 1, to: 3 }], v, v)[0]?.vpLost).toBeUndefined();
  });

  it('reports the prior occupier’s loss when a third empire gets the city', () => {
    const v = cityView();
    v.cities.find((c) => c.id === 77)!.owner = v.me;
    const events: Event[] = [
      { type: 'CityCaptured', city: 77, from: v.me, to: 2 },
      { type: 'CityLiberated', city: 77, from: 2, to: 3, at },
      { type: 'CapitalLost', player: v.me, capital: 77, name: 'Brasslock' },
    ];
    expect(alarmsForTurn(events, v, v)).toMatchObject([{ kind: 'cityLost', line: { text: expect.stringContaining('Brasslock returned to'), details: [] }, city: { name: 'Brasslock' }, vpLost: expect.stringContaining('You lose 1 VP') }]);
    expect(feedbackForTurn(events, v, v).filter((x) => x.startsWith('city'))).toEqual(['cityLost']);
    const captor = { ...v, me: 2, team: 1 };
    expect(feedbackForTurn(events, captor, captor).filter((x) => x.startsWith('city'))).toEqual(['cityLost']);
  });

  it('does not warn the original holder or a team that keeps the city', () => {
    const v = cityView();
    const capture: Event = { type: 'CityCaptured', city: 77, from: 0, to: 2 };
    const back: Event = { type: 'CityLiberated', city: 77, from: 2, to: 0, at };
    expect(alarmsForTurn([capture, back], v, v)).toEqual([]);
    expect(alarmsForTurn([{ ...back, from: 1 }], v, v)).toEqual([]);
    expect(feedbackForTurn([capture, back], v, v).filter((x) => x.startsWith('city'))).toEqual(['cityCaptured']);
  });
});

describe('how a Peace came about (#4606)', () => {
  const peace = (team: number): Event => ({ type: 'PeaceEstablished', relation: { ...relation(0, team, [], view.turn, 'Peace'), guarantee_until: view.turn + 10 } });
  const claims = [{ city: 90, legal: 0, holder: 2 }, { city: 91, legal: 0, holder: 2 }];
  const accepted = (p: Partial<PeaceProposal>): Event => ({ type: 'ProposalAccepted', effective_turn: view.turn, proposal: {
    id: 5, kind: 'Peace', from: 1, to: 0, proposer: 2, created_turn: view.turn - 1, respond_by: view.turn, relation_version: 1, ...p } });
  const settled: Event = { type: 'WarSettled', ceded: [{ city: 90, name: 'Agra', legal: 0, holder: 2, to: 2 }], returned: [{ city: 91, name: 'Kashi', legal: 0, holder: 2, to: 0 }] };
  const imposed = () => accepted({ settlement: { cities: [90], claims, imposed: true } });
  const texts = (a: Alarm) => alarmFacts(view, a).map((f) => f.text);
  const who = () => empireTitle(view, 1);

  it('imposed on you: a screen of its own, before anything else that turn', () => {
    const events = [war(0, 3, [3]), imposed(), peace(1), settled];
    const alarms = alarmsForTurn(events, prev, view);
    expect(alarms.map((a) => a.kind)).toEqual(['peaceImposed', 'war']);
    expect(alarms[0]!.events).toEqual([1, 2]);
    expect(alarmHeadline(view, [alarms[0]!])).toMatch(/ impose Peace on you$/);
    expect(alarmKicker(alarms[0]!)).toBe('Peace imposed');
    expect(texts(alarms[0]!).slice(0, 3)).toEqual(['All your cities were occupied, so you couldn’t refuse.',
      expect.stringMatching(/^Agra now belongs to .+\.$/), 'Kashi is yours again.']);
    // Its small treaty card would say it twice.
    expect(planStory(momentsForTurn(events, 0, prev, view), alarms).shown.filter((m) => m.treaty)).toEqual([]);
    expect(feedbackForTurn(events, view)).not.toContain('vpGained');
  });

  it('reads the terms themselves when no city was reported settled, and names a third army still in one', () => {
    const [a] = alarmsForTurn([imposed(), peace(1)], prev, view);
    expect(texts(a!)).toEqual(expect.arrayContaining([expect.stringMatching(/now belongs to/), expect.stringMatching(/yours again/)]));
    const held = structuredClone(view);
    held.cities.push({ ...held.cities[0]!, id: 95, name: 'Surat', owner: named(2).id, occupied_from: 0 });
    const [b] = alarmsForTurn([imposed(), peace(1), settled], prev, held);
    expect(alarmFacts(held, b!).map((f) => f.text)).toContainEqual(expect.stringMatching(/^Surat is still occupied by .+\.$/));
    held.cities.at(-1)!.owner = 2; // The empire that imposed it.
    expect(alarmFacts(held, alarmsForTurn([imposed(), peace(1), settled], prev, held)[0]!).map((f) => f.text).join()).not.toContain('Surat');
  });

  it('two imposed the same turn each keep their own reason and cities', () => {
    const second = accepted({ from: 2, proposer: named(2).id, settlement: { cities: [], claims: [], imposed: true } });
    const alarms = alarmsForTurn([imposed(), peace(1), second, peace(2), settled], prev, view);
    expect(alarms.map((a) => [a.kind, a.team])).toEqual([['peaceImposed', 1], ['peaceImposed', 2]]);
    expect(texts(alarms[0]!).join()).toContain('Agra');
    expect(texts(alarms[1]!).join()).not.toContain('Agra');
  });

  it('any other Peace says whose offer was signed, or that you imposed it, and its terms', () => {
    const read = (e: Event) => { const [a] = alarmsForTurn([e, peace(1)], prev, view); expect(a!.kind).toBe('peace'); return { kicker: alarmKicker(a!), text: texts(a!) }; };
    // Ada and Bo share this side.
    expect(read(accepted({ gold: 40 })).text).toEqual(expect.arrayContaining(['Your team accepted their Peace offer.', 'You get 40 Gold.']));
    const plain = read(accepted({ from: 0, to: 1, proposer: 0 }));
    expect(plain.kicker).toBe('Peace signed');
    expect(plain.text).toEqual(expect.arrayContaining(['They accepted your Peace offer.', 'No city changed hands and nothing was paid.']));
    const ours = read(accepted({ from: 0, to: 1, proposer: 0, settlement: { cities: [], claims: [], imposed: true } }));
    expect(ours.kicker).toBe('Peace imposed');
    expect(ours.text).toContain('You imposed this Peace. All their cities were occupied, so they couldn’t refuse.');
  });

  it('says what is paid for the cities handed back: what arrived, else what was agreed', () => {
    const concession = { payer: 0, recipient: 2, gold: 180, resource: { resource: 'Coal' as const, amount: 4 } };
    const paid: Event = { type: 'ConcessionDelivered', proposal: 5, from: 0, to: 2, gold: 100, gold_due: 180, resource: 'Coal', due: 4, paid: 4, first: true, through: 148 };
    for (const [kind, taken] of [['peaceImposed', true], ['peace', false]] as const) {
      const signed = accepted({ settlement: { cities: [90], claims, concession, ...(taken ? { imposed: true } : {}) } });
      const read = (events: Event[]) => { const [a] = alarmsForTurn(events, prev, view); expect(a!.kind).toBe(kind); return alarmFacts(view, a!); };
      // Short: the imposed terms asked for 180 Gold, and there were 100.
      expect(read([signed, peace(1), settled, paid])).toContainEqual(expect.objectContaining({ tone: 'bad',
        text: expect.stringMatching(/^You paid .+ 100 of 180 Gold and the first 4 Coal\. You don’t owe the missing 80 Gold\. 4 Coal a turn through turn 148\.$/) }));
      expect(read([signed, peace(1), settled]).map((f) => f.text)).toContain(`You pay ${taken ? 'up to ' : ''}180 Gold at once and 4 Coal a turn for 30 turns. War between the two sides ends it.`);
      // Another Peace's payment is not this one's.
      expect(read([signed, peace(1), settled, { ...paid, proposal: 6 } as Event]).map((f) => f.text).join()).not.toContain('You paid');
    }
  });

  it('an empire a Peace finished is told how it fell', () => {
    const all: Event = { type: 'WarSettled', ceded: [{ city: 90, name: 'Agra', legal: 0, holder: 2, to: 2 }], returned: [] };
    expect(fellAtPeace(view, [imposed(), peace(1), all])).toBe(`${upperFirst(withThe(who()))} imposed Peace and kept Agra. All your cities were occupied, so you couldn’t refuse.`);
    expect(fellAtPeace(view, [accepted({ settlement: { cities: [90], claims } }), peace(1), all])).toBe(`Your last city, Agra, went to ${withThe(who())} in the Peace you signed.`);
    expect(fellAtPeace(view, [peace(1)])).toBeNull();
    const both: Event = { type: 'WarSettled', ceded: [{ city: 90, name: 'Agra', legal: 0, holder: 2, to: 2 }, { city: 91, name: 'Kashi', legal: 0, holder: named(2).id, to: named(2).id }], returned: [] };
    const second = accepted({ from: 2, proposer: named(2).id, settlement: { cities: [91], claims: [], imposed: true } });
    expect(fellAtPeace(view, [imposed(), second, both])).toMatch(/imposed Peace and kept Agra\. .+ imposed Peace and kept Kashi\. All your cities were occupied, so you couldn’t refuse\.$/);
  });
});
