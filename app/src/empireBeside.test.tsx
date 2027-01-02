// @vitest-environment happy-dom
// The one panel of sections (#5068): where a button, a key or a rival opens it, and how it closes beside a map.
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import DeskShell from './desktop/DeskShell';
import { sleepSelected } from './commands';
import { EMPIRE_AGE } from './empireUnlock';
import { handleOverlayKey, notePointerDown, returnFocusAfterPointer } from './gameplayKeys';
import { onGo, shareShown, useEmpire } from './map/empire';
import { showEmpire, showGood, showTrade } from './map/empireOpen';
import { closePanel, keepPanel, openPanel, quietly, resetPanel, slide, toggleCities, useEmpirePanel } from './map/empirePanelShown';
import { EmpireView } from './map/EmpireView';
import EmpireTrade from './map/EmpireTrade';
import { useMissionsUi } from './missions/state';
import { handleGameKey } from './screens/gameKeyHandler';
import { useGame } from './store';
import { citiesFixture } from './test/citiesFixture';
import { viewFromFixture } from './test/fixtureEngine';
import { pendingDecisions } from './turnFlow';
import type { PlayerView } from './types';
import { stepInstruction, targetElement } from './ui/Advisor';
import { QUESTIONS } from './ui/ask/questions';
import { CitiesButton } from './ui/CitiesButton';
import { destinations } from './ui/commandDestinations';
import { SeatBar } from './ui/SeatBar';
import { VpTrack } from './ui/VpTrack';

// The panel has come in, or gone, at once, except where a test is about the time it takes.
let still = true;
vi.stubGlobal('matchMedia', (query: string) => ({ matches: still && query.includes('reduce'), addEventListener() {}, removeEventListener() {} }));
let view: PlayerView;
const went = vi.fn(), state = () => useGame.getState(), panel = () => useEmpirePanel.getState();
const tabs = () => [...document.querySelectorAll<HTMLElement>('.ep-nav > [data-section]')].map((b) => b.dataset.section);
const start = (age: number, ready: boolean, race = false) => {
  view = { ...view, world_age: age };
  useGame.setState({ views: [view] });
  useEmpire.setState({ ready, empire: false, under: false });
  render(<div className="game"><canvas data-game-map tabIndex={0} /><EmpireView /><CitiesButton /><SeatBar />{race && <VpTrack />}</div>);
};
const key = (name: string, at: Element = document.activeElement ?? document.body) => act(() => { fireEvent.keyDown(at, { key: name }); });
const go = (label: string) => act(() => { destinations(state(), () => {}, () => {}).find((d) => d.label === label)!.go(); });
const unit = () => view.units.find((u) => u.owner === view.me)!;

beforeEach(() => {
  view = viewFromFixture(citiesFixture(), 0);
  useGame.setState({ ...useGame.getInitialState(), screen: 'game', seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false], siegeSeen: {} });
  still = true;
  resetPanel();
  shareShown(0);
  went.mockClear(); onGo(went); notePointerDown();
  window.addEventListener('keydown', handleOverlayKey, true);
  window.addEventListener('keydown', handleGameKey);
  window.addEventListener('click', returnFocusAfterPointer, true);
});
afterEach(() => {
  cleanup(); onGo(null);
  window.removeEventListener('keydown', handleOverlayKey, true);
  window.removeEventListener('keydown', handleGameKey);
  window.removeEventListener('click', returnFocusAfterPointer, true);
});

