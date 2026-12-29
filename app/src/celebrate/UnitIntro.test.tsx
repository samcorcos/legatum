// @vitest-environment happy-dom
import { useGuide } from '../ui/guideState';
import { gameplayFocusAllowed, handleOverlayKey } from '../gameplayKeys';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { beforeEach, afterEach, expect, it, vi } from 'vitest';
import { CelebrationProvider, MomentLane } from './MomentLane';
import { celebrationFixture } from '../test/celebrationFixture';
import { useGame } from '../store';
import { cancelFeedback, useCombatFx } from '../feel';
import { onlineUnitIntros } from './unitIntroModel';
import { filmUrl } from './filmManifest';
import filmManifest from '../assets/cinematics/manifest.json';
vi.mock('./filmManifest', () => ({ filmUrl: vi.fn(() => null) }));
let host: HTMLDivElement, root: Root;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  await celebrationFixture('notable', 1);
  const report = useGame.getState().report!;
  const base = report.moments![0][0];
  useGame.setState({ report: { ...report, moments: [[
    { ...base, id: 'first-unit', unitIntro: { id: 'keshig', kind: 'Cataphract', faction: 'Mongols' } },
    { ...base, id: 'second-unit', unitIntro: { id: 'musketman', kind: 'Musketman', faction: 'Mongols' } },
  ]] } });
  useCombatFx.getState().update({ enabled: true });
  vi.mocked(filmUrl).mockReturnValue(null);
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
});
afterEach(() => { act(() => root.unmount()); host.remove(); cancelFeedback(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });
const render = () => act(() => root.render(<CelebrationProvider><MomentLane /></CelebrationProvider>));
const setTime = (t: number) => {
  const video = host.querySelector('video')!;
  Object.defineProperty(video, 'currentTime', { configurable: true, writable: true, value: t });
  act(() => { video.dispatchEvent(new Event('timeupdate')); });
};
/** The film is on screen and past the moment in which a stray press is ignored. */
const playFor = async (ms: number) => { setTime(ms / 1000); await act(async () => { await new Promise((resolve) => setTimeout(resolve, ms)); }); };
const press = (key: string) => act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })));
it('missing films reveal held cards, focus Continue, and progress through both types', () => {
  render();
  expect(host.querySelector('h2')?.textContent).toBe('Keshig');
  expect(document.activeElement?.textContent).toMatch(/^Continue/);
  expect(host.textContent).toContain('Each turn it shoots or charges, never both.');
  expect(host.querySelector('video')).toBeNull();
  press('Enter');
  expect(host.querySelector('h2')?.textContent).toBe('Musketman');
  press('Escape');
  expect(host.querySelector('[data-testid=unit-intro]')).toBeNull();
});
it('composed queue consumes film skip and rapid second Escape without discarding the card', async () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  render(); await act(async () => {});
  expect(host.querySelector('video')).not.toBeNull();
  press('Escape'); press('Escape');
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('h2')?.textContent).toBe('Keshig');
  expect(document.activeElement?.textContent).toMatch(/^Continue/);
  const dialog = document.body.appendChild(document.createElement('dialog'));
  await act(async () => { dialog.setAttribute('open', ''); });
  expect(host.querySelector('[data-testid=unit-intro]')).toBeNull();
  await act(async () => { dialog.remove(); });
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('h2')?.textContent).toBe('Keshig');
  await act(async () => { await new Promise(resolve => setTimeout(resolve, 650)); });
  press('Enter');
  expect(host.querySelector('video')).not.toBeNull();
});
it('map animation preference suppresses optional films', () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  useCombatFx.getState().update({ enabled: false }); render();
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('h2')?.textContent).toBe('Keshig');
});
it('reduced motion suppresses optional films', () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: true, addEventListener() {}, removeEventListener() {} } as unknown as MediaQueryList);
  render(); expect(host.querySelector('video')).toBeNull();
});
it('media errors reveal the same card without skipping the next introduction', async () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockRejectedValue(new Error('no media'));
  render(); await act(async () => {});
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('h2')?.textContent).toBe('Keshig');
});

it('online history survives a same-game rejoin and cannot bleed into a new game or another seat', () => {
  onlineUnitIntros('game-a', 0, ['0:keshig']);
  expect(onlineUnitIntros('game-a', 0)).toEqual(['0:keshig']);
  expect(onlineUnitIntros('game-b', 0)).toEqual([]);
  expect(onlineUnitIntros('game-a', 1)).toEqual([]);
  expect(onlineUnitIntros(null, 0)).toEqual([]);
});

it('lets the focused How to Play button receive Enter without closing the held card', () => {
  render();
  const button = host.querySelector<HTMLButtonElement>('[data-unit-intro-guide]')!;
  button.focus();
  const event = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
  act(() => button.dispatchEvent(event));
  expect(event.defaultPrevented).toBe(false);
  act(() => button.click());
  expect(useGuide.getState()).toMatchObject({ open: true, section: 'combat' });
  expect(host.querySelector('h2')?.textContent).toBe('Keshig');
  useGuide.getState().close();
});

