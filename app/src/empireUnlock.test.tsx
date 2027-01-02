// @vitest-environment happy-dom
// When the Empire view opens (#4798), its locked button, and the advisor's introduction with his tips off.
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { EMPIRE_AGE, empireLockText, empireOpen } from './empireUnlock';
import { useCombatFx } from './feel';
import { onGo, useEmpire } from './map/empire';
import { EmpireView } from './map/EmpireView';
import { closePanel, openPanel, resetPanel, useEmpirePanel } from './map/empirePanelShown';
import { useMapDisplay } from './platform/mapDisplay';
import { useGame } from './store';
import { citiesFixture } from './test/citiesFixture';
import { viewFromFixture } from './test/fixtureEngine';
import type { PlayerView } from './types';
import { Advisor, advisorGameKey } from './ui/Advisor';
import { useAdvisor } from './ui/advisorModel';
import { tipRationState } from './ui/advisorTips';
import { NO_CHAT, openAsk, useAsk, useChat } from './ui/ask/askState';
import { CommandBar, useCommandBar } from './ui/CommandBar';
import { destinations } from './ui/commandDestinations';
import { READ_MS, useEmpireIntroduced } from './ui/empireIntro';

const KEY = 'game:0';
vi.mock('./store', async (original) => ({ ...await original<typeof import('./store')>(), pinKey: (s: { views: unknown[] | null }) => s.views ? 'game:0' : null }));
vi.mock('./ui/advisorStage', async (original) => {
  const m = await original<typeof import('./ui/advisorStage')>();
  const laptop = { width: 1000, height: 600, dock: new DOMRect(704, 434, 280, 166), foot: 600, above: [], open: 0, map: 299 };
  return { ...m, readScreen: () => laptop, useStage: (stage: 'talk' | 'audience') => m.stageLayout(stage, laptop) };
});
let view: PlayerView;
function Bar() {
  const bar = useCommandBar(() => {});
  return bar.visible ? <CommandBar close={bar.close} ask={bar.ask} beside={bar.beside} places={{ menu: () => {}, sidebar: () => {} }} /> : null;
}
const change = (edit: Partial<PlayerView>) => act(() => { view = { ...view, ...edit }; useGame.setState({ views: [view] }); });
const wait = (ms: number) => act(() => { vi.advanceTimersByTime(ms); });
const talk = () => screen.queryByTestId('advisor-talk');
const empire = () => screen.queryByRole('button', { name: 'Empire' });
const went = vi.fn();
const start = (edit: Partial<PlayerView> = {}) => {
  view = { ...view, ...edit };
  useGame.setState({ views: [view] });
  render(<div className="game"><EmpireView /><Advisor /><Bar /></div>);
  wait(900);
};
beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] });
  view = { ...viewFromFixture(citiesFixture(), 0), world_age: EMPIRE_AGE };
  localStorage.clear();
  useChat.setState(NO_CHAT);
  useAsk.setState({ talking: null });
  useEmpireIntroduced.setState({ seen: [] });
  useEmpire.setState({ ready: true, empire: false, under: false });
  useMapDisplay.setState({ enabled: false });
  resetPanel();
  useCombatFx.setState({ enabled: true });
  useAdvisor.setState({ enabled: false, tips: {}, seen: [], gameKey: advisorGameKey(null), lastObservedTurn: view.turn });
  useGame.setState({ ...useGame.getInitialState(), seat: 0, humans: [0], orders: [[]], errors: [[]], ready: [false] });
  went.mockClear(); onGo(went);
});
afterEach(() => { cleanup(); onGo(null); vi.useRealTimers(); });

describe('the rule', () => {
  it.each([[1, false], [2, false], [4, false], [5, true], [7, true]])('in World Age %i it is %s', (world_age, open) => {
    useGame.setState({ views: [{ ...view, world_age }] });
    expect(empireOpen()).toBe(open);
  });
  it('is always open to someone who only watches, or is out of the game', () => {
    useGame.setState({ views: [{ ...view, world_age: 1 }], observer: { ...useGame.getState().observer, active: true } });
    expect(empireOpen()).toBe(true);
    useGame.setState({ observer: { ...useGame.getState().observer, active: false } });
    expect(empireOpen()).toBe(false);
    useGame.setState({ views: [{ ...view, world_age: 1, players: view.players.map((p) => p.id === view.me ? { ...p, alive: false } : p) }] });
    expect(empireOpen()).toBe(true);
  });
});

