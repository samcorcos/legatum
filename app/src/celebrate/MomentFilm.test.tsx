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
  expect(jumpTo).toHaveBeenCalledWith(at, true);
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
  expect(later[0].effect).toBe('Another empire found it first.');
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

  // 5. A map reveal gives a timed notice. Only the later payout plays the film.
  const turn1After = { ...after, tiles: revealed.map((t, i) => i === idx ? { ...t, wonder_found: false } : t) };
  const turn1 = momentsForTurn([], view.me, before, turn1After);
  expect(turn1).toMatchObject([{
    title: 'Iguazu Falls', tier: 'notable', kicker: 'Natural wonder on the map',
    effect: expect.stringMatching(/unclaimed.*move a unit.*sight/i), deltas: [],
  }]);
  expect(turn1[0].naturalWonder).toBeUndefined();
  expect(turn1[0].effect).toContain('80 Gold');
  const turn2After = { ...after, turn: view.turn + 2 };
  const turn2 = momentsForTurn([{ type: 'WonderDiscovered', owner: view.me, wonder: 'IguazuFalls', at, gold: 80, science: 0 }], view.me, turn1After, turn2After);
  expect(turn2).toMatchObject([{
    naturalWonder: 'IguazuFalls', tier: 'major', kicker: 'Natural wonder discovered',
    effect: '+80 Gold', deltas: [{ counter: 'gold', amount: 80 }],
  }]);
});

/** A rival empire (Aztecs) that your team knocks out, seen by seat 0; `mate` puts a third player on your team. */
function fallScene(mate = false) {
  const seen = useGame.getState().views![0];
  const rivals = seen.players.filter((p) => p.team !== seen.team);
  const view = { ...seen, diplomacy: seen.diplomacy && { ...seen.diplomacy, met: [...new Set([...(seen.diplomacy.met ?? []), ...rivals.map((r) => r.team)])] } };
  const rival = rivals[0]!, city = view.cities[0]!.id;
  const ally = { ...rival, id: 90, name: 'Anna', faction: 'Rome' as const, team: view.team };
  const after = {
    ...view, winner: null, finished: false,
    players: [...view.players.map((p) => (p.id === rival.id ? { ...p, faction: 'Aztecs' as const } : p)), ...(mate ? [ally] : [])],
  };
  const take = (to: number, decisive = true) => ({ type: 'CityCaptured' as const, city, from: rival.id, to, ...(decisive && { decisive: [rival.id] }) });
  return { view, after, rival, city, take, out: { type: 'PlayerEliminated' as const, player: rival.id, rebels: 2 } };
}

it('a rival your team knocks out is one scene that replaces the capture card', () => {
  const { view, after, take, out } = fallScene();
  const told = momentsForTurn([take(view.me), out], view.me, view, after);
  expect(told).toHaveLength(1);
  expect(told[0]).toMatchObject({ eliminated: 'Aztecs', eventIndex: 1, title: 'You defeated the Aztecs', kicker: 'An empire falls' });
  expect(told[0]!.effect).toMatch(/^Captured .+, the last city/);
  expect(told[0]!.effect).toContain('2\u00a0units\u00a0turned\u00a0barbarian');
  // A game played on after its victory still has a winner, and its rivals can still fall.
  expect(momentsForTurn([take(view.me), out], view.me, view, { ...after, winner: view.team })[0]?.eliminated).toBe('Aztecs');
});

it('credits only the marked blow, and names the teammate who struck it', () => {
  const { view, after, take, out } = fallScene(true);
  const none = (events: Parameters<typeof momentsForTurn>[0], v = after) => expect(momentsForTurn(events, view.me, view, v).some((m) => m.eliminated)).toBe(false);
  expect(momentsForTurn([take(90), out], view.me, view, after)[0]).toMatchObject({ title: 'Anna defeated the Aztecs', partner: true });
  none([take(view.me, false), out]); // A later blow out of our sight ended it.
  none([out]);
  none([take(view.me)]);
  none([take(view.me), out, { type: 'PlayerEliminated', player: view.me }]);
  none([take(view.me), out], { ...after, observer: true });
  // Without credit the capture keeps its own card.
  expect(momentsForTurn([take(view.me, false), out], view.me, view, after)[0]?.kicker).toBe('A city taken');
});

