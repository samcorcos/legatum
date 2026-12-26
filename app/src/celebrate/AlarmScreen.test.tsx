// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { ageView } from './ageCardFixture';
import { AlarmScreen } from './AlarmScreen';
import { confirmEndTurn, requestReady } from '../turnReady';
import { buildCombatPlan } from '../map/combatFx';
import { useCombatFx } from '../feel';
import type { Alarm } from './alarms';
import type { Event } from '../types';

it.each([false, true])('offers a peaceful exit alongside Declare War (near: %s)', (near) => {
  const vp = near ? 8 : 10;
  const view = ageView({ vp: [4, 5, vp] });
  view.diplomacy.actions = [{ order: { type: 'DeclareWar', against: 2 }, cost: 0, effective_turn: view.turn, blocked_reason: null }];
  if (!near) view.standings[2].victory_hold = { turns_held: 1, turns_needed: 10 };
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  try {
    useGame.setState({ ...useGame.getInitialState(), seat: 0, views: [view], orders: [[]],
      holdReopen: { team: 2, vp, target: 10, turnsNeeded: 10, near } }, true);
    act(() => root.render(<AlarmScreen />));
    expect(host.querySelector('.alarm-primary')?.textContent).toContain('Declare War');
    // How close it is stands in the headline only (#2131).
    expect(host.querySelector('h1')!.textContent).toMatch(near ? /2\sVP from victory/ : /10\sVP/);
    expect(host.querySelector('[data-testid=rival-win]')!.textContent).not.toMatch(/ VP/);
    const dismiss = Array.from(host.querySelectorAll('button')).find((b) => b.textContent === 'Continue');
    expect(dismiss).toBeDefined();
    act(() => dismiss!.click());
    expect(useGame.getState().holdReopen).toBeNull();
    expect(useGame.getState().orders[0]).toEqual([]);
  } finally {
    act(() => root.unmount());
    host.remove();
    useGame.setState(useGame.getInitialState(), true);
    vi.unstubAllGlobals();
  }
});

// A city taken from you: its fight plays first, then the plate comes up; End turn meanwhile brings the plate, not the next turn (#2241).
it('waits for your fights, and End turn skips to it instead of ending the turn', async () => {
  const view = ageView({ vp: [4, 5, 3] });
  const pos = { q: 5, r: 5 };
  const alarm = { kind: 'cityLost', team: 1, events: [0], city: { name: 'Lugano', pos, owner: 0 }, line: { icon: 'city', tone: 'bad', text: 'Lugano was captured', details: [], players: [1], weight: 9, category: 'losses' } } as unknown as Alarm;
  const events = [{ type: 'Battle', attacker: 90, attacker_owner: 1, defender: { kind: 'City', city: 80, owner: 0 }, at: pos, attacker_at: { q: 6, r: 5 },
    damage_to_attacker: 0, damage_to_defender: 40, attacker_hp_after: 100, defender_hp_after: 0, ranged: true, meeting: false }] as unknown as Event[];
  const plan = buildCombatPlan(events, view, view, { queue: true })!;
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useCombatFx.setState({ enabled: true });
  const show = () => useGame.setState({ ...useGame.getInitialState(), seat: 0, views: [view], orders: [[]], ready: [false], errors: [[]],
    report: { turn: 1, hash: '', lines: [[]], events: [events], moments: [[]], alarms: [[alarm]] } as never,
    anim: { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null } }, true);
  try {
    show();
    act(() => root.render(<AlarmScreen />));
    expect(plan.queue!.beats).toHaveLength(1);
    expect(host.querySelector('.alarm-screen')).toBeNull();
    act(() => requestReady(0));
    // Straight to the plate, with no pending-decisions question first.
    expect(useGame.getState().ready).toEqual([false]);
    expect(useGame.getState().endTurnConfirmation).toBeNull();
    expect(host.querySelector('.alarm-screen')?.textContent).toContain('Lugano');
    // The Esc that skipped the fights, pressed again, does not close a plate that only just came up.
    const esc = () => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true })); });
    esc();
    expect(host.querySelector('.alarm-screen')).not.toBeNull();
    // A question already open when the fights end holds the plate back: answering it brings the plate, not the next turn.
    act(() => { useGame.setState({ anim: null, endTurnConfirmation: { seat: 0, view, orders: useGame.getState().orders[0] } }); });
    act(() => confirmEndTurn());
    expect(useGame.getState().ready).toEqual([false]);
    expect(host.querySelector('.alarm-screen')).not.toBeNull();
    await act(async () => { await new Promise((r) => setTimeout(r, 650)); });
    esc();
    expect(host.querySelector('.alarm-screen')).toBeNull();
    // With map animations off there is no queue to wait for.
    act(() => { useCombatFx.setState({ enabled: false }); show(); });
    expect(host.querySelector('.alarm-screen')).not.toBeNull();
  } finally {
    act(() => root.unmount());
    host.remove();
    useCombatFx.setState({ enabled: true });
    useGame.setState(useGame.getInitialState(), true);
    vi.unstubAllGlobals();
  }
});

