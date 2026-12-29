// @vitest-environment happy-dom
import { useMissionsUi } from '../missions/state';
import { act, StrictMode } from 'react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CelebrationProvider, CounterDelta, MomentLane, momentPresentation } from './MomentLane';
import PhoneMoment from '../mobile/moments/PhoneMoment';
import { celebrationFixture, unlockCelebrationFixture } from '../test/celebrationFixture';
import { useGame } from '../store';
import { SeatBar } from '../ui/SeatBar';
import { TurnReport } from '../ui/TurnReport';
import { cancelFeedback } from '../feel';

let root: Root, host: HTMLDivElement;
/** Is the window up to 800 px tall, where the report waits for every card (#2535)? */
let short = false;
beforeEach(async () => {
  short = false;
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: short && query === '(max-height: 800px)', addEventListener() {}, removeEventListener() {} }));
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  document.body.innerHTML = '';
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  vi.useFakeTimers();
  await celebrationFixture('notable', 5);
});
afterEach(() => {
  act(() => root.unmount());
  cancelFeedback();
  useGame.setState(useGame.getInitialState(), true);
  vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals();
});
function render() {
  act(() => root.render(<StrictMode><CelebrationProvider><MomentLane /><CounterDelta counter="gold" /><SeatBar /><TurnReport /></CelebrationProvider></StrictMode>));
}
const card = () => host.querySelector('.moment-card');
const click = (selector: string) => act(() => host.querySelector<HTMLButtonElement>(selector)!.click());

it('auto-dismisses on schedule, never plays a fourth card, and removes the overflow chip', () => {
  render(); expect(card()).not.toBeNull();
  expect(host.querySelector('.moment-more')?.textContent).toContain('+2 more');
  act(() => vi.advanceTimersByTime(3499)); expect(card()).not.toBeNull();
  act(() => vi.advanceTimersByTime(1)); expect(card()).not.toBeNull();
  act(() => vi.advanceTimersByTime(3500)); expect(card()).not.toBeNull();
  act(() => vi.advanceTimersByTime(3500)); expect(card()).toBeNull();
  expect(host.querySelector('.moment-more')).toBeNull();
});

it('a pointer on End Turn interrupts the story and still resolves the real next turn', async () => {
  render();
  const endTurn = host.querySelector<HTMLButtonElement>('.touch-turn-controls .primary')!;
  expect(endTurn.disabled).toBe(false); expect(card()).not.toBeNull();
  await act(async () => {
    const pointer = new PointerEvent('pointerdown', { bubbles: true, cancelable: true });
    expect(endTurn.dispatchEvent(pointer)).toBe(true);
    expect(pointer.defaultPrevented).toBe(false);
    endTurn.click();
    await vi.advanceTimersByTimeAsync(0);
  });
  // With decisions pending, End Turn asks once (B1); confirming resolves the turn.
  await act(async () => {
    [...host.querySelectorAll<HTMLButtonElement>('dialog.end-turn-confirmation button')].find((b) => b.textContent === 'End turn anyway')!.click();
    await vi.advanceTimersByTimeAsync(200);
  });
  expect(useGame.getState().views![0].turn).toBe(3);
  expect(host.textContent).not.toContain('The buried hoard');
});

it('a viewer or session change discards the old private reward before the next timer', () => {
  render(); expect(card()).not.toBeNull();
  const view = useGame.getState().views![0];
  act(() => useGame.setState({ report: null, views: [{ ...view, me: 2, team: 2 }] }));
  expect(card()).toBeNull();
  act(() => vi.advanceTimersByTime(10000)); expect(card()).toBeNull();
});

it('Escape and background taps cancel all queued cards without taking keyboard focus', () => {
  const opener = document.body.appendChild(document.createElement('button')); opener.focus();
  render(); expect(document.activeElement).toBe(opener);
  const escape = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  act(() => window.dispatchEvent(escape));
  expect(card()).toBeNull();
  // Consumed, so the game's Escape does not also close the report the story was holding.
  expect(escape.defaultPrevented).toBe(true);
  act(() => vi.advanceTimersByTime(20000)); expect(card()).toBeNull();
  expect(document.activeElement).toBe(opener);
});

it('opens collapsed discoveries during the sequence and removes every queued card', () => {
  render(); click('.moment-more');
  expect(card()).toBeNull();
  expect(host.querySelector('.moment-more')).toBeNull();
  expect(useGame.getState()).toMatchObject({ reportOpen: true, reportFocus: 'discoveries' });
  expect(host.querySelector('.report')).not.toBeNull();
});

it('holds the report for only the first card, while the later cards and overflow continue', () => {
  useGame.setState({ reportOpen: true });
  render();
  expect(host.querySelector('.report')).toBeNull();
  act(() => vi.advanceTimersByTime(3499));
  expect(host.querySelector('.report')).toBeNull();
  act(() => vi.advanceTimersByTime(1));
  expect(host.querySelector('.report')).not.toBeNull();
  expect(card()).not.toBeNull();
  expect(host.querySelector('.moment-more')).not.toBeNull();
  act(() => vi.advanceTimersByTime(3500));
  expect(card()).not.toBeNull();
  expect(host.querySelector('.report')).not.toBeNull();
  act(() => vi.advanceTimersByTime(3500));
  expect(card()).toBeNull();
  expect(host.querySelector('.moment-more')).toBeNull();
  expect(host.querySelector('.report')).not.toBeNull();
});

it('in a short window the report waits for every card, not only the first (#2535)', () => {
  short = true;
  useGame.setState({ reportOpen: true });
  render();
  for (let shown = 0; shown < 3; shown++) {
    expect(card()).not.toBeNull();
    expect(host.querySelector('.report')).toBeNull();
    act(() => vi.advanceTimersByTime(3500));
  }
  expect(card()).toBeNull();
  expect(host.querySelector('.report')).not.toBeNull();
});

