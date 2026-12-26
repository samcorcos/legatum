// @vitest-environment happy-dom
// Verify `Game.lobby_call` stays strictly out of React render loops (0 calls on mount and
// unrelated re-renders) and fires exactly 1 call per map-size, Blitz, or seat-count click on both
// desktop (`LobbyScreen`) and phone (`SoloSetup`).
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useGame } from './store';
import { LobbyScreen } from './screens/LobbyScreen';
import { SoloSetup } from './mobile/pregame/SoloSetup';

vi.mock('./screens/HexBackdrop', () => ({ HexBackdrop: () => null }));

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

describe('lobby_call render isolation and per-edit call counts', () => {
  it('desktop LobbyScreen: 0 calls on mount and unrelated re-renders, 1 call per edit click', () => {
    act(() => { root.render(createElement(LobbyScreen)); });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(0);

    // Unrelated re-renders (e.g. toggling Advanced, store noise) must not call lobby_call.
    act(() => { root.render(createElement(LobbyScreen)); });
    act(() => { useGame.setState({ error: 'temporary' }); });
    act(() => { useGame.setState({ error: null }); });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(0);

    // Clicking Map size -> Small: exactly 1 call.
    const mapGroup = container.querySelector('[role="radiogroup"][aria-label="Map size"]');
    const smallRadio = [...(mapGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Small')) ?? null;
    click(smallRadio, 'Small radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(1);

    // Clicking Blitz -> On: exactly 1 call; clicking Blitz again (no-op): 0 additional calls.
    const gameGroup = container.querySelector('[role="radiogroup"][aria-label="Game"]');
    const blitzRadio = [...(gameGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Blitz')) ?? null;
    click(blitzRadio, 'Blitz radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(2);
    click(blitzRadio, 'Blitz radio no-op');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(2);

    // Clicking + Add an AI empire: exactly 1 call.
    click(container.querySelector('button.add-seat'), 'Add seat button');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(3);

    // Clicking Remove seat: exactly 1 call.
    click(container.querySelector('button.seat-remove'), 'Remove seat button');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(4);
  });

  it('phone SoloSetup: 0 calls on mount and unrelated re-renders, 1 call per edit tap', () => {
    act(() => { root.render(createElement(SoloSetup)); });
    expect(lobbyCallSpy).toHaveBeenCalledTimes(0);

    // Toggling "More options" re-renders SoloSetup without invoking lobby_call.
    click(container.querySelector('[data-testid="setup-more"]'), 'More options toggle');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(0);

    // Tapping Map size -> Small: 1 call.
    const mapGroup = container.querySelector('[role="radiogroup"][aria-label="Map size"]');
    const smallRadio = [...(mapGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Small')) ?? null;
    click(smallRadio, 'Phone Small radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(1);

    // Tapping stepper + and -: 1 call each.
    click(container.querySelector('button[aria-label="One more opponent"]'), 'Stepper +');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(2);
    click(container.querySelector('button[aria-label="One fewer opponent"]'), 'Stepper -');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(3);

    // Tapping Blitz -> On: 1 call; tapping Blitz again: 0 calls.
    const gameGroup = container.querySelector('[role="radiogroup"][aria-label="Game"]');
    const blitzRadio = [...(gameGroup?.querySelectorAll('[role="radio"]') ?? [])].find((b) => b.textContent?.startsWith('Blitz')) ?? null;
    click(blitzRadio, 'Phone Blitz radio');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(4);
    click(blitzRadio, 'Phone Blitz radio no-op');
    expect(lobbyCallSpy).toHaveBeenCalledTimes(4);
  });
});
