// @vitest-environment happy-dom
import { finishMomentFilm, resetMomentFilms } from '../celebrate/momentFilms';
import { act, StrictMode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { GameOver, winReason } from './GameOver';
import { eraAt, postGame, timelineByEra } from '../postgame';
import { eraArt } from '../celebrate/eraArt';
import type { TeamTrack } from '../vp';
import { saveFile, useGame } from '../store';
import { FixtureClient } from '../test/fixtureEngine';
import { scoreGame } from '../test/scoreGameFixture';
import { coopVsAiSetup } from '../gameSetup';
import { FakeSocket } from '../test/fakeSocket';
import { useCombatFx } from '../feel';
import { RemoteClient, setLocalEndpoint } from '../remote';
import { hexAt, hexToPixel } from '../hex';
import { minimapLayout, worldToMini } from '../map/minimapView';
import { HEX_SIZE } from '../map/render';
import type { SaveFile } from '../store';

let root: Root;
let host: HTMLDivElement;
let opener: HTMLButtonElement;
let finishedSave: SaveFile;
let unfinishedSave: SaveFile;
const skipEndFilms = () => { finishMomentFilm('victory'); finishMomentFilm('defeat'); };
beforeEach(async () => {
  useCombatFx.getState().update({ enabled: true });
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  document.body.innerHTML = '';
  opener = document.body.appendChild(document.createElement('button'));
  opener.textContent = 'Game menu';
  opener.focus();
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
  unfinishedSave = saveFile(client, [client.view(0)]);
  Object.assign(client.debugState(), { finished: true, winner: 0 });
  finishedSave = saveFile(client, [client.view(0)]);
  await useGame.getState().loadSave(finishedSave);
  skipEndFilms();
  act(() => root.render(<StrictMode><GameOver /></StrictMode>));
});
afterEach(() => {
  act(() => { root.unmount(); useGame.getState().leaveOnline(); });
  useCombatFx.getState().update({ enabled: true });
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const key = (target: HTMLElement, key: string, shiftKey = false) => act(() => {
  target.dispatchEvent(new KeyboardEvent('keydown', { key, shiftKey, bubbles: true, cancelable: true }));
});
const dismiss = () => act(() => host.querySelector<HTMLButtonElement>('.go-actions button')!.click());

it('opens a labelled native modal, contains keyboard focus and shortcuts, and restores focus on dismissal', () => {
  const dialog = host.querySelector('dialog')!;
  expect(dialog.open).toBe(true);
  expect(document.getElementById(dialog.getAttribute('aria-labelledby')!)?.textContent).toBe('Victory');
  const buttons = [...dialog.querySelectorAll<HTMLButtonElement>('button')];
  const map = buttons[0];
  const title = buttons.at(-1)!;
  expect(document.activeElement).toBe(map);
  expect(map.textContent).toBe('View the map');
  expect(buttons.map((b) => b.textContent)).toEqual(['View the map', 'One more turn', 'Back to title']);
  key(map, 'Tab', true);
  expect(document.activeElement).toBe(title);
  key(title, 'Tab');
  expect(document.activeElement).toBe(map);
  const backgroundKeys = vi.fn();
  window.addEventListener('keydown', backgroundKeys);
  try {
    key(map, 't');
    expect(backgroundKeys).not.toHaveBeenCalled();
    key(map, 'Escape');
    expect(host.querySelector('dialog')).toBeNull();
    expect(document.activeElement).toBe(opener);
    expect(backgroundKeys).not.toHaveBeenCalled();
  } finally {
    window.removeEventListener('keydown', backgroundKeys);
  }
});

it('leads with the winning team\'s leader portraits and a ribbon, and lists every empire with a portrait thumbnail', () => {
  const dialog = host.querySelector('dialog')!;
  // The solo setup puts India on the winning team.
  expect(dialog.querySelectorAll('.go-hero .pf')).toHaveLength(1);
  expect(dialog.querySelector('.go-hero .pf')!.classList.contains('fallen')).toBe(false);
  expect(dialog.querySelector('.go-hero .rb')?.textContent).toBe('India');
  const rows = dialog.querySelectorAll('.go-row');
  expect(rows.length).toBeGreaterThan(1);
  expect([...rows].every((r) => r.querySelector('.pf-roundel'))).toBe(true);
  expect(dialog.querySelector('.go-row.win')?.textContent).toContain('You');
});

it('restores focus when View the map is clicked or the component unmounts', () => {
  dismiss();
  expect(document.activeElement).toBe(opener);
  act(() => useGame.setState({ outcomeDismissed: false }));
  expect(host.querySelector('dialog')!.open).toBe(true);
  act(() => root.render(null));
  expect(document.activeElement).toBe(opener);
});

it('resets dismissal when the same finished save is loaded again without unmounting', async () => {
  dismiss();
  expect(host.querySelector('dialog')).toBeNull();
  await act(async () => { await useGame.getState().loadSave(finishedSave); skipEndFilms(); root.render(<StrictMode><GameOver /></StrictMode>); });
  expect(host.querySelector('dialog')!.open).toBe(true);
  expect(document.activeElement?.textContent).toBe('View the map');
});

it('shows the eventual outcome after loading an unfinished save', async () => {
  dismiss();
  await act(async () => { await useGame.getState().loadSave(unfinishedSave); skipEndFilms(); });
  expect(host.querySelector('dialog')).toBeNull();
  expect(useGame.getState().outcomeDismissed).toBe(false);
  // The next turn finishes the installed game, retaining the same client and screen.
  act(() => useGame.setState({ views: useGame.getState().views!.map((v) => ({ ...v, finished: true, winner: v.team })) }));
  expect(host.querySelector('dialog')!.open).toBe(true);
});

it('resets dismissal for an installed online session and a replacement game on the same socket', () => {
  finishMomentFilm('victory', 'remote:g1');
  finishMomentFilm('victory', 'remote:g2');
  const socket = new FakeSocket('ws://host/ws');
  vi.stubGlobal('WebSocket', class { constructor() { return socket; } });
  const view = useGame.getState().views![0];
  dismiss();
  act(() => {
    useGame.getState().joinSeat(0, 'Ada');
    socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
    socket.push({ type: 'view', view });
  });
  expect(host.querySelector('dialog')!.open).toBe(true);
  dismiss();
  act(() => socket.push({ type: 'view', view }));
  expect(host.querySelector('dialog')).toBeNull(); // Same session's ordinary refresh retains dismissal.
  act(() => {
    socket.push({ type: 'welcome', seat: 0, game_id: 'g2', orders: [] });
    socket.push({ type: 'view', view });
  });
  expect(host.querySelector('dialog')!.open).toBe(true);
});

async function showDefeat(dead = [0]) {
  await act(async () => {
    await useGame.getState().loadSave(unfinishedSave);
    skipEndFilms();
    useGame.setState({
      views: useGame.getState().views!.map((v) => ({ ...v, turn: 9,
        players: v.players.map((p) => ({ ...p, alive: !dead.includes(p.id) })),
      })),
      eliminationTurns: { 0: 7, 1: 8 },
    });
  });
}

it('shows an unfinished eliminated empire a labelled Defeat modal with turn, cause and observer actions', async () => {
  await showDefeat();
  const dialog = host.querySelector('dialog')!;
  expect(dialog.open).toBe(true);
  expect(document.getElementById(dialog.getAttribute('aria-labelledby')!)?.textContent).toBe('Defeat');
  expect(dialog.textContent).toContain('Your empire has fallen');
  expect(dialog.textContent).toContain('Eliminated on turn 7');
  // Said once: no second line without a rank at elimination.
  expect([...dialog.querySelectorAll('.gr-reason p')].map((p) => p.textContent)).toEqual(['Your empire has fallen.']);
  expect(document.activeElement?.textContent).toBe('Watch the rest of the game');
  // Your own leader, drained of colour, under a red ribbon.
  expect(dialog.querySelector('.go-hero .pf')!.classList.contains('fallen')).toBe(true);
  expect(dialog.querySelector('.go-hero .rb')?.textContent).toBe('Fallen');
  expect([...dialog.querySelectorAll('button')].map((b) => b.textContent)).toEqual(['Watch the rest of the game', 'Resolve to the end', 'Return to title']);
  dismiss();
  expect(host.querySelector('dialog')).toBeNull();
  expect(useGame.getState().outcomeDismissed).toBe(false);
  expect(useGame.getState().defeatDismissed).toEqual([0]);
});

it('offers automatic resolution only once all human empires are dead', async () => {
  await showDefeat([0]);
  const resolve = vi.fn();
  act(() => useGame.setState({ resolveToEnd: resolve }));
  const button = [...host.querySelectorAll('button')].find((b) => b.textContent === 'Resolve to the end')!;
  expect(button).toBeDefined();
  act(() => button.click());
  expect(resolve).toHaveBeenCalledOnce();
});

it('returns to title from Defeat and resets dismissal when an eliminated save is loaded', async () => {
  await showDefeat();
  const title = [...host.querySelectorAll('button')].find((b) => b.textContent === 'Return to title')!;
  act(() => title.click());
  expect(useGame.getState().screen).toBe('title');
  const client = new FixtureClient();
  client.load(unfinishedSave.game);
  client.debugState().players[0].alive = false;
  const defeatedSave = saveFile(client, [client.view(0)]);
  dismiss();
  await act(async () => { await useGame.getState().loadSave(defeatedSave); skipEndFilms(); root.render(<StrictMode><GameOver /></StrictMode>); });
  expect(host.querySelector('dialog')!.open).toBe(true);
  expect(host.querySelector('h1')?.textContent).toBe('Defeat');
  // Saves have no elimination history: show the current turn, not an invented elimination turn.
  expect(host.querySelector('.go-kicker')?.textContent).toContain(`Turn ${defeatedSave.turn}`);
});

it('names how the game was won: VP target, last team standing, or turn limit', () => {
  const track = (team: number, vp: number, alive: boolean, isMine = false) => ({
    team, members: [{ id: team, name: `P${team}` }], label: `P${team}`, vp, target: 10, progress: vp / 10, needed: 10 - vp, isMine, alive, rank: 0,
  }) as unknown as TeamTrack;
  const me = track(0, 5, true, true);
  expect(winReason(me, [me, track(1, 3, false)], 10)).toBe('You are the last empire standing.');
  const rival = track(1, 3, true);
  expect(winReason(rival, [rival, track(0, 2, false, true)], 10)).toBe('P1 is the last empire standing.');
  const aztecs = { ...track(2, 3, true), label: 'Aztecs' } as TeamTrack;
  expect(winReason(aztecs, [aztecs, track(0, 2, false, true)], 10)).toBe('The Aztecs are the last empire standing.');
  expect(winReason(me, [me, track(1, 3, true)], 10)).toBe('You had the most VP at the turn limit.');
  const done = track(0, 10, true, true);
  expect(winReason(done, [done, track(1, 3, true)], 10)).toBe('You held the 10 VP target for 10 turns.');
  expect(winReason(done, [done, track(1, 3, true)], 5)).toBe('You held the 10 VP target for 5 turns.');
  const reason = "Ada holds the last capital: every rival's capital has fallen";
  expect(winReason(done, [done, track(1, 3, true)], 10, reason)).toBe("You won. Every rival's original capital has been taken or destroyed.");
  expect(winReason(rival, [rival, track(0, 2, true, true)], 10, reason)).toBe("P1 won. Every rival's original capital has been taken or destroyed.");
  // The GameWon reason decides: a team over its target at the turn limit had not finished holding.
  expect(winReason(done, [done, track(1, 3, true)], 10, 'Ada held 10 of 10 VP for 10 turns')).toBe('You held the 10 VP target for 10 turns.');
  expect(winReason(done, [done, track(1, 3, true)], 10, 'Ada has the most VP (11) at the turn limit')).toBe('You had the most VP at the turn limit.');
});

function withHistory() {
  act(() => useGame.setState({
    outcomeDismissed: false,
    views: useGame.getState().views!.map((v) => ({
      ...v,
      history: {
        first_turn: 1,
        empires: v.players.map((p) => ({ vp: [0, 1, 2 + p.id], cities: [1, 1, 2], population: [1, 2, 3], science: [1, 2, 3], gold: [10, 20, 30], army: [5, 6, 7], techs: [0, 1, 1], era: [1, 1, 2] })),
        chronicle: [
          { kind: 'Founded', turn: 1, player: 0, city: 'Kyoto' },
          { kind: 'Era', turn: 3, player: 0, era: 2, first: true },
          { kind: 'Won', turn: 3, team: v.team, reason: 'Ada held 10 of 10 VP for 10 turns' },
        ],
      },
    })),
  }));
}
const button = (name: string) => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === name);

it('with a recorded history, the reveal leads to the game report, whose primary returns to title', () => {
  withHistory();
  const dialog = host.querySelector('dialog')!;
  expect(dialog.dataset.stage).toBe('reveal');
  expect(document.activeElement?.textContent).toBe('See the game report');
  expect([...dialog.querySelectorAll('.gr-actions button')].map((b) => b.textContent)).toEqual(['See the game report', 'One more turn', 'Keep looking at the map', 'Return to title']);
  act(() => button('See the game report')!.click());
  expect(dialog.dataset.stage).toBe('report');
  expect(host.querySelector('[data-testid="postgame-report"]')).not.toBeNull();
  // Focus starts on the first tab, so a stray Return never leaves the game.
  expect(document.activeElement?.getAttribute('role')).toBe('tab');
  expect(document.activeElement?.textContent).toContain('Victory race');
  expect(host.querySelector('.pg-actions .btn.primary')?.textContent).toBe('Return to title');
  expect(host.querySelectorAll('.pg-legend .pg-key')).toHaveLength(useGame.getState().views![0].players.length);
  // The tabs switch with the arrow keys.
  key(document.activeElement as HTMLElement, 'ArrowRight');
  expect(document.activeElement?.textContent).toContain('Empires over time');
  act(() => button(' Timeline')?.click() ?? [...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')][2].click());
  expect(host.querySelector('.pg-timeline')?.textContent).toContain('You founded Kyoto');
  act(() => [...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')][3].click());
  expect(host.querySelectorAll('.pg-table tbody tr')).toHaveLength(useGame.getState().views![0].players.length);
});

it('closes the report to the map, reopens it straight to the report, and replays the reveal', () => {
  withHistory();
  act(() => button('See the game report')!.click());
  act(() => button('Keep looking at the map')!.click());
  expect(host.querySelector('dialog')).toBeNull();
  expect(useGame.getState().outcomeDismissed).toBe(true);
  act(() => useGame.getState().openGameReport());
  expect(host.querySelector('dialog')!.dataset.stage).toBe('report');
  act(() => button('Replay the reveal')!.click());
  expect(host.querySelector('dialog')!.dataset.stage).toBe('reveal');
  expect(host.querySelector('[data-testid="game-reveal"]')!.getAttribute('data-settled')).toBe('false');
  act(() => button('Return to title')!.click());
  expect(useGame.getState().screen).toBe('title');
});

it('Return during the reveal finishes it instead of acting; the next Return opens the report', () => {
  withHistory();
  const primary = document.activeElement as HTMLButtonElement;
  key(primary, 'Enter');
  expect(host.querySelector('[data-testid="game-reveal"]')!.getAttribute('data-settled')).toBe('true');
  expect(host.querySelector('dialog')!.dataset.stage).toBe('reveal');
  // The standings show their final numbers once settled.
  expect(host.querySelector('.go-row b')?.getAttribute('aria-label')).toMatch(/^\d+ of \d+ VP$/);
});

it('settles a running victory reveal when Map animations is switched Off', () => {
  expect(host.querySelector('[data-testid="game-reveal"]')?.getAttribute('data-settled')).toBe('false');
  act(() => useCombatFx.getState().update({ enabled: false }));
  expect(host.querySelector('[data-testid="game-reveal"]')?.getAttribute('data-settled')).toBe('true');
  expect(host.querySelector('.go-row b')?.getAttribute('aria-label')).toMatch(/^\d+ of \d+ VP$/);
});


it('plays victory once and skips to the result without dismissing it', () => {
  resetMomentFilms();
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  const now = vi.spyOn(performance, 'now').mockReturnValue(1000);
  act(() => root.render(<StrictMode><GameOver /></StrictMode>));
  expect(host.querySelector('[data-testid="victory-cinematic"]')).not.toBeNull();
  const dialog = host.querySelector('dialog')!;
  key(dialog, 'Escape');
  expect(host.querySelector('video')).toBeNull();
  expect(dialog.open).toBe(true);
  key(dialog, 'Escape');
  expect(dialog.open).toBe(true);
  now.mockReturnValue(1700);
  key(dialog, 'Escape');
  expect(host.querySelector('dialog')).toBeNull();
  act(() => useGame.setState({ outcomeDismissed: false }));
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('dialog')!.open).toBe(true);
});

it('bypasses the result film with Map animations off', () => {
  resetMomentFilms();
  act(() => useCombatFx.getState().update({ enabled: false }));
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('dialog')!.dataset.stage).toBe('reveal');
});

it('never shows a personal victory or defeat film in observer mode', () => {
  resetMomentFilms();
  act(() => useGame.setState((s) => ({ observer: { ...s.observer, active: true } })));
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('dialog')!.textContent).toContain('wins');
});

it('honours reduced motion for result films', () => {
  resetMomentFilms();
  act(() => root.unmount()); root = createRoot(host);
  vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() } as unknown as MediaQueryList);
  act(() => root.render(<GameOver />));
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('dialog')!.dataset.stage).toBe('reveal');
});