describe('the locked button', () => {
  it('says when it opens, to the keyboard and a tap, and does nothing', () => {
    start({ world_age: EMPIRE_AGE - 1 });
    expect(empire()).toBeNull();
    const locked = document.querySelector<HTMLElement>('.empire-locked')!;
    expect(locked.tabIndex).toBe(0);
    fireEvent.click(locked);
    expect(document.body.textContent).toContain('Opens for everyone when the Industrial Age begins. The world is now in the Renaissance Age.');
    expect(went).not.toHaveBeenCalled();
    expect(talk()).toBeNull();
  });
  it('names the first Age too', () => expect(empireLockText({ world_age: 1 })).toContain('now in the Ancient Age'));
  it('unlocks where it stands, with a ring that keeps still when animations are off', () => {
    start({ world_age: EMPIRE_AGE - 1 });
    change({ world_age: EMPIRE_AGE });
    expect(empire()!.dataset.new).toBe('moves');
    act(() => useCombatFx.setState({ enabled: false }));
    expect(empire()!.dataset.new).toBe('still');
  });
  it('is in the command bar, locked or open', () => {
    const row = (world_age: number) => destinations({ ...useGame.getState(), views: [{ ...view, world_age }] }, () => {}, () => {}).find((r) => r.label === 'Empire view')!;
    row(EMPIRE_AGE - 1).go();
    expect(went).not.toHaveBeenCalled();
    expect(row(EMPIRE_AGE - 1).text).toEqual([empireLockText({ world_age: EMPIRE_AGE - 1 })]);
    row(EMPIRE_AGE).go();
    expect(went).toHaveBeenCalledWith(true);
  });
});

