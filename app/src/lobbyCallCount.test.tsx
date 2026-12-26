// @vitest-environment happy-dom
// Verify `Game.lobby_call` stays strictly out of React render loops (1 initial `new` call inside
// `useState` lazy init on mount, 0 calls on unrelated re-renders/hover/seed typing/guest staging
// render) and fires at most 1 call per explicit edit or Start game click on both desktop
// (`LobbyScreen`) and phone (`SoloSetup`).
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useGame } from './store';
import { LobbyScreen } from './screens/LobbyScreen';
import { SoloSetup } from './mobile/pregame/SoloSetup';
import { configFromLobby, lobbyFromStaging, type StagingState } from './staging';
import { newLobby } from './lobby';
import { listAutosaves } from './platform/autosaveStore';

vi.mock('./screens/HexBackdrop', () => ({ HexBackdrop: () => null }));
vi.mock('./platform/autosaveStore', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./platform/autosaveStore')>();
  return { ...actual, listAutosaves: vi.fn(async () => []) };
});

let container: HTMLDivElement;
let root: Root;
let origLobbyCall: ((request: string) => string) | undefined;
let lobbyCallSpy: ReturnType<typeof vi.fn<(request: string) => string>>;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const g = globalThis as { __legatumLobbyCall?: (request: string) => string };
  origLobbyCall = g.__legatumLobbyCall;
  expect(origLobbyCall).toBeTypeOf('function');
  lobbyCallSpy = vi.fn((request: string) => origLobbyCall!(request));
  g.__legatumLobbyCall = lobbyCallSpy;

  localStorage.clear();
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ screen: 'setup', setupMode: 'solo' });
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(async () => {
  await act(async () => { root.unmount(); });
  container.remove();
  const g = globalThis as { __legatumLobbyCall?: (request: string) => string };
  g.__legatumLobbyCall = origLobbyCall;
  vi.unstubAllGlobals();
});

function click(el: Element | null, label: string) {
  expect(el, label).not.toBeNull();
  act(() => { (el as HTMLElement).click(); });
}

function lastCallMethod(): string {
  const last = lobbyCallSpy.mock.calls.at(-1)?.[0];
  expect(last).toBeTypeOf('string');
  const parsed = JSON.parse(last!) as { m: string; change?: { m: string } };
  return parsed.change ? `${parsed.m}:${parsed.change.m}` : parsed.m;
}

