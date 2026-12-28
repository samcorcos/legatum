// @vitest-environment happy-dom
// Mission trees (#3430): the tree as data, the page, the city picker and the moments, over the real engine's view and
// catalog. No mission's name is written here: its words are the engine's and may change.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { ageCards } from '../ageCards';
import { heldMoment, momentsForTurn } from '../celebrate/moments';
import { FACTIONS, itemCardText, itemDescription, itemSummary } from '../data';
import { coloniaRingKey } from '../goalCities';
import { hallCardText } from '../ui/goalText';
import { contextFromViews, formatEvents, nearRule } from '../format';
import { unlockHover, type BuildingHover } from '../ui/unlockCardModel';
import { goalRow } from '../goalActionModel';
import { describeOrder } from '../orders';
import { pointsAvailable } from '../pointsAvailable';
import { rivalPointNotices } from '../rivalNotices';
import { useGame } from '../store';
import { unmetTeam } from '../empires';
import { FixtureClient } from '../test/fixtureEngine';
import type { DeedProgress, Event, MissionStatus, MissionView, Order, PlayerView } from '../types';
import { stepInstruction, targetElement } from '../ui/Advisor';
import { advisorSuggestion, howToWin } from '../ui/advisorModel';
import { strategyTip } from '../ui/advisorTips';
import { GuideContent } from '../ui/GuideContent';
import { FactionSheetView, MissionsSetup } from '../ui/FactionPicker';
import { CHAPTERS, missionText, missionTree, missionTrees, ROUTES } from './catalog';
import { MissionActions, MissionCardBody } from './MissionCard';
import { MissionPicker } from './MissionPicker';
import { cityChoices, forMission, goalRuleIn, goalVpIn, lostProgress, missionNode, missionRows, missionSeal, missionSummary, stateWords, treeOwners, withMission, withoutMission } from './model';
import { Deeds, MissionArt } from './parts';
import { SidebarMissions } from './SidebarMissions';
import { useMissionsUi } from './state';

const deed = (have: number, need: number): DeedProgress => ({ have, need, done: have >= need });
const text = (chapter: number, route: number) => missionText('Russia', chapter, route)!;
let view: PlayerView, fresh: PlayerView, home: number;
/** Your missions with these standings; the rest are locked. */
const stand = (states: Record<string, [MissionStatus, Partial<MissionView>?]>, base = view): PlayerView => ({ ...base,
  missions: CHAPTERS.flatMap((chapter) => ROUTES.map((route): MissionView => {
    const [status, more] = states[`${chapter}.${route}`] ?? ['locked'];
    return { player: 0, chapter, route, status, ...more };
  })) });
const open = (): Partial<MissionView> => ({ cities: [{ city: home, deeds: text(1, 1).deeds.map(() => deed(0, 4)) }] });

beforeAll(async () => {
  const client = new FixtureClient();
  const setup = await client.standardSetup('42', 'Russia', 'India', 'Ada', 'Bo');
  await client.newGame({ ...setup, rule_experiments: { missions: true } });
  fresh = client.view(0);
  const settler = fresh.units.find((u) => u.owner === 0 && u.kind === 'Settler');
  client.endTurn(settler ? { 0: [{ type: 'FoundCity', unit: settler.id }] } : {});
  view = client.view(0);
  home = view.cities.find((c) => c.owner === 0)!.id;
});

describe('the catalog', () => {
  it('has every people’s 12 missions, worth 1, 1, 2 and 3 VP by chapter, the last two held', () => {
    for (const f of FACTIONS) {
      const tree = missionTrees()!.get(f);
      expect(tree, f).toBeTruthy();
      expect(tree!.branches.map((b) => b.missions.map((m) => [m.chapter, m.vp, m.held]))).toEqual(ROUTES.map(() => [[1, 1, false], [2, 1, false], [3, 2, true], [4, 3, true]]));
      for (const m of tree!.branches.flatMap((b) => b.missions)) expect([m.name, m.history, ...m.deeds].every((s) => s.trim())).toBe(true);
    }
  });
  it('a mission without a painting shows the people’s seal, never an empty picture', () => {
    const html = renderToStaticMarkup(<MissionArt faction="Russia" text={{ ...text(1, 1), chapter: 9 }} />);
    expect(html).toContain('blank');
    expect(html).not.toContain('<img');
  });
});

