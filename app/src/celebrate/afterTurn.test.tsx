// @vitest-environment happy-dom
// The order of a turn's screens (#4450) and the sounds that wait for them (#4451).
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cancelFeedback, useCombatFx } from '../feel';
import { buildCombatPlan } from '../map/combatFx';
import { useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import { PromotionModal } from '../ui/PromotionModal';
import type { Event, PlayerView, Relation } from '../types';
import { AlarmScreen } from './AlarmScreen';
import { alarmHeadline, alarmsForTurn } from './alarms';
import { playTurnSounds } from './feedback';
import { MEETING_AT_WAR } from './greetings';
import { CelebrationProvider, MomentLane } from './MomentLane';
import { momentsForTurn, planStory, type Moment } from './moments';

let root: Root, host: HTMLDivElement, reduced: boolean, before: PlayerView, after: PlayerView;

beforeEach(async () => {
  reduced = false;
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: reduced && query.includes('reduced-motion'), addEventListener() {}, removeEventListener() {} }));
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  document.body.innerHTML = '';
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  useCombatFx.setState({ enabled: true });
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  before = structuredClone(client.view(0));
  client.endTurn({ 0: [], 1: [] });
  after = structuredClone(client.view(0));
  before.diplomacy.met = [];
  after.diplomacy.met = [];
  useGame.setState({ client });
  vi.useFakeTimers();
});
afterEach(() => {
  act(() => root.unmount());
  cancelFeedback();
  useCombatFx.setState({ enabled: true });
  useGame.setState(useGame.getInitialState(), true);
  vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals();
});

const relation = (a: number, b: number, declarers: number[]): Relation =>
  ({ a, b, state: 'War', security: null, effective_turn: after.turn - 1, guarantee_until: 0, version: 1, war_id: 1, declarers });
const declared = (by: number): Event => ({ type: 'WarDeclared', relation: relation(0, by, [by]) });
const myCity = () => after.cities.find((c) => c.owner === 0)!;
const ruin = (): Event => ({ type: 'RuinExplored', unit: 2, owner: 0, at: myCity().pos, reward: { kind: 'Gold', amount: 40, balance: 80, affordable: null } });
const lost = (): Event => ({ type: 'CityCaptured', city: myCity().id, from: 0, to: 2 });
const meet = (...teams: number[]) => { after.diplomacy.met = teams; };
/** One of your cities is shot at: a fight the turn plays before anything else. */
const fight = (): Event => ({ type: 'Battle', attacker: 990, attacker_owner: 2, defender: { kind: 'City', city: myCity().id, owner: 0 }, at: myCity().pos,
  attacker_at: { q: myCity().pos.q + 1, r: myCity().pos.r }, damage_to_attacker: 0, damage_to_defender: 40, attacker_hp_after: 100, defender_hp_after: 10, ranged: true, meeting: false }) as unknown as Event;

/** The next turn arrives while the screens are up. */
function nextTurn(events: Event[]) {
  before = after;
  after = { ...structuredClone(after), turn: after.turn + 1 };
  turn(events);
}
/** The turn arrives as `applyTurn` gives it, and its sounds start. */
function turn(events: Event[], { fights = false } = {}) {
  const plan = fights ? buildCombatPlan(events, before, after, { queue: true })! : null;
  const report = { turn: after.turn - 1, hash: 'h', lines: [[]], events: [events], moments: [momentsForTurn(events, 0, before, after)], alarms: [alarmsForTurn(events, before, after)] };
  window.__feelLog = [];
  act(() => {
  useGame.setState({ views: [after], humans: [0], screen: 'game', booted: true, seat: 0, orders: [[]], errors: [[]], ready: [false], introSeats: [], selection: null,
    reportOpen: false, report, alarmSeen: [], alarmStep: {}, anim: plan ? { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null } : null });
  playTurnSounds(report, 0, after, before, () => true);
  });
  act(() => root.render(<CelebrationProvider><AlarmScreen /><MomentLane /><PromotionModal /></CelebrationProvider>));
}
const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms));
const press = (key: string) => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })); });
/** Which screen the player is looking at. */
const screen = () => host.querySelector('[data-testid="promotion-modal"]') ? 'promotion' : host.querySelector('[data-testid="alarm-screen"]') ? 'alarm'
  : host.querySelector('[data-testid="meeting-takeover"]') ? 'meeting' : host.querySelector('.moment-card') ? 'card' : null;
