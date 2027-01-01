// @vitest-environment happy-dom
// Every way from the rest of the game into Trade and Diplomacy (#4798, #5068): in the Empire view, and beside the 2D map or the close 3D map.
// The old window opens only in God view, whose panel has no such section, and in a page without the Empire view.
import { readdirSync, readFileSync } from 'node:fs';
import { act, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AlarmScreen } from '../celebrate/AlarmScreen';
import { MeetingTakeover } from '../celebrate/MeetingTakeover';
import { empireTitle } from '../empires';
import { EMPIRE_AGE } from '../empireUnlock';
import { openShortPayment } from '../openPayment';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient } from '../test/fixtureEngine';
import { marketState } from '../test/marketState';
import type { PlayerView } from '../types';
import { ForeignCityActions } from '../ui/ForeignCityActions';
import { QUESTIONS } from '../ui/ask/questions';
import { destinations } from '../ui/commandDestinations';
import { SupplyChips } from '../ui/SupplyChips';
import { TurnReport } from '../ui/TurnReport';
import { VpTrack } from '../ui/VpTrack';
import { openTrade } from '../undelivered';
import { onGo, useEmpire } from './empire';
import { showEmpire, showGood, showRelations, showTrade } from './empireOpen';
import { resetPanel, useEmpirePanel, type SectionName } from './empirePanelShown';

/** Whether the page has the Empire view. The real switch is read once for each page. */
const page = vi.hoisted(() => ({ on: true }));
vi.mock('../empireUnlock', async (original) => {
  const real = await original<typeof import('../empireUnlock')>();
  return { ...real, empireSwitchOn: () => page.on, empireOpen: () => page.on && real.empireOpenIn(useGame.getState()), useEmpireOpen: () => useGame(real.empireOpenIn) && page.on };
});
const went = vi.fn();

let host: HTMLDivElement, root: Root;
const state = () => useGame.getState(), view = (): PlayerView => state().views![0]!;
const show = (node: ReactNode) => act(() => root.render(node));
const press = (name: string | RegExp) => {
  const b = [...document.body.querySelectorAll('button')].find((x) => { const t = (x.getAttribute('aria-label') ?? x.textContent!).replace(/\u00a0/g, ' '); return typeof name === 'string' ? t === name : name.test(t); });
  if (!b) throw new Error(`no button ${name}: ${[...document.body.querySelectorAll('button')].map((x) => x.textContent).join(' | ')}`);
  act(() => b.click());
};
const command = (label: string) => () => act(() => { destinations(state(), () => {}, () => {}).find((d) => d.label === label)!.go(); });
const line = (more: object) => act(() => useGame.setState({ reportOpen: true, report: { turn: 119, hash: '1', events: [[]], lines: [[{ icon: 'city', tone: 'neutral', text: 'News', details: [], players: [0, 1], weight: 9, category: 'diplomacy', ...more }]] } as never }));