it('plays the defeat film for a rival victory and restores the result primary after media failure', () => {
  resetMomentFilms();
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  act(() => useGame.setState((s) => ({ views: s.views!.map((v) => ({ ...v, winner: 1 })) })));
  const film = host.querySelector('[data-testid="defeat-cinematic"]');
  expect(film).not.toBeNull();
  act(() => film!.querySelector('video')!.dispatchEvent(new Event('error')));
  expect(host.querySelector('video')).toBeNull();
  expect(host.querySelector('dialog')!.dataset.stage).toBe('reveal');
  expect(document.activeElement).toBe(host.querySelector('[data-go-primary]'));
});

it('offers One more turn on single-player local victory (reveal and report) and resumes play when clicked', () => {
  const baseView = structuredClone(useGame.getState().views![0]);
  baseView.finished = true;
  baseView.winner = baseView.team;
  baseView.players = baseView.players.map((p, i) => ({ ...p, is_human: i === 0, alive: true }));
  let continued = false;
  const mockClient = {
    ...useGame.getState().client!,
    kind: 'wasm' as const,
    continueAfterVictory: () => { continued = true; },
    view: () => ({ ...baseView, finished: !continued, continued_after_victory: continued, history: undefined }),
    save: () => '{}',
    hash: () => 'continued-hash',
  };
  act(() => useGame.setState({
    client: mockClient,
    humans: [0],
    seat: 0,
    outcomeDismissed: false,
    outcomeStage: 'reveal',
    views: [{
      ...baseView,
      history: {
        first_turn: 1,
        empires: baseView.players.map((p) => ({ vp: [0, 1, 2 + p.id], cities: [1, 1, 2], population: [1, 2, 3], science: [1, 2, 3], gold: [10, 20, 30], army: [5, 6, 7], techs: [0, 1, 1], era: [1, 1, 2] })),
        chronicle: [{ kind: 'Won', turn: 3, team: baseView.team, reason: 'Ada held 10 of 10 VP for 10 turns' }],
      },
    }],
  }));
  // Present on victory reveal
  expect(button('One more turn')).toBeTruthy();
  // Also present on post-game report
  act(() => button('See the game report')!.click());
  expect(button('One more turn')).toBeTruthy();
  // Clicking resumes play, hides modal, and sets continued_after_victory
  act(() => button('One more turn')!.click());
  expect(continued).toBe(true);
  expect(host.querySelector('dialog')).toBeNull();
  const nextView = useGame.getState().views![0];
  expect(nextView.finished).toBe(false);
  expect(nextView.continued_after_victory).toBe(true);
  expect(nextView.winner).toBe(baseView.team);
});

