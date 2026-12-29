// @vitest-environment happy-dom
// Every victory point the viewer's team gains takes the whole screen once: how many, how it was earned, the new count
// and the next point. These tests use a hand-built view, so they need no engine.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Event, PlayerView } from '../types';
import { missionText } from '../missions/catalog';
import { useGame } from '../store';
import { heldMoment, momentsForTurn, planMoments, type Moment } from './moments';
import { CelebrationProvider, MomentLane } from './MomentLane';
import { VpTakeover } from './VpTakeover';
import { vpNext } from './vpCards';
import { vpLostWith } from './alarms';
import { missionScored, victoryView } from '../test/victoryView';

/** The view after the mission scored: 4 VP. */
const after = (vp: [number, number, number] = [4, 5, 6]) => victoryView({ vp });

describe('a victory point gained', () => {
  it('a mission becomes a held takeover that says its name, its city and the new count', () => {
    const [m] = momentsForTurn([missionScored()], 0, null, after());
    expect(heldMoment(m)).toBe(true);
    expect(m.vp).toMatchObject({ amount: 1, total: 4, target: 10, keep: 'Kept for good. Nobody can take it.', teammate: null });
    expect(m.vp!.name).toBe(missionText('Rome', 2, 2)!.name);
    // Your piece stands on the new count.
    expect(m.vp!.track[4].pieces.map((p) => p.id)).toContain(0);
  });

  it('names the nearest rival capital as the next point after a capital taken', () => {
    expect(vpNext(victoryView())!.eyebrow).toBe('Rival capitals');
  });

  it('several points in one turn play one after another, first, counting up, and are never folded away', () => {
    const view = after([5, 5, 6]);
    const captured: Event = { type: 'CapitalTaken', captor: 0, capital: 9, name: 'Athens' };
    const noise: Event[] = Array.from({ length: 5 }, (_, i): Event => ({ type: 'CityFounded', city: 20 + i, owner: 0, name: `Town ${i}`, at: { q: i, r: 0 } }));
    const moments = momentsForTurn([...noise, missionScored(), captured], 0, null, view);
    const { shown, collapsed } = planMoments(moments);
    expect(shown.slice(0, 2).map((m) => [m.vp?.name, m.vp?.total])).toEqual([[missionText('Rome', 2, 2)!.name, 4], ['Athens', 5]]);
    expect(shown[1].vp).toMatchObject({ amount: 1, keep: 'Held, not kept. Lose Athens and you lose the point.' });
    expect(shown[1].vp!.how).toBe('You took Athens, a rival’s original capital.');
    expect(collapsed.some((m) => m.vp)).toBe(false);
    expect(shown.filter((m) => !m.vp)).toHaveLength(3);
  });

  it('a rise in the score that no event explains still gets a takeover, but only across a real turn', () => {
    const before = victoryView({ turn: 117, vp: [3, 5, 6] });
    const [m] = momentsForTurn([], 0, before, victoryView({ vp: [4, 5, 6] }));
    expect(m.vp).toMatchObject({ amount: 1, total: 4, name: 'VP scored' });
    expect(m.vp!.how).toContain('The Victory race lists every point you have.');
    expect(momentsForTurn([], 0, victoryView({ vp: [3, 5, 6] }), victoryView({ vp: [4, 5, 6] }))).toEqual([]);
    // A point the events explain is not told twice.
    expect(momentsForTurn([missionScored()], 0, before, after()).filter((x) => x.vp)).toHaveLength(1);
  });

  it('a teammate’s point is told too, in their name, and counts for the team', () => {
    const view = after();
    view.players[1].team = 0;
    view.standings = [{ team: 0, members: [0, 1], vp: 9, target: 14, victory_hold: null }, view.standings[2]] as PlayerView['standings'];
    const [m] = momentsForTurn([missionScored({ player: 1 })], 0, null, view);
    expect(m.vp).toMatchObject({ amount: 1, total: 9, target: 14, teammate: 'Bo' });
  });

  it('a rival’s mission is not your takeover', () => {
    expect(momentsForTurn([missionScored({ player: 2 })], 0, null, after())).toEqual([]);
  });
});

