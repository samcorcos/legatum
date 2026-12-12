// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { App } from './App';
import { useGame } from './store';

// The speculative downloads behind the title both fail, as on a dropped connection.
vi.mock('./screens/LobbyScreen', () => Promise.reject(new TypeError('Failed to fetch dynamically imported module')));
vi.mock('./artWarm', () => Promise.reject(new TypeError('Failed to fetch dynamically imported module')));
vi.mock('./map/terrainVariant', () => ({ terrainSpritesReady: () => Promise.resolve() }));
vi.mock('./screens/TitleScreen', () => ({ TitleScreen: () => <main data-testid="title">Legatum</main> }));
vi.mock('./ui/Guide', () => ({ Guide: () => null }));

let host: HTMLDivElement;
let root: Root;
const escaped: unknown[] = [];
const onRejection = (event: PromiseRejectionEvent) => escaped.push(event.reason);
const onNodeRejection = (reason: unknown) => escaped.push(reason);

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ booted: true, screen: 'title', boot: vi.fn(async () => {}) });
  window.addEventListener('unhandledrejection', onRejection);
  process.on('unhandledRejection', onNodeRejection);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  window.removeEventListener('unhandledrejection', onRejection);
  process.off('unhandledRejection', onNodeRejection);
  vi.unstubAllGlobals();
});

it('keeps the title usable when the preloads behind it fail to download', async () => {
  await act(async () => {
    root.render(<App />);
  });
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 20));
  });
  expect(host.querySelector('[data-testid="title"]')).not.toBeNull();
  expect(escaped).toEqual([]);
});