describe('where it opens', () => {
  it.each([['3D', true], ['2D', false]])('before the Industrial Age, all five sections open in the workspace on the %s map without moving the camera', (_, ready) => {
    start(EMPIRE_AGE - 1, ready);
    expect(screen.getByTestId('cities-button').title).toBe('Your cities and army (C)');
    key('c');
    expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
    act(() => { showGood('Iron', 'sell'); });
    expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
    expect([panel().section, state().marketDraft]).toEqual(['Trade', { kind: 'Iron', side: 'sell' }]);
    expect(went).not.toHaveBeenCalled();
  });
  it('from the Industrial Age opening any section on the 3D map opens the workspace without zooming out', () => {
    start(EMPIRE_AGE, true);
    act(() => { showGood('Iron', 'sell'); });
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside, state().marketDraft]).toEqual(['Trade', true, { kind: 'Iron', side: 'sell' }]);
    expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
    fireEvent.click(document.querySelector<HTMLElement>('.ep-nav [data-section="Diplomacy"]')!);
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside]).toEqual(['Diplomacy', true]);
    act(() => { showGood('Iron', 'sell'); });
    act(toggleCities);
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside]).toEqual(['Cities', true]);
    act(() => { showEmpire(1); });
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside, state().diplomacyTeam]).toEqual(['Diplomacy', true, 1]);
    act(closePanel);
    act(() => { showEmpire(1); });
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside, state().diplomacyTeam]).toEqual(['Diplomacy', true, 1]);
  });
  it('in-panel links (running deals and Overview portraits) open the workspace without zooming out', () => {
    const rival = view.players.find((p) => p.team !== view.team)!.team;
    view = {
      ...view,
      world_age: EMPIRE_AGE,
      diplomacy: {
        ...view.diplomacy,
        met: [...new Set([...(view.diplomacy.met ?? []), rival])],
        gpt_deals: [{ from: rival, to: view.team, gold_per_turn: 5, turns_left: 12 }],
      },
    };
    useGame.setState({ views: [view] });
    useEmpire.setState({ ready: true, empire: false, under: false });
    render(<div className="game"><EmpireTrade view={view} /><VpTrack inPanel /></div>);
    act(() => { showTrade(); useEmpirePanel.setState({ shown: true }); });
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside]).toEqual(['Trade', true]);
    const dealRow = document.querySelector<HTMLElement>('[data-testid="running-deals"] button')!;
    expect(dealRow).not.toBeNull();
    fireEvent.click(dealRow);
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside, state().diplomacyTeam]).toEqual(['Diplomacy', true, rival]);
    // Clicking a rival portrait in Overview's in-panel race stays without zooming out too.
    act(() => { showTrade(); });
    const rivalPortrait = screen.getByTestId(`leader-ribbon-team-${rival}`);
    fireEvent.click(rivalPortrait);
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside, state().diplomacyTeam]).toEqual(['Diplomacy', true, rival]);
  });
  it('on the Empire zoom map, Overview shows clear section buttons (no tabs) and opening any section opens the workspace without moving the camera', () => {
    start(EMPIRE_AGE, true);
    act(() => { useEmpire.setState({ empire: true }); shareShown(1); });
    expect(tabs()).toEqual(['Cities', 'Army', 'Trade', 'Diplomacy']);
    expect(document.querySelector('.ep-nav [aria-current]')).toBeNull();
    act(() => { showGood('Steel', 'buy'); });
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside, state().marketDraft]).toEqual(['Trade', true, { kind: 'Steel', side: 'buy' }]);
    expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
    act(closePanel);
    expect([panel().beside, panel().shown]).toEqual([false, true]);
    expect(tabs()).toEqual(['Cities', 'Army', 'Trade', 'Diplomacy']);
  });
  it('on the 2D map it has all five then', () => {
    start(EMPIRE_AGE, false);
    key('c');
    expect(went).not.toHaveBeenCalled();
    expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
  });
  it('for someone who watches one empire it is the same, and in God view the cities give way to the Overview', () => {
    start(1, false);
    act(() => useGame.setState({ observer: { ...state().observer, active: true, perspective: 0 } }));
    expect(screen.getByTestId('cities-button').title).toBe('This empire’s cities and army (C)');
    key('c');
    expect(tabs()).toHaveLength(5);
    act(() => useGame.setState({ observer: { ...state().observer, perspective: 'god' } }));
    expect([panel().beside, panel().section, tabs()]).toEqual([true, 'Overview', ['Overview', 'Trade', 'Diplomacy']]);
    expect(screen.queryByTestId('pick-an-empire')).toBeNull();
    key('c');
    expect(screen.getByTestId('pick-an-empire').textContent).toBe('Pick an empire to see its cities.');
    expect(panel().section).toBe('Overview');
    act(() => { openPanel('Cities'); });
    act(toggleCities);
    expect(panel().section).toBe('Overview');
    act(() => useGame.setState({ observer: { ...state().observer, perspective: 0 } }));
    expect(screen.queryByTestId('pick-an-empire')).toBeNull();
  });
  it('the command bar opens the table of wars and Alliances, and the army', () => {
    start(EMPIRE_AGE, false);
    go('Wars and Alliances');
    expect([panel().section, panel().relations, state().diplomacyTeam]).toEqual(['Diplomacy', true, null]);
    go('Army');
    expect(panel().section).toBe('Army');
  });
});

