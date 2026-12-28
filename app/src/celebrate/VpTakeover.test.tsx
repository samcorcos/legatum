// @vitest-environment happy-dom
// Every victory point the viewer's team gains takes the whole screen once: how many, how it was earned, the new count
// and the next point. These tests use a hand-built view, so they need no engine.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Event, PlayerView } from '../types';
import { useGame } from '../store';
import { heldMoment, momentsForTurn, planMoments, type Moment } from './moments';
import { CelebrationProvider, MomentLane } from './MomentLane';
import { VpTakeover } from './VpTakeover';
import { vpNext } from './vpCards';
import { vpLostWith } from './alarms';
import { ageEra, ageView } from '../test/ageCardFixture';

const paid = (extra: Partial<Extract<Event, { type: 'EraObjectiveScored' }>> = {}): Event =>
  ({ type: 'EraObjectiveScored', player: 0, era: 3, slot: 0, objective: 'Tribute: pay 450 Gold', vp: 1, how: 'Paid 450 Gold', ...extra });
/** The view after paying the Medieval Tribute: 4 VP, 18 Gold left, the Classical Triumph still open. */
const after = (vp: [number, number, number] = [4, 5, 6]) => ageView({ vp, gold: 18, paid: [3] });

describe('a victory point gained', () => {
  it('an Age card paid becomes a held takeover that says the card, what was paid, the new count and the next point', () => {
    const [m] = momentsForTurn([paid()], 0, null, after());
    expect(heldMoment(m)).toBe(true);
    expect(m.kicker).toBe('Age card paid');
    expect(m.vp).toMatchObject({ amount: 1, total: 4, target: 10, name: 'Tribute', how: 'Medieval Age card. You paid 450 Gold.', keep: 'Kept for good. Nobody can take it.', teammate: null });
    expect(m.vp!.next).toMatchObject({ eyebrow: 'Classical Age card', worth: '1 VP', title: 'Triumph', rule: 'Price: 1 unit with 3 promotions.', ready: false });
    // Your piece stands on the new count.
    expect(m.vp!.track[4].pieces.map((p) => p.id)).toContain(0);
  });

  it('a card worth 2 VP says +2', () => {
    const view = ageView({ vp: [6, 5, 6], eras: [ageEra(6, 'Machine Age', 'Tribute', 'Tribute', 'Tribute: pay 1,400 Gold', { price: 'Gold', amount: 1400 }, null)], paid: [6] });
    const [m] = momentsForTurn([paid({ era: 6, vp: 2, how: 'Paid 1,400 Gold' })], 0, null, view);
    expect(m.vp).toMatchObject({ amount: 2, total: 6, name: 'Tribute', how: 'Machine Age card. You paid 1,400 Gold.' });
    expect(m.effect).toBe('+2 VP, kept for good');
  });

  it('several points in one turn play one after another, first, counting up, and are never folded away', () => {
    const view = after([5, 5, 6]);
    const captured: Event = { type: 'CapitalTaken', captor: 0, capital: 9, name: 'Athens' };
    const noise: Event[] = Array.from({ length: 5 }, (_, i): Event => ({ type: 'CityFounded', city: 20 + i, owner: 0, name: `Town ${i}`, at: { q: i, r: 0 } }));
    const moments = momentsForTurn([...noise, paid(), captured], 0, null, view);
    const { shown, collapsed } = planMoments(moments);
    expect(shown.slice(0, 2).map((m) => [m.vp?.name, m.vp?.total])).toEqual([['Tribute', 4], ['Athens', 5]]);
    expect(shown[1].vp).toMatchObject({ amount: 1, keep: 'Held, not kept. Lose Athens and you lose the point.' });
    expect(shown[1].vp!.how).toBe('You took Athens, a rival’s original capital.');
    expect(collapsed.some((m) => m.vp)).toBe(false);
    expect(shown.filter((m) => !m.vp)).toHaveLength(3);
  });

  it('a rise in the score that no event explains still gets a takeover, but only across a real turn', () => {
    const before = ageView({ turn: 117, vp: [3, 5, 6] });
    const [m] = momentsForTurn([], 0, before, ageView({ vp: [4, 5, 6] }));
    expect(m.vp).toMatchObject({ amount: 1, total: 4, name: 'VP scored' });
    expect(m.vp!.how).toContain('The Victory race lists every point you have.');
    expect(momentsForTurn([], 0, ageView({ vp: [3, 5, 6] }), ageView({ vp: [4, 5, 6] }))).toEqual([]);
    // A point the events explain is not told twice.
    expect(momentsForTurn([paid()], 0, before, after()).filter((x) => x.vp)).toHaveLength(1);
  });

  it('a teammate’s point is told too, in their name, and counts for the team', () => {
    const view = after();
    view.players[1].team = 0;
    view.standings = [{ team: 0, members: [0, 1], vp: 9, target: 14, victory_hold: null }, view.standings[2]] as PlayerView['standings'];
    const [m] = momentsForTurn([paid({ player: 1 })], 0, null, view);
    expect(m.vp).toMatchObject({ amount: 1, total: 9, target: 14, teammate: 'Bo', how: 'Medieval Age card. Bo paid 450 Gold.' });
  });

  it('a rival’s Age card is not your takeover', () => {
    expect(momentsForTurn([paid({ player: 2 })], 0, null, after())).toEqual([]);
  });

  it('the next point is a card ready to pay when there is one, else the nearest way to score', () => {
    expect(vpNext(ageView()).next).toMatchObject({ title: 'Tribute', status: 'Ready to pay', ready: true, rule: 'Price: 450 Gold.' });
    const none = vpNext(ageView({ paid: [2, 3] }));
    expect(none.next?.eyebrow).toBe('Rival capitals');
  });
});

describe('a victory point lost', () => {
  it('a held rival capital retaken is a sober card that says the point went with it, and is never folded away', () => {
    const view = ageView({ vp: [3, 5, 6] });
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
  const moment = (): Moment => momentsForTurn([paid()], 0, null, after())[0];

  it('says VP scored, +1, how, the count and the next point, with one primary that continues', () => {
    const dismiss = vi.fn();
    act(() => root.render(<VpTakeover moment={moment()} dismiss={dismiss} />));
    const el = host.querySelector('[data-testid="vp-takeover"]')!;
    expect(el.getAttribute('role')).toBe('dialog');
    expect(el.querySelector('.vp-kicker')!.textContent).toBe('VP scored');
    expect(el.querySelector('.vp-seal')!.textContent).toBe('+1');
    expect(el.querySelector('[data-testid="vp-total"]')!.textContent).toBe('4 of 10 to win');
    expect(el.querySelector('[data-testid="vp-how"]')!.textContent).toBe('Medieval Age card. You paid 450 Gold.');
    expect(el.querySelector('[data-testid="vp-next"]')!.textContent).toContain('Next point');
    expect(el.querySelector('[data-testid="vp-next"]')!.textContent).toContain('Triumph');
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
    const events = [paid()];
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
