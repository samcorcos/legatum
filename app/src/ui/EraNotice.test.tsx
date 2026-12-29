// @vitest-environment happy-dom
// A rival's victory point is a brief banner over the map: who, how, and the new count. It never blocks play.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Event, PlayerView } from '../types';
import { missionText } from '../missions/catalog';
import { useGame } from '../store';
import { missionScored, victoryView } from '../test/victoryView';
import { rivalEraNotices } from '../rivalNotices';
import { useLossesShown } from '../celebrate/LossesCard';
import { EraNotice, rivalPointNotices } from './EraNotice';

const scored: Event = missionScored({ player: 1, chapter: 1, route: 1, name: 'Gergovia' });
/** The Celts at 6 VP after their mission. */
const scoredView = (): PlayerView => victoryView({ vp: [4, 6, 6] });
const celtic = missionText('Celts', 1, 1)!.name;

describe('rivalPointNotices', () => {
  it('says who scored, with which mission and where, and their new count', () => {
    const [n] = rivalPointNotices([scored], scoredView());
    expect(n.title).toBe('A point for the Celts: 6 of 10');
    expect(n.text).toBe(`Mission: ${celtic}, in Gergovia.`);
    expect(n).toMatchObject({ player: 1, faction: 'Celts', unmet: false });
  });

  it('never tells the viewer’s own team’s points', () => {
    expect(rivalPointNotices([{ ...scored, player: 0 } as Event], victoryView())).toEqual([]);
  });

  it('an empire you have not met is not named', () => {
    const view = scoredView();
    view.diplomacy = { ...view.diplomacy, met: [2] } as PlayerView['diplomacy'];
    expect(rivalPointNotices([scored], view)[0]).toMatchObject({ unmet: true, title: 'A point for an unknown empire: 6 of 10' });
  });

  it('on a phone, the race label takes "the" too', () => {
    expect(rivalPointNotices([scored], scoredView(), 1, { labels: true })[0].title.replace(/\u00a0/g, ' ')).toMatch(/^A point for the Celts\b.*: 6 of 10$/);
  });
});

describe('rivalEraNotices', () => {
  const entered: Event = { type: 'EraEntered', player: 1, era: 4, first: false };
  it('names a people with "the"', () => {
    expect(rivalEraNotices([entered], scoredView(), 1)[0].text).toMatch(/^The Celts\b.* entered the Renaissance era$/);
  });
  it('an empire you have not met is not named', () => {
    const view = scoredView();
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
    useLossesShown.setState({ shown: false });
    host = document.body.appendChild(document.createElement('div'));
    root = createRoot(host);
  });
  afterEach(() => { act(() => root.unmount()); host.remove(); vi.useRealTimers(); vi.unstubAllGlobals(); });
  const show = (events: Event[], view = scoredView()) => {
    useGame.setState({ seat: 0, views: [view], report: { turn: view.turn, lines: [[]], events: [events], hash: '', moments: [[]], alarms: [[]] } } as never);
    act(() => root.render(<EraNotice />));
  };
  const banner = () => host.querySelector('[data-testid="point-notice"]');

  it('shows each rival point in turn for a few seconds, then the era notice, and blocks nothing', () => {
    const second: Event = missionScored({ player: 2, chapter: 1, route: 1, name: 'Piraeus' });
    show([scored, second, { type: 'EraEntered', player: 2, era: 4, first: false }]);
    expect(banner()!.getAttribute('role')).toBe('status');
    expect(banner()!.textContent).toContain('A point for the Celts: 6 of 10');
    expect(banner()!.textContent).toContain('1 more to come');
    expect(host.querySelector('[data-testid="era-notice"]')).toBeNull();
    act(() => { vi.advanceTimersByTime(9000); });
    expect(banner()!.textContent).toContain('A point for the Athenians: 6 of 10');
    expect(banner()!.textContent).toContain('in Piraeus.');
    act(() => { vi.advanceTimersByTime(9000); });
    expect(banner()).toBeNull();
    expect(host.querySelector('[data-testid="era-notice"]')!.textContent).toContain('entered the Renaissance era');
  });

  it('waits for the report to close at any width, then runs its full time (#2504)', () => {
    show([scored, { type: 'EraEntered', player: 2, era: 4, first: false }]);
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
    show([scored, { type: 'EraEntered', player: 2, era: 4, first: false }]);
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

  it('waits for the Losses card to close, then runs its full time (#2428)', () => {
    useLossesShown.setState({ shown: true });
    show([scored, { type: 'EraEntered', player: 2, era: 4, first: false }]);
    act(() => { vi.advanceTimersByTime(60_000); });
    expect(banner()).toBeNull();
    expect(host.querySelector('[data-testid="era-notice"]')).toBeNull();
    act(() => useLossesShown.setState({ shown: false }));
    expect(banner()).not.toBeNull();
    act(() => { vi.advanceTimersByTime(8_900); });
    expect(banner()).not.toBeNull();
    act(() => { vi.advanceTimersByTime(200); });
    expect(host.querySelector('[data-testid="era-notice"]')).not.toBeNull();
  });

  it('a click or its close button moves on at once', () => {
    show([scored]);
    act(() => { banner()!.querySelector<HTMLButtonElement>('button[aria-label="Dismiss"]')!.click(); });
    expect(banner()).toBeNull();
  });

  it('shows nothing for a turn with no rival point', () => {
    show([{ ...scored, player: 0 } as Event]);
    expect(banner()).toBeNull();
  });
});
