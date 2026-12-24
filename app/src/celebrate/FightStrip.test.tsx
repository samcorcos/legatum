// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FightStrip, useStoryWaits } from './FightStrip';
import { useGame } from '../store';
import { useCombatFx } from '../feel';
import { buildCombatPlan } from '../map/combatFx';
import type { Event, PlayerView } from '../types';

// Two of your fights far apart: the strip names the one on stage, counts "n of m" and skips.
const view = {
  me: 0, team: 0, width: 40, height: 30, players: [{ id: 0, team: 0, era: 3 }, { id: 2, team: 1, era: 1 }],
  units: [{ id: 7, owner: 0, kind: 'Archer', pos: { q: 3, r: 3 } }, { id: 9, owner: 2, kind: 'Spearman', pos: { q: 5, r: 3 } },
    { id: 20, owner: 0, kind: 'Archer', pos: { q: 20, r: 10 } }, { id: 21, owner: 2, kind: 'Spearman', pos: { q: 22, r: 10 } }].map((u) => ({ hp: 100, military: true, ranged: 0, ...u })),
  cities: [], aircraft: [],
} as unknown as PlayerView;
const shot = (attacker: number, unit: number, at: { q: number; r: number }, from: { q: number; r: number }) => ({ type: 'Battle', attacker, attacker_owner: 0,
  defender: { kind: 'Unit', unit, owner: 2, unit_kind: 'Spearman' }, at, attacker_at: from, damage_to_attacker: 0, damage_to_defender: 30, attacker_hp_after: 100, defender_hp_after: 70, ranged: true, meeting: false }) as unknown as Event;

let root: Root, host: HTMLDivElement;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  useCombatFx.setState({ enabled: true });
});
afterEach(() => { act(() => root.unmount()); host.remove(); useGame.setState(useGame.getInitialState(), true); vi.unstubAllGlobals(); });

const play = (at: number) => {
  const plan = buildCombatPlan([shot(7, 9, { q: 5, r: 3 }, { q: 3, r: 3 }), shot(20, 21, { q: 22, r: 10 }, { q: 20, r: 10 })], view, view, { queue: true })!;
  plan.queue!.beats.forEach((b, i) => { b.label = `Fight ${i + 1}`; });
  useGame.setState({ anim: { start: performance.now() - at, duration: 0, rate: 1, paths: new Map(), plan, moments: null } });
  return plan;
};

it('shows what is on stage, "n of m" and Skip, which plays what is left at once', () => {
  const plan = play(0);
  act(() => root.render(<FightStrip />));
  expect(host.textContent).toContain('Fight 1');
  expect(host.textContent).toContain('1 of 2');
  act(() => host.querySelector<HTMLButtonElement>('.fight-strip-skip')!.click());
  expect(useGame.getState().anim!.plan!.queue!.skipped).toBe(true);
  expect(host.querySelector('[data-testid="fight-strip"]')).toBeNull();
  expect(plan.queue!.skipped).toBeUndefined();
});

it('is not shown with map animations off: the turn plays as before', () => {
  useCombatFx.setState({ enabled: false });
  play(0);
  act(() => root.render(<FightStrip />));
  expect(host.querySelector('[data-testid="fight-strip"]')).toBeNull();
});

it('a loss replays its engagement on its own, and not with animations off', () => {
  const plan = play(0);
  useGame.setState({ fights: { turn: 5, beats: plan.queue!.beats }, report: { turn: 5 } as never, anim: null });
  expect(useGame.getState().replayFight({ q: 22, r: 10 })).toBe(true);
  expect(useGame.getState().anim!.plan!.queue!.replay).toBe(true);
  expect(useGame.getState().anim!.plan!.shots.map((s) => s.shooter)).toEqual([20]);
  useCombatFx.setState({ enabled: false });
  expect(useGame.getState().replayFight({ q: 22, r: 10 })).toBe(false);
});

it('says only Skip on a phone or touch screen, which has no Esc key', () => {
  play(0);
  act(() => root.render(<FightStrip phone />));
  expect(host.querySelector('.fight-strip-skip')!.textContent).toBe('Skip');
  act(() => root.render(<FightStrip />));
  expect(host.querySelector('.fight-strip-skip .kbd')?.textContent).toBe('Esc');
});

it('leaves in the same update that lets the story in, however late the next frame is', () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  try {
    // A busy page: no animation frame runs after the fights end.
    vi.stubGlobal('requestAnimationFrame', () => 0);
    const Story = () => (useStoryWaits() ? null : <i data-story />);
    const plan = play(0);
    act(() => root.render(<><Story /><FightStrip /></>));
    const up = () => ({ strip: !!host.querySelector('[data-testid="fight-strip"]'), story: !!host.querySelector('[data-story]') });
    expect(up()).toEqual({ strip: true, story: false });
    act(() => { vi.advanceTimersByTime(plan.queue!.end - 5); });
    expect(up()).toEqual({ strip: true, story: false });
    act(() => { vi.advanceTimersByTime(10); });
    expect(up()).toEqual({ strip: false, story: true });
  } finally { vi.useRealTimers(); }
});

it('the second click of a double click on Skip reaches nothing; a click elsewhere does (#2428)', () => {
  play(0);
  act(() => root.render(<FightStrip />));
  const under = document.body.appendChild(document.createElement('button')), clicked = vi.fn();
  under.addEventListener('pointerdown', clicked); under.addEventListener('click', clicked);
  const press = (el: Element, x: number, detail: number) => act(() => {
    el.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true, clientX: x, clientY: 90 }));
    el.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: x, clientY: 90, detail }));
  });
  try {
    press(host.querySelector('.fight-strip-skip')!, 600, 1);
    expect(useGame.getState().anim!.plan!.queue!.skipped).toBe(true);
    press(under, 100, 1);
    expect(clicked).toHaveBeenCalledTimes(2);
    press(under, 602, 2);
    expect(clicked).toHaveBeenCalledTimes(2);
    press(under, 602, 1);
    expect(clicked, 'only one press is swallowed').toHaveBeenCalledTimes(4);
  } finally { under.remove(); }
});

it('a second press held a long time still reaches nothing, and the wait then ends (#2428)', () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  const under = document.body.appendChild(document.createElement('button')), clicked = vi.fn();
  under.addEventListener('click', clicked);
  const send = (el: Element, type: string, x = 600) => act(() => { el.dispatchEvent(new MouseEvent(type, { bubbles: true, clientX: x, clientY: 90, detail: 1 })); });
  const skip = () => { play(0); act(() => root.render(<FightStrip />)); send(host.querySelector('.fight-strip-skip')!, 'click'); };
  try {
    skip();
    send(under, 'pointerdown');
    vi.advanceTimersByTime(2000);
    send(under, 'pointerup'); send(under, 'click');
    expect(clicked, 'held for 2 s').not.toHaveBeenCalled();
    // Let go somewhere else, so no click follows: the next press works again.
    skip();
    send(under, 'pointerdown');
    vi.advanceTimersByTime(2000);
    send(under, 'pointerup', 100);
    vi.advanceTimersByTime(600);
    send(under, 'click');
    expect(clicked, 'after a press let go elsewhere').toHaveBeenCalledTimes(1);
  } finally { under.remove(); vi.useRealTimers(); }
});