it('cycles Tab within the card and lets an open native guide own keyboard focus', () => {
  render();
  const guide = host.querySelector<HTMLButtonElement>('[data-unit-intro-guide]')!;
  press('Tab'); expect(document.activeElement).toBe(guide);
  act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true, cancelable: true })));
  expect(document.activeElement?.textContent).toMatch(/^Continue/);
  const dialog = document.body.appendChild(document.createElement('dialog')); dialog.setAttribute('open', '');
  const close = dialog.appendChild(document.createElement('button')); close.focus();
  press('Tab'); expect(document.activeElement).toBe(close);
  dialog.remove(); guide.focus(); press('Tab'); expect(document.activeElement?.textContent).toMatch(/^Continue/);
});

for (const id of ['keshig', 'musketman'] as const) {
  it(`holds the ${id} scene when its manifest film ends, and one press closes it`, async () => {
    vi.mocked(filmUrl).mockImplementation(key => key === `unit/${id}` ? filmManifest.films[`unit/${id}`].url : null);
    vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
    const report = useGame.getState().report!;
    useGame.setState({ report: { ...report, moments: [[report.moments![0][id === 'keshig' ? 0 : 1]]] } });
    render(); await act(async () => {});
    const video = host.querySelector('video')!;
    expect(video.src).toBe(filmManifest.films[`unit/${id}`].url);
    act(() => video.dispatchEvent(new Event('ended')));
    // The film and the card are one scene: the picture stays up under the words, and no second card follows.
    expect(host.querySelector('.et-cine')?.getAttribute('data-phase')).toBe('held');
    expect(host.querySelector('.et-cine h2')?.textContent).toBe(id === 'keshig' ? 'Keshig' : 'Musketman');
    expect(document.activeElement?.textContent).toMatch(/^Continue/);
    await playFor(700);
    press('Escape');
    expect(host.querySelector('[data-testid=unit-intro]')).toBeNull();
  });
}

it('shows a complete faction card when its film lookup is unavailable instead of substituting a base-unit film', () => {
  const report = useGame.getState().report!;
  const moment = report.moments![0][0];
  useGame.setState({ report: { ...report, moments: [[{ ...moment, unitIntro: { id: 'panzer', kind: 'Tank', faction: 'Germany' } }]] } });
  render();
  expect(filmManifest.films).toHaveProperty('unit/panzer');
  // Simulate unavailable metadata even after the production roster is complete.
  expect(vi.mocked(filmUrl).mock.results.at(-1)?.value).toBeNull();
  expect(filmUrl).toHaveBeenCalledWith('unit/panzer');
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('h2')?.textContent).toBe('Panzer');
  expect(host.textContent).toContain('Strength');
  expect(document.activeElement?.textContent).toMatch(/^Continue/);
  press('Enter');
  expect(host.querySelector('[data-testid=unit-intro]')).toBeNull();
});

it('aircraft cards use hangar rules without a ground movement stat or preamble', () => {
  const report = useGame.getState().report!;
  const moment = report.moments![0][0];
  useGame.setState({ report: { ...report, moments: [[{ ...moment, unitIntro: { id: 'bomber', kind: 'Bomber', faction: 'Rome' } }]] } });
  render();
  expect(host.textContent).toContain('Strike range');
  expect(host.textContent).toContain('hangar');
  expect(host.textContent).not.toMatch(/moves|Movement/);
});

it('Continue moves on to the next scene, and the rest of a double press never closes that one', async () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  render(); await act(async () => {});
  await playFor(700);
  act(() => [...host.querySelectorAll('button')].find(b => b.textContent?.startsWith('Continue'))!.click());
  setTime(1);
  press('Escape'); press('Escape');
  expect(host.querySelector('.et-cine h2')?.textContent).toBe('Musketman');
  expect(document.activeElement?.textContent).toMatch(/^Continue/);
});

it('lets a film mounted after the queue listener own Escape and its settling card', async () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  // A deferred surface or later queue item can install film handlers after the provider's.
  act(() => root.render(<CelebrationProvider>{null}</CelebrationProvider>));
  render(); await act(async () => {});
  press('Escape'); press('Escape');
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('h2')?.textContent).toBe('Keshig');
  expect(document.activeElement?.textContent).toMatch(/^Continue/);
});


it('a held Escape never advances through the introduction queue', () => {
  render();
  act(() => document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', repeat: true, bubbles: true, cancelable: true })));
  expect(host.querySelector('h2')?.textContent).toBe('Keshig');
});


it('a queued film and its modal card block earlier game capture handlers', async () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  useGame.setState({ reportOpen: true });
  const reportSurface = document.body.appendChild(document.createElement('div'));
  reportSurface.dataset.dismissible = 'report';
  // GameScreen installs this before later films mount. It must not close the report beneath Skip.
  window.addEventListener('keydown', handleOverlayKey, true);
  try {
    render(); await act(async () => {});
    const skip = host.querySelector<HTMLButtonElement>('.et-skip')!;
    expect(gameplayFocusAllowed(skip, 's')).toBe(false);
    act(() => skip.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })));
    expect(useGame.getState().reportOpen).toBe(true);
    expect(host.querySelector('h2')?.textContent).toBe('Keshig');
    expect(gameplayFocusAllowed(document.activeElement, 's')).toBe(false);
    press('Escape');
    expect(useGame.getState().reportOpen).toBe(true);
    expect(host.querySelector('h2')?.textContent).toBe('Keshig');
  } finally {
    window.removeEventListener('keydown', handleOverlayKey, true);
    reportSurface.remove();
  }
});