describe('the model', () => {
  it('shows the whole tree from the first turn, and nothing to begin yet', () => {
    expect(missionRows(fresh, missionTrees()!.get('Russia')!, 0).flat()).toHaveLength(12);
    expect(missionSummary(fresh)).toMatchObject({ active: [], beginning: [], ready: [] });
  });
  it('an order replaces the last one for the same mission, and can be taken back', () => {
    const slot = { chapter: 1, route: 2 }, other: Order = { type: 'PursueMission', chapter: 1, route: 1, city: 3 };
    const twice = withMission(withMission([other], slot, 4), slot, null);
    expect(twice).toEqual([other, { type: 'PursueMission', chapter: 1, route: 2, city: null }]);
    expect(withoutMission(twice, slot)).toEqual([other]);
  });
  it('a city another order takes this turn is busy, so one city is never offered twice', () => {
    const v = stand({ '1.1': ['available', open()], '1.2': ['available', open()] });
    expect(missionSummary(v).ready).toHaveLength(2);
    const orders = withMission([], { chapter: 1, route: 1 }, home);
    const node = missionNode(v, 0, text(1, 2), orders);
    expect(cityChoices(v, node, orders)[0]!.blocker).toBe(`Already has a mission: ${text(1, 1).name}`);
    expect(missionSummary(v, orders)).toMatchObject({ ready: [], beginning: [{ chapter: 1, route: 1 }] });
  });
  it('says what moving or stopping loses', () => {
    const at = (deeds: DeedProgress[]) => lostProgress(missionNode(stand({ '1.1': ['active', { city: home, deeds }] }), 0, text(1, 1)));
    expect(at([deed(0, 2), deed(0, 1)])).toBeNull();
    expect(at([deed(1, 2), deed(0, 1)])).toBe('the progress on its deeds');
    // Work on a great deed is lost too; what it counts on the board is not.
    expect(at([{ ...deed(0, 1), total: { of: 'work', have: 2, need: 3 } }])).toBe('the progress on its deeds');
    expect(at([{ ...deed(0, 1), total: { of: 'goal', have: 2, need: 3 } }])).toBeNull();
    expect(at([deed(2, 2), deed(0, 1)])).toBe('the deed already done');
    expect(at([deed(2, 2), deed(1, 1)])).toBe('the 2 deeds already done');
  });
  it('a rival’s mission that is not begun says so, and only met empires’ trees open', () => {
    expect(stateWords(missionNode(view, 1, missionText('India', 1, 1)!), false)).toBe('Not begun');
    expect(treeOwners(view, () => true)).toEqual([0]);
    expect(treeOwners(view, () => false)).toHaveLength(view.players.length);
  });
  it('marks a mission’s city on the map: dashed under way, whole only where the city keeps the VP', () => {
    const seal = (chapter: number, status: MissionStatus) => missionSeal(stand({ [`${chapter}.1`]: [status, { city: home }] }), home);
    expect(seal(1, 'active')).toEqual({ of: 0, dashed: true });
    expect(seal(3, 'scored')).toEqual({ of: 0, dashed: false });
    expect(seal(1, 'scored')).toBeNull();
  });
});