describe('how it closes', () => {
  it('C, × and Escape close it', () => {
    start(2, false);
    act(toggleCities);
    act(toggleCities);
    expect(panel().beside).toBe(false);
    act(toggleCities);
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(panel().beside).toBe(false);
    act(toggleCities);
    key('Escape');
    expect(panel()).toMatchObject({ beside: false, shown: false });
  });
  it.each([['at once', true], ['while it slides in', false]])('takes the keyboard %s, and gives it back to the button that opened it', async (_, atOnce) => {
    still = atOnce;
    start(2, false);
    const button = screen.getByTestId('cities-button');
    key('Tab');
    button.focus();
    fireEvent.click(button);
    await vi.waitFor(() => expect(slide.k).toBe(1));
    expect(document.activeElement?.getAttribute('data-section')).toBe('Cities');
    key('Escape');
    expect(document.activeElement).toBe(button);
  });
  it('leaves the keyboard with the map after a mouse click, and keeps its sections until it is gone', async () => {
    still = false;
    start(2, false);
    const button = screen.getByTestId('cities-button');
    button.focus();
    fireEvent.click(button, { detail: 1 });
    await vi.waitFor(() => expect(slide.k).toBe(1));
    expect(document.activeElement?.matches('[data-game-map]')).toBe(true);
    act(closePanel);
    expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
    await vi.waitFor(() => expect(panel().shown).toBe(false));
  });
  it.each([
    ['a unit is chosen', () => state().select({ kind: 'unit', id: unit().id })],
    ['a place is shown on the map', () => state().jumpTo(unit().pos, true)],
    ['a tile is picked', () => useGame.setState({ mode: 'move' } as never)],
    ['a mission’s city is picked', () => useMissionsUi.setState({ picking: {} as never })],
    ['the player marks Ready to end the turn', () => useGame.setState({ ready: [true] })],
    ['a new turn arrives', () => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }] })],
  ])('when %s', (_, act_) => {
    start(2, false);
    act(toggleCities);
    act(act_);
    expect(panel().beside).toBe(false);
    act(() => useMissionsUi.setState({ picking: null }));
  });
  it.each([['opened after it, stays open', false], ['opened before it, closes', true]])('the game goes on to the next unit by itself after an order: a panel %s', (_, before) => {
    vi.useFakeTimers();
    try {
      start(2, false);
      const first = unit(), next = { ...first, id: 999 };
      view = { ...view, units: [...view.units, next] };
      act(() => useGame.setState({ views: [view] }));
      act(() => state().select({ kind: 'unit', id: first.id }));
      if (before) act(toggleCities);
      act(sleepSelected);
      if (!before) act(toggleCities);
      act(() => { vi.advanceTimersByTime(200); });
      expect(panel().beside).toBe(!before);
      expect(state().selection).toEqual({ kind: 'unit', id: before ? next.id : first.id });
    } finally { vi.useRealTimers(); }
  });
  it('when a city is chosen in a window under 960 pixels wide, unless it was open before', () => {
    const width = window.innerWidth, city = { kind: 'city' as const, id: view.cities.find((c) => c.owner === view.me)!.id };
    start(2, false);
    try {
      for (const [w, stays] of [[959, false], [960, true]] as const) {
        window.innerWidth = w;
        act(() => state().select(null));
        act(() => { openPanel('Cities'); });
        act(() => state().select(city));
        expect(panel().beside).toBe(stays);
      }
      window.innerWidth = 959;
      act(closePanel);
      act(() => { openPanel('Army'); });
      expect(panel().beside).toBe(true);
    } finally { window.innerWidth = width; }
  });
  it('C toggles the Cities workspace without moving the camera in either view', () => {
    start(EMPIRE_AGE, true);
    act(toggleCities);
    expect(went).not.toHaveBeenCalled();
    expect([panel().section, panel().beside]).toEqual(['Cities', true]);
    act(toggleCities);
    expect(went).not.toHaveBeenCalled();
    expect(panel().beside).toBe(false);
    act(() => { useEmpire.setState({ empire: true }); shareShown(1); });
    act(toggleCities);
    expect([panel().section, panel().beside]).toEqual(['Cities', true]);
    act(toggleCities);
    expect([panel().beside, panel().shown, went.mock.calls]).toEqual([false, true, []]);
  });
  it('stays when a city is chosen, and when the game moves the map by itself', () => {
    start(2, false);
    act(toggleCities);
    act(() => state().select({ kind: 'city', id: view.cities.find((c) => c.owner === view.me)!.id }, true));
    act(() => quietly(() => state().jumpTo(unit().pos, true)));
    act(() => state().jumpTo(unit().pos));
    expect(panel().beside).toBe(true);
  });
});