describe('the introduction', () => {
  it('comes with tips off, says how to get there and back, and goes only when asked', () => {
    start({ world_age: EMPIRE_AGE - 1 });
    expect(talk()).toBeNull();
    change({ world_age: EMPIRE_AGE, turn: view.turn + 1 });
    wait(900);
    expect(talk()!.textContent).toContain('You can now use the Empire view');
    expect(talk()!.textContent).toContain('The panel beside it has an overview of your empire, and your cities, army, trade and diplomacy.');
    // In a small window he stands over the small map, which hides.
    expect(talk()!.classList.contains('over-map')).toBe(true);
    expect(talk()!.textContent).toContain('click Empire');
    expect(talk()!.textContent).toContain('click Tactical');
    expect(went).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('option', { name: 'Go to the Empire view' }));
    expect(went).toHaveBeenCalledWith(true);
    act(() => useEmpire.setState({ empire: true }));
    expect(talk()).toBeNull();
    expect(useEmpireIntroduced.getState().seen).toEqual([KEY]);
  });
  it('comes once: closed, it does not return, not even after going back a turn', () => {
    start();
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(talk()).toBeNull();
    expect(JSON.parse(localStorage.getItem('legatum.empireIntro.v1')!)).toEqual([KEY]);
    // It holds back no tip, as advice would for some turns, and leaves no chat to go back to.
    expect(tipRationState(useAdvisor.getState().tips, 'gold', 'gold', view.turn)).toEqual({ status: 'ready' });
    expect(useChat.getState()).toEqual(NO_CHAT);
    change({ world_age: EMPIRE_AGE - 1, turn: view.turn - 1 });
    expect(empire()).toBeNull();
    change({ world_age: EMPIRE_AGE, turn: view.turn + 1 });
    wait(900);
    expect(empire()!.dataset.new).toBeUndefined();
    expect(talk()).toBeNull();
  });
  it('counts as seen once it has stood long enough to read, and comes back if the turn ended before', () => {
    start();
    change({ turn: view.turn + 1 });
    expect(useEmpireIntroduced.getState().seen).toEqual([]);
    wait(900);
    expect(talk()).not.toBeNull();
    wait(READ_MS);
    expect(useEmpireIntroduced.getState().seen).toEqual([KEY]);
    expect(talk()).not.toBeNull();
    change({ turn: view.turn + 1 });
    wait(900);
    expect(talk()).toBeNull();
  });
  it.each([{ ctrlKey: true }, { metaKey: true }])('closed with the command bar’s key (%o), it does not return', (held) => {
    start();
    fireEvent.keyDown(window, { key: 'k', ...held });
    expect(talk()).toBeNull();
    expect(useEmpireIntroduced.getState().seen).toEqual([KEY]);
    change({ turn: view.turn + 1 });
    wait(900);
    expect(talk()).toBeNull();
  });
  it.each(['city', 'unit'] as const)('waits while a %s’s panel is open, and comes once it is closed', (kind) => {
    const id = kind === 'city' ? view.cities.find((c) => c.owner === view.me)!.id : view.units.find((u) => u.owner === view.me)!.id;
    start({ world_age: EMPIRE_AGE - 1 });
    act(() => useGame.setState({ selection: { kind, id } }));
    change({ world_age: EMPIRE_AGE, turn: view.turn + 1 });
    wait(3000);
    expect(talk()).toBeNull();
    expect(empire()!.dataset.new).toBe('moves');
    act(() => useGame.setState({ selection: null }));
    wait(900);
    expect(talk()).not.toBeNull();
  });
  it('does not count as seen in a browser tab nobody looks at', () => {
    const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
    start();
    wait(READ_MS * 3);
    expect(useEmpireIntroduced.getState().seen).toEqual([]);
    hidden.mockRestore();
    wait(READ_MS);
    expect(useEmpireIntroduced.getState().seen).toEqual([KEY]);
  });
  it('comes to a game saved after the Age that never showed it', () => {
    start({ world_age: 6, turn: 180 });
    expect(talk()).not.toBeNull();
  });
  it('waits for a decision that can’t wait', () => {
    const errors = [[{ index: 0, message: 'That tile is taken' }]], unit = view.units.find((u) => u.owner === view.me)!;
    useGame.setState({ orders: [[{ type: 'MoveUnit', unit: unit.id, to: unit.pos }]], errors } as never);
    start();
    expect(talk()).toBeNull();
    act(() => useGame.setState({ orders: [[]], errors: [[]] }));
    wait(900);
    expect(talk()).not.toBeNull();
  });
  it.each(['watching', 'out of the game', 'after the end', 'whose 3D map is still starting', 'found already'])('never comes to a player %s', (who) => {
    if (who === 'watching') useGame.setState({ observer: { ...useGame.getState().observer, active: true } });
    if (who === 'whose 3D map is still starting') { useEmpire.setState({ ready: false }); useMapDisplay.setState({ enabled: true }); }
    if (who === 'found already') useEmpire.setState({ empire: true });
    start(who === 'out of the game' ? { players: view.players.map((p) => p.id === view.me ? { ...p, alive: false } : p) } : who === 'after the end' ? { finished: true } as never : {});
    expect(talk()).toBeNull();
    act(() => useEmpire.setState({ empire: false }));
    wait(900);
    expect(talk()).toBeNull();
  });
  it('on the 2D map tells of the five sections instead, once, and leaves the Empire view to be introduced', () => {
    useEmpire.setState({ ready: false });
    start({ world_age: EMPIRE_AGE - 1 });
    expect(talk()).toBeNull();
    change({ world_age: EMPIRE_AGE, turn: view.turn + 1 });
    wait(900);
    expect(talk()!.textContent).toContain('The side panel now has five sections');
    expect(talk()!.textContent).not.toContain('Empire view');
    fireEvent.click(screen.getByRole('option', { name: 'Open the panel' }));
    expect(useEmpirePanel.getState()).toMatchObject({ beside: true, section: 'Overview' });
    expect(went).not.toHaveBeenCalled();
    expect(talk()).toBeNull();
    act(() => closePanel());
    change({ turn: view.turn + 1 });
    wait(900);
    expect(talk()).toBeNull();
    // They change to the 3D map.
    act(() => useEmpire.setState({ ready: true }));
    wait(900);
    expect(talk()!.textContent).toContain('You can now use the Empire view');
  });
  it('stops speaking when the player opens the panel themselves, and his ordinary advice comes back the next turn', () => {
    useEmpire.setState({ ready: false });
    useAdvisor.setState({ enabled: true });
    start();
    expect(talk()!.textContent).toContain('The side panel now has five sections');
    act(() => { openPanel('Cities'); });
    // Gone, not only out of sight, with the panel still open.
    expect(talk()).toBeNull();
    expect(useAsk.getState().talking).toBeNull();
    act(() => closePanel());
    wait(900);
    expect(talk()).toBeNull();
    expect(useEmpireIntroduced.getState().seen).toEqual([`${KEY}:2d`]);
    // His ordinary advice waits for the next turn.
    expect(screen.queryByTestId('advisor')).toBeNull();
    act(() => useGame.setState((s) => ({ views: [{ ...s.views![0]!, turn: s.views![0]!.turn + 1 }] })));
    wait(900);
    expect(screen.queryByTestId('advisor')).not.toBeNull();
    // A question asked beside him goes the same way: he has no place beside that panel.
    act(() => openAsk('win'));
    expect(talk()).not.toBeNull();
    act(() => { openPanel('Cities'); });
    expect(talk()).toBeNull();
  });
  it('says nothing of the sections to a player who has them open when they come, or knows the Empire view', () => {
    useEmpire.setState({ ready: false });
    useEmpirePanel.setState({ beside: true });
    start();
    act(() => closePanel());
    wait(900);
    expect(talk()).toBeNull();
    expect(useEmpireIntroduced.getState().seen).toEqual([`${KEY}:2d`]);
    act(() => useEmpireIntroduced.setState({ seen: [KEY] }));
    wait(900);
    expect(talk()).toBeNull();
  });
  it('leaves his other advice off', () => {
    start({ world_age: EMPIRE_AGE - 1 });
    expect(screen.queryByTestId('advisor')).toBeNull();
    expect(document.querySelector('.advisor-figure')).toBeNull();
  });
});