const heard = (name: string) => window.__feelLog!.filter((e) => e.name === name).length;
/** A unit of yours has a perk to pick. */
const promotable = () => { Object.assign(after.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!, { level: 1, promotions: [], promotion_choices: ['Bulwark', 'Shock'] }); };

describe('the order of a turn’s screens', () => {
  it('first contact, then that empire’s War alarm, then the other cards: none is lost', () => {
    useCombatFx.setState({ enabled: false }); // No first-contact film: the card itself.
    meet(1);
    after.diplomacy.relations.find((r) => r.a === 0 && r.b === 1)!.state = 'War';
    turn([declared(1), ruin()]);
    expect(screen()).toBe('meeting');
    const people = after.players.find((p) => p.team === 1)!.faction;
    expect(host.textContent).toContain(MEETING_AT_WAR[people]);
    expect(host.textContent).not.toMatch(/welcome/i);
    wait(700); press('Escape');
    expect(screen()).toBe('alarm');
    wait(700); press('Escape');
    expect(screen()).toBe('card');
    wait(3600);
    expect(screen()).toBeNull();
  });

  it('first contact with an empire no alarm names keeps its place after the alarms', () => {
    useCombatFx.setState({ enabled: false });
    meet(1, 2);
    turn([declared(1)]);
    expect(screen()).toBe('meeting');
    wait(700); press('Escape');
    expect(screen()).toBe('alarm');
    wait(700); press('Escape');
    expect(screen()).toBe('meeting');
  });

  it('planStory puts only the empires an alarm names first', () => {
    meet(1, 2);
    const alarms = alarmsForTurn([declared(2)], before, after);
    const story = planStory(momentsForTurn([declared(2)], 0, before, after), alarms);
    expect(story.greetings).toBe(1);
    expect(story.shown.map((m: Moment) => m.meeting?.team)).toEqual([2, 1]);
  });

  it('the promotion window waits for the fights, the alarm and the story cards', () => {
    promotable();
    turn([fight(), lost(), ruin()], { fights: true });
    expect(useGame.getState().anim!.plan!.queue!.beats.length).toBeGreaterThan(0);
    expect(screen()).toBeNull();
    act(() => useGame.getState().skipFights());
    expect(screen()).toBe('alarm');
    wait(700); press('Escape');
    expect(screen()).toBe('card');
    press('Escape');
    expect(screen()).toBe('promotion');
    // A press meant for the card that just closed picks no perk and puts nothing off.
    press('1'); press('Escape');
    expect(screen()).toBe('promotion');
    expect(useGame.getState().orders[0]).toEqual([]);
    wait(700); press('1');
    expect(useGame.getState().orders[0]).toMatchObject([{ type: 'PromoteUnit', perk: 'Bulwark' }]);
  });

  it('a window the player asks for during a card answers at once', () => {
    promotable();
    turn([ruin()]);
    act(() => useGame.setState({ promotionModalOpen: true }));
    expect(screen()).toBe('promotion');
    press('1');
    expect(useGame.getState().orders[0]).toMatchObject([{ type: 'PromoteUnit', perk: 'Bulwark' }]);
  });

  it('cards on a turn with no promotion leave no guard for a later quiet turn', () => {
    turn([ruin()]);
    wait(4000);
    expect(screen()).toBeNull();
    promotable();
    nextTurn([]);
    expect(screen()).toBe('promotion');
    press('1');
    expect(useGame.getState().orders[0]).toMatchObject([{ type: 'PromoteUnit', perk: 'Bulwark' }]);
  });

  it('a moment with no card does not hold the promotion window back', () => {
    promotable();
    turn([{ type: 'CityGrew', city: myCity().id, owner: 0, population: 3 }]);
    expect(useGame.getState().report!.moments![0]!.map((m) => m.tier)).toEqual(['minor']);
    expect(screen()).toBe('promotion');
  });

  it('This Turn opens the promotion window while the cards still play', () => {
    promotable();
    turn([ruin()]);
    expect(screen()).toBe('card');
    act(() => useGame.setState({ promotionModalOpen: true }));
    expect(screen()).toBe('promotion');
  });
});