it.each([['game mobile-game', false], ['game', true]])('a press on the map under "%s" ends the cards; the due report stays: %s (#2535)', (shell, stays) => {
  useGame.setState({ reportOpen: true });
  render();
  const game = document.body.appendChild(document.createElement('div'));
  game.className = shell;
  const map = game.appendChild(document.createElement('div'));
  map.setAttribute('data-game-map', '');
  act(() => { map.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true })); });
  game.remove();
  expect(card()).toBeNull();
  expect(useGame.getState().reportOpen).toBe(stays);
});

it('Turn report pressed while a card holds the report back opens it and ends the cards (#2535)', () => {
  useGame.setState({ reportOpen: true });
  render();
  expect(host.querySelector('.report')).toBeNull();
  // Its name says what the press does: nothing is open yet.
  expect(host.querySelector('.last-turn')!.getAttribute('title')).toBe('Open the turn report (L)');
  click('.last-turn');
  expect(card()).toBeNull();
  expect(host.querySelector('.report')).not.toBeNull();
  click('.last-turn');
  expect(host.querySelector('.report')).toBeNull();
});

it.each(['button', 'L'])('%s under a card that waits for the player keeps the card and the waiting report (#2535)', async (way) => {
  await unlockCelebrationFixture();
  useGame.setState({ reportOpen: true });
  render();
  expect(card()).not.toBeNull();
  if (way === 'button') click('.last-turn');
  else act(() => void document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'l', bubbles: true, cancelable: true })));
  expect(card()).not.toBeNull();
  expect(useGame.getState().reportOpen).toBe(true);
  act(() => void window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })));
  expect(card()).toBeNull();
  expect(host.querySelector('.report')).not.toBeNull();
});

it.each(['.moment-effect', '.moment-primary', '.moment-dismiss'])('a tap on %s releases the report immediately without discarding later cards', (selector) => {
  useGame.setState({ reportOpen: true }); render();
  expect(host.querySelector('.report')).toBeNull();
  click(selector);
  expect(host.querySelector('.report')).not.toBeNull();
  expect(card()).not.toBeNull();
});

it('a press on the card leaves the report held until the tap lands (#2535)', () => {
  useGame.setState({ reportOpen: true }); render();
  act(() => void host.querySelector('.moment-primary')!.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true })));
  expect(host.querySelector('.report')).toBeNull();
  click('.moment-primary');
  expect(host.querySelector('.report')).not.toBeNull();
});

it.each(['Escape', 'background'])('%s releases the report and interrupts the sequence', (gesture) => {
  useGame.setState({ reportOpen: true }); render();
  act(() => {
    if (gesture === 'Escape') window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', cancelable: true }));
    else document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true }));
  });
  expect(host.querySelector('.report')).not.toBeNull();
  expect(card()).toBeNull();
});

it('keeps a tapped selection control in place until its click is delivered', () => {
  useGame.setState({ reportOpen: true }); render();
  const action = document.body.appendChild(document.createElement('button'));
  const clicked = vi.fn(); action.addEventListener('click', clicked);
  act(() => action.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })));
  expect(card()).not.toBeNull();
  expect(host.querySelector('.report')).toBeNull();
  act(() => action.click());
  expect(clicked).toHaveBeenCalledOnce();
  expect(card()).toBeNull();
  expect(host.querySelector('.report')).not.toBeNull();
});

it('starts a fresh first-card hold on the next report without reopening a dismissed report', async () => {
  useGame.setState({ reportOpen: true }); render(); click('.moment-dismiss');
  click('.report-head button[aria-label="Close report"]');
  act(() => vi.advanceTimersByTime(10000));
  expect(host.querySelector('.report')).toBeNull();
  await act(async () => { await celebrationFixture('major', 3); useGame.setState({ reportOpen: true }); });
  expect(host.querySelector('.report')).toBeNull();
  act(() => vi.advanceTimersByTime(5000));
  expect(host.querySelector('.report')).not.toBeNull();
  expect(card()).not.toBeNull();
});

it('has one filled primary, Show on map with Return, and never offers an empty details disclosure', async () => {
  await celebrationFixture('legendary'); render();
  expect(host.querySelector('button.moment-effect')).toBeNull();
  expect(host.querySelector('.moment-effect')?.textContent).toContain('Completed in');
  // The turn report is L, not a second button on the card.
  expect([...card()!.querySelectorAll('footer button')].map((b) => b.textContent)).toEqual(['Show on map Return']);
  const focus = useGame.getState().focus;
  click('.moment-primary');
  expect(useGame.getState().focus).not.toBe(focus);
});

it('Return takes the card\'s primary and L opens the turn report it was holding', async () => {
  await celebrationFixture('legendary'); useGame.setState({ reportOpen: false }); render();
  const focus = useGame.getState().focus;
  const press = (key: string) => { const e = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }); act(() => { window.dispatchEvent(e); }); return e; };
  expect(press('Enter').defaultPrevented).toBe(true);
  expect(useGame.getState().focus).not.toBe(focus);
  await celebrationFixture('notable', 3); render();
  expect(card()).not.toBeNull();
  press('l');
  expect(useGame.getState().reportOpen).toBe(true);
  expect(card()).toBeNull();
  expect(host.querySelector('.report')).not.toBeNull();
});