describe('Return', () => {
  it('goes to the next decision while one waits', () => {
    start(2, false);
    const next = vi.fn();
    useGame.setState({ nextDecision: next });
    act(() => { showTrade(); });
    key('Enter', document.body);
    expect(next).toHaveBeenCalled();
  });
  const none = () => ({ ...view, units: [], cities: [], research: { ...view.research, current: view.research.available[0]!.tech, queue: [view.research.available[0]!.tech] } }) as PlayerView;
  it.each([['left', true], ['none left', false]])('after a mouse click in it, with decisions %s, never presses that button', (_, waits) => {
    start(2, false);
    const next = vi.fn(), ready = vi.fn(async () => {});
    act(() => useGame.setState({ nextDecision: next, toggleReady: ready, ...(waits ? {} : { views: [none()] }) }));
    expect(pendingDecisions(state().views![0]!, [], [], state()).length > 0).toBe(waits);
    act(() => { showTrade(); });
    const tab = document.querySelector<HTMLElement>('.ep-nav [data-section="Diplomacy"]')!;
    tab.focus();
    fireEvent.click(tab, { detail: 1 });
    expect(document.activeElement?.closest('.empire-panel')).toBeNull();
    // Even where the focus stayed on a button.
    tab.focus();
    key('Enter');
    expect([next.mock.calls.length, panel().beside]).toEqual(waits ? [1, true] : [0, false]);
    expect(ready).not.toHaveBeenCalled();
  });
  it('presses the button a player came to with Tab', () => {
    start(2, false);
    const next = vi.fn();
    act(() => useGame.setState({ nextDecision: next }));
    act(() => { showTrade(); });
    key('Tab');
    const tab = document.querySelector<HTMLElement>('.ep-nav [data-section="Diplomacy"]')!;
    tab.focus();
    let own = true;
    act(() => { own = fireEvent.keyDown(tab, { key: 'Enter' }); });
    expect([own, next.mock.calls.length, panel().beside]).toEqual([true, 0, true]);
  });
  it('closes it before it can end the turn', () => {
    start(2, false);
    const ready = vi.fn(async () => {});
    act(() => useGame.setState({ toggleReady: ready, views: [none()] }));
    act(() => { showTrade(); });
    key('Enter', document.body);
    expect(panel().beside).toBe(false);
    expect(ready).not.toHaveBeenCalled();
  });
});

describe('from one map to the other', () => {
  it('keeps the workspace open when changing between 3D and 2D maps, without opening it from the Overview column alone', () => {
    start(EMPIRE_AGE, true);
    act(() => { shareShown(1); });
    // On the Empire Overview column (beside: false), retiring/restarting the 3D map does not open the workspace by itself.
    act(() => { keepPanel(); shareShown(0); useEmpire.setState({ ready: false }); });
    expect(panel().beside).toBe(false);
    act(() => { useEmpire.setState({ ready: true }); shareShown(1); });
    expect(panel()).toMatchObject({ beside: false, shown: true });
    // Once the workspace itself is open, switching 3D -> 2D -> 3D keeps it open on the same section.
    act(() => { showGood('Iron', 'sell'); });
    act(() => { keepPanel(); shareShown(0); useEmpire.setState({ ready: false }); });
    expect(panel()).toMatchObject({ beside: true, shown: true, section: 'Trade' });
    expect(state().marketDraft).toEqual({ kind: 'Iron', side: 'sell' });
    act(() => { useEmpire.setState({ ready: true }); shareShown(1); });
    expect(panel()).toMatchObject({ beside: true, shown: true, section: 'Trade' });
    expect(document.querySelectorAll('.ep-body')).toHaveLength(1);
    act(closePanel);
  });
});