describe('a victory point lost', () => {
  it('a held rival capital retaken is a sober card that says the point went with it, and is never folded away', () => {
    const view = victoryView({ vp: [3, 5, 6] });
    const events: Event[] = [
      ...Array.from({ length: 4 }, (_, i): Event => ({ type: 'CityFounded', city: 20 + i, owner: 0, name: `Town ${i}`, at: { q: i, r: 0 } })),
      { type: 'CityCaptured', city: 9, from: 0, to: 2 }, { type: 'CapitalLost', player: 0, capital: 9, name: 'Athens' },
    ];
    const moments = momentsForTurn(events, 0, null, view);
    const lost = moments.find((m) => m.vpLost)!;
    expect(lost).toMatchObject({ vpLost: 1, loss: true, kicker: 'A loss' });
    expect(lost.effect.startsWith('−1 VP · Taken by')).toBe(true);
    expect(lost.details).toEqual(['It was a rival capital you held. Retake it and the point returns.']);
    expect(heldMoment(lost)).toBe(false);
    expect(planMoments(moments).shown).toContain(lost);
    expect(vpLostWith(events, 9, 0)).toBe('You lose 1 VP: it was a rival capital you held. Retake the city and the point returns.');
    expect(vpLostWith([events[4]], 9, 0)).toBeNull();
  });
});

describe('the takeover on screen', () => {
  let host: HTMLElement, root: Root;
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    useGame.setState(useGame.getInitialState(), true);
    host = document.body.appendChild(document.createElement('div'));
    root = createRoot(host);
  });
  afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });
  const moment = (): Moment => momentsForTurn([missionScored()], 0, null, after())[0];

  it('says VP scored, +1, how, the count and the mission’s painting, with one primary that continues', () => {
    const dismiss = vi.fn();
    act(() => root.render(<VpTakeover moment={moment()} dismiss={dismiss} />));
    const el = host.querySelector('[data-testid="vp-takeover"]')!;
    expect(el.getAttribute('role')).toBe('dialog');
    expect(el.querySelector('.vp-kicker')!.textContent).toBe('VP scored');
    expect(el.querySelector('.vp-seal')!.textContent).toBe('+1');
    expect(el.querySelector('[data-testid="vp-total"]')!.textContent).toBe('4 of 10 to win');
    expect(el.querySelector('[data-testid="vp-how"]')!.textContent).toBe('You completed this mission in Mediolanum.');
    expect(el.querySelector('[data-testid="vp-mission"]')).not.toBeNull();
    expect(el.querySelector('[data-testid="vp-next"]')).toBeNull();
    expect(el.querySelector('.vp-track li.mine')!.getAttribute('data-vp')).toBe('4');
    expect(el.textContent).not.toContain('First to');
    const buttons = el.querySelectorAll('button');
    expect(buttons).toHaveLength(1);
    expect(buttons[0].textContent).toContain('Continue');
    expect(document.activeElement).toBe(buttons[0]);
    act(() => buttons[0].click());
    expect(dismiss).toHaveBeenCalledTimes(1);
  });

  it('plays in the moment lane, waits for the player, and Return closes it', () => {
    const view = after();
    const events = [missionScored()];
    useGame.setState({ seat: 0, views: [view], report: { turn: view.turn, lines: [[]], events: [events], hash: '', moments: [momentsForTurn(events, 0, null, view)], alarms: [[]] } } as never);
    vi.useFakeTimers();
    act(() => root.render(<CelebrationProvider><MomentLane /></CelebrationProvider>));
    expect(host.querySelector('[data-testid="vp-takeover"]')).not.toBeNull();
    // It never times out, and a click elsewhere leaves it up.
    act(() => { vi.advanceTimersByTime(60_000); });
    act(() => { document.body.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true })); });
    expect(host.querySelector('[data-testid="vp-takeover"]')).not.toBeNull();
    act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })); });
    expect(host.querySelector('[data-testid="vp-takeover"]')).toBeNull();
    vi.useRealTimers();
  });
});