describe('lobby_call render isolation and per-edit call counts', () => {
  it('desktop LobbyScreen: 1 init call on mount, 0 on re-renders/hover/seed typing, 1 per edit & Start click', async () => {
    const startGame = vi.fn(async () => {});
    useGame.setState({ startGame });

    act(() => { root.render(createElement(LobbyScreen)); });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(1);
    expect(lastCallMethod()).toBe('new');

    // Unrelated re-renders, hover, and seed typing must not call lobby_call.
    act(() => { root.render(createElement(LobbyScreen)); });
    act(() => { useGame.setState({ error: 'temporary' }); });
    act(() => { useGame.setState({ error: null }); });
    const seatBtn = container.querySelector('.faction-current');
    act(() => { seatBtn?.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })); });
    const seedInput = container.querySelector<HTMLInputElement>('input[aria-label="Map seed"]');
    expect(seedInput).not.toBeNull();
    act(() => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
      setter.call(seedInput, '98765');
      seedInput!.dispatchEvent(new Event('input', { bubbles: true }));
    });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(1);

    // Clicking Map size -> Small: exactly 1 call.
    const mapGroup = container.querySelector('[role="radiogroup"][aria-label="Map size"]');
    const smallRadio = [...(mapGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Small')) ?? null;
    click(smallRadio, 'Small radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(2);
    expect(lastCallMethod()).toBe('apply:set_map_size');

    // Clicking Blitz -> On: 1 call; clicking Blitz again (no-op): 0 calls.
    const gameGroup = container.querySelector('[role="radiogroup"][aria-label="Game"]');
    const blitzRadio = [...(gameGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Blitz')) ?? null;
    click(blitzRadio, 'Blitz radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(3);
    expect(lastCallMethod()).toBe('apply:set_blitz');
    click(blitzRadio, 'Blitz radio no-op');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(3);

    // Clicking AI level -> Easy: 1 call; clicking Easy again (no-op): 0 calls.
    const aiGroup = container.querySelector('[role="radiogroup"][aria-label="AI level"]');
    const easyRadio = [...(aiGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Easy')) ?? null;
    click(easyRadio, 'Easy radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(4);
    expect(lastCallMethod()).toBe('apply:set_difficulty');
    click(easyRadio, 'Easy radio no-op');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(4);

    // Editing a seat (changing seat 2 team): 1 call.
    const teamSelect = container.querySelector<HTMLSelectElement>('select[aria-label="Seat 2 team"]');
    expect(teamSelect).not.toBeNull();
    act(() => {
      teamSelect!.value = '0';
      teamSelect!.dispatchEvent(new Event('change', { bubbles: true }));
    });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(5);
    expect(lastCallMethod()).toBe('apply:set_slot');

    // Clicking + Add an AI empire: 1 call.
    click(container.querySelector('button.add-seat'), 'Add seat button');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(6);
    expect(lastCallMethod()).toBe('apply:add_slot');

    // Clicking Remove seat: 1 call.
    click(container.querySelector('button.seat-remove'), 'Remove seat button');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(7);
    expect(lastCallMethod()).toBe('apply:remove_slot');

    // Clicking Start game: exactly 1 `setup` call.
    click(container.querySelector('button.lobby-go'), 'Start game button');
    await act(async () => { await Promise.resolve(); });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(8);
    expect(lastCallMethod()).toBe('setup');
    expect(startGame).toHaveBeenCalledTimes(1);
  });

  it('phone SoloSetup: 1 init call on mount, 0 on re-renders/More options, 1 per edit & Start tap', async () => {
    const startGame = vi.fn(async () => {});
    useGame.setState({ startGame });

    act(() => { root.render(createElement(SoloSetup)); });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(1);
    expect(lastCallMethod()).toBe('new');

    // Toggling "More options" and unrelated re-renders must not call lobby_call.
    click(container.querySelector('[data-testid="setup-more"]'), 'More options toggle');
    act(() => { root.render(createElement(SoloSetup)); });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(1);

    // Tapping First empire -> Watch, then Play (`setSlot`): 1 call each.
    const watchGroup = container.querySelector('[role="radiogroup"][aria-label="First empire: play or watch"]');
    const watchRadio = [...(watchGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent === 'Watch') ?? null;
    const playRadio = [...(watchGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent === 'Play') ?? null;
    click(watchRadio, 'Watch radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(2);
    expect(lastCallMethod()).toBe('apply:set_slot');
    click(playRadio, 'Play radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(3);
    expect(lastCallMethod()).toBe('apply:set_slot');

    // Tapping AI level -> Easy: 1 call; tapping Easy again (no-op): 0 calls.
    const aiGroup = container.querySelector('[data-testid="setup-ai-level"]');
    const easyRadio = [...(aiGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Easy')) ?? null;
    click(easyRadio, 'Phone Easy radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(4);
    expect(lastCallMethod()).toBe('apply:set_difficulty');
    click(easyRadio, 'Phone Easy radio no-op');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(4);

    // Tapping Map size -> Small: 1 call.
    const mapGroup = container.querySelector('[role="radiogroup"][aria-label="Map size"]');
    const smallRadio = [...(mapGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Small')) ?? null;
    click(smallRadio, 'Phone Small radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(5);
    expect(lastCallMethod()).toBe('apply:set_map_size');

    // Tapping stepper + and -: 1 call each.
    click(container.querySelector('button[aria-label="One more opponent"]'), 'Stepper +');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(6);
    expect(lastCallMethod()).toBe('apply:add_slot');
    click(container.querySelector('button[aria-label="One fewer opponent"]'), 'Stepper -');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(7);
    expect(lastCallMethod()).toBe('apply:remove_slot');

    // Tapping Blitz -> On: 1 call; tapping Blitz again: 0 calls.
    const gameGroup = container.querySelector('[role="radiogroup"][aria-label="Game"]');
    const blitzRadio = [...(gameGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Blitz')) ?? null;
    click(blitzRadio, 'Phone Blitz radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(8);
    expect(lastCallMethod()).toBe('apply:set_blitz');
    click(blitzRadio, 'Phone Blitz radio no-op');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(8);

    // Tapping Start game: exactly 1 `setup` call.
    click(container.querySelector('[data-testid="setup-start"]'), 'Phone Start game');
    await act(async () => { await Promise.resolve(); });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(9);
    expect(lastCallMethod()).toBe('setup');
    expect(startGame).toHaveBeenCalledTimes(1);
  });

  it('lobbyFromStaging (used during GuestRoom and StagingScreen renders) makes 0 lobby_call invocations even on mixed-level rooms', () => {
    const base = newLobby('host', '77');
    const { seed, ...config } = configFromLobby(base);
    config.seats = config.seats.map((s, i) => (s.kind === 'ai' ? { ...s, difficulty: i === 2 ? 'Easy' : 'Normal' } : s));
    const st: StagingState = { room_id: 'r1', config, seed, occupants: base.slots.map(() => null) };

    lobbyCallSpy.mockClear();
    const hydrated = lobbyFromStaging(st);
    expect(lobbyCallSpy).toHaveBeenCalledTimes(0);
    expect(hydrated.difficulty).toBe('Normal');
    expect(hydrated.slots.filter((s) => s.kind === 'ai').every((s) => s.difficulty === 'Normal')).toBe(true);
  });

  it('disables Start and shows the validation message when Seat 1 name is U+0085 (NEL)', () => {
    act(() => { root.render(createElement(LobbyScreen)); });
    const nameInput = container.querySelector<HTMLInputElement>('input[aria-label="Seat 1 name"]');
    expect(nameInput).not.toBeNull();
    act(() => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
      setter.call(nameInput, '\u0085');
      nameInput!.dispatchEvent(new Event('input', { bubbles: true }));
    });
    expect(container.querySelector('.lobby-problem')?.textContent).toBe('Every human seat needs a name.');
    const startBtn = container.querySelector<HTMLButtonElement>('button.lobby-go');
    expect(startBtn?.disabled).toBe(true);
  });

  it('surfaces buildSetup failures visibly in store and UI without an unhandled rejection', async () => {
    const startGame = vi.fn(async () => {});
    useGame.setState({ startGame });
    const rejections: unknown[] = [];
    const onUnhandled = (reason: unknown) => { rejections.push(reason); };
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    process.on('unhandledRejection', onUnhandled);
    try {
      act(() => { root.render(createElement(LobbyScreen)); });
      lobbyCallSpy.mockImplementation((request: string) => {
        const parsed = JSON.parse(request) as { m: string };
        if (parsed.m === 'setup') throw new Error('Setup rejected by engine');
        return origLobbyCall!(request);
      });
      click(container.querySelector('button.lobby-go'), 'Start game button');
      await act(async () => {
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(startGame).not.toHaveBeenCalled();
      expect(useGame.getState().screen).toBe('setup');
      expect(useGame.getState().error).toBe('The game could not start. Try again.');
      expect(container.querySelector('[role="alert"]')?.textContent).toBe('The game could not start. Try again.');
      expect(errorSpy).toHaveBeenCalledTimes(1);
      expect(rejections).toEqual([]);
    } finally {
      process.off('unhandledRejection', onUnhandled);
      errorSpy.mockRestore();
    }
  });

  it('surfaces listAutosaves failures with a plain-language message and allows clean retry', async () => {
    const startGame = vi.fn(async () => {});
    useGame.setState({ startGame });
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    try {
      vi.mocked(listAutosaves).mockRejectedValueOnce(new Error('IndexedDB unavailable'));
      act(() => { root.render(createElement(LobbyScreen)); });
      click(container.querySelector('button.lobby-go'), 'Start game button');
      await act(async () => {
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(startGame).not.toHaveBeenCalled();
      expect(useGame.getState().screen).toBe('setup');
      expect(useGame.getState().error).toBe('Could not check your saved game. Try again.');
      expect(container.querySelector('[role="alert"]')?.textContent).toBe('Could not check your saved game. Try again.');
      expect(errorSpy).toHaveBeenCalledTimes(1);

      // Retry succeeds cleanly once storage is available again.
      click(container.querySelector('button.lobby-go'), 'Start game button retry');
      await act(async () => {
        await Promise.resolve();
        await Promise.resolve();
      });
      expect(startGame).toHaveBeenCalledTimes(1);
    } finally {
      errorSpy.mockRestore();
    }
  });
});