it('hides One more turn in local multiplayer, for an online guest, observer, and defeat', () => {
  const baseView = structuredClone(useGame.getState().views![0]);
  baseView.finished = true;
  baseView.winner = baseView.team;
  const wasmLike = { ...useGame.getState().client!, kind: 'wasm' as const, continueAfterVictory: () => {} };

  // Two-human multiplayer
  act(() => useGame.setState({
    client: wasmLike,
    humans: [0, 1],
    outcomeDismissed: false,
    views: [{ ...baseView, players: baseView.players.map((p, i) => ({ ...p, is_human: i < 2, alive: true })) }],
  }));
  expect(button('One more turn')).toBeUndefined();

  // An online guest (this tab is not hosting)
  act(() => useGame.setState({
    client: { ...wasmLike, kind: 'remote' as const },
    humans: [0],
    outcomeDismissed: false,
    views: [{ ...baseView, players: baseView.players.map((p, i) => ({ ...p, is_human: i === 0, alive: true })) }],
  }));
  expect(button('One more turn')).toBeUndefined();

  // Rival victory (defeat)
  act(() => useGame.setState({
    client: wasmLike,
    humans: [0],
    outcomeDismissed: false,
    views: [{ ...baseView, winner: baseView.team + 1, players: baseView.players.map((p, i) => ({ ...p, is_human: i === 0, alive: true })) }],
  }));
  expect(button('One more turn')).toBeUndefined();

  // Observer mode
  act(() => useGame.setState({
    client: wasmLike,
    humans: [0],
    outcomeDismissed: false,
    observer: { ...useGame.getState().observer, active: true },
    views: [{ ...baseView, players: baseView.players.map((p, i) => ({ ...p, is_human: i === 0, alive: true })) }],
  }));
  expect(button('One more turn')).toBeUndefined();
});

