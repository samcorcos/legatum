// @vitest-environment happy-dom
// A rival's victory point is a brief banner over the map: who, how, and the new count. It never blocks play.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Event, PlayerView } from '../types';
import { useGame } from '../store';
import { ageView } from '../celebrate/ageCardFixture';
import { rivalEraNotices } from '../rivalNotices';
import { EraNotice, rivalPointNotices } from './EraNotice';

const levy: Event = { type: 'EraObjectiveScored', player: 1, era: 3, slot: 0, objective: 'Levy: give up all your Iron for 30 turns', vp: 1, how: 'Gave up all its Iron for 30 turns' };
/** The Celts (6 VP after paying) under a Levy on Iron through turn 147. */
function levied(): PlayerView {
  const view = ageView({ vp: [4, 6, 6] });
  view.eras[1].objectives[0] = { ...view.eras[1].objectives[0], name: 'Levy', objective: { kind: 'Levy' } };
  view.players[1].levy = { until: 147, resources: ['Iron'] };
  return view;
}

describe('rivalPointNotices', () => {
  it('says who paid, what it cost them and their new count, and where the payment leaves them weaker', () => {
    const [n] = rivalPointNotices([levy], levied());
    expect(n.title).toBe('A point for the Celts: 6 of 10');
    expect(n.text).toBe('Levy: gave up all its Iron for 30 turns. Its units that need Iron fight weaker until turn 148.');
    expect(n).toMatchObject({ player: 1, faction: 'Celts', unmet: false });
  });

  it('a 2 VP card says 2 points, and a Tribute has no after-effect to name', () => {
    const view = ageView({ vp: [4, 5, 8] });
    const [n] = rivalPointNotices([{ type: 'EraObjectiveScored', player: 2, era: 3, slot: 0, objective: 'Tribute: pay 1400 Gold', vp: 2, how: 'Paid 1400 Gold' }], view);
    expect(n.title).toBe('2 points for the Athenians: 8 of 10');
    expect(n.text).toBe('Tribute: paid 1400 Gold.');
  });

  it('covers a world wonder and a faction goal, and never the viewer’s own team', () => {
    const view = ageView();
    const notices = rivalPointNotices([
      { type: 'GreatWorkCompleted', player: 2, of: 2, building: 'GreatLibrary', vp: 2, again: false },
      { type: 'FactionGoalCompleted', player: 2, faction: 'Athens', vp: 2 },
      { ...levy, player: 0 } as Event,
      { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'GreatLibrary', vp: 2, again: false },
    ], view);
    expect(notices.map((n) => n.player)).toEqual([2, 2]);
    expect(notices[0].title).toBe('2 points for the Athenians: 6 of 10');
    expect(notices[0].text).toContain('Whoever holds its city has the points.');
    expect(notices[1].text.startsWith('Faction goal: ')).toBe(true);
  });

  it('an empire you have not met is not named', () => {
    const view = levied();
    view.diplomacy = { ...view.diplomacy, met: [2] } as PlayerView['diplomacy'];
    expect(rivalPointNotices([levy], view)[0]).toMatchObject({ unmet: true, title: 'A point for an unknown empire: 6 of 10' });
  });

  it('on a phone, the race label takes "the" too', () => {
    expect(rivalPointNotices([levy], levied(), 1, { labels: true })[0].title.replace(/\u00a0/g, ' ')).toMatch(/^A point for the Celts\b.*: 6 of 10$/);
  });
});

describe('rivalEraNotices', () => {
  const entered: Event = { type: 'EraEntered', player: 1, era: 4, first: false };
  it('names a people with "the"', () => {
    expect(rivalEraNotices([entered], levied(), 1)[0].text).toMatch(/^The Celts\b.* entered the Renaissance era$/);
  });
  it('an empire you have not met is not named', () => {
    const view = levied();
    view.diplomacy = { ...view.diplomacy, met: [2] } as PlayerView['diplomacy'];
    expect(rivalEraNotices([entered], view, 1)[0].text).toBe('An unknown empire entered the Renaissance era');
  });
});