describe('an empire you have not met', () => {
  const place = 'Novgorod', rival = () => view.players.find((p) => p.team !== view.team)!;
  const events = (chapter: number) => [
    { type: 'MissionBegun', player: rival().id, chapter, route: 1, city: home, name: place },
    { type: 'MissionCompleted', player: rival().id, chapter, route: 1, city: home, name: place, vp: 2 },
    { type: 'MissionCompleted', player: rival().id, chapter, route: 1, city: home, name: place, vp: 2, again: true },
    { type: 'MissionLost', player: rival().id, chapter, route: 1, name: place, vp: 2 },
    { type: 'MissionLost', player: rival().id, chapter, route: 1, name: place, vp: 0 }] as Event[];
  /** The same view with the rival's team met. */
  const met = () => ({ ...view, diplomacy: { ...view.diplomacy!, met: [rival().team] } });
  it('its report lines and notices name neither its city nor its mission, and point nowhere', () => {
    expect(unmetTeam(view, rival().team)).toBe(true);
    for (const l of formatEvents(events(3), contextFromViews(view, view))) {
      expect(l.text).not.toContain(place);
      expect(l.text).not.toContain(missionText(rival().faction, 3, 1)!.name);
      expect(l.at ?? null).toBeNull();
    }
    const notices = rivalPointNotices(events(3), view);
    expect(notices).toHaveLength(2);
    for (const n of notices) expect(n.text).toBe('It completed a mission. Take the city to end these VP.');
  });
  it('once met, a city you have not seen has no name, and the mission still has one', () => {
    const unseen = events(3).map((e) => ('name' in e ? { ...e, name: '' } : e)) as Event[];
    const title = missionText(rival().faction, 3, 1)!.name;
    const lines = formatEvents(unseen.slice(1), contextFromViews(met(), met()));
    for (const l of lines) { expect(l.text).toContain(title); expect(l.text).not.toMatch(/ in [:(]|lost (and|,)|undefined/); }
    expect(rivalPointNotices(unseen, met())[0]!.text).toBe(`Mission: ${title}. Take the city to end these VP.`);
  });
  it('once met, both name them', () => {
    const lines = formatEvents(events(1), contextFromViews(met(), met()));
    expect(lines).toHaveLength(5);
    for (const l of lines) { expect(l.text).toContain(place); expect(l.text).toContain(missionText(rival().faction, 1, 1)!.name); }
    expect(rivalPointNotices(events(1), met())[0]!.text).toContain(place);
  });
  it('it has no moment', () => {
    for (const e of events(3)) expect(momentsForTurn([e], 0, null, view)).toEqual([]);
  });
});

describe('the great deed', () => {
  it('names the mission under way that asks for it, and no other', () => {
    const all = missionTrees()!.get('India')!.branches.flatMap((b) => b.missions), asks = all.find((m) => m.great_deed !== undefined)!;
    const india = { ...stand({ [`${asks.chapter}.${asks.route}`]: ['active', { city: home }] }), players: view.players.map((p) => (p.id === 0 ? { ...p, faction: 'India' as const } : p)) };
    expect(forMission(india)).toBe(`Counts toward your mission: ${asks.name}`);
    expect(forMission(view)).toBe('Counts toward your mission');
  });
  it('is not listed at all until then, so no row says it is switched off', () => {
    const asks = missionTrees()!.get('Celts')!.branches.flatMap((b) => b.missions).find((m) => m.great_deed !== undefined)!;
    const celts = (status: MissionStatus): PlayerView => ({ ...stand({ [`${asks.chapter}.${asks.route}`]: [status, { city: home }] }),
      players: view.players.map((p) => (p.id === 0 ? { ...p, faction: 'Celts' as const } : p)),
      actions: { ...view.actions!, wild: { blocker: null, sites: [], with_camp: 0, cities: 1 } } });
    expect(goalRow(celts('available'), [])).toBeNull();
    expect(goalRow(celts('active'), [])).toMatchObject({ kind: 'CallTheWild', vp: 0 });
    for (const action of ['Swarm', 'Broadcast'] as const) expect(describeOrder({ type: 'Action', action: { action } }, view)).not.toContain('VP');
  });
});

describe('what missions replace', () => {
  it('no word about a people’s own act, building or city promises VP', () => {
    const said: string[] = [coloniaRingKey(view), hallCardText(true)];
    for (const f of FACTIONS) said.push(goalRuleIn(view, f));
    for (const building of ['ImperialDiwan', 'WallsOfConstantinople', 'YamRelayStation'] as const) {
      const item = { kind: 'Building', building } as const;
      for (const f of ['India', 'Byzantium', 'Mongols'] as const) said.push(itemSummary(item, f, false, true), itemDescription(item, f, false, true), itemCardText(item, f, false, true));
    }
    for (const p of [0, 1]) {
      const events: Event[] = [
        { type: 'SwarmUnleashed', player: p, cities: [] }, { type: 'ScorchedEarth', player: p, improvements_destroyed: 9, strategic_destroyed: 0 },
        { type: 'TombStarted', player: p, turns: 0 }, { type: 'TombPaused', player: p, turns: 3 } as Event, { type: 'SignalBroadcast', from: p, receivers: [1 - p], techs_each: 3 },
        { type: 'RoadsLaid', owner: p, city: home, at: { q: 0, r: 0 }, linked: 2 } as Event, { type: 'VeteranRetired', player: p, unit: 1, kind: 'Hoplite' as never, city: home, retired: 3, of: 3 },
        { type: 'VeteranRetired', player: p, unit: 1, kind: 'Hoplite' as never, city: home, retired: 1, of: 3 }, { type: 'WildCalled', player: p, camps: 2 },
      ];
      events.push({ type: 'SakokuClosed', player: p }, { type: 'SakokuReopened', player: p, turns: 4 });
      said.push(...formatEvents(events, contextFromViews(view, view)).flatMap((l) => [l.text, ...l.details ?? []]));
      for (const m of momentsForTurn(events, 0, view, view)) said.push(m.title, m.effect, ...m.details);
    }
    for (const action of [{ action: 'Swarm' }, { action: 'Broadcast' }, { action: 'Sakoku', close: true }, { action: 'Sakoku', close: false }, { action: 'CallTheWild' }, { action: 'Tomb', build: true }] as const) said.push(describeOrder({ type: 'Action', action }, view));
    for (const building of ['ImperialDiwan', 'WallsOfConstantinople', 'YamRelayStation', 'Agoge'] as const) {
      const unlock = { tech: 'Currency', item: { kind: 'Building', building } };
      const h = unlockHover({ kind: 'unlock', label: building, item: unlock.item, unlock } as never, 'India', true) as BuildingHover;
      expect(h.type).toBe('building');
      said.push(h.why ?? '', h.rule);
    }
    expect(nearRule('rival', true)).not.toMatch(/goal/i);
    expect(said.length).toBeGreaterThan(70);
    for (const line of said) expect(line).not.toMatch(/\bVP\b|\bpoints?\b|to score/);
  });
  it('a people’s sheet names its mission tree in place of its goal when the game being set up has missions', () => {
    const sheet = (on: boolean) => renderToStaticMarkup(<MissionsSetup.Provider value={on}><FactionSheetView faction="Russia" sheetId="s" /></MissionsSetup.Provider>);
    const title = missionTrees()!.get('Russia')!.title;
    expect(sheet(true)).toContain(title);
    expect(sheet(true)).not.toContain('fs-goal-location');
    expect(sheet(false)).not.toContain(title);
  });
  it('no Age card, no goal VP and no goal point is on offer', () => {
    expect(ageCards(view)).toEqual([]);
    expect(goalVpIn(view, 'Russia')).toBe(0);
    expect(goalVpIn({ ...view, rule_experiments: {} }, 'Russia')).toBeGreaterThan(0);
    expect(pointsAvailable(view, []).sources).toEqual([]);
  });
  it('an Age’s report line no longer speaks of its card', () => {
    const line = formatEvents([{ type: 'AgeBegan', era: 2, first: 0 } as Event], contextFromViews(view, view))[0]!;
    expect(line.text).toContain('began');
    expect(line.text).not.toMatch(/card/i);
  });
});

describe('moments', () => {
  const done = (more: object = {}): Event => ({ type: 'MissionCompleted', player: 0, chapter: 1, route: 1, city: home, name: 'Moscow', vp: 1, ...more });
  it('a mission done over in another city does not claim you held it before', () => {
    const [m] = momentsForTurn([done({ again: true })], 0, null, view);
    expect(m!.vp!.how).toBe('You scored this mission again in Moscow.');
  });
  it('a scored mission is a held takeover with its history', () => {
    const [m] = momentsForTurn([done()], 0, null, view);
    expect(heldMoment(m)).toBe(true);
    expect(m!.vp).toMatchObject({ amount: 1, name: text(1, 1).name, keep: 'Kept for good. Nobody can take it.', mission: { faction: 'Russia', text: { history: text(1, 1).history } } });
  });
  it('a lost one is a card that does not wait', () => {
    const [m] = momentsForTurn([{ type: 'MissionLost', player: 0, chapter: 3, route: 1, name: 'Moscow', vp: 2 }], 0, null, view);
    expect(heldMoment(m)).toBe(false);
    expect(m).toMatchObject({ loss: true, title: text(3, 1).name });
    expect(m!.effect).toContain('−2 VP');
  });
  it('an Age that opens a chapter shows its three missions; the others show nothing', () => {
    const began = (era: number) => momentsForTurn([{ type: 'AgeBegan', era, first: 1 } as Event], 0, null, view);
    expect(began(text(2, 1).age)[0]!.chapter!.missions.map((m) => [m.chapter, m.route])).toEqual([[2, 1], [2, 2], [2, 3]]);
    expect(began(3)).toEqual([]);
  });
  it('says which of a new chapter you can begin', () => {
    const rule = (states: Parameters<typeof stand>[0]) => momentsForTurn([{ type: 'AgeBegan', era: text(2, 1).age, first: 1 } as Event], 0, null, stand(states))[0]!.chapter!.rule;
    expect(rule({})).toBe('Finish the mission above one to open it.');
    expect(rule({ '2.1': ['available'], '2.3': ['available'] })).toBe(`You can begin ${text(2, 1).name} and ${text(2, 3).name}.`);
    expect(rule({ '2.1': ['available'], '2.2': ['available'], '2.3': ['available'] })).toMatch(/^Begin any of them/);
  });
});

describe('the advisor', () => {
  const tip = (v: PlayerView) => strategyTip({ ...v, turn: 30 }, {})?.id;
  it('offers a first mission, and is quiet once one is under way', () => {
    expect(tip(stand({ '1.1': ['available', open()] }))).toBe('tip:mission:begin');
    expect(tip(stand({ '1.1': ['active', { city: home, deeds: [deed(0, 1)] }], '1.2': ['available', open()] }))).not.toBe('tip:mission:begin');
  });
});

describe('the first lesson on winning', () => {
  it('rings the missions line on a computer, whose See all it names', () => {
    const s = howToWin(view).steps[0]!;
    expect(s.target).toEqual({ kind: 'control', name: 'missions' });
    expect(s.instruction).toContain('See all');
    document.body.innerHTML = '<section data-testid="sidebar-missions"></section>';
    expect(targetElement({ kind: 'control', name: 'missions' })?.dataset.testid).toBe('sidebar-missions');
    document.body.innerHTML = '';
  });
  it('drops the way there once the phone’s race page is open', () => {
    const s = howToWin(view, true).steps[0]!;
    expect(s.target).toEqual({ kind: 'control', name: 'race' });
    expect(s.instruction).toMatch(/^Tap the Victory race to see your missions\./);
    expect(stepInstruction(s, 'race-page')).toBe('Missions, world wonders and rival capitals score VP.');
    // The top bar's pill is still mounted under the page: the step resolves to the page, not to the pill.
    document.body.innerHTML = '<button class="m-race" data-advisor-target="race"></button><div class="m-rpage"><div class="m-seg m-vr-seg"><button data-testid="race-tab-missions"></button><button data-testid="race-tab-race"></button></div></div>';
    const el = targetElement({ kind: 'control', name: 'race' });
    expect(el?.dataset.testid).toBe('race-tab-missions');
    expect(stepInstruction(s, el)).toBe('Missions, world wonders and rival capitals score VP.');
    document.querySelector('.m-rpage')!.remove();
    expect(stepInstruction(s, targetElement({ kind: 'control', name: 'race' }))).toMatch(/^Tap the Victory race/);
    document.body.innerHTML = '';
  });
  // Which mission to begin is the player's ambition: the card offers the choice (`missionTip`), never the AI's pick.
  it('never passes on the mission the Hard plan would begin', () => {
    const v = stand({ '1.1': ['available', open()] });
    const plan: Order[] = [{ type: 'PursueMission', chapter: 1, route: 1, city: home }];
    const s = advisorSuggestion({ view: v, orders: [], selection: null, humans: 1, touch: false, plan } as Parameters<typeof advisorSuggestion>[0], ['welcome', 'report', 'howToWin'], [], {});
    expect(JSON.stringify(s ?? {})).not.toContain(text(1, 1).name);
  });
});

describe('the screens', () => {
  let root: Root, host: HTMLElement;
  const show = (node: React.ReactNode) => act(async () => root.render(node));
  const by = (id: string) => host.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`);
  const load = (v: PlayerView) => useGame.setState({ views: [v], seat: 0, orders: [[]], net: null, vpExpanded: false, selection: null });
  beforeEach(() => { (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true; host = document.body.appendChild(document.createElement('div')); root = createRoot(host); });
  afterEach(() => { act(() => root.unmount()); host.remove(); useMissionsUi.setState({ picking: null, city: null, slot: null, player: null }); });

  it('the card reads the live need, not the number in the rule', async () => {
    const v = stand({ '1.1': ['active', { city: home, deeds: text(1, 1).deeds.map(() => deed(1, 77)) }] });
    await show(<MissionCardBody view={v} node={missionNode(v, 0, text(1, 1))} faction="Russia" mine />);
    expect(host.textContent).toContain('1/77');
    expect(host.textContent).toContain(text(1, 1).history);
  });
  it('a deed that saves Gold names the total to reach once under way, and only what to save before', async () => {
    const m = missionText('Rome', 1, 1)!, i = m.deeds.findIndex((d) => d.includes('Gold'));
    expect(m.deeds[i]).toBe('Save up 150 more Gold, not counting gifts to you');
    const deeds = m.deeds.map((_, j): DeedProgress => (j === i ? { ...deed(0, 150), total: { of: 'gold', have: 160, need: 310 } } : deed(0, 1)));
    await show(<Deeds words={m.deeds} deeds={deeds} whose="your" />);
    expect(host.textContent).toContain('Have 310 Gold in your treasury');
    expect(host.textContent).toContain('150 more than when the mission began, plus any Gold given to you');
    expect(host.textContent).toContain('160/310');
    await show(<Deeds words={m.deeds} deeds={deeds} />);
    expect(host.textContent).toContain(m.deeds[i]);
    expect(host.textContent).not.toContain('310');
  });
  it('a growing city names the population to reach, and a great deed shows what it counts', async () => {
    await show(<Deeds words={['Grow the city by 3 population', 'Build the Royal Tomb']} whose="their"
      deeds={[{ ...deed(1, 3), total: { of: 'population', have: 7, need: 9 } }, { ...deed(0, 1), total: { of: 'work', have: 5, need: 20 } }]} />);
    const [grow, tomb] = [...host.querySelectorAll('li')].map((l) => l.textContent);
    expect(grow).toBe('Grow the city to 9 population3 more than when the mission began7/9');
    expect(tomb).toBe('Build the Royal Tomb5/20');
  });
  it('How to Play names no faction goal and no Age card', async () => {
    load(view);
    for (const section of ['victory', 'factions', 'combat', 'controls', 'cities'] as const) {
      await show(<GuideContent section={section} />);
      expect(host.textContent!.length, section).toBeGreaterThan(200);
      expect(host.textContent, section).not.toMatch(/faction goal|goal action|goal’s VP|whoever holds its city scores|Age cards? (?:is|are|scores?|paid)/i);
    }
  });
  it('a rival’s card never speaks to you as its owner', async () => {
    for (const [f, tree] of missionTrees()!) for (const m of tree.branches.flatMap((b) => b.missions)) {
      expect([...m.rival_site, ...m.rival_deeds].join(' '), `${f} ${m.name}`).not.toMatch(/\byou(r|rs)?\b/i);
      expect(m.rival_deeds).toHaveLength(m.deeds.length);
    }
    const far = missionTree('India')!.branches.flatMap((b) => b.missions).find((m) => m.site.some((s) => s.includes('from your capital')))!;
    await show(<MissionCardBody view={view} node={missionNode(view, 1, far)} faction="India" mine={false} />);
    expect(host.textContent).toContain('from their capital');
    expect(host.textContent!.replace(far.history, '')).not.toMatch(/\byour?\b/);
  });
  it('stopping asks first, and Keep going is the filled button', async () => {
    const v = stand({ '1.1': ['active', { city: home, deeds: [deed(2, 2), deed(0, 1)] }] });
    load(v);
    await show(<MissionActions view={v} node={missionNode(v, 0, text(1, 1))} onOpen={() => {}} />);
    await act(async () => by('mission-stop')!.click());
    expect(host.textContent).toContain('You lose the deed already done');
    expect(host.querySelector('.btn.primary')!.textContent).toBe('Keep going');
    expect(useGame.getState().orders[0]).toEqual([]);
  });
  it('choosing a city gives one order, which the sidebar then shows', async () => {
    const v = stand({ '1.1': ['available', open()] });
    load(v);
    useMissionsUi.setState({ picking: { chapter: 1, route: 1 } });
    await show(<MissionPicker view={v} />);
    await act(async () => by('mission-begin')!.click());
    const orders = useGame.getState().orders[0]!;
    expect(orders).toEqual([{ type: 'PursueMission', chapter: 1, route: 1, city: home }]);
    expect(describeOrder(orders[0]!, v)).toContain(`begin the mission ${text(1, 1).name}`);
    expect(useMissionsUi.getState().picking).toBeNull();
    await show(<SidebarMissions view={v} />);
    expect(by('side-mission-1-1')!.textContent).toContain('Beginning in');
    expect(by('mission-ready')).toBeNull();
  });
  it('a city that cannot host it gives its reason and cannot be chosen', async () => {
    const v = stand({ '1.1': ['available', { cities: [{ city: home, blocker: 'Not on the coast' }] }] });
    load(v);
    useMissionsUi.setState({ picking: { chapter: 1, route: 1 } });
    await show(<MissionPicker view={v} />);
    expect(host.textContent).toContain('Not on the coast');
    expect(by('mission-begin')!.disabled).toBe(true);
  });
});