it('lets the online host continue a game a guest won, and only the host', () => {
  const baseView = structuredClone(useGame.getState().views![0]);
  baseView.finished = true;
  // Seat 0 (the host) and a guest on another team are human; the guest's team won.
  const guestTeam = baseView.team + 1;
  baseView.players = baseView.players.map((p, i) => ({ ...p, is_human: i < 2, alive: true, team: i === 1 ? guestTeam : p.team }));
  baseView.winner = guestTeam;
  let sent = 0;
  const remote = Object.assign(Object.create(RemoteClient.prototype) as RemoteClient, {
    ...useGame.getState().client!,
    kind: 'remote' as const,
    continueGame: () => { sent += 1; return true; },
  });
  const show = () => act(() => useGame.setState({ client: remote, humans: [0], seat: 0, outcomeDismissed: false, views: [{ ...baseView }] }));

  show();
  expect(button('One more turn')).toBeUndefined();

  setLocalEndpoint({ fetch: async () => ({ ok: true, status: 200, text: async () => '{}' }), socket: () => new FakeSocket('loopback') });
  try {
    show();
    act(() => button('One more turn')!.click());
    expect(sent).toBe(1);
    expect(host.querySelector('dialog')).toBeNull();

    // An AI's win cannot continue.
    act(() => useGame.setState({ outcomeDismissed: false, views: [{ ...baseView, winner: baseView.team + 2 }] }));
    expect(button('One more turn')).toBeUndefined();
  } finally {
    setLocalEndpoint(null);
  }
});