describe('the tech unlock card', () => {
  const unlock = () => host.querySelector('.moment-card.unlock');
  const key = (name: string) => { const event = new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true }); act(() => { window.dispatchEvent(event); }); return event; };
  const buttons = () => [...unlock()!.querySelectorAll('footer button')].map((b) => b.textContent);

  it('waits for the player: no timer ends it, and it names what it unlocks and what to do', async () => {
    await unlockCelebrationFixture(); render();
    expect(unlock()?.textContent).toContain('Bronze Working');
    expect(unlock()?.textContent).toContain('Build a Workshop in any city: +2 Production');
    expect(buttons()[0]).toMatch(/^Show Workshop in .+Return$/);
    act(() => vi.advanceTimersByTime(60_000));
    expect(unlock()).not.toBeNull();
  });

  it('Escape puts it off, and is consumed so the game does not also act on it', async () => {
    await unlockCelebrationFixture(); render();
    expect(key('Escape').defaultPrevented).toBe(true);
    expect(unlock()).toBeNull();
    expect(useGame.getState().selection).toBeNull();
  });

  it('Return opens the city that builds it, is consumed so End Turn does not also fire, and keeps the cards queued behind it', async () => {
    await unlockCelebrationFixture(true, true, 2); render();
    const city = useGame.getState().views![0].cities.find((c) => c.owner === 0)!;
    expect(key('Enter').defaultPrevented).toBe(true);
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
    expect(unlock()).toBeNull();
    expect(useGame.getState().ready[0]).toBe(false);
    // The two ordinary celebrations are still to play, as after Esc.
    expect(card()?.textContent).toContain('The buried hoard');
    act(() => vi.advanceTimersByTime(3500));
    expect(card()?.textContent).toContain('The buried hoard');
  });

  it('with nothing buildable yet and research set the primary is Continue, which only dismisses', async () => {
    await unlockCelebrationFixture(false); render();
    expect(buttons()).toEqual(['Continue Return']);
    key('Enter');
    expect(unlock()).toBeNull();
    expect(useGame.getState().selection).toBeNull();
    expect(useGame.getState().techOpen).toBe(false);
  });

  it('idle research gets a Choose research button beside Later; the building stays primary', async () => {
    await unlockCelebrationFixture(true, false); render();
    expect(unlock()?.textContent).toContain('No research is set.');
    expect(buttons().map((t) => t?.replace(/\s+/g, ' '))).toEqual([expect.stringMatching(/^Show Workshop in .+ Return$/), 'Choose research T', 'Later Esc']);
    act(() => unlock()!.querySelectorAll<HTMLButtonElement>('footer button')[1].click());
    expect(unlock()).toBeNull();
    expect(useGame.getState().techOpen).toBe(true);
    expect(useGame.getState().selection).toBeNull();
  });

  it('idle research with nothing to build makes Choose research the primary on Return', async () => {
    await unlockCelebrationFixture(false, false); render();
    expect(buttons().map((t) => t?.replace(/\s+/g, ' '))).toEqual(['Choose research Return', 'Later Esc']);
    expect(unlock()?.querySelector('.btn.primary')?.textContent).toContain('Choose research');
    key('Enter');
    expect(unlock()).toBeNull();
    expect(useGame.getState().techOpen).toBe(true);
  });

  it.each(['button', 'L', 'automatic'])('after research, keeps only an explicitly requested report (%s, #2535)', async (way) => {
    await unlockCelebrationFixture(false, false);
    useGame.setState({ reportOpen: way !== 'button' });
    render();
    if (way === 'button') click('.last-turn');
    if (way === 'L') key('l');
    expect(host.querySelector('.report')).toBeNull();
    if (way === 'button') click('.moment-card.unlock .btn.primary');
    else key('Enter');
    expect(useGame.getState().techOpen).toBe(true);
    expect(host.querySelector('.report')).toBeNull();
    act(() => useGame.setState({ techOpen: false }));
    expect(!!host.querySelector('.report')).toBe(way !== 'automatic');
    expect(useGame.getState().heldReportRequest).toBeUndefined();
  });

  it.each([false, true])('keeps a request made on the first of two held cards through research (short: %s)', async (isShort) => {
    short = isShort;
    await unlockCelebrationFixture(false, false);
    const report = useGame.getState().report!;
    const first = report.moments![0][0];
    useGame.setState({ report: { ...report, moments: [[first, { ...first, id: 'second-unlock' }]] } });
    render();
    key('l');
    key('Escape');
    expect(unlock()).not.toBeNull();
    expect(!!host.querySelector('.report')).toBe(!isShort);
    key('Enter');
    expect(useGame.getState().techOpen).toBe(true);
    expect(host.querySelector('.report')).toBeNull();
    act(() => useGame.setState({ techOpen: false }));
    expect(host.querySelector('.report')).not.toBeNull();
  });

  it('T takes Choose research even when Show Workshop is primary, keeping the requested report', async () => {
    await unlockCelebrationFixture(true, false); render();
    key('l');
    expect(key('t').defaultPrevented).toBe(true);
    expect(unlock()).toBeNull();
    expect(useGame.getState().techOpen).toBe(true);
    expect(useGame.getState().selection).toBeNull();
    expect(host.querySelector('.report')).toBeNull();
    act(() => useGame.setState({ techOpen: false }));
    expect(host.querySelector('.report')).not.toBeNull();
  });

  it('only its own controls close it: not a click or drag elsewhere, nor an opened report', async () => {
    await unlockCelebrationFixture(true, true, 1); render();
    const endTurn = host.querySelector<HTMLButtonElement>('.touch-turn-controls .primary')!;
    act(() => { endTurn.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true })); });
    act(() => { document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true })); document.body.click(); });
    act(() => { window.dispatchEvent(new PointerEvent('pointermove', { bubbles: true })); });
    expect(unlock()).not.toBeNull();
    // The report stays held behind it until the card is dealt with.
    useGame.setState({ reportOpen: true });
    expect(host.querySelector('.report')).toBeNull();
    key('Escape');
    expect(unlock()).toBeNull();
    expect(host.querySelector('.report')).not.toBeNull();
  });

  it('can be reopened from the report line, plays alone, and leaves the turn’s own story alone', async () => {
    await unlockCelebrationFixture(true, true, 1); render();
    key('Escape');
    act(() => vi.advanceTimersByTime(20_000));
    expect(card()).toBeNull();
    act(() => useGame.getState().reopenUnlock('BronzeWorking'));
    expect(unlock()?.textContent).toContain('Bronze Working');
    key('Escape');
    expect(card()).toBeNull();
    expect(useGame.getState().unlockReopen).toBeNull();
    act(() => vi.advanceTimersByTime(20_000));
    expect(card()).toBeNull();
    act(() => useGame.getState().reopenUnlock('BronzeWorking'));
    expect(unlock()).not.toBeNull();
  });

  it('research picked while it waits behind the research screen drops Choose research, so Return does not reopen it', async () => {
    await unlockCelebrationFixture(false, false); render();
    const dialog = document.body.appendChild(document.createElement('dialog'));
    await act(async () => { dialog.setAttribute('open', ''); await Promise.resolve(); });
    expect(unlock()).toBeNull();
    const tech = useGame.getState().views![0].research.available[0].tech;
    act(() => useGame.setState({ orders: [[{ type: 'SetResearchQueue', techs: [tech] }]] }));
    await act(async () => { dialog.removeAttribute('open'); await Promise.resolve(); });
    dialog.remove();
    expect(unlock()?.textContent).not.toContain('No research is set.');
    expect(buttons()).toEqual(['Continue Return']);
    key('Enter');
    expect(unlock()).toBeNull();
    expect(useGame.getState().techOpen).toBe(false);
  });

  it('waits out an open dialog instead of hiding behind it, and Esc is left to the dialog', async () => {
    await unlockCelebrationFixture(); render();
    const dialog = document.body.appendChild(document.createElement('dialog'));
    await act(async () => { dialog.setAttribute('open', ''); await Promise.resolve(); });
    expect(unlock()).toBeNull();
    expect(key('Escape').defaultPrevented).toBe(false);
    expect(key('Enter').defaultPrevented).toBe(false);
    await act(async () => { dialog.removeAttribute('open'); await Promise.resolve(); });
    expect(unlock()).not.toBeNull();
    dialog.remove();
  });

  it('waits while a city is chosen for a mission, and leaves Return and Esc to the picker (#3430)', async () => {
    await unlockCelebrationFixture(); render();
    act(() => useMissionsUi.setState({ picking: { chapter: 1, route: 1 } }));
    expect(unlock()).toBeNull();
    expect(key('Escape').defaultPrevented).toBe(false);
    expect(key('Enter').defaultPrevented).toBe(false);
    act(() => useMissionsUi.setState({ picking: null }));
    expect(unlock()).not.toBeNull();
  });
});

