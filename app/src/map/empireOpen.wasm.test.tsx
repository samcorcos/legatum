// @vitest-environment happy-dom
// Every way from the rest of the game into Trade and Diplomacy, while the Empire view is locked, open and watched (#4798).
// It goes to the side panel only when that is on the screen and the view is open in this game. Otherwise the old window opens, as without the view.
import { readdirSync, readFileSync } from 'node:fs';
import { act, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AlarmScreen } from '../celebrate/AlarmScreen';
import { MeetingTakeover } from '../celebrate/MeetingTakeover';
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
import { showEmpire, showGood, showTrade } from './empireOpen';
import { useEmpirePanel, type SectionName } from './empirePanelShown';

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

interface Way { from: string; section: SectionName; go(): void; /** Nobody who only watches is shown it. */ player?: true; /** The panel doesn’t have it. */ closeMap?: true }
/** `file`: where it is. One that is missing here fails the last test. */
const WAYS: Record<string, Way[]> = {
  'openPayment.ts': [{ from: 'a payment that came short', section: 'Diplomacy', go: () => act(() => openShortPayment({ team: 1, paying: false, good: 'Gold' } as never)) }],
  'undelivered.ts': [{ from: 'goods that don’t arrive', section: 'Diplomacy', go: () => act(() => openTrade(1)) }],
  'ui/SupplyChips.tsx': [{ from: 'a material in the top bar', section: 'Trade', player: true, go: () => {
    show(<SupplyChips view={view()} />);
    act(() => { [...host.querySelectorAll<HTMLElement>('.tip-trigger, button')].find((x) => /Iron/.test(x.getAttribute('aria-label') ?? x.textContent!))!.click(); });
    act(() => { document.querySelector<HTMLElement>('[data-testid="stockpile-buy-Iron"]')!.click(); });
  } }],
  'ui/ask/questions.ts': [{ from: 'an answer about War', section: 'Diplomacy', go: () => act(() => QUESTIONS.find((q) => q.id === 'war')!.answer({ view: view(), orders: [], errors: [], state: state() } as never).show!.go(state())) }],
  'ui/commandDestinations.ts': [
    { from: 'the command bar, Diplomacy', section: 'Diplomacy', go: command('Diplomacy') },
    { from: 'the command bar, Quick deals', section: 'Diplomacy', go: command('Quick deals') },
    ...['Buy resources', 'Sell resources', 'World market'].map((label) => ({ from: `the command bar, ${label}`, section: 'Trade' as const, go: command(label) })),
  ],
  'ui/TurnReport.tsx': [
    { from: 'an offer in the turn report', section: 'Diplomacy', go: () => { line({ openInboxTeam: 1 }); show(<TurnReport />); press('Open Diplomacy'); } },
    { from: 'a shortage in the turn report', section: 'Trade', go: () => { line({ findResource: 'Oil' }); show(<TurnReport />); press('Find Oil'); } },
  ],
  'ui/VpTrack.tsx': [
    { from: 'a rival in the Victory race', section: 'Diplomacy', player: true, go: () => { race(); act(() => [...host.querySelectorAll<HTMLElement>(useEmpirePanel.getState().shown ? '.lr-medallion' : '.rv-row')].find((b) => /Rome/.test(b.getAttribute('aria-label') ?? b.textContent!))!.click()); } },
    { from: 'the Victory race’s link', section: 'Diplomacy', player: true, closeMap: true, go: () => { race(); press(/^Diplomacy/); } },
  ],
  'ui/ForeignCityActions.tsx': [{ from: 'a rival’s city', section: 'Diplomacy', player: true, go: () => { show(<ForeignCityActions city={view().cities.find((c) => c.owner === 1)!} view={view()} />); press(/^Diplomacy with/); } }],
  'celebrate/MeetingTakeover.tsx': [{ from: 'an empire you meet', section: 'Diplomacy', player: true, go: () => {
    show(<MeetingTakeover dismiss={() => {}} moment={{ id: 'm', tier: 2, meeting: { team: 1, members: [{ id: 1, faction: 'Rome' }], where: null } } as never} />);
    press(/Diplomacy/);
  } }],
  'celebrate/AlarmScreen.tsx': [{ from: 'a War declared on you', section: 'Diplomacy', player: true, go: () => {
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

/** A game in this Age, with the panel on the screen or not, for a player or someone who only watches. */
function game(world_age: number, shown: boolean, observer?: 'god' | number) {
  const client = new FixtureClient();
  client.load(coreFixture(marketState()));
  const first = useGame.getInitialState();
  useGame.setState({ ...first, client, views: [{ ...client.view(0), world_age }], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0,
    ...(observer === undefined ? {} : { observer: { ...first.observer, active: true, perspective: observer as never } }) });
  useEmpirePanel.setState({ shown, section: 'Overview' });
}
const where = () => ({ section: useEmpirePanel.getState().section, window: state().diplomacyOpen });

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); document.body.innerHTML = ''; useEmpirePanel.setState({ shown: false, section: 'Overview' }); vi.unstubAllGlobals(); });

describe('before the view opens', () => {
  it.each(ALL)('%s opens the window', (_, way) => {
    game(EMPIRE_AGE - 1, false);
    way.go();
    expect(where()).toEqual({ section: 'Overview', window: true });
  });
  // The map puts the panel away a moment after the game has gone back.
  it.each(IN_PANEL)('%s opens the window in a game just gone back to an earlier Age', (_, way) => {
    game(EMPIRE_AGE - 1, true);
    way.go();
    expect(where()).toEqual({ section: 'Overview', window: true });
  });
});
describe('once it is open', () => {
  it.each(IN_PANEL)('%s opens its section while the panel is on the screen', (_, way) => {
    game(EMPIRE_AGE, true);
    way.go();
    expect(where()).toEqual({ section: way.section, window: false });
  });
  it.each(ALL)('%s opens the window on the close map, and never takes the player away from it', (_, way) => {
    game(EMPIRE_AGE, false);
    way.go();
    expect(where()).toEqual({ section: 'Overview', window: true });
  });
});
describe('for someone who only watches, in any Age', () => {
  it.each(WATCHED)('%s opens its section', (_, way) => {
    game(1, true, 0);
    way.go();
    expect(where()).toEqual({ section: way.section, window: false });
  });
  it.each(WATCHED)('%s opens the window in God view, whose panel has no such section', (_, way) => {
    game(1, true, 'god');
    way.go();
    expect(where()).toEqual({ section: 'Overview', window: true });
  });
});

it('asks the rule itself, and changes nothing while it says no', () => {
  game(EMPIRE_AGE - 1, true);
  const before = state();
  expect([showGood('Iron', 'buy'), showTrade(), showEmpire(1), showEmpire(null)]).toEqual([false, false, false, false]);
  expect(state()).toBe(before);
});
it('keeps Relations, which only the window has, in the window', () => {
  game(EMPIRE_AGE, true);
  command('Relations')();
  expect(where()).toEqual({ section: 'Overview', window: true });
});
it('covers every file that leads there', () => {
  const src = `${process.cwd()}/src/`;
  const files = (readdirSync(src, { recursive: true }) as string[]).filter((f) => /\.tsx?$/.test(f) && !/\.test\./.test(f) && /from '[./]*(map\/)?empireOpen'/.test(readFileSync(src + f, 'utf8')));
  // The two sections lead to each other from inside the panel.
  expect(files.filter((f) => !/^map\/Empire(Trade|Diplomacy)\.tsx$/.test(f)).sort()).toEqual(Object.keys(WAYS).sort());
});