describe('War you declared yourself', () => {
  const own = (against: number): Event => ({ type: 'WarDeclared', relation: relation(0, against, [0]) });
  const joins = (team: number, ally: number): Event => ({ type: 'WarJoined', team, ally, relation: relation(0, team, [0]) });

  it('raises no alarm; one a teammate or your coalition declared still does', () => {
    expect(alarmsForTurn([own(1)], before, after, [1])).toEqual([]);
    expect(alarmsForTurn([own(1)], before, after, [])).toMatchObject([{ kind: 'warByYou', team: 1 }]);
    expect(alarmsForTurn([own(1)], before, after, [2])).toMatchObject([{ kind: 'warByYou', team: 1 }]);
  });

  it('everyone who joins because of it shares one alarm that says who', () => {
    meet(1, 2, 3);
    const alarms = alarmsForTurn([own(1), joins(2, 1), joins(3, 1)], before, after, [1]);
    expect(alarms).toHaveLength(1);
    expect(alarms[0]!.events).toEqual([1, 2]);
    expect(alarmHeadline(after, alarms)).toMatch(/ and .+ join the war against you$/);
    expect(alarmHeadline(after, alarms)).not.toContain('coalition');
  });

  it('an empire that joined and was eliminated is left out, not the others with it', () => {
    meet(1, 2, 3);
    after.players.filter((p) => p.team === 2).forEach((p) => { p.alive = false; });
    const alarms = alarmsForTurn([own(1), joins(2, 1), joins(3, 1)], before, after, [1]);
    expect(alarms).toMatchObject([{ kind: 'war', team: 3, joined: true }]);
    expect(alarms[0]!.coalition).toBeUndefined();
  });

  it('when both declare at once, theirs is still an alarm', () => {
    expect(alarmsForTurn([{ type: 'WarDeclared', relation: relation(0, 1, [0, 1]) }], before, after, [1])).toMatchObject([{ kind: 'war', team: 1 }]);
  });
});

