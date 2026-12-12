// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { beforeEach, afterEach, expect, it, vi } from 'vitest';
import { CelebrationProvider, MomentLane } from './MomentLane';
import { momentsForTurn, planMoments } from './moments';
import { tileIndex } from '../hex';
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
it('natural wonder discovery selects the slug film, runs Show on map on Return, and stays stable when motion toggles', async () => {
  const report = useGame.getState().report!;
  const base = report.moments![0][0];
  const at = { q: 3, r: 2 };
  const jumpTo = vi.fn();
  useGame.setState({ jumpTo, report: { ...report, moments: [[{ ...base, id: 'nw-film', wonder: undefined, naturalWonder: 'IguazuFalls', at, title: 'Iguazu Falls', kicker: 'Natural wonder discovered' }]] } });
  // Start with animations off -> fallback card renders without film, and re-enabling animations must not restart the film.
  useCombatFx.getState().update({ enabled: false });
  vi.mocked(filmUrl).mockReturnValue('test-only.mp4');
  render(); await act(async () => {});
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('h2')?.textContent).toBe('Iguazu Falls');
  expect(host.querySelector('article')?.getAttribute('aria-modal')).toBe('true');
  act(() => useCombatFx.getState().update({ enabled: true }));
  await act(async () => {});
  expect(host.querySelector('video')).toBeNull();
  // Return runs Show on map primary action and dismisses the held card.
  press('Enter');
  expect(jumpTo).toHaveBeenCalledWith(at);
  expect(host.querySelector('h2')).toBeNull();
});
it('a tap beside a natural wonder card with nothing to claim closes it; a rewarded card and the world wonder stay', async () => {
  const report = useGame.getState().report!;
  const base = report.moments![0][0];
  const at = { q: 3, r: 2 };
  const jumpTo = vi.fn();
  useGame.setState({ jumpTo, report: { ...report, moments: [[
    { ...base, id: 'nw-reward', wonder: undefined, naturalWonder: 'IguazuFalls', at, title: 'Iguazu Falls', kicker: 'Natural wonder discovered' },
    { ...base, id: 'nw-claimed', wonder: undefined, naturalWonder: 'IguazuFalls', noReward: true, at, title: 'Iguazu Again', kicker: 'Natural wonder discovered' },
    { ...base, id: 'ww', title: 'Marib Dam', wonder: 'MaribDam' },
  ]] } });
  render(); await act(async () => {});
  const backdrop = () => host.querySelector<HTMLElement>('.world-wonder-backdrop')!;
  // A rewarded discovery is held: a tap beside it does nothing.
  act(() => backdrop().click()); expect(host.querySelector('h2')?.textContent).toBe('Iguazu Falls');
  press('Escape'); expect(host.querySelector('h2')?.textContent).toBe('Iguazu Again');
  // A tap on the card body keeps it; a tap beside it closes it without acting.
  act(() => host.querySelector<HTMLElement>('article h2')!.click()); expect(host.querySelector('h2')?.textContent).toBe('Iguazu Again');
  act(() => backdrop().click()); expect(jumpTo).not.toHaveBeenCalled();
  expect(host.querySelector('h2')?.textContent).toBe('Marib Dam');
  act(() => backdrop().click()); expect(host.querySelector('h2')?.textContent).toBe('Marib Dam');
});
it('per-seat natural wonder discovery handles two seats, shared vision, rejoin baseline, and crowded turns', () => {
  const view = useGame.getState().views![0];
  const at = { q: 2, r: 1 };
  const idx = tileIndex(at, view.width, view.height);
  const hidden = view.tiles.map((t, i) => i === idx ? { ...t, explored: false, visible: false, wonder: null } : t);
  const revealed = view.tiles.map((t, i) => i === idx ? { ...t, explored: true, visible: true, wonder: 'IguazuFalls' as const, wonder_found: true } : t);
  const before = { ...view, tiles: hidden };
  const after = { ...view, turn: view.turn + 1, tiles: revealed };

  // 1. Rejoin/load (before === null): already-known wonder tiles produce no replay card.
  expect(momentsForTurn([], view.me, null, after).filter((m) => m.naturalWonder)).toHaveLength(0);

  // 2. Second empire sees an already-claimed wonder later (no WonderDiscovered event): gets film without payout.
  const later = momentsForTurn([], view.me, before, after).filter((m) => m.naturalWonder === 'IguazuFalls');
  expect(later).toHaveLength(1);
  expect(later[0].deltas).toEqual([]);
  expect(later[0].at).toEqual(at);
  expect(later[0].noReward).toBe(true);

  // 3. Shared vision teammate payout: teammate gets ONE card with both the film and partner reward attribution.
  const mateId = view.players.find((p) => p.id !== view.me)!.id;
  const teamView = { ...after, players: after.players.map((p) => p.id === mateId ? { ...p, team: after.team } : p) };
  const shared = momentsForTurn([{ type: 'WonderDiscovered', owner: mateId, wonder: 'IguazuFalls', at, gold: 80, science: 0 }], view.me, { ...before, players: teamView.players }, teamView);
  const sharedNw = shared.filter((m) => m.naturalWonder === 'IguazuFalls');
  expect(sharedNw).toHaveLength(1);
  expect(sharedNw[0].partner).toBe(true);
  expect(sharedNw[0].effect).toContain('+80 Gold');
  expect(sharedNw[0].noReward).toBeUndefined();

  // 4. Crowded turn: naturalWonder is never folded into collapsed behind other major moments.
  const report = useGame.getState().report!;
  const base = report.moments![0][0];
  const crowded = planMoments([
    { ...base, id: 'm1', eventIndex: 0, tier: 'major', wonder: undefined },
    { ...base, id: 'm2', eventIndex: 1, tier: 'major', wonder: undefined },
    { ...base, id: 'm3', eventIndex: 2, tier: 'major', wonder: undefined },
    { ...base, id: 'm4', eventIndex: 3, tier: 'major', wonder: undefined },
    { ...later[0], id: 'nw-crowded', eventIndex: 4 },
  ]);
  expect(crowded.shown.some((m) => m.id === 'nw-crowded')).toBe(true);
  expect(crowded.collapsed.some((m) => m.id === 'nw-crowded')).toBe(false);

  // 5. Two-turn aircraft-sight -> later Scout payout: turn 1 plays film with unclaimed wording, turn 2 pays reward without a second film.
  const unclaimedTiles = view.tiles.map((t, i) => i === idx ? { ...t, explored: true, visible: true, wonder: 'IguazuFalls' as const, wonder_found: false } : t);
  const turn1After = { ...view, turn: view.turn + 1, tiles: unclaimedTiles };
  const turn1 = momentsForTurn([], view.me, before, turn1After).filter((m) => m.naturalWonder === 'IguazuFalls');
  expect(turn1).toHaveLength(1);
  expect(turn1[0].effect).toBe('No discovery reward this turn');
  expect(turn1[0].details.join(' ')).toContain('80 Gold');
  const turn2After = { ...view, turn: view.turn + 2, tiles: revealed };
  const turn2 = momentsForTurn([{ type: 'WonderDiscovered', owner: view.me, wonder: 'IguazuFalls', at, gold: 80, science: 0 }], view.me, turn1After, turn2After);
  const turn2Card = turn2.find((m) => m.title === 'Iguazu Falls')!;
  expect(turn2Card).toBeDefined();
  expect(turn2Card.effect).toBe('+80 Gold');
  expect(turn2Card.naturalWonder).toBeUndefined();
});
