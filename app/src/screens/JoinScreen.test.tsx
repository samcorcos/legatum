// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { JoinScreen } from './JoinScreen';
import { FACTIONS } from '../data';
import { rememberSeat, serverBase } from '../remote';
import { missionTree } from '../missions/catalog';
import { useGame } from '../store';
import { FakeSocket } from '../test/fakeSocket';
import type { PlayerView } from '../types';

vi.mock('./HexBackdrop', () => ({ HexBackdrop: () => null }));

class Socket extends FakeSocket {
  static all: Socket[] = [];
  constructor(url: string) { super(url); Socket.all.push(this); }
}

let root: Root;
let host: HTMLDivElement;
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('WebSocket', Socket);
  // JoinScreen polls status; leave the installed status intact during this regression.
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: false })));
  Socket.all = [];
  sessionStorage.clear();
  document.body.innerHTML = '';
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  const seats = [{ seat: 0, player: 0, name: 'Ada', faction: 'India' as const, connected: false, reserved: false, ready: false, orders: 0 }];
  // The host's own tab may take any open seat, seat 0 included; the guest cases below turn is_local off.
  useGame.setState({ screen: 'join', net: {
    status: { mode: 'server', has_game: true, turn: 1, seats, is_local: true },
    mySeat: null, seats, conn: 'closed',
  } });
  act(() => root.render(<JoinScreen />));
});
afterEach(() => {
  act(() => { root.unmount(); useGame.getState().leaveOnline(); });
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it.each(['connecting', 'welcomed'] as const)('Back cancels a %s join, clears busy, and ignores late responses', (stage) => {
  act(() => host.querySelector<HTMLButtonElement>('.join-seat')!.click());
  const socket = Socket.all[0];
  if (stage === 'welcomed') act(() => {
    socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: 'old-game', orders: [] });
  });
  expect(useGame.getState().busy).toBe('Joining…');
  act(() => host.querySelector<HTMLButtonElement>('.setup-top button')!.click());
  expect(socket.readyState).toBe(3);
  expect(useGame.getState()).toMatchObject({ screen: 'title', busy: null, client: null, views: null, net: { conn: 'closed', mySeat: null } });

  const lateView = { me: 0, turn: 1, players: [{ id: 0, faction: 'India' }], units: [], cities: [], finished: true } as unknown as PlayerView;
  act(() => {
    socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: 'old-game', orders: [] });
    socket.push({ type: 'view', view: lateView });
    socket.push({ type: 'error', message: 'Late join failure' });
    vi.advanceTimersByTime(10_000);
  });
  expect(useGame.getState()).toMatchObject({ screen: 'title', busy: null, error: null, client: null, views: null });
  expect(Socket.all).toHaveLength(1);

  // A new attempt is independent of any final response from the cancelled socket.
  act(() => { useGame.getState().goto('join'); useGame.getState().joinSeat(0, 'Ada'); });
  act(() => socket.push({ type: 'view', view: lateView }));
  expect(useGame.getState()).toMatchObject({ screen: 'join', busy: 'Joining…', client: null });
  const next = Socket.all[1];
  act(() => {
    next.open();
    next.push({ type: 'welcome', seat: 0, game_id: 'new-game', orders: [] });
    next.push({ type: 'view', view: lateView });
  });
  expect(useGame.getState()).toMatchObject({ screen: 'game', busy: null, client: { kind: 'remote' } });
});