describe('the banner', () => {
  let host: HTMLElement, root: Root;
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    vi.useFakeTimers();
    useGame.setState(useGame.getInitialState(), true);
    host = document.body.appendChild(document.createElement('div'));
    root = createRoot(host);
  });
  afterEach(() => { act(() => root.unmount()); host.remove(); vi.useRealTimers(); vi.unstubAllGlobals(); });
  const show = (events: Event[], view = levied()) => {
    useGame.setState({ seat: 0, views: [view], report: { turn: view.turn, lines: [[]], events: [events], hash: '', moments: [[]], alarms: [[]] } } as never);
    act(() => root.render(<EraNotice />));
  };
  const banner = () => host.querySelector('[data-testid="point-notice"]');

  it('shows each rival point in turn for a few seconds, then the era notice, and blocks nothing', () => {
    const second: Event = { type: 'EraObjectiveScored', player: 2, era: 2, slot: 0, objective: 'Triumph', vp: 1, how: 'Retired 1 unit with 3 promotions' };
    show([levy, second, { type: 'EraEntered', player: 2, era: 4, first: false }]);
    expect(banner()!.getAttribute('role')).toBe('status');
    expect(banner()!.textContent).toContain('A point for the Celts: 6 of 10');
    expect(banner()!.textContent).toContain('1 more to come');
    expect(host.querySelector('[data-testid="era-notice"]')).toBeNull();
    act(() => { vi.advanceTimersByTime(9000); });
    expect(banner()!.textContent).toContain('A point for the Athenians: 6 of 10');
    expect(banner()!.textContent).toContain('Triumph: retired 1 unit with 3 promotions.');
    act(() => { vi.advanceTimersByTime(9000); });
    expect(banner()).toBeNull();
    expect(host.querySelector('[data-testid="era-notice"]')!.textContent).toContain('entered the Renaissance era');
  });

  it('waits for a report in the same column to close, then runs its full time (#2504)', () => {
    vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener() {}, removeEventListener() {} }));
    show([levy, { type: 'EraEntered', player: 2, era: 4, first: false }]);
    act(() => useGame.setState({ reportOpen: true }));
    act(() => { vi.advanceTimersByTime(60_000); });
    expect(banner()).toBeNull();
    expect(host.querySelector('[data-testid="era-notice"]')).toBeNull();
    act(() => useGame.setState({ reportOpen: false }));
    expect(banner()).not.toBeNull();
    act(() => { vi.advanceTimersByTime(8_900); });
    expect(banner()).not.toBeNull();
    act(() => { vi.advanceTimersByTime(200); });
    expect(host.querySelector('[data-testid="era-notice"]')).not.toBeNull();
  });

  it('steps aside while a fight replays, then runs its full time (#2428)', () => {
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
    show([levy, { type: 'EraEntered', player: 2, era: 4, first: false }]);
    expect(banner()).not.toBeNull();
    const beat = { start: 0, lead: 0, gap: 2000 };
    const replay = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan: { queue: { beats: [beat], start: 0, end: 2000, replay: true } }, moments: null };
    act(() => useGame.setState({ anim: replay as never }));
    expect(banner()).toBeNull();
    act(() => { vi.advanceTimersByTime(1_900); });
    expect(banner()).toBeNull();
    expect(host.querySelector('[data-testid="era-notice"]')).toBeNull();
    act(() => { vi.advanceTimersByTime(200); });
    expect(banner()).not.toBeNull();
    act(() => { vi.advanceTimersByTime(8_800); });
    expect(banner()).not.toBeNull();
    // Skipped, the replay is over at once.
    act(() => useGame.setState({ anim: { ...replay, start: performance.now() } as never }));
    expect(banner()).toBeNull();
    act(() => useGame.getState().skipFights());
    expect(banner()).not.toBeNull();
  });

  it('follows a resize while the report stays open (#2504)', () => {
    let narrow = false;
    const changed = new Set<() => void>();
    vi.stubGlobal('matchMedia', () => ({ get matches() { return narrow; }, addEventListener: (_: string, f: () => void) => changed.add(f), removeEventListener: (_: string, f: () => void) => changed.delete(f) }));
    const resize = (to: boolean) => act(() => { narrow = to; changed.forEach((f) => f()); });
    show([levy]);
    act(() => useGame.setState({ reportOpen: true }));
    expect(banner()).not.toBeNull();
    resize(true);
    expect(banner()).toBeNull();
    act(() => { vi.advanceTimersByTime(60_000); });
    resize(false);
    expect(banner()).not.toBeNull();
    act(() => root.render(null));
    expect(changed.size).toBe(0);
  });

  it('a click or its close button moves on at once', () => {
    show([levy]);
    act(() => { banner()!.querySelector<HTMLButtonElement>('button[aria-label="Dismiss"]')!.click(); });
    expect(banner()).toBeNull();
  });

  it('shows nothing for a turn with no rival point', () => {
    show([{ ...levy, player: 0 } as Event]);
    expect(banner()).toBeNull();
  });
});