it('folds Constantinople\u2019s summary into the scene and keeps its cities and the capital point', () => {
  const { view, after, rival, city, take, out } = fallScene();
  const fell = { type: 'CapitalFell' as const, player: rival.id, captor: view.me, capital: city, cities: [777], camps: true };
  const razed = { type: 'CityRazed' as const, city: 777, from: rival.id, by: 255, at: { q: 1, r: 1 } };
  const told = momentsForTurn([take(view.me), fell, razed, out], view.me, view, after);
  expect(told).toHaveLength(1);
  expect(told[0]!.effect).toContain('fell · 1 other city became a barbarian camp');
  // City 777 was never seen: it is counted, not named or called yours.
  expect(told[0]!.details[0]).toBe('Now barbarian camps: 1 you had not seen.');
  expect(told[0]!.keepDetails).toBe(true);
  const unseen = momentsForTurn([{ ...razed, by: view.me, ordered: true, occupied: true, decisive: [rival.id] }, out], view.me, view, after)[0]!;
  expect(unseen.effect).toMatch(/^Razed the last city · /);
  const alone = momentsForTurn([take(view.me), { ...fell, cities: [] }, out], view.me, view, after);
  expect(alone).toHaveLength(1);
  const point = momentsForTurn([take(view.me), { type: 'CapitalTaken', captor: view.me, capital: city, name: 'X' }, out], view.me, view, after);
  expect(point.filter((m) => m.eliminated)).toHaveLength(1);
  expect(point.some((m) => m.vp)).toBe(true);
});

it('only the army that keeps Constantinople gets the scene, not the one that lost it again', () => {
  const { view, after, rival, city, take, out } = fallScene();
  const other = { ...rival, id: 91, name: 'Rome', faction: 'Rome' as const, team: 91 };
  const both = { ...after, players: [...after.players, other] };
  const fell = (captor: number) => ({ type: 'CapitalFell' as const, player: rival.id, captor, capital: city, cities: [], camps: true });
  const second = (from: number, to: number) => ({ type: 'CityCaptured' as const, city, from, to });
  // You took it from the first captor.
  const won = momentsForTurn([take(91, false), { ...second(91, view.me), decisive: [rival.id] }, fell(view.me), out], view.me, view, both);
  expect(won.map((m) => m.title)).toEqual(['You defeated the Aztecs']);
  expect(won[0]!.effect).toContain(' fell');
  expect(won[0]!.effect).not.toContain('last city');
  // You took it first and lost it to them.
  const lost = momentsForTurn([take(view.me, false), second(view.me, 91), fell(91), out], view.me, view, both);
  expect(lost.some((m) => m.eliminated)).toBe(false);
  expect(lost.map((m) => m.effect).join(' ')).not.toContain('last city');
});

it('the conqueror of an empire that had just taken Constantinople gets one scene for each', () => {
  const { view, after, rival, city, take, out } = fallScene();
  const between = { ...rival, id: 91, name: 'Second', faction: 'Byzantium' as const, team: 91 };
  const three = { ...after, players: [...after.players, between] };
  const fell = (player: number, capital: number) => ({ type: 'CapitalFell' as const, player, captor: view.me, capital, cities: [], camps: true });
  const told = momentsForTurn([
    take(91, false), { type: 'CityCaptured', city: 900, from: 91, to: view.me, decisive: [91] },
    fell(rival.id, city), fell(91, 900),
    { type: 'CityCaptured', city, from: 91, to: view.me, decisive: [rival.id] },
    out, { type: 'PlayerEliminated', player: 91 },
  ], view.me, { ...view, diplomacy: view.diplomacy && { ...view.diplomacy, met: [...(view.diplomacy.met ?? []), 91] } }, { ...three, diplomacy: three.diplomacy && { ...three.diplomacy, met: [...(three.diplomacy.met ?? []), 91] } });
  expect(told.map((m) => m.eliminated)).toEqual(['Aztecs', 'Byzantium']);
  expect(told.map((m) => m.effect).join(' ')).not.toContain('last city');
});