it('shows a connection notice right under the lede, above the seats, as an alert', () => {
  act(() => useGame.setState({ error: 'Too many people on your internet connection have joined this game. Close any extra windows, then join again.' }));
  const notice = host.querySelector('.toast')!;
  expect(notice.getAttribute('role')).toBe('alert');
  const seats = host.querySelector('.join-seats')!;
  expect(notice.compareDocumentPosition(seats) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(host.querySelector('.setup-lede')!.nextElementSibling).toBe(notice);
});

it('focuses the join code box on a locked game and marks a refused code in the box, not above the seats', () => {
  act(() => useGame.setState((s) => ({ net: { ...s.net!, locked: true } })));
  const input = host.querySelector<HTMLInputElement>('#join-code-input')!;
  expect(document.activeElement).toBe(input);

  act(() => useGame.getState().setJoinCodeText('WOLF41'));
  act(() => host.querySelector<HTMLButtonElement>('.join-seat')!.click());
  const socket = Socket.all[0];
  act(() => {
    socket.open();
    socket.push({ type: 'error', code: 'wrong_join_code', message: 'That private code is not right.' });
  });
  expect(useGame.getState()).toMatchObject({ busy: null, error: null, joinCodeRejected: 'WOLF41' });
  expect(host.querySelector('.toast')).toBeNull();
  expect(host.querySelector('.join-code')!.classList.contains('wrong')).toBe(true);
  expect(input.getAttribute('aria-invalid')).toBe('true');
  expect(host.querySelector('#join-code-hint')!.textContent!.trim()).toBe('Wrong code. Check it with the host and try again.');
  expect(host.querySelector('#join-code-hint .ui-mark')).not.toBeNull();
  expect(document.activeElement).toBe(input);

  // Changing the code clears the warning.
  act(() => useGame.getState().setJoinCodeText('WOLF42'));
  expect(host.querySelector('.join-code')!.classList.contains('wrong')).toBe(false);
  expect(host.querySelector('#join-code-hint')!.textContent).toBe('Now pick a seat.');
});

it('gives every people a Strength, a Price and a short Goal on lines of their own', () => {
  const seats = FACTIONS.map((faction, seat) => ({ seat, player: seat, name: faction, faction, connected: false, reserved: false, ready: false, orders: 0 }));
  const { net } = useGame.getState();
  act(() => useGame.setState({ net: { ...net!, status: { ...net!.status, seats }, seats } }));
  const cards = [...host.querySelectorAll('.join-seat')];
  expect(cards).toHaveLength(FACTIONS.length);
  for (const card of cards) {
    const lines = [...card.querySelectorAll('.join-rule > div')].map((l) => l.textContent!);
    expect(lines, card.textContent!).toEqual([expect.stringMatching(/^Strength: \S/), expect.stringMatching(/^Price: \S/), expect.stringMatching(/^Goal: [^·]+ · \+\d+ VP [^.]+$/)]);
  }
  expect(host.querySelector('.setup-lede')!.textContent).toMatch(/^Pick a seat to command that empire\. Turn \d+ is being planned\.$/);
});

it("lists this device's own seat first, and only that seat says Rejoin", () => {
  const seats = FACTIONS.slice(0, 3).map((faction, seat) => ({ seat, player: seat, name: `P${seat}`, faction, connected: false, reserved: false, ready: false, orders: 0 }));
  const show = () => act(() => useGame.setState((s) => ({ net: { ...s.net!, status: { ...s.net!.status, seats }, seats } })));
  const cards = () => [...host.querySelectorAll<HTMLElement>('.join-seat')];
  const actions = () => cards().map((c) => c.querySelector('.join-cta')!.textContent);
  show();
  expect(actions()).toEqual(['Play as P0', 'Play as P1', 'Play as P2']);
  const colours = cards().map((c) => c.style.getPropertyValue('--pc'));

  rememberSeat({ seat: 2, name: 'P2', gameId: null, token: 'mine', room: serverBase() });
  show();
  expect(actions()).toEqual(['Rejoin as P2', 'Play as P0', 'Play as P1']);
  expect(cards()[0].classList.contains('mine')).toBe(true);
  expect(host.querySelector('.setup-lede')!.textContent).toMatch(/^Rejoin your seat to keep playing\. Turn/);
  // Every people keeps its own colour when its card moves.
  expect(cards().map((c) => c.style.getPropertyValue('--pc'))).toEqual([colours[2], colours[0], colours[1]]);
});

it("says when this device's own seat is in use, and asks for no code to take it back", () => {
  const seats = FACTIONS.slice(0, 2).map((faction, seat) => ({ seat, player: seat, name: `P${seat}`, faction, connected: seat === 1, reserved: seat === 1, ready: false, orders: 0 }));
  rememberSeat({ seat: 1, name: 'P1', gameId: null, token: 'mine', room: serverBase() });
  act(() => useGame.setState((s) => ({ net: { ...s.net!, locked: true, status: { ...s.net!.status, seats, is_local: false }, seats } })));
  const mine = host.querySelector<HTMLButtonElement>('.join-seat')!;
  expect(mine.querySelector('.join-status')!.textContent).toBe('Your seat, in use right now');
  expect(mine.disabled).toBe(false);
  expect(host.querySelector('.setup-lede')!.textContent).toMatch(/^Take over your seat to play here\. Turn/);
  // The code is only for another seat, so its box doesn't take the keyboard.
  expect(host.querySelector('#join-code-hint')!.textContent).toBe('Only needed for a different seat.');
  expect(document.activeElement).not.toBe(host.querySelector('#join-code-input'));
});

it('asks for the private code when the host has opened this device\'s own seat', () => {
  const seats = [{ seat: 0, player: 0, name: 'P0', faction: FACTIONS[0], connected: true, reserved: true, ready: false, orders: 0 },
    { seat: 1, player: 1, name: 'P1', faction: FACTIONS[1], connected: false, reserved: false, ready: false, orders: 0 }];
  rememberSeat({ seat: 1, name: 'P1', gameId: null, token: 'mine', room: serverBase() });
  act(() => useGame.setState((s) => ({ net: { ...s.net!, locked: true, status: { ...s.net!.status, seats, is_local: false }, seats } })));
  expect(host.querySelector('#join-code-hint')!.textContent).toBe('Type the code the host gave you, then pick a seat.');
  expect(document.activeElement).toBe(host.querySelector('#join-code-input'));
  const own = host.querySelector<HTMLButtonElement>('.join-seat')!;
  expect(own.textContent).toContain('Rejoin as P1');
  expect(own.disabled).toBe(true);
  expect(own.classList.contains('mine')).toBe(false); // no button look while it waits for the code
  act(() => useGame.getState().setJoinCodeText('WOLF41'));
  expect(own.disabled).toBe(false);
  expect(own.classList.contains('mine')).toBe(true);
});

it('says when no seat is open, asks for no code, and asks the host only for a seat nobody is playing', () => {
  const seat = (n: number, connected: boolean, reserved: boolean) => ({ seat: n, player: n, name: `P${n}`, faction: FACTIONS[n], connected, reserved, ready: false, orders: 0 });
  const show = (seats: ReturnType<typeof seat>[]) => act(() => useGame.setState((s) => ({ net: { ...s.net!, locked: true, status: { ...s.net!.status, seats, is_local: false }, seats }, error: 'The host removed you from this game.' })));
  const lede = () => host.querySelector('.setup-lede')!;
  const actions = () => [...host.querySelectorAll('.join-seat')].map((c) => c.querySelector('.join-cta')?.textContent ?? null);
  show([seat(0, true, true), seat(1, true, true), seat(2, false, true)]);
  expect(lede().textContent).toMatch(/^No seat is open\. Ask the host to open one\. Turn/);
  expect(host.querySelector('#join-code-input')).toBeNull();
  expect(lede().nextElementSibling!.textContent).toBe('The host removed you from this game.');
  expect(actions()).toEqual([null, '\u00a0', 'Ask the host to open this seat']);

  // Someone is playing every seat: the host has none to open.
  show([seat(0, true, true), seat(1, true, true)]);
  expect(lede().textContent).toMatch(/^Every seat is taken\. Turn/);
  expect(host.querySelector('#join-code-input')).toBeNull();
  expect(actions()).toEqual([null, '\u00a0']);

  // The host opens a seat: the page asks for the code and a seat again, the open one first.
  show([seat(0, true, true), seat(1, true, true), seat(2, false, false)]);
  expect(lede().textContent).toMatch(/^Pick a seat/);
  expect(document.activeElement).toBe(host.querySelector('#join-code-input'));
  expect(actions()).toEqual(['Play as P2', null, '\u00a0']);
});

it('shows a guest the seats it can take first, and the rest as shut, with the host seat never on offer', () => {
  const seat = (n: number, connected: boolean, reserved: boolean) => ({ seat: n, player: n, name: `P${n}`, faction: FACTIONS[n], connected, reserved, ready: false, orders: 0 });
  const show = (seats: ReturnType<typeof seat>[]) => act(() => useGame.setState((s) => ({ net: { ...s.net!, status: { ...s.net!.status, seats, is_local: false }, seats } })));
  const cards = () => [...host.querySelectorAll<HTMLButtonElement>('.join-seat')]
    .map((c) => `${c.querySelector('.join-name')!.textContent} ${c.querySelector('.join-status')!.textContent}${c.classList.contains('shut') ? ', shut' : ''}${c.disabled ? ', disabled' : ''}`);
  // Nobody has taken the host's seat yet, but the host refuses it to every guest.
  show([seat(0, false, false), seat(1, true, true), seat(2, false, true), seat(3, false, false), seat(4, false, false)]);
  expect(cards()).toEqual(['P3 Open', 'P4 Open', 'P0 Host, shut, disabled', 'P1 In use, shut, disabled', 'P2 Reserved, shut, disabled']);

  // Someone takes P3 while P4 is still open: nothing moves under a finger.
  show([seat(0, true, true), seat(1, true, true), seat(2, false, true), seat(3, true, true), seat(4, false, false)]);
  expect(cards()).toEqual(['P3 In use, shut, disabled', 'P4 Open', 'P0 Host, shut, disabled', 'P1 In use, shut, disabled', 'P2 Reserved, shut, disabled']);

  // None is open, then the host opens P2: it leads the list.
  show([seat(0, true, true), seat(1, true, true), seat(2, false, true), seat(3, true, true), seat(4, true, true)]);
  show([seat(0, true, true), seat(1, true, true), seat(2, false, false), seat(3, true, true), seat(4, true, true)]);
  expect(cards()[0]).toBe('P2 Open');
  expect(cards().slice(1).every((c) => c.endsWith('shut, disabled'))).toBe(true);
});

it('renders a loading view with Back and error alert instead of a blank screen when net is null', () => {
  act(() => useGame.setState({ screen: 'join', net: null, error: 'Could not reach the game.' }));
  expect(host.querySelector('h2')?.textContent).toBe('Choose your seat');
  expect(host.querySelector('.waiting-host')?.textContent).toContain('Connecting to the game');
  expect(host.querySelector('.toast[role="alert"]')?.textContent).toBe('Could not reach the game.');
  const back = host.querySelector<HTMLButtonElement>('.setup-top button')!;
  expect(back.textContent).toContain('Back');
  act(() => back.click());
  expect(useGame.getState().screen).toBe('title');
});

it('a game with Mission trees shows each people’s tree in place of its goal; any other game keeps the goal', () => {
  const rows = () => [...host.querySelectorAll('.join-rule b')].map((b) => b.textContent);
  expect(rows()).toContain('Goal:');
  expect(rows()).not.toContain('Missions:');
  const net = useGame.getState().net!;
  act(() => useGame.setState({ net: { ...net, status: { ...net.status, missions: true } } }));
  expect(rows()).toContain('Missions:');
  expect(rows()).not.toContain('Goal:');
  expect(host.textContent).toContain(missionTree('India')!.title);
});