describe('the Losses card (#2097)', () => {
  const losses = () => host.querySelector('[data-testid="losses-card"]');
  it('stands beside the story until closed: no timer, no Return key, Show on map to the first loss', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    const events = await lossesCelebrationFixture();
    render();
    // It waits for the strikes to land on the map, so it never covers them.
    expect(losses()).toBeNull();
    act(() => vi.advanceTimersByTime(10000));
    expect(losses()?.querySelector('.moment-kicker')).toBeNull();
    expect(losses()?.textContent).toMatch(/^Lost /);
    // Once it is on screen (a frame later) the map glides the first loss clear of it, so it never covers its own label.
    act(() => vi.advanceTimersByTime(20));
    const firstLoss = events.find((e) => e.type === 'UnitDestroyed') as Extract<typeof events[number], { type: 'UnitDestroyed' }>;
    expect(useGame.getState().focus).toMatchObject({ hex: firstLoss.at, clear: true });
    expect(host.querySelector('[data-testid="losses-card"] footer .btn')?.textContent).toBe('Show losses on map');
    act(() => vi.advanceTimersByTime(60000)); expect(losses()).not.toBeNull();
    const enter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
    act(() => window.dispatchEvent(enter)); expect(losses()).not.toBeNull();
    expect(host.querySelectorAll('.losses-list button')).toHaveLength(2);
    click('[data-testid="losses-card"] footer .btn');
    const first = events.find((e) => e.type === 'UnitDestroyed') as Extract<typeof events[number], { type: 'UnitDestroyed' }>;
    expect(useGame.getState().focus).toMatchObject({ hex: first.at, clear: true });
    // It replays that fight (#2097 Part 2), stepping aside meanwhile.
    expect(losses()).toBeNull();
    act(() => vi.advanceTimersByTime(10000));
    expect(losses()).not.toBeNull();
    // Opening the turn report, which repeats every loss, tucks the card away until it closes.
    act(() => useGame.setState({ reportOpen: true }));
    expect(losses()).toBeNull();
    expect(host.querySelector('.report-group[data-category="losses"]')).not.toBeNull();
    act(() => useGame.setState({ reportOpen: false }));
    expect(losses()).not.toBeNull();
    click('[data-testid="losses-card"] .moment-dismiss');
    expect(losses()).toBeNull();
  });

  it('at a second turn it never shows before the fights, and moves the camera only once it is back on screen', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    const { useLossesShown } = await import('./LossesCard');
    await lossesCelebrationFixture();
    const next = useGame.getState();
    const report = next.report!, anim = next.anim!;
    // Last turn: no losses, its playback long over; the card stays mounted into the next turn.
    act(() => useGame.setState({ report: { ...report, hash: 'last-turn', events: [[]], moments: [[]], lines: [[]] }, anim: { ...anim, start: performance.now() - 1e6 } }));
    render();
    act(() => vi.advanceTimersByTime(100));
    expect(losses()).toBeNull();
    const shownLog: boolean[] = [];
    const unShown = useLossesShown.subscribe((s) => shownLog.push(s.shown));
    const moves: boolean[] = [];
    const unFocus = useGame.subscribe((s, prev) => { if (s.focus !== prev.focus) moves.push(!!losses()); });
    const seen: boolean[] = [];
    const observer = new MutationObserver(() => seen.push(!!losses()));
    observer.observe(host, { subtree: true, childList: true });
    // This turn: losses, and the strikes play first.
    act(() => useGame.setState({ report, anim: { ...anim, start: performance.now() } }));
    await act(async () => { await Promise.resolve(); });
    expect(losses()).toBeNull();
    expect(seen.some(Boolean)).toBe(false);
    // Held from the first render (the advisor stands down for the fights and the card to come), never shown on screen.
    expect(shownLog.every(Boolean)).toBe(true);
    expect(moves).toEqual([]);
    act(() => vi.advanceTimersByTime(anim.plan!.total - 50));
    expect(losses()).toBeNull();
    expect(moves).toEqual([]);
    act(() => vi.advanceTimersByTime(200));
    expect(losses()).not.toBeNull();
    // The camera moves a frame later, with the card on screen, so the first loss is cleared of it.
    act(() => vi.advanceTimersByTime(50));
    expect(moves).toEqual([true]);
    const firstLoss = report.events[0]!.find((e) => e.type === 'UnitDestroyed') as Extract<typeof report.events[number][number], { type: 'UnitDestroyed' }>;
    expect(useGame.getState().focus).toMatchObject({ hex: firstLoss.at, clear: true });
    observer.disconnect(); unShown(); unFocus();
  });

  it('the advisor stands down while it shows, and comes back once it is closed (advisor on, its default)', async () => {
    vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    const { Advisor } = await import('../ui/Advisor');
    const { EMPTY_TURN_SCOPE, useAdvisor } = await import('../ui/advisorModel');
    await lossesCelebrationFixture();
    act(() => useAdvisor.setState({ enabled: true, seen: [], turnSkipped: EMPTY_TURN_SCOPE }));
    act(() => root.render(<StrictMode><CelebrationProvider><MomentLane /><Advisor /></CelebrationProvider></StrictMode>));
    const advisor = () => host.querySelector('[data-testid="advisor"]');
    // No gap: not while the fights play, nor between the last beat and the card (#2119 advisor review).
    const plan = useGame.getState().anim!.plan!;
    let at = 0;
    for (const t of [10, plan.queue!.end + 10, plan.total - 10]) {
      act(() => vi.advanceTimersByTime(t - at));
      at = t;
      expect(advisor()).toBeNull();
      expect(losses()).toBeNull();
    }
    act(() => vi.advanceTimersByTime(10000));
    expect(losses()).not.toBeNull();
    expect(advisor()).toBeNull();
    click('[data-testid="losses-card"] .moment-dismiss');
    expect(losses()).toBeNull();
    expect(advisor()).not.toBeNull();
  });

  it('waits for the whole queue of your fights, and a loss replays its fight, then the card comes back (#2097 Part 2)', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture();
    const plan = useGame.getState().anim!.plan!;
    const q = plan.queue!;
    expect(q.beats.length).toBeGreaterThan(0);
    render();
    // Not before the last beat has played: the card never covers a fight still to come, nor stacks on the playback strip.
    act(() => vi.advanceTimersByTime(q.end - 50));
    expect(losses()).toBeNull();
    act(() => vi.advanceTimersByTime(plan.total - q.end + 100));
    expect(losses()).not.toBeNull();
    // A loss replays its own fight; the card steps aside for it and returns when it is over.
    click('.losses-list button');
    const replay = useGame.getState().anim!.plan!;
    expect(replay.queue!.replay).toBe(true);
    expect(losses()).toBeNull();
    act(() => vi.advanceTimersByTime(replay.total + 100));
    expect(losses()).not.toBeNull();
    // Show losses on map replays the first loss's fight too.
    click('[data-testid="losses-card"] footer .btn');
    expect(useGame.getState().anim!.plan!.queue!.replay).toBe(true);
  });

  it('is one strip under a timed story card, never a second card stacked below it', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture();
    // A timed card in the turn's story alongside the losses.
    const s = useGame.getState();
    const report = s.report!;
    const view = s.views![0];
    const city = view.cities.find((c) => c.owner === 0)!;
    const { momentsForTurn } = await import('./moments');
    const ruin = { type: 'RuinExplored', unit: 2, owner: 0, at: city.pos, reward: { kind: 'Gold', amount: 40, balance: 80, affordable: null } } as const;
    act(() => useGame.setState({ anim: null, report: { ...report, moments: [[...report.moments![0], ...momentsForTurn([ruin], 0, null, view)]] } }));
    render();
    expect(card()).not.toBeNull();
    expect(host.querySelector('.losses-strip')?.textContent).toContain('Show losses on map');
    expect(host.querySelector('.losses-card')).toBeNull();
    // Its button replays the first loss's fight (#2097 Part 2); the strip steps aside meanwhile, never stacking on the playback strip.
    click('.losses-strip .btn');
    expect(useGame.getState().anim!.plan!.queue!.replay).toBe(true);
    expect(host.querySelector('.losses-strip')).toBeNull();
    act(() => useGame.setState({ anim: null }));
    act(() => vi.advanceTimersByTime(4000));
    expect(host.querySelector('.losses-card')).not.toBeNull();
  });

  it('the turn\'s story waits for your fights, then comes with the losses as one strip under it (UI review of #2119)', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture({ story: true });
    const plan = useGame.getState().anim!.plan!;
    const q = plan.queue!;
    render();
    // No timed card covers the map while a fight plays, and the report stays held for the story to come.
    for (const t of [10, q.end - 50]) {
      act(() => vi.advanceTimersByTime(t - (t === 10 ? 0 : 10)));
      expect(card()).toBeNull();
    }
    // Asking for the report while they play keeps it waiting; a second press never cancels it (#2535).
    click('.last-turn');
    act(() => void document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'l', bubbles: true, cancelable: true })));
    expect(useGame.getState().reportOpen).toBe(true);
    expect(host.querySelector('.report')).toBeNull();
    // Nor when an alarm waits behind the fights as well.
    const told = useGame.getState().report!;
    act(() => useGame.setState({ report: { ...told, alarms: [[{ events: [] } as never]] } }));
    click('.last-turn');
    act(() => void document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'l', bubbles: true, cancelable: true })));
    expect(useGame.getState().reportOpen).toBe(true);
    expect(host.querySelector('.report')).toBeNull();
    act(() => useGame.setState({ report: told, reportOpen: false }));
    act(() => vi.advanceTimersByTime(plan.total - q.end + 100));
    expect(card()?.textContent).toContain('The buried hoard');
    expect(host.querySelector('.losses-strip')).not.toBeNull();
    const chip = () => host.querySelector('[data-celebrate-delta="gold"]');
    expect(chip()).not.toBeNull();
    // A replay from the strip: the story card steps aside for the fight, then the same card comes back for its full time.
    act(() => vi.advanceTimersByTime(3000));
    click('.losses-strip .btn');
    const replay = useGame.getState().anim!.plan!;
    expect(replay.queue!.replay).toBe(true);
    expect(card()).toBeNull();
    act(() => vi.advanceTimersByTime(replay.queue!.end - 50));
    expect(card()).toBeNull();
    act(() => vi.advanceTimersByTime(replay.total - replay.queue!.end + 100));
    expect(card()?.textContent).toContain('The buried hoard');
    // Its Gold chip played once already.
    expect(chip()).toBeNull();
    act(() => vi.advanceTimersByTime(4000));
    expect(card()?.textContent).toContain('The buried hoard');
    // Skipping the replay brings it back at once.
    click('.losses-strip .btn');
    expect(card()).toBeNull();
    click('.fight-strip-skip');
    expect(card()?.textContent).toContain('The buried hoard');
  });

  it('a story first reached during a replay still shows its Gold chip when it appears', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture({ story: true });
    const anim = useGame.getState().anim!, plan = anim.plan!;
    useGame.setState({ anim: { ...anim, plan: { ...plan, queue: { ...plan.queue!, replay: true } } } });
    render();
    expect(card()).toBeNull();
    act(() => vi.advanceTimersByTime(plan.total + 100));
    expect(card()?.textContent).toContain('The buried hoard');
    expect(host.querySelector('[data-celebrate-delta="gold"]')).not.toBeNull();
  });

  it.each(['report', 'map'] as const)('a story stepped aside for a replay does not come back once you open the %s', async (what) => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture({ story: true });
    render();
    act(() => vi.advanceTimersByTime(useGame.getState().anim!.plan!.total + 100));
    expect(card()?.textContent).toContain('The buried hoard');
    click('.losses-strip .btn');
    const replay = useGame.getState().anim!.plan!;
    expect(card()).toBeNull();
    act(() => { what === 'report' ? window.dispatchEvent(new KeyboardEvent('keydown', { key: 'l', bubbles: true, cancelable: true }))
      : document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); });
    expect(useGame.getState().reportOpen).toBe(what === 'report');
    act(() => vi.advanceTimersByTime(replay.total + 100));
    expect(host.querySelector('.moment-card:not(.losses-card)')).toBeNull();
  });

  it('a story stepped aside for a replay does not come back once Return takes you on, and Return still reaches the game', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture({ story: true });
    render();
    act(() => vi.advanceTimersByTime(useGame.getState().anim!.plan!.total + 100));
    click('.losses-strip .btn');
    const replay = useGame.getState().anim!.plan!;
    expect(card()).toBeNull();
    const enter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
    act(() => { window.dispatchEvent(enter); });
    expect(enter.defaultPrevented).toBe(false);
    act(() => vi.advanceTimersByTime(replay.total + 100));
    expect(host.querySelector('.moment-card:not(.losses-card)')).toBeNull();
  });

  it('Return on the fight strip\'s Skip only skips: the story card comes back', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture({ story: true });
    render();
    act(() => vi.advanceTimersByTime(useGame.getState().anim!.plan!.total + 100));
    click('.losses-strip .btn');
    act(() => vi.advanceTimersByTime(50));
    const skip = host.querySelector<HTMLButtonElement>('.fight-strip-skip')!;
    act(() => { skip.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })); skip.click(); });
    expect(card()?.textContent).toContain('The buried hoard');
  });

  it('Esc pressed twice to skip a replay leaves the story card that came back; a later Esc closes it', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture({ story: true });
    render();
    act(() => vi.advanceTimersByTime(useGame.getState().anim!.plan!.total + 100));
    click('.losses-strip .btn');
    const esc = (init: KeyboardEventInit = {}) => act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true, ...init })); });
    // The first Esc is the fight's (the map skips it); the card is back, and the second press 100 ms on is not for it.
    esc();
    act(() => useGame.getState().skipFights());
    expect(card()?.textContent).toContain('The buried hoard');
    act(() => vi.advanceTimersByTime(100));
    esc();
    expect(card()?.textContent).toContain('The buried hoard');
    // Nor is a key still held down.
    act(() => vi.advanceTimersByTime(600));
    esc({ repeat: true });
    expect(card()?.textContent).toContain('The buried hoard');
    esc();
    expect(host.querySelector('.moment-card:not(.losses-card)')).toBeNull();
  });

  it('after a replay the losses strip comes back with the story card, not after the fight\'s last marks fade', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture({ story: true });
    render();
    act(() => vi.advanceTimersByTime(useGame.getState().anim!.plan!.total + 100));
    click('.losses-strip .btn');
    const replay = useGame.getState().anim!.plan!;
    expect(replay.total).toBeGreaterThan(replay.queue!.end + 100);
    expect(host.querySelector('.losses-strip')).toBeNull();
    act(() => vi.advanceTimersByTime(replay.queue!.end + 50));
    expect(card()?.textContent).toContain('The buried hoard');
    expect(host.querySelector('.losses-strip')).not.toBeNull();
  });

  it('a skipped queue lets the story start at once', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture({ story: true });
    render();
    act(() => vi.advanceTimersByTime(10));
    expect(card()).toBeNull();
    act(() => useGame.getState().skipFights());
    expect(card()?.textContent).toContain('The buried hoard');
  });

  it('is a short notice in the phone shell that opens the turn report on its losses', async () => {
    const { lossesCelebrationFixture } = await import('../test/celebrationFixture');
    await lossesCelebrationFixture();
    act(() => root.render(<StrictMode><CelebrationProvider><MomentLane phone={{ draws: () => false, Plate: () => null }} /></CelebrationProvider></StrictMode>));
    act(() => vi.advanceTimersByTime(10000));
    expect(losses()).toBeNull();
    const toast = host.querySelector('[data-testid="losses-toast"]')!;
    expect(toast.textContent).toContain('Lost ');
    // Its own classed element (not span:first-of-type), cut only after three lines (#2454).
    const title = toast.querySelector('.losses-toast-title')!;
    expect(title.textContent).toMatch(/^Lost /);
    const css = readFileSync(join(__dirname, 'celebrate.css'), 'utf8');
    const rule = css.match(/\.losses-toast-title \{([^}]*)\}/)?.[1] ?? '';
    expect(rule).toContain('white-space: normal'); expect(rule).toContain('-webkit-line-clamp: 3'); expect(rule).toContain('overflow: hidden');
    expect(css).toMatch(/\.losses-toast \{[^}]*min-height: 40px/);
    expect(css).not.toMatch(/losses-toast-open > span:first-of-type/);
    click('.losses-toast-open');
    expect(useGame.getState()).toMatchObject({ reportOpen: true, reportFocus: 'losses' });
    expect(host.querySelector('[data-testid="losses-toast"]')).toBeNull();
  });
});