it('preserves holdReopen on ordinary Continue steps, and clears alarms so map jumps and race opens stay visible', () => {
  const view = ageView({ vp: [4, 5, 8] });
  const firstPos = { q: 2, r: 2 };
  const secondPos = { q: 7, r: 4 };
  const alarmA = { kind: 'cityLost', team: 1, events: [0], city: { name: 'Alpha', pos: firstPos, owner: 0 }, line: { icon: 'city', tone: 'bad', text: 'Alpha was captured', details: [], players: [1], weight: 9, category: 'losses', at: firstPos } } as unknown as Alarm;
  const alarmB = { kind: 'cityLost', team: 2, events: [1], city: { name: 'Beta', pos: secondPos, owner: 0 }, line: { icon: 'city', tone: 'bad', text: 'Beta was captured', details: [], players: [2], weight: 8, category: 'losses', at: secondPos } } as unknown as Alarm;
  const alarmRace = { kind: 'victoryNear', team: 2, events: [2], near: { vp: 8, target: 10, stance: 'rival' }, line: { icon: 'vp', tone: 'bad', text: 'Athens is 2 VP from victory', details: [], players: [2], weight: 7, category: 'victory' } } as unknown as Alarm;
  const holdReopen = { team: 2, vp: 8, target: 10, turnsNeeded: 10, near: true };
  const jumpTo = vi.fn();
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  try {
    useGame.setState({
      ...useGame.getInitialState(),
      seat: 0,
      views: [view],
      orders: [[]],
      reportOpen: true,
      jumpTo,
      holdReopen,
      report: { turn: 5, hash: 'h', lines: [[]], events: [[]], moments: [[]], alarms: [[alarmA, alarmB, alarmRace]] } as never,
    }, true);
    act(() => root.render(<AlarmScreen />));
    expect(host.querySelector('h1')?.textContent).toContain('Alpha');

    // Ordinary Continue step preserves queued holdReopen and advances to alarmB.
    act(() => host.querySelector<HTMLButtonElement>('.alarm-primary')!.click());
    expect(useGame.getState().holdReopen).toEqual(holdReopen);
    expect(host.querySelector('h1')?.textContent).toContain('Beta');

    // Explicit "Show on map" from Coming next dismisses pending alarms AND clears holdReopen so Beta stays visible on the map.
    act(() => useGame.setState({ alarmStep: { 0: 0 }, alarmSeen: [], holdReopen, reportOpen: true }));
    expect(host.querySelector('h1')?.textContent).toContain('Alpha');
    const restButtons = [...host.querySelectorAll<HTMLButtonElement>('.alarm-also .alarm-show')];
    const restShow = restButtons.find((b) => b.textContent === 'Show on map')!;
    act(() => restShow.click());
    expect(jumpTo).toHaveBeenCalledWith(secondPos);
    expect(useGame.getState().reportOpen).toBe(false);
    expect(useGame.getState().alarmSeen).toContain(0);
    expect(useGame.getState().holdReopen).toBeNull();
    expect(host.querySelector('[data-testid="alarm-screen"]')).toBeNull();

    // Explicit "See the race" from Coming next clears alarms/holdReopen and opens Victory Race with no alarm covering it.
    act(() => useGame.setState({ alarmStep: { 0: 0 }, alarmSeen: [], holdReopen, reportOpen: true, vpExpanded: false }));
    const restRace = [...host.querySelectorAll<HTMLButtonElement>('.alarm-also .alarm-show')].find((b) => b.textContent === 'See the race')!;
    act(() => restRace.click());
    expect(useGame.getState().vpExpanded).toBe(true);
    expect(useGame.getState().reportOpen).toBe(false);
    expect(useGame.getState().holdReopen).toBeNull();
    expect(host.querySelector('[data-testid="alarm-screen"]')).toBeNull();

    // Single remaining pending alarm's primary map jump ("Show Beta") also leaves the map uncovered by holdReopen.
    jumpTo.mockClear();
    act(() => useGame.setState({
      alarmStep: { 0: 0 }, alarmSeen: [], holdReopen, reportOpen: true, vpExpanded: false,
      report: { turn: 5, hash: 'h', lines: [[]], events: [[]], moments: [[]], alarms: [[alarmB]] } as never,
    }));
    expect(host.querySelector('.alarm-primary')?.textContent).toContain('Show Beta');
    act(() => host.querySelector<HTMLButtonElement>('.alarm-primary')!.click());
    expect(jumpTo).toHaveBeenCalledWith(secondPos);
    expect(useGame.getState().holdReopen).toBeNull();
    expect(host.querySelector('[data-testid="alarm-screen"]')).toBeNull();
  } finally {
    act(() => root.unmount());
    host.remove();
    useGame.setState(useGame.getInitialState(), true);
    vi.unstubAllGlobals();
  }
});

it('cancels pending focus-restore requestAnimationFrame on cleanup and keeps keydown listener stable across rerenders', () => {
  const view = ageView({ vp: [4, 5, 8] });
  const cancelSpy = vi.spyOn(window, 'cancelAnimationFrame');
  const addSpy = vi.spyOn(window, 'addEventListener');
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  try {
    useGame.setState({
      ...useGame.getInitialState(),
      seat: 0,
      views: [view],
      orders: [[]],
      holdReopen: { team: 2, vp: 8, target: 10, turnsNeeded: 10, near: true },
    }, true);
    act(() => root.render(<AlarmScreen />));
    const keydownAddsBefore = addSpy.mock.calls.filter(([t]) => t === 'keydown').length;
    // Unrelated rerender must not detach/re-attach the keydown listener.
    act(() => root.render(<AlarmScreen />));
    const keydownAddsAfter = addSpy.mock.calls.filter(([t]) => t === 'keydown').length;
    expect(keydownAddsAfter).toBe(keydownAddsBefore);

    // Closing schedules rAF focus restore; unmounting immediately cancels it.
    act(() => useGame.setState({ holdReopen: null }));
    act(() => root.unmount());
    expect(cancelSpy).toHaveBeenCalled();
  } finally {
    host.remove();
    cancelSpy.mockRestore();
    addSpy.mockRestore();
    useGame.setState(useGame.getInitialState(), true);
    vi.unstubAllGlobals();
  }
});