describe('a big sound plays as its own card or alarm opens, once', () => {
  it('a lost city waits for its fight', () => {
    turn([fight(), lost()], { fights: true });
    wait(600);
    expect(heard('turnResolved')).toBe(1);
    expect(heard('cityLost')).toBe(0);
    act(() => useGame.getState().skipFights());
    wait(200);
    expect(screen()).toBe('alarm');
    expect(heard('cityLost')).toBe(1);
    wait(700); press('Escape'); wait(1000);
    expect(heard('cityLost')).toBe(1);
  });

  it.each([['map animations off', () => useCombatFx.setState({ enabled: false })], ['reduced motion', () => { reduced = true; }]])('with %s it plays at once, with the alarm', (_, off) => {
    off();
    turn([fight(), lost()], { fights: true });
    wait(600);
    expect(screen()).toBe('alarm');
    expect(heard('cityLost')).toBe(1);
  });

  it('War declared on you waits for first contact with whoever declared it', () => {
    useCombatFx.setState({ enabled: false });
    meet(1);
    turn([declared(1)]);
    wait(700);
    expect(screen()).toBe('meeting');
    expect(heard('warDeclared')).toBe(0);
    press('Escape'); wait(200);
    expect(screen()).toBe('alarm');
    expect(heard('warDeclared')).toBe(1);
  });

  it('an empire that joins a War against you is heard as its alarm opens', () => {
    turn([{ type: 'WarJoined', team: 2, ally: 1, relation: relation(0, 2, [1]) }]);
    wait(300);
    expect(screen()).toBe('alarm');
    expect(heard('warDeclared')).toBe(1);
  });

  it('the next turn’s alarm of the same kind is heard too, though the last one is still up', () => {
    turn([lost()]);
    wait(300);
    expect(heard('cityLost')).toBe(1);
    nextTurn([lost()]);
    wait(300);
    expect(screen()).toBe('alarm');
    expect(heard('cityLost')).toBe(1); // The log starts again with each turn.
  });

  it('sounds that wait take no place among the four at the start of the turn', () => {
    const at = myCity().pos;
    turn([lost(), { type: 'CityFounded', city: myCity().id, owner: 0, name: 'New', at }, { type: 'TechResearched', player: 0, tech: 'BronzeWorking' }, ruin(),
      { type: 'CityStarved', city: myCity().id, owner: 0, population: 1 }]);
    wait(600);
    expect(window.__feelLog!.map((e) => e.name).sort()).toEqual(['cityLost', 'turnResolved', 'warning']);
  });

  const theirs = () => after.cities.find((c) => c.owner === 0)!.id;
  const rival = () => after.players.find((p) => p.team === 1)!.id;
  it.each<[string, () => Event[]]>([
    ['an original capital', () => [{ type: 'CapitalTaken', captor: 0, capital: theirs(), name: 'Roma' }]],
    ['Constantinople', () => [{ type: 'CapitalFell', player: rival(), captor: 0, capital: theirs(), cities: [] }]],
    ['a rival’s last city', () => [{ type: 'PlayerEliminated', player: rival() }]],
  ])('taking %s is heard with the card that tells it, after the fight', (_, news) => {
    before.diplomacy.met = [1]; // Met long ago: no first contact in the way.
    meet(1);
    const capture: Event = { type: 'CityCaptured', city: theirs(), from: rival(), to: 0, decisive: [rival()] };
    turn([fight(), capture, ...news()], { fights: true });
    expect(useGame.getState().report!.moments![0]!.some((m) => m.eventIndex === 1)).toBe(false);
    wait(600);
    expect(heard('cityCaptured')).toBe(0);
    act(() => useGame.getState().skipFights());
    wait(300);
    expect(heard('cityCaptured')).toBe(1);
  });

  it('a capital two armies took in one turn is heard with the winner’s card, after the fight', () => {
    before.diplomacy.met = [1, 2];
    meet(1, 2);
    const first = after.players.find((p) => p.team === 2)!.id, capital = theirs();
    turn([fight(),
      { type: 'CityCaptured', city: capital, from: rival(), to: first },
      { type: 'CityCaptured', city: capital, from: first, to: 0, decisive: [rival()] },
      { type: 'CapitalFell', player: rival(), captor: 0, capital, cities: [] },
      { type: 'PlayerEliminated', player: rival() }], { fights: true });
    expect(useGame.getState().report!.moments![0]!.map((m) => m.eventIndex)).toEqual([4]);
    wait(600);
    expect(heard('cityCaptured')).toBe(0);
    act(() => useGame.getState().skipFights());
    wait(300);
    expect(heard('cityCaptured')).toBe(1);
  });

  it('a card behind an alarm plays its sound when the alarm closes', () => {
    turn([lost(), ruin()]);
    wait(700);
    expect(heard('discovery')).toBe(0);
    press('Escape'); wait(200);
    expect(screen()).toBe('card');
    expect(heard('discovery')).toBe(1);
    expect(window.__feelLog!.find((e) => e.name === 'discovery')!.soundHook).toBe('sting.notable');
  });

  it('two cards with the same sound play it once, with the first', () => {
    turn([ruin(), ruin()]);
    wait(200);
    expect(heard('discovery')).toBe(1);
    wait(3600);
    expect(screen()).toBe('card');
    expect(heard('discovery')).toBe(1);
  });

  it('a sound with no card plays at the start of the turn, as before', () => {
    turn([fight(), { type: 'CityGrew', city: myCity().id, owner: 0, population: 3 }, { type: 'CityStarved', city: myCity().id, owner: 0, population: 1 }], { fights: true });
    wait(600);
    expect(window.__feelLog!.map((e) => e.name)).toContain('warning');
  });
});