it('a scene is only for the empires your blow ended, even when the city came from another that fell', () => {
  const { view, after, rival, city, out } = fallScene();
  const holder = { ...rival, id: 91, name: 'Swiss', faction: 'Switzerland' as const, team: 91 };
  const met = <T extends typeof after>(v: T) => ({ ...v, diplomacy: v.diplomacy && { ...v.diplomacy, met: [...(v.diplomacy.met ?? []), 91] } });
  const both = met({ ...after, players: [...after.players, holder] });
  const told = (decisive: number[]) => momentsForTurn([
    { type: 'CityCaptured', city, from: rival.id, to: 91 }, { type: 'CityCaptured', city, from: 91, to: view.me, decisive },
    { type: 'CapitalFell', player: rival.id, captor: view.me, capital: city, cities: [], camps: true },
    out, { type: 'PlayerEliminated', player: 91 },
  ], view.me, view, both).filter((m) => m.eliminated);
  // Someone else took the Swiss home city later, out of your sight.
  expect(told([rival.id]).map((m) => m.eliminated)).toEqual(['Aztecs']);
  // It had already gone, so this capture ended both.
  const two = told([rival.id, 91]);
  expect(two.map((m) => m.eliminated)).toEqual(['Aztecs', 'Switzerland']);
  expect(two[1]!.effect).toContain('the last city');
});

it('two empires that fall in one turn play in the order they fell, neither folded away', () => {
  const { view, after, take, out, city } = fallScene();
  const other = { ...after.players.find((p) => p.team !== view.team)!, id: 91, faction: 'Rome' as const };
  const both = { ...after, players: [...after.players, other] };
  const told = momentsForTurn([{ type: 'CityCaptured', city, from: 91, to: view.me, decisive: [91] }, take(view.me), out, { type: 'PlayerEliminated', player: 91 }], view.me, view, both);
  expect(planMoments(told).shown.map((m) => m.eliminated)).toEqual(['Aztecs', 'Rome']);
});

it('the fall film is the card too: it holds, one Continue ends it and it never plays again', async () => {
  const { view, after, take, out } = fallScene();
  const moment = momentsForTurn([take(view.me), out], view.me, view, after)[0]!;
  vi.mocked(filmUrl).mockImplementation((id) => `https://cinematics.playlegatum.com/${id}/test.mp4`);
  useGame.setState({ report: { ...useGame.getState().report!, moments: [[moment]] } });
  render(); await act(async () => {});
  const video = host.querySelector('video')!;
  expect(video.getAttribute('src')).toBe('https://cinematics.playlegatum.com/fall/aztecs/test.mp4');
  expect(host.querySelector('.et-cine-title')?.textContent).toBe('You defeated the Aztecs');
  expect(host.querySelector('.et-cine-line')?.textContent).toBe(moment.effect);
  Object.defineProperty(video, 'currentTime', { value: 5, configurable: true, writable: true });
  act(() => { video.dispatchEvent(new Event('timeupdate')); });
  act(() => { video.dispatchEvent(new Event('ended')); });
  expect(host.querySelector('.et-cine')?.getAttribute('data-phase')).toBe('held');
  vi.spyOn(performance, 'now').mockReturnValue(performance.now() + 60_000);
  act(() => host.querySelector<HTMLButtonElement>('.et-skip')!.click());
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('.moment-card')).toBeNull();
});

it('a fall with no film shows the still card, and a spectator\u2019s empty story stays empty', () => {
  const { view, after, take, out } = fallScene();
  const events = [take(view.me), out];
  const report = useGame.getState().report!;
  vi.mocked(filmUrl).mockClear();
  useGame.setState({ report: { ...report, events: [events], moments: [[]] }, views: [after] });
  render();
  expect(host.querySelector('.moment-card')).toBeNull();
  expect(vi.mocked(filmUrl).mock.calls.filter(([id]) => id.startsWith('fall/'))).toEqual([]);
  act(() => useGame.setState({ report: { ...report, events: [events], moments: [momentsForTurn(events, view.me, view, after)] } }));
  expect(host.querySelector('.moment-card h2')?.textContent).toBe('You defeated the Aztecs');
});
