// @vitest-environment happy-dom
// A guest's Trade section while the engine still loads: the host's prices can come first.
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { marketPrice } from '../market';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient } from '../test/fixtureEngine';
import { marketState } from '../test/marketState';
import EmpireTrade from './EmpireTrade';
import { resetPanel } from './empirePanelShown';

const engine = vi.hoisted(() => { let ready!: () => void; return { loading: new Promise<void>((done) => { ready = done; }), ready: () => ready() }; });
vi.mock('../wasmClient', async (original) => ({ ...await original<object>(), loadedWasmModule: () => null, loadWasmModule: () => engine.loading }));

it('compares an empire’s offer with the market only once there is a market price', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  client.load(coreFixture(marketState()));
  const view = client.view(0), sells = (kind: 'Iron' | 'Coal') => marketPrice(view, kind, 10)!.sell;
  // For Iron the market pays more than the host's empires, for Coal less.
  const pays = { Iron: sells('Iron') - 5, Coal: sells('Coal') + 7 } as Record<string, number>;
  const asked = new Map<string, { status: 'asking' } | { status: 'done'; value: { gold: number; acceptable: boolean; affordable: boolean } }>();
  const guest = Object.assign(Object.create(client) as FixtureClient, {
    kind: 'remote' as const,
    dealQuoteCapabilities: () => ({ deals: true, gpt: true, trade: true, teammates: true }),
    dealQuote: (_from: number, to: number, _kind: string, _gpt = 0, goods: { resource: string }[] = []) => {
      const key = `${to}:${goods[0]?.resource ?? ''}`;
      const existing = asked.get(key);
      if (existing) return existing;
      asked.set(key, { status: 'asking' });
      queueMicrotask(() => {
        asked.set(key, { status: 'done', value: { gold: -(pays[goods[0]!.resource] ?? 1), acceptable: true, affordable: true } });
        useGame.setState((s) => ({ forecastTick: s.forecastTick + 1 }));
      });
      return { status: 'asking' as const };
    },
  });
  const call = (globalThis as { __legatumClientCall?: unknown }).__legatumClientCall;
  vi.stubGlobal('__legatumClientCall', undefined);
  useGame.setState({ ...useGame.getInitialState(), client: guest as never, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
  const host = document.body.appendChild(document.createElement('div')), root = createRoot(host);
  const row = (kind: string) => host.querySelector(`[data-testid="trade-good-${kind}"]`)!.textContent!.replace(/\u00a0/g, ' ');
  const settle = () => act(async () => { for (let i = 0; i < 5; i++) await new Promise((done) => setTimeout(done)); });
  act(() => root.render(<EmpireTrade view={view} />));
  await settle();
  for (const kind of ['Iron', 'Coal']) expect(row(kind)).not.toMatch(/pays|market/);
  // The engine is in: nothing else changes, and only the better offer is named.
  vi.stubGlobal('__legatumClientCall', call);
  await act(async () => { engine.ready(); await engine.loading; });
  await settle();
  expect(row('Iron')).not.toMatch(/pays|market/);
  expect(row('Coal')).toContain('7 Gold more than the market');
  act(() => root.unmount()); host.remove(); resetPanel(); vi.unstubAllGlobals();
});