it('Map Replay exposes proper radiogroup keyboard navigation, native empire buttons, and stable chronicle keys', () => {
  act(() => useGame.setState({
    outcomeDismissed: false,
    views: useGame.getState().views!.map((v) => ({
      ...v,
      replay_terrain: new Array(v.width * v.height).fill('Plains'),
      history: {
        first_turn: 1,
        empires: v.players.map((p) => ({
          vp: [0, 1, 2 + p.id],
          cities: [1, 1, 2],
          population: [1, 2, 3],
          science: [1, 2, 3],
          gold: [10, 20, 30],
          army: [5, 6, 7],
          techs: [0, 1, 1],
          era: [1, 1, 2],
        })),
        chronicle: [
          { kind: 'Founded', turn: 1, player: 0, city: 'Kyoto' },
          { kind: 'Era', turn: 2, player: 0, era: 2, first: true },
          { kind: 'Won', turn: 3, team: v.team, reason: 'Ada held 10 of 10 VP for 10 turns' },
        ],
        owner_deltas: [[[0, 0]], [[1, 0]], [[2, 0]]],
        city_events: [{ kind: 'Founded', turn: 1, tile: 0, owner: 0, name: 'Kyoto', capital: true }],
      },
    })),
  }));
  act(() => button('See the game report')!.click());
  const replayTab = [...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((b) => b.textContent?.includes('Map replay'))!;
  expect(replayTab).toBeDefined();
  act(() => replayTab.click());
  expect(host.querySelector('[data-testid="map-replay"]')).not.toBeNull();

  // Radiogroup: single tab stop (roving tabindex) + arrow-key selection.
  const radios = [...host.querySelectorAll<HTMLButtonElement>('.mr-speeds [role="radio"]')];
  expect(radios).toHaveLength(3);
  expect(radios.map((r) => r.tabIndex)).toEqual([0, -1, -1]);
  radios[0].focus();
  key(radios[0], 'ArrowRight');
  expect(radios.map((r) => r.getAttribute('aria-checked'))).toEqual(['false', 'true', 'false']);
  expect(radios.map((r) => r.tabIndex)).toEqual([-1, 0, -1]);
  expect(document.activeElement).toBe(radios[1]);
  key(radios[1], 'End');
  expect(radios[2].getAttribute('aria-checked')).toBe('true');
  expect(document.activeElement).toBe(radios[2]);

  // Empire filter buttons keep native button semantics inside <li> items.
  const empireList = host.querySelector('ul.mr-empires');
  expect(empireList).not.toBeNull();
  const empireButtons = [...empireList!.querySelectorAll<HTMLButtonElement>('li > button.mr-emp')];
  expect(empireButtons.length).toBe(useGame.getState().views![0].players.length);
  for (const btn of empireButtons) {
    expect(btn.getAttribute('role')).toBeNull();
    expect(btn.getAttribute('aria-pressed')).toBe('false');
  }

  // Chronicle button stays mounted (preserving focus) when stepping forward prepends a newer event.
  const firstEvBtn = host.querySelector<HTMLButtonElement>('[data-testid="replay-chronicle"] .mr-ev-btn')!;
  expect(firstEvBtn.textContent).toContain('Kyoto');
  firstEvBtn.focus();
  const nextBtn = host.querySelector<HTMLButtonElement>('button[aria-label="Next turn"]')!;
  act(() => nextBtn.click());
  const buttonsAfter = [...host.querySelectorAll<HTMLButtonElement>('[data-testid="replay-chronicle"] .mr-ev-btn')];
  expect(buttonsAfter).toHaveLength(2);
  expect(buttonsAfter[1]).toBe(firstEvBtn);
});

it('Map Replay updates a stationary hover tooltip across capture and clears it on raze', () => {
  const baseView = useGame.getState().views![0];
  expect(baseView.players.length).toBeGreaterThanOrEqual(2);
  const p0 = baseView.players[0];
  const p1 = baseView.players[1];

  act(() => useGame.setState({
    outcomeDismissed: false,
    views: useGame.getState().views!.map((v) => ({
      ...v,
      replay_terrain: new Array(v.width * v.height).fill('Plains'),
      history: {
        first_turn: 1,
        empires: v.players.map((p) => ({
          vp: [0, 1, 2 + p.id],
          cities: [1, 1, 0],
          population: [1, 2, 1],
          science: [1, 2, 3],
          gold: [10, 20, 30],
          army: [5, 6, 7],
          techs: [0, 1, 1],
          era: [1, 1, 2],
        })),
        chronicle: [
          { kind: 'Founded', turn: 1, player: p0.id, city: 'Kyoto' },
          { kind: 'Captured', turn: 2, city: 'Kyoto', from: p0.id, by: p1.id },
          { kind: 'Won', turn: 3, team: v.team, reason: 'Ada held 10 of 10 VP for 10 turns' },
        ],
        owner_deltas: [[[0, p0.id]], [[0, p1.id]], [[0, null]]],
        city_events: [
          { kind: 'Founded', turn: 1, tile: 0, owner: p0.id, name: 'Kyoto', capital: true },
          { kind: 'Transferred', turn: 2, tile: 0, owner: p1.id },
          { kind: 'Removed', turn: 3, tile: 0 },
        ],
      },
    })),
  }));

  act(() => button('See the game report')!.click());
  const replayTab = [...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((b) => b.textContent?.includes('Map replay'))!;
  act(() => replayTab.click());

  const canvas = host.querySelector<HTMLCanvasElement>('[data-testid="map-replay-canvas"]')!;
  const view = useGame.getState().views![0];
  const layout = minimapLayout(view, 220, 160);
  vi.spyOn(canvas, 'getBoundingClientRect').mockReturnValue({
    left: 0,
    top: 0,
    right: layout.w,
    bottom: layout.h,
    width: layout.w,
    height: layout.h,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  });

  const w = hexToPixel(hexAt(0, view.width), HEX_SIZE);
  const p = worldToMini(layout, w.x, w.y);

  // Hover over Kyoto on Turn 1 and keep the pointer stationary across turns 2 and 3.
  act(() => {
    canvas.dispatchEvent(new PointerEvent('pointermove', { clientX: p.x, clientY: p.y, bubbles: true }));
  });
  const tipTurn1 = host.querySelector('.mr-tip');
  expect(tipTurn1).not.toBeNull();
  expect(tipTurn1!.textContent).toContain('Kyoto');
  expect(tipTurn1!.textContent).toContain('You');

  // Turn 2: Kyoto is captured by player 1 while pointer stays still.
  const nextBtn = host.querySelector<HTMLButtonElement>('button[aria-label="Next turn"]')!;
  act(() => nextBtn.click());
  const tipTurn2 = host.querySelector('.mr-tip');
  expect(tipTurn2).not.toBeNull();
  expect(tipTurn2!.textContent).toContain('Kyoto');
  expect(tipTurn2!.textContent).toContain(p1.faction);
  expect(tipTurn2!.textContent).not.toContain('You');

  // Turn 3: Kyoto is razed while pointer stays still; tooltip must clear.
  act(() => nextBtn.click());
  expect(host.querySelector('.mr-tip')).toBeNull();
});

it('Map Replay offers Download video with progress and Cancel when supported and baseline is valid', () => {
  const baseView = useGame.getState().views![0];
  const p0 = baseView.players[0];
  const p1 = baseView.players[1];

  const stopTrack = vi.fn();
  const origCaptureStream = HTMLCanvasElement.prototype.captureStream;
  Object.defineProperty(HTMLCanvasElement.prototype, 'captureStream', {
    configurable: true,
    writable: true,
    value: vi.fn(() => ({ getTracks: () => [{ stop: stopTrack }] }) as unknown as MediaStream),
  });

  const fakeCtx = {
    canvas: { width: 1920, height: 1080 },
    fillStyle: '',
    strokeStyle: '',
    lineWidth: 1,
    lineCap: 'butt',
    lineJoin: 'miter',
    globalAlpha: 1,
    font: '',
    textAlign: 'left',
    textBaseline: 'top',
    setTransform: vi.fn(),
    clearRect: vi.fn(),
    fillRect: vi.fn(),
    strokeRect: vi.fn(),
    drawImage: vi.fn(),
    beginPath: vi.fn(),
    closePath: vi.fn(),
    moveTo: vi.fn(),
    lineTo: vi.fn(),
    arc: vi.fn(),
    rect: vi.fn(),
    fill: vi.fn(),
    stroke: vi.fn(),
    save: vi.fn(),
    restore: vi.fn(),
    measureText: vi.fn((t: string) => ({ width: t.length * 10 })),
    fillText: vi.fn(),
  } as unknown as CanvasRenderingContext2D;
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(fakeCtx);

  class StubRecorder {
    static isTypeSupported = vi.fn(() => true);
    state: 'inactive' | 'recording' = 'inactive';
    mimeType = 'video/webm';
    ondataavailable: ((ev: BlobEvent) => void) | null = null;
    onerror: (() => void) | null = null;
    onstop: (() => void) | null = null;
    start() { this.state = 'recording'; }
    stop() {
      this.state = 'inactive';
      this.onstop?.();
    }
  }
  vi.stubGlobal('MediaRecorder', StubRecorder);
  vi.stubGlobal('requestAnimationFrame', vi.fn(() => 1));
  vi.stubGlobal('cancelAnimationFrame', vi.fn());

  try {
    act(() => useGame.setState({
      outcomeDismissed: false,
      views: useGame.getState().views!.map((v) => ({
        ...v,
        replay_terrain: new Array(v.width * v.height).fill('Plains'),
        history: {
          first_turn: 1,
          empires: v.players.map((p) => ({
            vp: [0, 2 + p.id],
            cities: [1, 1],
            population: [1, 2],
            science: [1, 2],
            gold: [10, 20],
            army: [5, 6],
            techs: [0, 1],
            era: [1, 2],
          })),
          chronicle: [
            { kind: 'Won', turn: 2, team: v.team, reason: 'Victory' },
          ],
          owner_deltas: [[[0, p0.id], [1, p1.id]], [[1, p0.id]]],
          city_events: [
            { kind: 'Founded', turn: 1, tile: 0, owner: p0.id, name: 'Kyoto', capital: true },
          ],
        },
      })),
    }));

    act(() => button('See the game report')!.click());
    const replayTab = [...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((b) => b.textContent?.includes('Map replay'))!;
    act(() => replayTab.click());

    const exportBtn = host.querySelector<HTMLButtonElement>('[data-testid="replay-export-btn"]');
    expect(exportBtn).not.toBeNull();
    expect(exportBtn!.textContent).toBe('Download video');

    // Start export -> shows progress + Cancel button
    act(() => exportBtn!.click());
    expect(host.querySelector('[data-testid="replay-export-progress"]')?.textContent).toContain('Exporting');
    const cancelBtn = host.querySelector<HTMLButtonElement>('[data-testid="replay-export-cancel"]');
    expect(cancelBtn).not.toBeNull();

    // Cancel -> restores Download video button and stops stream tracks
    act(() => cancelBtn!.click());
    expect(host.querySelector('[data-testid="replay-export-btn"]')).not.toBeNull();
    expect(stopTrack).toHaveBeenCalled();

    // Start a second export, then replace the replay with a different finished game having the SAME
    // turn range (firstTurn=1, lastTurn=2): recorder must cancel AND progress UI must reset.
    stopTrack.mockClear();
    act(() => host.querySelector<HTMLButtonElement>('[data-testid="replay-export-btn"]')!.click());
    expect(host.querySelector('[data-testid="replay-export-progress"]')).not.toBeNull();

    act(() => useGame.setState({
      views: useGame.getState().views!.map((v) => ({
        ...v,
        history: { ...v.history! },
      })),
    }));
    expect(stopTrack).toHaveBeenCalled();
    expect(host.querySelector('[data-testid="replay-export-progress"]')).toBeNull();
    expect(host.querySelector('[data-testid="replay-export-btn"]')).not.toBeNull();

    // Start export again, then toggle prefers-reduced-motion mid-export: the active recorder and
    // progress/Cancel UI must stay intact (never hidden while still recording).
    stopTrack.mockClear();
    const listeners: Array<() => void> = [];
    let reduced = false;
    const origMatchMedia = window.matchMedia;
    window.matchMedia = vi.fn((query: string) => ({
      matches: query.includes('prefers-reduced-motion') ? reduced : false,
      media: query,
      onchange: null,
      addListener: () => {},
      removeListener: () => {},
      addEventListener: (_: string, cb: () => void) => { listeners.push(cb); },
      removeEventListener: () => {},
      dispatchEvent: () => false,
    })) as unknown as typeof window.matchMedia;
    try {
      // Re-mount replay tab so useReducedMotion subscribes to our mocked matchMedia.
      const raceTab = [...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((b) => b.textContent?.includes('Victory race'))!;
      act(() => raceTab.click());
      act(() => replayTab.click());

      act(() => host.querySelector<HTMLButtonElement>('[data-testid="replay-export-btn"]')!.click());
      expect(host.querySelector('[data-testid="replay-export-progress"]')).not.toBeNull();

      reduced = true;
      act(() => { listeners.forEach((cb) => cb()); });
      expect(stopTrack).not.toHaveBeenCalled();
      expect(host.querySelector('[data-testid="replay-export-progress"]')).not.toBeNull();
      expect(host.querySelector('[data-testid="replay-export-cancel"]')).not.toBeNull();

      act(() => host.querySelector<HTMLButtonElement>('[data-testid="replay-export-cancel"]')!.click());
      expect(stopTrack).toHaveBeenCalled();
    } finally {
      window.matchMedia = origMatchMedia;
    }
  } finally {
    Object.defineProperty(HTMLCanvasElement.prototype, 'captureStream', {
      configurable: true,
      writable: true,
      value: origCaptureStream,
    });
  }
});

it('in an all-AI observer game, shows seat 0 empire name instead of You in final standings and report', () => {
  withHistory();
  act(() => useGame.setState({
    observer: { ...useGame.getState().observer, active: true, perspective: 'god' },
  }));
  const dialog = host.querySelector('dialog')!;
  const names = [...dialog.querySelectorAll('.go-row .go-name')].map((el) => el.textContent?.trim() ?? '');
  expect(names.length).toBeGreaterThan(0);
  expect(names.some((n) => n === 'You' || n.startsWith('Your team'))).toBe(false);
  expect(dialog.querySelector('.go-row.mine')).toBeNull();

  act(() => button('See the game report')!.click());
  const legendNames = [...dialog.querySelectorAll('.pg-legend .pg-key-name')].map((el) => el.textContent?.trim() ?? '');
  expect(legendNames.length).toBeGreaterThan(0);
  expect(legendNames).not.toContain('You');
  expect(dialog.querySelector('.pg-legend .pg-key.mine')).toBeNull();

  const timelineTab = [...dialog.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((b) => b.textContent?.includes('Timeline'))!;
  act(() => timelineTab.click());
  expect([...dialog.querySelectorAll('.pg-switch button')].map((b) => b.textContent)).toEqual(['Key events', 'Every empire']);
});

it('paints the latest Age when the winner skipped an old technology (issue 2108)', () => {
  const view = useGame.getState().views![0];
  // The core keeps an empire's era at the first era with a technology it does not know.
  const late = { ...view, players: view.players.map((p) => ({ ...p, era: 1 })), world_age: 6 };
  act(() => useGame.setState({ views: [late] }));
  const painted = host.querySelector<HTMLImageElement>('.gr-art img')!.getAttribute('src');
  expect(painted).toBe(eraArt(5)!.small);
  expect(painted).not.toBe(eraArt(0)!.small);
});

it('in a Blitz score game, the report legend lists final scores in score order and notes the game was decided on score', () => {
  withHistory();
  const base = useGame.getState().views![0]!;
  // withHistory() gives higher VP to later seats (2 + p.id), while seat 0 has the highest score.
  const scoredPlayers = base.players.map((p, i) => ({
    ...p,
    score: [['Cities', i === 0 ? 12 : i === 1 ? 8 : 5, i === 0 ? 1200 : i === 1 ? 800 : 500]] as [import('../types').ScorePart, number, number][],
  }));
  const blitzView = {
    ...base,
    turn: 41,
    turn_limit: 40,
    finished: true,
    winner: scoredPlayers[0]!.team,
    players: scoredPlayers,
    history: { ...base.history!, chronicle: [{ kind: 'Won' as const, turn: 40, team: scoredPlayers[0]!.team, reason: 'You has the highest score (1200) at the turn limit' }] },
  };
  // The end screen: the table has every total, so the parts under it repeat none.
  act(() => useGame.setState({ views: [blitzView], outcomeDismissed: false, outcomeStage: 'reveal' }));
  expect([...host.querySelectorAll('.gr-table b')].map((b) => b.getAttribute('aria-label')).slice(0, 2)).toEqual(['1,200 points', '800 points']);
  expect([...host.querySelectorAll('[data-testid="score-breakdown"] li')].map((li) => li.textContent)).toEqual(['You · 12 cities: 1,200']);

  act(() => useGame.setState({ outcomeStage: 'report' }));
  const report = host.querySelector('[data-testid="postgame-report"]')!;
  const values = [...report.querySelectorAll('.pg-legend .pg-key b')].map((b) => b.textContent);
  expect(values.slice(0, 3)).toEqual(['1,200', '800', '500']);
  expect(report.textContent).not.toContain('Target 10 VP');
  expect(report.querySelector('.pg-note')!.textContent).toContain('The score decided the game');

  // The same game won early on a VP hold: the target it was won on shows, and the note does not credit the score.
  const held = { ...blitzView, history: { ...blitzView.history, chronicle: [{ ...blitzView.history.chronicle[0]!, reason: 'You held 10 of 10 VP for 10 turns' }] } };
  act(() => useGame.setState({ views: [held] }));
  expect(report.textContent).toContain('Target 10 VP');
  expect(report.querySelector('.pg-note')!.textContent).toMatch(/^Final scores are on the right\./);
});

it('charts score over time when it decided the game, and VP when it did not or a score is missing', () => {
  const base = useGame.getState().views![0]!;
  const report = () => host.querySelector('[data-testid="postgame-report"]')!;
  const chart = () => report().querySelector('.hc svg')!;
  const open = (view: typeof base) => act(() => useGame.setState({ views: [view], outcomeDismissed: false, outcomeStage: 'report' }));
  const lineOf = (view: typeof base, id: number) => report().querySelector(`.hc-line path[stroke="${postGame(view)!.empires.find((e) => e.id === id)!.ink}"]`)!.getAttribute('d')!;
  const readout = () => {
    key(chart() as unknown as HTMLElement, 'Home');
    key(chart() as unknown as HTMLElement, 'ArrowRight');
    return { unit: report().querySelector('.hc-readout-unit')!.textContent, rows: [...report().querySelectorAll('.hc-readout-row b')].map((b) => b.textContent) };
  };

  // The winner never held a VP. Its score line climbs, joined point to point, and the empire that fell on turn 2 stops there.
  const byScore = scoreGame(base);
  open(byScore);
  expect(chart().getAttribute('aria-label')).toBe('Score of every empire over the game');
  expect(lineOf(byScore, 0).match(/L/g)).toHaveLength(3);
  expect(lineOf(byScore, 0)).not.toMatch(/[HV]/);
  expect(lineOf(byScore, 2).match(/L/g)).toHaveLength(1);
  expect(report().querySelector('.hc-target')).toBeNull();
  expect(report().querySelector('.pg-note')!.textContent).toMatch(/^The score decided the game\. Score at the end of each turn\..*every empire’s score on that turn/);
  expect(report().querySelector('.pg-legend .pg-key b')!.textContent).toBe('900');
  const shown = readout();
  expect(shown.unit).toBe('Score');
  expect(shown.rows).toContain('300');

  // A draw in a score game was on score too.
  open(scoreGame(base, { reason: null }));
  expect(chart().getAttribute('aria-label')).toBe('Score of every empire over the game');

  // One short series, or none: VP, in steps, and said to be VP.
  for (const drop of [1, null]) {
    const view = scoreGame(base, { drop });
    open(view);
    expect(chart().getAttribute('aria-label')).toBe('VP of every empire over the game');
    expect(lineOf(view, 1)).toMatch(/H.*V/);
    expect(report().querySelector('.pg-note')!.textContent).toMatch(/^The score decided the game; final scores are on the right\. The chart shows VP at the end of each turn\./);
    expect(readout().unit).toBe('VP');
  }

  // Won early on VP or capitals: the VP race it was won on, with its target.
  for (const reason of ['Ada held 10 of 10 VP for 10 turns', 'Ada holds the last capital: every rival’s capital has fallen']) {
    const view = scoreGame(base, { reason });
    open(view);
    expect(chart().getAttribute('aria-label')).toBe('VP of every empire over the game');
    expect(report().querySelector('.pg-note')!.textContent).toMatch(/^Final scores are on the right\./);
    expect(report().querySelector('.hc-target') !== null).toBe(postGame(view)!.target !== null);
  }

  // Teammates keep a line each, and the legend still ranks every empire by its own score.
  const mates = { ...byScore, players: byScore.players.map((p) => (p.id === 1 ? { ...p, team: byScore.players[0]!.team } : p)),
    standings: byScore.standings.filter((s) => !s.members.includes(1)).map((s) => (s.members.includes(0) ? { ...s, members: [0, 1] } : s)) };
  open(mates);
  expect(chart().getAttribute('aria-label')).toBe('Score of every empire over the game');
  expect(report().querySelectorAll('.hc-line')).toHaveLength(mates.players.length);
  expect(report().querySelectorAll('.hc-line.mine')).toHaveLength(2);
});

it('lists the winner above you when the win was not on VP', () => {
  const v = useGame.getState().views![0];
  const rival = v.standings.find((s) => s.team !== v.team)!.team;
  const standings = v.standings.map((s) => ({ ...s, vp: s.team === rival ? 3 : s.team === v.team ? 8 : 0 }));
  const names = () => [...host.querySelectorAll('.gr-table .go-name')].map((n) => n.textContent);
  act(() => useGame.setState({ views: [{ ...v, standings, winner: rival }], outcomeDismissed: false }));
  expect(names()[1]).toBe('You');
  expect(host.querySelector('.gr-table .go-row')!.classList.contains('win')).toBe(true);
});

it('groups the timeline by era with each era\'s exact turn bounds', () => {
  const base = useGame.getState().views![0]!;
  const players = base.players.slice(0, 3);
  const sample = (vp: number[], era: number[]) => ({
    vp, cities: vp.map(() => 2), population: vp.map(() => 5), science: vp.map(() => 3),
    gold: vp.map(() => 50), army: vp.map((_, i) => 10 + i), techs: vp.map(() => 4), era,
  });
  const pg = postGame({
    ...base,
    players,
    finished: true,
    winner: players[0]!.team,
    history: {
      first_turn: 1,
      empires: [
        sample([0, 1, 2, 4, 8, 10], [1, 1, 2, 2, 3, 3]),
        sample([0, 1, 2, 3, 3, 4], [1, 1, 1, 2, 2, 3]),
        sample([0, 0, 1, 1, 0, 0], [1, 1, 1, 2, 2, 2]),
      ],
      chronicle: [
        { kind: 'Founded', turn: 1, player: players[0]!.id, city: 'Bern' },
        { kind: 'Era', turn: 3, player: players[0]!.id, era: 2, first: true },
        { kind: 'Won', turn: 6, team: players[0]!.team, reason: 'Player 1 held 10 of 10 VP for 10 turns' },
      ],
    },
  })!;
  expect(eraAt(pg.eras, 2)).toBe(1);
  expect(eraAt(pg.eras, 4)).toBe(2);
  expect(timelineByEra(pg, pg.timeline).map((g) => [g.era, g.from, g.to])).toEqual([[1, 1, 2], [2, 3, 4], [3, 5, 6]]);
});