describe('beside the desktop frame’s rail', () => {
  const rail = () => screen.queryByTestId('desk-rail');
  const list = () => act(() => { fireEvent.click(screen.getByTestId('desk-this-turn')); });
  const desk = (age: number, ready: boolean) => {
    view = { ...view, world_age: age };
    useGame.setState({ views: [view] });
    useEmpire.setState({ ready, empire: false, under: false });
    render(<div className="game desk-game"><canvas data-game-map tabIndex={0} /><EmpireView /><DeskShell /></div>);
  };
  it('opening one closes the other', () => {
    desk(2, false);
    list();
    expect(rail()).not.toBeNull();
    key('c');
    expect([rail(), panel().beside]).toEqual([null, true]);
    list();
    expect([!!rail(), panel().beside]).toEqual([true, false]);
    act(() => { showEmpire(1); });
    expect([rail(), panel().section]).toEqual([null, 'Diplomacy']);
    act(() => { fireEvent.click(document.querySelector('.d-face')!); });
    expect([!!rail(), panel().beside]).toEqual([true, false]);
  });
  it('in the Empire view its lists are in the Overview column', () => {
    desk(EMPIRE_AGE, true);
    act(() => { useEmpire.setState({ empire: true }); shareShown(1); });
    act(() => { openPanel('Army'); });
    list();
    expect([rail(), panel().beside]).toEqual([null, false]);
  });
});

describe('the advisor’s way to Trade', () => {
  it('leads from the closed panel through Diplomacy to a material, before and after the Industrial Age', () => {
    const rects = vi.spyOn(HTMLElement.prototype, 'getClientRects').mockReturnValue([new DOMRect(0, 0, 100, 30)] as unknown as DOMRectList);
    const control = (name: 'diplomacy' | 'panelTrade') => ({ kind: 'control', name }) as const;
    const closed = { instruction: 'Open Rivals in the leader ribbon, click Diplomacy, then open Trade and choose a material.', target: control('diplomacy') };
    const open = { instruction: 'Open Trade in the panel, then choose a material.', target: control('panelTrade') };
    const says = (step: typeof closed | typeof open) => stepInstruction(step, targetElement(step.target));
    const press = (step: typeof closed | typeof open) => act(() => { fireEvent.click(targetElement(step.target)!); });
    for (const age of [EMPIRE_AGE - 1, EMPIRE_AGE]) {
      start(age, false, true);
      expect(says(closed)).toBe(closed.instruction);
      press(closed);
      expect(says(closed)).toBe('Click Diplomacy in Rivals, then open Trade and choose a material.');
      press(closed);
      expect([panel().section, tabs().includes('Trade')]).toEqual(['Diplomacy', true]);
      expect(says(open)).toBe(open.instruction);
      press(open);
      expect(panel().section).toBe('Trade');
      expect(says(open)).toBe('Choose a material.');
      act(closePanel);
      cleanup();
    }
    rects.mockRestore();
  });
  it('leads to News from another section, from a material’s page and from the list', () => {
    const rects = vi.spyOn(HTMLElement.prototype, 'getClientRects').mockReturnValue([new DOMRect(0, 0, 100, 30)] as unknown as DOMRectList);
    view = { ...view, market: view.market!.map((m) => ({ ...m, blocked: null })) };
    start(EMPIRE_AGE, false, true);
    const step = { instruction: 'Open Trade in the panel, then News.', target: { kind: 'control', name: 'panelNews' } as const };
    const says = () => stepInstruction(step, targetElement(step.target)), press = () => act(() => { fireEvent.click(targetElement(step.target)!); });
    act(() => { openPanel('Diplomacy'); });
    expect(says()).toBe(step.instruction);
    press();
    act(() => { showGood('Iron', 'buy'); });
    expect(says()).toBe('Go back to All materials, then open News.');
    press();
    expect(says()).toBe('Open News.');
    press();
    expect(panel().news).toBe(true);
    // News has no material to choose: the lesson on comparing prices leads back to the list first.
    const compare = { instruction: 'Open Trade in the panel, then choose a material.', target: { kind: 'control', name: 'panelTrade' } as const };
    expect(stepInstruction(compare, targetElement(compare.target))).toBe('Go back to All materials, then choose a material.');
    act(() => { fireEvent.click(targetElement(compare.target)!); });
    expect(panel().news).toBe(false);
    expect(stepInstruction(compare, targetElement(compare.target))).toBe('Choose a material.');
    rects.mockRestore();
  });
  it('says the world market is in Trade', () => {
    const own = { ...view, market: [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 10 }], stockpiles: view.stockpiles?.map((s) => ({ ...s, revealed: true })) } as PlayerView;
    const said = QUESTIONS.find((q) => q.id === 'iron')!.answer({ view: own, orders: [], errors: [] } as never).text.join(' ');
    expect(said).toContain('at the world market in Trade');
  });
});
