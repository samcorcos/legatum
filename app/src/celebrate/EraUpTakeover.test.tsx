// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { withV2 } from '../test/vpV2Fixture';
import type { PlayerView } from '../types';
import { momentsForTurn, type Moment } from './moments';
import { EraUpTakeover } from './EraUpTakeover';
import { eraArt } from './eraArt';
import { eraCinematic, resetEraFilms } from './eraCinematic';
import { useCombatFx } from '../feel/combatFxPreferences';
import { settleResearch } from './researchSettled';

let view: PlayerView;
beforeAll(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  view = client.view(0);
});

let root: Root, host: HTMLDivElement;
beforeEach(() => {
  resetEraFilms();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  document.body.innerHTML = '';
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); vi.unstubAllGlobals(); });

function enter(opts: { first?: boolean; queued?: boolean } = {}): Moment {
  const v = withV2(view, { era: 2 });
  v.research = { ...v.research, queue: opts.queued ? [v.research.available[0]?.tech ?? v.research.known[0]] : [] } as typeof v.research;
  return momentsForTurn([{ type: 'EraEntered', player: 0, era: 2, first: opts.first ?? false }], 0, view, v)[0];
}
const render = (moment: Moment, dismiss = vi.fn()) => { act(() => root.render(<EraUpTakeover moment={moment} dismiss={dismiss} />)); return dismiss; };

describe('the era-up takeover', () => {
  it('shows the era, what changes and the one primary', () => {
    render(enter({ first: true }));
    const t = host.querySelector('[data-testid=era-takeover]')!;
    expect(t.getAttribute('aria-label')).toBe('The Classical era begins');
    expect(t.querySelector('.et-title')?.textContent).toBe('The Classical Era');
    expect(t.querySelector('.et-numeral')?.textContent).toBe('II');
    expect(t.querySelector('.et-kicker')?.textContent).toBe('You are the first empire into this era');
    // The points open now live on the Age's score check, not here.
    expect(t.querySelector('[data-testid=era-up-objectives]')).toBeNull();
    // The board change: the Ancient city beside the Classical one.
    expect(t.querySelectorAll('[data-testid=era-up-board] img')).toHaveLength(2);
    expect(t.querySelector('[data-testid=era-up-board]')?.textContent).toContain('Ancient');
    expect(t.querySelector('.et-art img')?.getAttribute('src')).toBe(eraArt(1)!.small);
    expect(t.querySelector('.et-rule-line')?.textContent).toContain('Finish all');
    expect(t.querySelector('.et-rule-line')?.textContent).toContain('to enter the next era:');
    expect(t.querySelectorAll('[data-primary-action]')).toHaveLength(1);
  });

  it('the primary is Choose research when nothing is queued, else Continue; either closes the card', () => {
    const idle = render(enter());
    const button = () => host.querySelector<HTMLButtonElement>('[data-primary-action]')!;
    expect(button().textContent).toContain('Choose research');
    expect(host.querySelector('[data-testid=era-up-choose]')).not.toBeNull();
    act(() => button().click());
    expect(idle).toHaveBeenCalledTimes(1);
    act(() => root.unmount()); root = createRoot(host);
    const queued = render(enter({ queued: true }));
    expect(button().textContent).toContain('Continue');
    expect(host.querySelector('[data-testid=era-up-choose]')).toBeNull();
    act(() => button().click());
    expect(queued).toHaveBeenCalledTimes(1);
  });

  it('every era has a painting', () => {
    for (let era = 0; era < 7; era++) expect(eraArt(era)).toMatchObject({ small: expect.stringContaining('1280'), large: expect.stringContaining('1920') });
  });

  it('research picked before the card shows (behind the research screen) turns Choose research into Continue', () => {
    const idle = enter();
    expect(idle.eraUp?.primary).toBe('research');
    expect(settleResearch(idle, false)).toBe(idle);
    render(settleResearch(idle, true)!);
    expect(host.querySelector('[data-testid=era-takeover]')?.getAttribute('data-primary')).toBe('continue');
    expect(host.querySelector('[data-primary-action]')?.textContent).toContain('Continue');
    expect(host.querySelector('[data-testid=era-up-choose]')).toBeNull();
  });
  it('the Classical era opens with its film; any key skips the film but leaves the card up', () => {
    expect(eraCinematic(1)).toMatch(/classical.*\.mp4/);
    expect(eraCinematic(0)).toBeNull();
    const dismiss = render(enter());
    const film = () => host.querySelector('[data-testid=era-cinematic]');
    expect(film()?.querySelector('video')?.getAttribute('src')).toBe(eraCinematic(1));
    expect(host.querySelector('[data-testid=era-takeover]')?.classList.contains('filming')).toBe(true);
    act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); });
    expect(film()).toBeNull();
    expect(dismiss).not.toHaveBeenCalled();
    expect(host.querySelector('[data-testid=era-takeover]')?.classList.contains('filming')).toBe(false);
    // A second Esc straight after is held back, so a double press can't lose the card.
    const second = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
    act(() => { window.dispatchEvent(second); });
    expect(second.defaultPrevented).toBe(true);
    expect(host.querySelector('[data-testid=era-takeover]')?.hasAttribute('data-settling')).toBe(true);
    expect(document.activeElement).toBe(host.querySelector('[data-primary-action]'));
  });

  it('Skip ends the film, it plays once per era, and with animations off there is no film at all', () => {
    render(enter());
    act(() => host.querySelector<HTMLButtonElement>('.et-skip')!.click());
    expect(host.querySelector('[data-testid=era-cinematic]')).toBeNull();
    // Reopening the takeover (the report's "Show score check") shows the card, not the film again.
    act(() => root.unmount()); root = createRoot(host);
    render(enter());
    expect(host.querySelector('[data-testid=era-cinematic]')).toBeNull();
    expect(host.querySelector('[data-testid=era-takeover]')).not.toBeNull();
    act(() => root.unmount()); root = createRoot(host);
    resetEraFilms();
    act(() => useCombatFx.setState({ enabled: false }));
    try {
      render(enter());
      expect(host.querySelector('[data-testid=era-cinematic]')).toBeNull();
    } finally { act(() => useCombatFx.setState({ enabled: true })); }
  });
});

it('bypasses era films under reduced motion', () => {
  vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() } as unknown as MediaQueryList);
  try {
    render(enter());
    expect(host.querySelector('video')).toBeNull();
    expect(document.activeElement).toBe(host.querySelector('[data-primary-action]'));
  } finally { vi.restoreAllMocks(); }
});
