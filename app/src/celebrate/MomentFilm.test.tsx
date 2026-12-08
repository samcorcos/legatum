// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { beforeEach, afterEach, expect, it, vi } from 'vitest';
import { CelebrationProvider, MomentLane } from './MomentLane';
import { celebrationFixture } from '../test/celebrationFixture';
import { useGame } from '../store';
import { cancelFeedback, useCombatFx } from '../feel';
import { filmUrl } from './filmManifest';
vi.mock('./filmManifest', () => ({ filmUrl: vi.fn(() => null) }));
let host: HTMLDivElement, root: Root;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div')); root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  await celebrationFixture('notable', 1);
  const report = useGame.getState().report!;
  const base = report.moments![0][0];
  useGame.setState({ report: { ...report, moments: [[
    { ...base, id: 'wonder-film', wonder: 'MaribDam', title: 'Marib Dam' },
    { ...base, id: 'next-film', wonder: 'GreatLibrary', title: 'Great Library' },
  ]] } });
  useCombatFx.getState().update({ enabled: true });
  vi.mocked(filmUrl).mockReturnValue(null);
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
});
afterEach(() => { act(() => root.unmount()); host.remove(); cancelFeedback(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });
const render = () => act(() => root.render(<CelebrationProvider><MomentLane /></CelebrationProvider>));
const press = (key: string) => act(() => window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })));
it('missing wonder films fall through to focused held rewards in order', () => {
  render(); expect(filmUrl).toHaveBeenCalledWith('wonders/MaribDam');
  expect(host.querySelector('h2')?.textContent).toBe('Marib Dam');
  expect(document.activeElement).toBe(host.querySelector('[data-primary-action]'));
  press('Enter'); expect(host.querySelector('h2')?.textContent).toBe('Great Library');
});
it('skip consumes rapid Escape, focuses the reward, and allows immediate pointer Continue', async () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4'); render(); await act(async () => {});
  press('Escape'); press('Escape');
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('h2')?.textContent).toBe('Marib Dam');
  expect(document.activeElement).toBe(host.querySelector('[data-primary-action]'));
  act(() => host.querySelector<HTMLButtonElement>('[data-primary-action]')!.click());
  expect(host.querySelector('video')).not.toBeNull();
  expect(filmUrl).toHaveBeenLastCalledWith('wonders/GreatLibrary');
});
it('error reveals rewards without discarding the next wonder', async () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4'); render(); await act(async () => {});
  act(() => host.querySelector('video')!.dispatchEvent(new Event('error')));
  expect(host.querySelector('h2')?.textContent).toBe('Marib Dam');
  expect(document.activeElement).toBe(host.querySelector('[data-primary-action]'));
});
it.each(['animations', 'reduced motion'])('%s preference shows the reward without requesting film', (preference) => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  if (preference === 'animations') useCombatFx.getState().update({ enabled: false });
  else vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: true, addEventListener() {}, removeEventListener() {} } as unknown as MediaQueryList);
  render(); expect(host.querySelector('video')).toBeNull(); expect(host.querySelector('h2')?.textContent).toBe('Marib Dam');
});
it('first contact selects the actual faction film and error reveals the focused greeting', async () => {
  const report = useGame.getState().report!;
  const view = useGame.getState().views![0];
  const rival = view.players.find(p => p.id !== view.me)!;
  const base = report.moments![0][0];
  useGame.setState({ report: { ...report, moments: [[{ ...base, wonder: undefined, meeting: { team: rival.team, members: [{ id: rival.id, faction: rival.faction }], where: null } }]] } });
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4'); render(); await act(async () => {});
  expect(filmUrl).toHaveBeenCalledWith(`first-contact/${rival.faction.toLowerCase()}`);
  act(() => host.querySelector('video')!.dispatchEvent(new Event('error')));
  expect(host.querySelector('[data-testid=meeting-greeting]')).not.toBeNull();
  expect(document.activeElement).toBe(host.querySelector('[data-primary-action]'));
});

it('keeps historical sources reachable by keyboard without dismissing the wonder', () => {
  render();
  const summary = host.querySelector<HTMLElement>('[data-wonder-history] summary')!;
  expect(summary).not.toBeNull();
  summary.focus();
  const enter = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
  act(() => summary.dispatchEvent(enter));
  expect(enter.defaultPrevented).toBe(false);
  expect(host.querySelector('h2')?.textContent).toBe('Marib Dam');
  act(() => summary.parentElement!.setAttribute('open', ''));
  press('Tab');
  const link = host.querySelector<HTMLAnchorElement>('[data-wonder-history] a')!;
  expect(document.activeElement).toBe(link);
  const openSource = new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
  act(() => link.dispatchEvent(openSource));
  expect(openSource.defaultPrevented).toBe(false);
  expect(host.querySelector('h2')?.textContent).toBe('Marib Dam');
});
it('plays the film in a full-screen layer, not inside the zero-height moment lane', async () => {
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4'); render(); await act(async () => {});
  const layer = host.querySelector('video')?.closest('.moment-film');
  expect(layer).not.toBeNull();
  expect(layer?.querySelector('.et-skip')).not.toBeNull();
});
it('natural wonder discovery selects the slug film and falls back to the focused reward card on error', async () => {
  const report = useGame.getState().report!;
  const base = report.moments![0][0];
  useGame.setState({ report: { ...report, moments: [[{ ...base, id: 'nw-film', wonder: undefined, naturalWonder: 'IguazuFalls', title: 'Iguazu Falls', kicker: 'Natural wonder discovered' }]] } });
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4'); render(); await act(async () => {});
  expect(filmUrl).toHaveBeenCalledWith('natural-wonders/iguazu-falls');
  act(() => host.querySelector('video')!.dispatchEvent(new Event('error')));
  expect(host.querySelector('h2')?.textContent).toBe('Iguazu Falls');
  expect(document.activeElement).toBe(host.querySelector('[data-primary-action]'));
});
