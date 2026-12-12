// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { App } from './App';
import { useGame } from './store';

let resolveLobby!: (mod: { LobbyScreen: () => import('react').ReactElement }) => void;
const lobbyModulePromise = new Promise<{ LobbyScreen: () => import('react').ReactElement }>((resolve) => {
  resolveLobby = resolve;
});

vi.mock('./screens/TitleScreen', () => ({
  TitleScreen: () => (
    <main>
      <button type="button" onClick={() => useGame.setState({ screen: 'setup' })}>
        Single Player
      </button>
    </main>
  ),
}));
vi.mock('./ui/Guide', () => ({ Guide: () => null }));
vi.mock('./screens/LobbyScreen', () => lobbyModulePromise);
// The real loader fetches every terrain image; the route only needs to know it finished.
vi.mock('./map/terrainVariant', () => ({ terrainSpritesReady: () => Promise.resolve() }));

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ booted: true, screen: 'title', boot: vi.fn(async () => {}) });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('shows the accessible loading screen while a lazy route chunk is pending, then renders the route once resolved', async () => {
  await act(async () => {
    root.render(<App />);
  });
  expect(host.querySelector('[role="status"]')).toBeNull();

  const singlePlayer = host.querySelector('button');
  expect(singlePlayer?.textContent).toBe('Single Player');

  await act(async () => {
    singlePlayer!.click();
  });

  const status = host.querySelector('[role="status"]');
  expect(status).not.toBeNull();
  expect(status?.getAttribute('aria-live')).toBe('polite');
  expect(status?.getAttribute('aria-busy')).toBe('true');
  expect(status?.textContent?.trim()).toContain('Loading');

  await act(async () => {
    resolveLobby({ LobbyScreen: () => <main data-testid="lobby-ready">New Game Setup</main> });
    await lobbyModulePromise;
  });

  expect(host.querySelector('[role="status"]')).toBeNull();
  expect(host.querySelector('[data-testid="lobby-ready"]')?.textContent).toBe('New Game Setup');
});
