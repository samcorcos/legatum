// @vitest-environment happy-dom
// #5197: a mission the game refused to begin is not under way. Every list of missions says what was refused and why, offers Cancel,
// and shows no progress and no request for its wonder or its great deed.
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { contextFromViews, formatEvents } from '../format';
import { missionRefusal } from '../orders';
import { resetSessionUi, useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import { pendingDecisions, WONDER_CHOICE } from '../turnFlow';
import type { Faction, MissionStatus, MissionView, Order, OrderError, PlayerView } from '../types';
import { DecisionNotice } from '../ui/DecisionNotice';
import { GoalActionRow } from '../ui/GoalActions';
import { TurnMore } from '../ui/SeatBar';
import { beginMission, stopMission } from './actions';
import { CHAPTERS, missionTrees, ROUTES, type MissionText } from './catalog';
import { MissionPicker } from './MissionPicker';
import { MissionsPage } from './MissionsPage';
import { cityChoices, missionNode, missionsLaid } from './model';
import { beginIn } from './plan';
import { SidebarMissions } from './SidebarMissions';
import { openMissions, pickCity } from './state';

const WHY = 'The reason given', OTHER = 901;
let client: FixtureClient, early: PlayerView, home: number;
beforeAll(async () => {
  client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Russia', 'India', 'Ada', 'Bo'));
  const settler = client.view(0).units.find((u) => u.owner === 0 && u.kind === 'Settler');
  client.endTurn(settler ? { 0: [{ type: 'FoundCity', unit: settler.id }] } : {});
  early = client.view(0);
  home = early.cities.find((c) => c.owner === 0)!.id;
});
beforeEach(() => resetSessionUi());
afterEach(() => { cleanup(); useGame.setState(useGame.getInitialState(), true); });

/** The first mission of any people that is `like` this, and the people. */
const find = (like: (m: MissionText) => boolean): [Faction, MissionText] => {
  for (const [f, t] of missionTrees()!) for (const m of t.missions) if (like(m)) return [f, m];
  throw new Error('no such mission');
};
const plain = () => find((m) => m.wonder === undefined && m.great_deed === undefined && m.gift === undefined && m.treasury === undefined);
/** Two cities, this mission in the given state, and the others locked unless named. */
const stand = (faction: Faction, text: MissionText, status: MissionStatus, more: Partial<MissionView> = {}, also: Record<string, Partial<MissionView>> = {}): PlayerView => {
  const city = early.cities.find((c) => c.id === home)!, deeds = text.deeds.map(() => ({ have: 0, need: 4, done: false }));
  return { ...early, world_age: 8, players: early.players.map((p) => (p.id === 0 ? { ...p, faction } : p)), cities: [...early.cities, { ...city, id: OTHER, name: 'Second' }],
    missions: CHAPTERS.flatMap((chapter) => ROUTES.map((route): MissionView => {
      const mine = chapter === text.chapter && route === text.route;
      return { player: 0, chapter, route, ...(mine ? { status, cities: [home, OTHER].map((id) => ({ city: id, deeds })), ...more } : { status: 'locked', ...also[`${chapter}.${route}`] }) };
    })) };
};
function show(view: PlayerView, text: MissionText, orders: Order[], errors: OrderError[]) {
  useGame.setState({ client, views: [view], humans: [0], seat: 0, orders: [orders], errors: [errors] });
  openMissions({ slot: { chapter: text.chapter, route: text.route } });
  render(<><MissionsPage view={view} close={() => {}} closeRef={{ current: null }} ledger={null} /><SidebarMissions view={view} />
    <div data-testid="this-turn"><TurnMore view={view} open showOrders setShowOrders={() => {}} /></div></>);
}
const at = (id: string) => screen.getByTestId(id), said = (id: string) => at(id).textContent!;
const nameOf = (view: PlayerView, id: number) => view.cities.find((c) => c.id === id)!.name;

describe('a refused start', () => {
  it('is red in the list, on the card and in the tree, with its reason and Cancel, and shows no progress', () => {
    const [f, m] = plain(), v = stand(f, m, 'available'), slot = `${m.chapter}-${m.route}`, orders = beginIn([], v, m, home);
    show(v, m, orders, []);
    expect(said(`side-mission-${slot}`)).toContain(`0 of ${m.deeds.length}`);
    expect(said('this-turn')).toContain(`begin the mission “${m.name}”`);
    act(() => useGame.setState({ errors: [[{ index: 0, message: WHY }]] }));

    expect(screen.queryByTestId(`side-mission-${slot}`)).toBeNull();
    const line = `Can’t begin in ${nameOf(v, home)}. ${WHY}.`, row = at(`side-mission-refused-${slot}`);
    expect(row.textContent).toBe(`${m.name}${line}Cancel`);
    expect(said('mission-refused')).toBe(line);
    expect(at('mission-refused').classList.contains('order-error')).toBe(true);
    for (const id of ['sidebar-missions', 'mission-card', `mission-${slot}`, 'mission-todo']) {
      expect(at(id).querySelector('.ms-pips, .ms-bar'), id).toBeNull();
      expect(said(id), id).not.toMatch(/\d of \d|Under way|None under way|can begin|Finish/i);
    }
    expect(at(`mission-${slot}`).classList.contains('refused')).toBe(true);
    expect(at(`mission-${slot}`).getAttribute('aria-label')).toContain('Can’t begin');
    expect(said('mission-todo')).toContain(`Can’t begin ${m.name}`);
    expect(said('this-turn')).toContain(`begin the mission “${m.name}”`);
    expect(said('this-turn').split(WHY)).toHaveLength(2);

    fireEvent.click(screen.getByRole('button', { name: `Cancel the order for “${m.name}”` }));
    expect(useGame.getState().orders[0]).toEqual([]);
  });

  it('can be cancelled on the card, or given to another city, where the refused one says why', () => {
    const [f, m] = plain(), v = stand(f, m, 'available'), orders = beginIn([], v, m, home), errors = [{ index: 0, message: WHY }];
    show(v, m, orders, errors);
    expect(said('mission-choose')).toBe('Choose another city');
    fireEvent.click(at('mission-cancel'));
    expect(useGame.getState().orders[0]).toEqual([]);
    cleanup();
    useGame.setState({ orders: [orders], errors: [errors] });
    pickCity({ chapter: m.chapter, route: m.route });
    render(<MissionPicker view={v} />);
    expect(said(`mission-city-${home}`)).toContain(WHY);
    expect(said(`mission-city-${home}`)).not.toContain('Working on it now');
    fireEvent.click(at(`mission-city-${OTHER}`));
    expect(useGame.getState().orders[0]!.filter((o) => o.type === 'PursueMission')).toMatchObject([{ type: 'PursueMission', chapter: m.chapter, route: m.route, city: OTHER }]);
  });

  it('leaves Cancel as the only step when no other city can take it', () => {
    const [f, m] = plain(), v = stand(f, m, 'available', { cities: [{ city: home, deeds: m.deeds.map(() => ({ have: 0, need: 4, done: false })) }] });
    show(v, m, beginIn([], v, m, home), [{ index: 0, message: WHY }]);
    expect(at('mission-cancel').classList.contains('primary')).toBe(true);
    expect(screen.queryByTestId('mission-choose')).toBeNull();
  });

  it('asks for no wonder', () => {
    const [f, m] = find((x) => x.wonder !== undefined);
    const option = { item: { kind: 'Wonder', building: 'GreatLibrary', tile: { q: 0, r: 0 } }, cost: 100, turns: 9 } as never;
    const v = stand(f, m, 'available', { cities: [home, OTHER].map((id) => ({ city: id, deeds: m.deeds.map(() => ({ have: 0, need: 1, done: false })), wonders: [{ option, other_sites: [] }] })) });
    const orders: Order[] = [{ type: 'PursueMission', chapter: m.chapter, route: m.route, city: home }], errors = [{ index: 0, message: WHY }];
    show(v, m, orders, []);
    const everywhere = () => ['sidebar-missions', 'mission-card', 'mission-tree', 'mission-todo'].map(said).join(' ');
    expect(everywhere()).toContain('Start the wonder');
    expect(pendingDecisions(v, orders).some((d) => 'label' in d && d.label?.includes(WONDER_CHOICE))).toBe(true);
    act(() => useGame.setState({ errors: [errors] }));
    expect(everywhere()).not.toMatch(/Start the wonder/i);
    expect(said(`side-mission-refused-${m.chapter}-${m.route}`)).toContain(WHY);
    expect(pendingDecisions(v, orders, errors).some((d) => 'label' in d && d.label?.includes(WONDER_CHOICE))).toBe(false);
  });

  it('asks for no great deed', () => {
    const m = missionTrees()!.get('Celts')!.missions.find((x) => x.great_deed !== undefined)!, base = stand('Celts', m, 'available');
    const wild = { with_camp: 0, cities: 1, blocker: null } as never;
    const v = { ...base, deed_preview: { chapter: m.chapter, route: m.route, actions: { wild } } } as unknown as PlayerView;
    const orders: Order[] = [{ type: 'PursueMission', chapter: m.chapter, route: m.route, city: home }];
    useGame.setState({ client, views: [v], humans: [0], seat: 0, orders: [orders], errors: [[]] });
    render(<><SidebarMissions view={v} /><div data-testid="deed"><GoalActionRow /></div></>);
    expect(said('deed')).not.toBe('');
    act(() => useGame.setState({ errors: [[{ index: 0, message: WHY }]] }));
    expect(said('deed')).toBe('');
    expect(at('sidebar-missions').querySelector('[data-goal-action]')).toBeNull();
  });
});

it('a refused move leaves the mission under way where it was, and says so', () => {
  const [f, m] = plain(), deeds = m.deeds.map(() => ({ have: 1, need: 4, done: false })), v = stand(f, m, 'active', { city: home, deeds }), slot = `${m.chapter}-${m.route}`;
  show(v, m, beginIn([], v, m, OTHER), [{ index: 0, message: WHY }]);
  expect(said(`side-mission-${slot}`)).toContain(nameOf(v, home));
  expect(said(`side-mission-refused-${slot}`)).toContain(`Can’t move it to Second. ${WHY}.`);
  expect(said('mission-refused')).toBe(`Can’t move it to Second. ${WHY}.`);
  expect(said('mission-cancel')).toBe('Cancel move');
  fireEvent.click(at('mission-cancel'));
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(said('mission-stop')).toBe('Stop mission');
});

it('a refused stop says so, and its Cancel takes back the stop', () => {
  const [f, m] = plain(), deeds = m.deeds.map(() => ({ have: 1, need: 4, done: false })), v = stand(f, m, 'active', { city: home, deeds });
  show(v, m, [{ type: 'PursueMission', chapter: m.chapter, route: m.route, city: null }], [{ index: 0, message: WHY }]);
  expect(said('mission-refused')).toBe(`Can’t stop it. ${WHY}.`);
  expect(said('mission-cancel')).toBe('Cancel order');
  fireEvent.click(at('mission-cancel'));
  expect(useGame.getState().orders[0]).toEqual([]);
});

// The engine's answer can come with the click, or online a moment later.
describe.each(['at once', 'later'])('the notice of an order refused %s', (when) => {
  it.each(['begin', 'stop'])('says that it can’t %s, and Undo takes the order back', (what) => {
    const [f, m] = plain(), deeds = m.deeds.map(() => ({ have: 1, need: 4, done: false })), v = what === 'stop' ? stand(f, m, 'active', { city: home, deeds }) : stand(f, m, 'available');
    const refuse = [{ index: 0, message: WHY }], answers = Object.assign(Object.create(client), { validate: () => (when === 'at once' ? refuse : []) }) as FixtureClient;
    useGame.setState({ client: answers, views: [v], humans: [0], seat: 0, orders: [[]], errors: [[]] });
    render(<DecisionNotice />);
    const node = missionNode(v, 0, m, []), notice = () => screen.getByRole('status');
    act(() => { if (what === 'stop') stopMission(node); else beginMission(node, cityChoices(v, node).find((c) => c.city === home)!, f); });
    if (when === 'later') {
      expect(notice().textContent).toContain(what === 'stop' ? `“${m.name}” stopped.` : `${nameOf(v, home)} works on “${m.name}”`);
      expect(notice().classList.contains('bad')).toBe(false);
      act(() => useGame.setState({ errors: [refuse] }));
    }
    expect(notice().querySelector('span')!.textContent!.trim()).toBe(`${what === 'stop' ? `Can’t stop “${m.name}”` : `Can’t begin “${m.name}” in ${nameOf(v, home)}`}. ${WHY}.`);
    expect(notice().classList.contains('bad')).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(screen.queryByRole('status')).toBeNull();
  });
});

it('the store marks a refused mission order, and clears the mark with the refusal', () => {
  const [f, m] = plain(), v = stand(f, m, 'available');
  const begin: Order = { type: 'PursueMission', chapter: m.chapter, route: m.route, city: home }, buy: Order = { type: 'BuyItem', city: home, item: { kind: 'Building', building: 'Granary' } };
  const orders = [begin, buy], now = () => useGame.getState().orders[0]!;
  useGame.setState({ views: [v], humans: [0], seat: 0, orders: [orders], errors: [[{ index: 1, message: WHY }]] });
  expect(now()).toBe(orders);
  useGame.setState({ errors: [[{ index: 0, message: WHY }]] });
  // A new list, so that whatever was worked out from the old one is worked out again. Nothing is sent or saved with the mark.
  expect(now()).not.toBe(orders);
  expect(now().map(missionRefusal)).toEqual([WHY, undefined]);
  expect(JSON.stringify(now())).toBe(JSON.stringify(orders));
  expect(missionsLaid(v, now())).toBe(v);
  expect(missionsLaid(v, orders)).not.toBe(v);
  const marked = now();
  useGame.setState({ errors: [[{ index: 0, message: WHY }]] });
  expect(now()).toBe(marked);
  useGame.setState({ errors: [[]] });
  expect(now()).toEqual(orders);
});

it('the engine’s own refusal reaches the list, and the turn report never says the mission began', () => {
  const m = missionTrees()!.get('Russia')!.missions[0]!, orders: Order[] = [{ type: 'PursueMission', chapter: m.chapter, route: m.route, city: home }];
  const errors = client.validate(0, orders);
  expect(errors).toHaveLength(1);
  show({ ...early, world_age: 2 }, m, orders, errors);
  expect(said(`side-mission-refused-${m.chapter}-${m.route}`)).toContain(errors[0]!.message);
  const before = client.view(0), result = client.endTurn({ 0: orders }), after = client.view(0);
  const lines = formatEvents(result.events, contextFromViews(before, after)).map((l) => l.text);
  expect(lines.join('\n')).not.toContain('began a mission');
});
