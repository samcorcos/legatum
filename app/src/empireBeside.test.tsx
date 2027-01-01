// @vitest-environment happy-dom
// The one panel of sections (#5068): where a button, a key or a rival opens it, and how it closes beside a map.
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { handleOverlayKey, notePointerDown } from './gameplayKeys';
import { onGo, shareShown, useEmpire } from './map/empire';
import { showEmpire, showGood, showTrade } from './map/empireOpen';
import { closePanel, handOver, keepPanel, openPanel, quietly, resetPanel, slide, toggleCities, useEmpirePanel } from './map/empirePanelShown';
import { EmpireView } from './map/EmpireView';
import { useMissionsUi } from './missions/state';
import { handleGameKey } from './screens/gameKeyHandler';
import { useGame } from './store';
import { citiesFixture } from './test/citiesFixture';
import { viewFromFixture } from './test/fixtureEngine';
import type { PlayerView } from './types';
import { CitiesButton } from './ui/CitiesOverview';
import { destinations } from './ui/commandDestinations';
import { SeatBar } from './ui/SeatBar';

vi.hoisted(() => { window.history.replaceState(null, '', '/?empirezoom=1'); });
// The panel has come in, or gone, at once.
vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('reduce'), addEventListener() {}, removeEventListener() {} }));
let view: PlayerView;
const went = vi.fn(), state = () => useGame.getState(), panel = () => useEmpirePanel.getState();
const tabs = () => [...document.querySelectorAll<HTMLElement>('.ep-nav > [data-section]')].map((b) => b.dataset.section);
const start = (age: number, ready: boolean) => {
  view = { ...view, world_age: age };
  useGame.setState({ views: [view] });
  useEmpire.setState({ ready, empire: false, under: false });
  render(<div className="game"><canvas data-game-map tabIndex={0} /><EmpireView /><CitiesButton /><SeatBar /></div>);
};
const key = (name: string, at: Element = document.activeElement ?? document.body) => act(() => { fireEvent.keyDown(at, { key: name }); });
const go = (label: string) => act(() => { destinations(state(), () => {}, () => {}).find((d) => d.label === label)!.go(); });
const unit = () => view.units.find((u) => u.owner === view.me)!;

beforeEach(() => {
  view = viewFromFixture(citiesFixture(), 0);
  useGame.setState({ ...useGame.getInitialState(), screen: 'game', seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false], siegeSeen: {} });
  resetPanel();
  shareShown(0);
  went.mockClear(); onGo(went); notePointerDown();
  window.addEventListener('keydown', handleOverlayKey, true);
  window.addEventListener('keydown', handleGameKey);
});
afterEach(() => {
  cleanup(); onGo(null);
  window.removeEventListener('keydown', handleOverlayKey, true);
  window.removeEventListener('keydown', handleGameKey);
});

describe('where it opens', () => {
  it.each([['3D', true], ['2D', false]])('before the Medieval Age, two sections beside the %s map', (_, ready) => {
    start(2, ready);
    key('c');
    expect(tabs()).toEqual(['Cities', 'Army']);
    act(() => { showGood('Iron', 'sell'); });
    expect(tabs()).toEqual(['Diplomacy', 'Trade']);
    expect([panel().section, state().marketDraft]).toEqual(['Trade', { kind: 'Iron', side: 'sell' }]);
    expect(went).not.toHaveBeenCalled();
    expect([state().citiesOpen, state().diplomacyOpen]).toEqual([false, false]);
  });
  it('from the Medieval Age the 3D map zooms out to it, and nothing opens beside it', () => {
    start(3, true);
    act(() => { showEmpire(1); });
    expect(went).toHaveBeenCalledWith(true);
    expect([panel().section, panel().beside, state().diplomacyTeam]).toEqual(['Diplomacy', false, 1]);
  });
  it('on the 2D map it has all five then', () => {
    start(3, false);
    key('c');
    expect(went).not.toHaveBeenCalled();
    expect(tabs()).toEqual(['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']);
  });
  it('for someone who watches one empire it is the same, and God view keeps its windows', () => {
    start(1, false);
    act(() => useGame.setState({ observer: { ...state().observer, active: true, perspective: 0 } }));
    act(() => { openPanel('Cities'); });
    expect(tabs()).toHaveLength(5);
    act(() => useGame.setState({ observer: { ...state().observer, perspective: 'god' } }));
    expect(panel().beside).toBe(false);
    expect(openPanel('Cities')).toBe(false);
  });
  it('the command bar opens the table of wars and Alliances, and the army', () => {
    start(3, false);
    go('Relations');
    expect([panel().section, panel().relations, state().diplomacyTeam]).toEqual(['Diplomacy', true, null]);
    go('Army');
    expect(panel().section).toBe('Army');
    expect(state().citiesOpen).toBe(false);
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
  it('gives the keyboard back to the button that opened it', async () => {
    start(2, false);
    const button = screen.getByTestId('cities-button');
    key('Tab');
    button.focus();
    fireEvent.click(button);
    await act(async () => { await new Promise((done) => requestAnimationFrame(() => done(null))); });
    expect(document.activeElement?.getAttribute('data-section')).toBe('Cities');
    key('Escape');
    expect(document.activeElement).toBe(button);
  });
  it.each([
    ['a unit is chosen', () => state().select({ kind: 'unit', id: unit().id })],
    ['a place is shown on the map', () => state().jumpTo(unit().pos, true)],
    ['a tile is picked', () => useGame.setState({ mode: 'move' } as never)],
    ['a mission’s city is picked', () => useMissionsUi.setState({ picking: {} as never })],
  ])('when %s', (_, act_) => {
    start(2, false);
    act(toggleCities);
    act(act_);
    expect(panel().beside).toBe(false);
    act(() => useMissionsUi.setState({ picking: null }));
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
  it('closes it before it can end the turn', () => {
    start(2, false);
    const ready = vi.fn(async () => {});
    act(() => useGame.setState({ toggleReady: ready, views: [{ ...view, units: [], cities: [], technology: { ...(view as never as { technology: object }).technology } } as never] }));
    act(() => { showTrade(); });
    const waits = document.querySelector('.cta')!.classList.contains('todo');
    if (!waits) {
      key('Enter', document.body);
      expect(panel().beside).toBe(false);
    }
    expect(ready).not.toHaveBeenCalled();
  });
});

describe('from one map to the other', () => {
  it('keeps what is open there when the 2D map takes over, and gives it to the Empire view once that is in', () => {
    start(3, true);
    act(() => { shareShown(1); });
    act(() => { showGood('Iron', 'sell'); });
    act(() => { keepPanel(); shareShown(0); useEmpire.setState({ ready: false }); });
    expect(panel()).toMatchObject({ beside: true, shown: true, section: 'Trade' });
    expect(state().marketDraft).toEqual({ kind: 'Iron', side: 'sell' });
    act(() => { useEmpire.setState({ ready: true }); shareShown(1); });
    expect(panel()).toMatchObject({ beside: false, shown: true, section: 'Trade' });
    expect(slide.k).toBe(0);
    expect(document.querySelectorAll('.ep-body')).toHaveLength(1);
    act(closePanel); act(handOver);
  });
});