interface Way { from: string; section: SectionName; go(): void; /** The empire it opens. */ team?: number; /** Nobody who only watches is shown it. */ player?: true; /** The panel doesn’t have it. */ closeMap?: true }
/** `file`: where it is. One that is missing here fails the last test. */
const WAYS: Record<string, Way[]> = {
  'openPayment.ts': [{ from: 'a payment that came short', section: 'Diplomacy', team: 1, go: () => act(() => openShortPayment({ team: 1, paying: false, good: 'Gold' } as never)) }],
  'undelivered.ts': [{ from: 'goods that don’t arrive', section: 'Diplomacy', team: 1, go: () => act(() => openTrade(1)) }],
  'ui/SupplyChips.tsx': [{ from: 'a material in the top bar', section: 'Trade', player: true, go: () => {
    show(<SupplyChips view={view()} />);
    act(() => { [...host.querySelectorAll<HTMLElement>('.tip-trigger, button')].find((x) => /Iron/.test(x.getAttribute('aria-label') ?? x.textContent!))!.click(); });
    act(() => { document.querySelector<HTMLElement>('[data-testid="stockpile-buy-Iron"]')!.click(); });
  } }],
  'ui/ask/questions.ts': [{ from: 'an answer about War', section: 'Diplomacy', go: () => act(() => QUESTIONS.find((q) => q.id === 'war')!.answer({ view: view(), orders: [], errors: [], state: state() } as never).show!.go(state())) }],
  'ui/commandDestinations.ts': [
    { from: 'the command bar, Diplomacy', section: 'Diplomacy', go: command('Diplomacy') },
    { from: 'the command bar, an empire chosen by name', section: 'Diplomacy', team: 1, go: () => command(empireTitle(view(), 1))() },
    { from: 'the command bar, Quick deals', section: 'Diplomacy', go: command('Quick deals') },
    { from: 'the command bar, World market', section: 'Trade', go: command('World market') },
    // The section says materials, and the old window says resources.
    ...['Buy', 'Sell'].map((side) => ({ from: `the command bar, ${side}`, section: 'Trade' as const, go: () => command(`${side} ${page.on ? 'materials' : 'resources'}`)() })),
  ],
  'ui/TurnReport.tsx': [
    { from: 'an offer in the turn report', section: 'Diplomacy', team: 1, go: () => { line({ openInboxTeam: 1 }); show(<TurnReport />); press('Open Diplomacy'); } },
    { from: 'a shortage in the turn report', section: 'Trade', go: () => { line({ findResource: 'Oil' }); show(<TurnReport />); press('Find Oil'); } },
  ],
  'ui/VpTrack.tsx': [
    { from: 'a rival in the Victory race', section: 'Diplomacy', team: 1, player: true, go: () => { race(); act(() => [...host.querySelectorAll<HTMLElement>(useEmpirePanel.getState().shown ? '.lr-medallion' : '.rv-row')].find((b) => /Rome/.test(b.getAttribute('aria-label') ?? b.textContent!))!.click()); } },
    { from: 'the Victory race’s link', section: 'Diplomacy', player: true, closeMap: true, go: () => { race(); press(/^Diplomacy/); } },
  ],
  'ui/ForeignCityActions.tsx': [{ from: 'a rival’s city', section: 'Diplomacy', team: 1, player: true, go: () => { show(<ForeignCityActions city={view().cities.find((c) => c.owner === 1)!} view={view()} />); press(/^Diplomacy with/); } }],
  'celebrate/MeetingTakeover.tsx': [{ from: 'an empire you meet', section: 'Diplomacy', team: 1, player: true, go: () => {
    show(<MeetingTakeover dismiss={() => {}} moment={{ id: 'm', tier: 2, meeting: { team: 1, members: [{ id: 1, faction: 'Rome' }], where: null } } as never} />);
    press(/Diplomacy/);
  } }],
  'celebrate/AlarmScreen.tsx': [{ from: 'a War declared on you', section: 'Diplomacy', team: 1, player: true, go: () => {
    act(() => useGame.setState({ report: { turn: 119, hash: '', lines: [[]], events: [[]], moments: [[]], alarms: [[{ kind: 'war', team: 1, events: [], line: { icon: 'war', tone: 'bad', text: 'Rome declared War', details: [], players: [1], weight: 9, category: 'diplomacy' } }]] } as never }));
    show(<AlarmScreen />);
    press('Open diplomacy');
  } }],
};
function race() {
  show(<div className="game"><div className="seatbar" /><VpTrack inPanel={useEmpirePanel.getState().shown} /></div>);
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')?.click());
}
const ALL = Object.values(WAYS).flat().map((w) => [w.from, w] as const), IN_PANEL = ALL.filter(([, w]) => !w.closeMap), WATCHED = ALL.filter(([, w]) => !w.player);

/** What is on the screen: the 2D map, the close 3D map, or the Empire view with its panel. */
type Map = '2D' | '3D' | 'Empire view';
/** A game in this Age on that map, for a player or someone who only watches. */
function game(world_age: number, map: Map, observer?: 'god' | number) {
  const client = new FixtureClient();
  client.load(coreFixture(marketState()));
  const first = useGame.getInitialState();
  useGame.setState({ ...first, client, views: [{ ...client.view(0), world_age }], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0,
    ...(observer === undefined ? {} : { observer: { ...first.observer, active: true, perspective: observer as never } }) });
  useEmpire.setState({ ready: map !== '2D', empire: map === 'Empire view' });
  useEmpirePanel.setState({ shown: map === 'Empire view' });
}
/** The section that is open, whether it stands beside the map, whether the map was asked to zoom out, and whether the old window is open. */
const where = () => ({ section: useEmpirePanel.getState().section, beside: useEmpirePanel.getState().beside, zoomed: went.mock.calls.length, window: state().diplomacyOpen });
const OLD_WINDOW = { section: 'Overview', beside: false, zoomed: 0, window: true };

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  page.on = true;
  resetPanel();
  went.mockClear(); onGo(went);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); document.body.innerHTML = ''; onGo(null); resetPanel(); useEmpire.setState({ ready: false, empire: false }); vi.unstubAllGlobals(); });