describe('celebration lane state machine safety (#3251)', () => {
  it('pauses timed moment auto-advance and ignores clicks inside a modal dialog, returning to the same card and advancing to the next on resume', async () => {
    const report = useGame.getState().report!;
    const cards = report.moments![0].map((m, i) => (
      i === 0 ? { ...m, id: 'story-1', title: 'First Story Card' }
        : i === 1 ? { ...m, id: 'story-2', title: 'Second Story Card' }
        : m
    ));
    useGame.setState({ report: { ...report, moments: [cards] } });
    render();
    expect(card()?.querySelector('h2')?.textContent).toBe('First Story Card');

    const dialog = document.body.appendChild(document.createElement('dialog'));
    const innerAction = dialog.appendChild(document.createElement('button'));
    innerAction.textContent = 'Dialog action';
    const closeBtn = dialog.appendChild(document.createElement('button'));
    closeBtn.textContent = 'Close dialog';
    closeBtn.addEventListener('click', () => { dialog.removeAttribute('open'); dialog.remove(); });
    await act(async () => { dialog.setAttribute('open', ''); await Promise.resolve(); });

    // Clicking a real control inside the open modal must NOT interrupt or discard the timed story.
    act(() => {
      innerAction.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true }));
      innerAction.click();
    });
    expect(card()?.querySelector('h2')?.textContent).toBe('First Story Card');

    // Even well past DURATION.notable (3500ms), the timed card does not expire behind the open dialog.
    act(() => vi.advanceTimersByTime(10_000));
    expect(card()?.querySelector('h2')?.textContent).toBe('First Story Card');

    // Clicking the dialog's Close button closes the modal without discarding the queue; the same card returns.
    await act(async () => {
      closeBtn.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true }));
      closeBtn.click();
      await Promise.resolve();
    });
    expect(card()?.querySelector('h2')?.textContent).toBe('First Story Card');

    // After the dialog closes, the timed card resumes and advances to the distinct second card on schedule.
    act(() => vi.advanceTimersByTime(3499));
    expect(card()?.querySelector('h2')?.textContent).toBe('First Story Card');
    act(() => vi.advanceTimersByTime(1));
    expect(card()?.querySelector('h2')?.textContent).toBe('Second Story Card');
    expect(useGame.getState().reportOpen).toBe(false);
  });

  it('prevents multi-takeover render collisions when a moment has both vp and another held variant', () => {
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue(undefined);
    vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
    const report = useGame.getState().report!;
    const base = report.moments![0][0];
    const fakeVp = { amount: 1, total: 2, target: 10, name: 'Wonder', how: 'You built it.', keep: '', teammate: null, next: null, also: null, hold: null, track: [], ours: [0], scoreVp: null } as never;
    const collision = { ...base, id: 'nw-with-vp', naturalWonder: 'IguazuFalls' as const, vp: fakeVp, title: 'Iguazu Falls' };
    expect(momentPresentation(collision, false, false)).toEqual({ kind: 'wonder', card: collision });

    useGame.setState({ report: { ...report, moments: [[collision]] } });
    render();
    // Only the wonder film/card renders — never VpTakeover alongside it.
    expect(host.querySelector('[data-testid="vp-takeover"]')).toBeNull();
    const skip = host.querySelector<HTMLButtonElement>('.et-skip');
    if (skip) act(() => skip.click());
    expect(host.querySelector('[data-testid="vp-takeover"]')).toBeNull();
    expect(host.querySelector('.moment-world-wonder')).not.toBeNull();
  });

  it('keys consecutive EraUpTakeover moments by card.id so local state resets cleanly', async () => {
    const { eraUpCardFor } = await import('./eraUp');
    const view = useGame.getState().views![0];
    const report = useGame.getState().report!;
    const base = report.moments![0][0];
    const era1 = { ...base, id: 'era-1', tier: 'major' as const, eraUp: eraUpCardFor(view, 0, false) };
    const era2 = { ...base, id: 'era-2', tier: 'major' as const, eraUp: eraUpCardFor(view, 1, true) };
    useGame.setState({ report: { ...report, moments: [[era1, era2]] } });
    render();
    const firstEl = host.querySelector('[data-testid="era-takeover"]');
    expect(firstEl?.getAttribute('data-era')).toBe('0');

    act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
    const secondEl = host.querySelector('[data-testid="era-takeover"]');
    expect(secondEl?.getAttribute('data-era')).toBe('1');
    // Distinct DOM instance confirms remount via key={card.id}.
    expect(secondEl).not.toBe(firstEl);
  });

  it('protects NamingCeremony rename mode even when focus leaves the form', () => {
    const report = useGame.getState().report!;
    const base = report.moments![0][0];
    const namingCard = {
      ...base,
      id: 'naming-1',
      tier: 'major' as const,
      naming: {
        unit: 42,
        kind: 'Spearman' as const,
        faction: 'Rome' as const,
        name: 'First Legion',
        level: 3,
        at: { q: 1, r: 1 },
        air: false,
        deed: 'TookCity' as const,
        place: 'Roma',
        record: { battles: 5, kills: 3, cities: 1 },
      },
    };
    useGame.setState({ report: { ...report, moments: [[namingCard]] } });
    render();
    expect(host.querySelector('[data-testid="naming-ceremony"]')).not.toBeNull();

    // Open rename mode, then move focus outside the <form>.
    act(() => host.querySelector<HTMLButtonElement>('[data-testid="naming-rename"]')!.click());
    expect(host.querySelector('[data-naming-rename]')).not.toBeNull();
    const outside = document.body.appendChild(document.createElement('button'));
    outside.focus();
    expect(document.activeElement).toBe(outside);

    // Enter outside the form must NOT dismiss NamingCeremony.
    const enter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
    act(() => { window.dispatchEvent(enter); });
    expect(enter.defaultPrevented).toBe(true);
    expect(host.querySelector('[data-testid="naming-ceremony"]')).not.toBeNull();
    expect(host.querySelector('[data-naming-rename]')).not.toBeNull();

    // Escape outside the form cancels rename mode without dismissing NamingCeremony.
    const esc = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    act(() => { window.dispatchEvent(esc); });
    expect(esc.defaultPrevented).toBe(true);
    expect(host.querySelector('[data-naming-rename]')).toBeNull();
    expect(host.querySelector('[data-testid="naming-ceremony"]')).not.toBeNull();
    outside.remove();
  });

  it('keeps Wonder race lost refund details visible without lore on desktop and includes the refund on the phone strip (#2650)', () => {
    const report = useGame.getState().report!;
    const base = report.moments![0][0];
    const lost = {
      ...base,
      id: 'wrl-1',
      tier: 'major' as const,
      kicker: 'Wonder race lost',
      title: 'Marib Dam',
      place: 'Thebes',
      effect: 'India completed it first',
      gains: undefined,
      lore: '',
      keepDetails: true as const,
      details: ['You got 70 Gold back, half the 140 Food Thebes had put into it.', 'Choose what Thebes builds next.'],
      loss: true,
      emblem: 'greatwork' as const,
    };
    useGame.setState({ report: { ...report, moments: [[lost]] } });
    render();
    const card = host.querySelector('.moment-card')!;
    expect(card.classList.contains('keep-details')).toBe(true);
    expect(card.querySelector('.moment-lore')).toBeNull();
    expect(card.querySelector('.moment-details')!.textContent).toContain('70 Gold back');
    expect(card.textContent!.match(/completed/gi)?.length).toBe(1);

    // On the phone strip, the refund is shown right after the loss line without styling the refund as a red penalty,
    // and keep-details lifts the 3-line clamp so queued wonder refunds fit at 320x568.
    act(() => root.render(<CelebrationProvider><MomentLane phone={{ draws: () => true, Plate: PhoneMoment }} /></CelebrationProvider>));
    const strip = host.querySelector('[data-testid="moment-strip"]')!;
    expect(strip.classList.contains('keep-details')).toBe(true);
    expect(strip.textContent).toContain('India completed it first.');
    expect(strip.textContent).toContain('You got 70 Gold back, half the 140 Food Thebes had put into it.');
    expect(strip.querySelector('small .m-neg')!.textContent).toBe('India completed it first.');
    const phoneCss = readFileSync(join(__dirname, '../mobile/moments/moments.css'), 'utf8');
    expect(phoneCss).toMatch(/\.m-moment-strip\.keep-details \.m-ms-text small \{[^}]*-webkit-line-clamp:\s*unset/);
  });
});