describe('before the view opens', () => {
  it.each(ALL)('%s opens its section beside the 2D map', (_, way) => {
    game(EMPIRE_AGE - 1, '2D');
    way.go();
    if (way.team !== undefined) expect(state().diplomacyTeam).toBe(way.team);
    expect(where()).toEqual({ section: way.section, beside: true, zoomed: 0, window: false });
  });
  it.each(ALL)('%s opens its section beside the 3D map, and doesn’t zoom out', (_, way) => {
    game(EMPIRE_AGE - 1, '3D');
    way.go();
    if (way.team !== undefined) expect(state().diplomacyTeam).toBe(way.team);
    expect(where()).toEqual({ section: way.section, beside: true, zoomed: 0, window: false });
  });
  // The map leaves the Empire view a moment after the game has gone back.
  it.each(IN_PANEL)('%s opens its section beside the map in a game just gone back to an earlier Age', (_, way) => {
    game(EMPIRE_AGE - 1, 'Empire view');
    way.go();
    if (way.team !== undefined) expect(state().diplomacyTeam).toBe(way.team);
    expect(where()).toEqual({ section: way.section, beside: true, zoomed: 0, window: false });
  });
});
describe('once it is open', () => {
  it.each(IN_PANEL)('%s opens its section in the Empire view', (_, way) => {
    game(EMPIRE_AGE, 'Empire view');
    way.go();
    if (way.team !== undefined) expect(state().diplomacyTeam).toBe(way.team);
    expect(where()).toEqual({ section: way.section, beside: false, zoomed: 0, window: false });
  });
  it.each(ALL)('%s zooms out from the close 3D map to its section', (_, way) => {
    game(EMPIRE_AGE, '3D');
    way.go();
    expect(went).toHaveBeenCalledWith(true);
    expect(where()).toEqual({ section: way.section, beside: false, zoomed: 1, window: false });
  });
  it.each(ALL)('%s opens its section beside the 2D map', (_, way) => {
    game(EMPIRE_AGE, '2D');
    way.go();
    if (way.team !== undefined) expect(state().diplomacyTeam).toBe(way.team);
    expect(where()).toEqual({ section: way.section, beside: true, zoomed: 0, window: false });
  });
});
describe('for someone who only watches, in any Age', () => {
  it.each(WATCHED)('%s opens its section', (_, way) => {
    game(1, 'Empire view', 0);
    way.go();
    if (way.team !== undefined) expect(state().diplomacyTeam).toBe(way.team);
    expect(where()).toEqual({ section: way.section, beside: false, zoomed: 0, window: false });
  });
  it.each(WATCHED)('%s opens the window in God view', (_, way) => {
    game(1, 'Empire view', 'god');
    way.go();
    if (way.team !== undefined) expect(state().diplomacyTeam).toBe(way.team);
    expect(where()).toEqual(OLD_WINDOW);
  });
});
describe('in a page without the Empire view', () => {
  it.each(ALL)('%s opens the window', (_, way) => {
    page.on = false;
    game(EMPIRE_AGE, '3D');
    way.go();
    if (way.team !== undefined) expect(state().diplomacyTeam).toBe(way.team);
    expect(where()).toEqual(OLD_WINDOW);
  });
});

it.each([['in God view', true, 'god'], ['in a page without the Empire view', false, undefined]] as const)('changes nothing while it says no, %s', (_, on, observer) => {
  page.on = on;
  game(EMPIRE_AGE, '3D', observer);
  const before = state(), panel = useEmpirePanel.getState();
  expect([showGood('Iron', 'buy'), showTrade(), showEmpire(1), showEmpire(null), showRelations()]).toEqual([false, false, false, false, false]);
  expect(state()).toBe(before);
  expect(useEmpirePanel.getState()).toBe(panel);
  expect(went).not.toHaveBeenCalled();
});
it('opens Relations at the foot of the list of empires', () => {
  game(EMPIRE_AGE, 'Empire view');
  command('Relations')();
  expect(where()).toEqual({ section: 'Diplomacy', beside: false, zoomed: 0, window: false });
  expect([state().diplomacyTeam, useEmpirePanel.getState().relations]).toEqual([null, true]);
});
it('covers every file that leads there', () => {
  const src = `${process.cwd()}/src/`;
  const files = (readdirSync(src, { recursive: true }) as string[]).filter((f) => /\.tsx?$/.test(f) && !/\.test\./.test(f) && /from '[./]*(map\/)?empireOpen'/.test(readFileSync(src + f, 'utf8')));
  // The two sections lead to each other from inside the panel.
  expect(files.filter((f) => !/^map\/Empire(Trade|Diplomacy)\.tsx$/.test(f)).sort()).toEqual(Object.keys(WAYS).sort());
});
