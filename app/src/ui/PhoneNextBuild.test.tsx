// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { useAdvisor } from './advisorModel';
import { PhoneNextBuildRing, usePhoneNextBuild } from './PhoneNextBuild';

vi.mock('./usePhoneLayout', () => ({ usePhoneLayout: () => true }));
vi.mock('../wasmClient', async (orig) => ({ ...(await orig<typeof import('../wasmClient')>()), loadedWasmModule: () => true }));
vi.mock('../automation', async (orig) => ({ ...(await orig<typeof import('../automation')>()),
  advisorOrders: () => [{ type: 'SetProduction', city: 7, item: { kind: 'Unit', unit: 'Warrior' } }] }));
vi.mock('./Advisor', async (orig) => ({ ...(await orig<typeof import('./Advisor')>()),
  AdvisorRing: ({ target }: { target: { value?: string } }) => <i data-testid="ring" data-value={target.value} /> }));

let host: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const view = { me: 0, cities: [{ id: 7, owner: 0, detail: { producing: null, production_queue: [] } }] };
  useGame.setState({ views: [view] as never, seat: 0, orders: { 0: [] } as never, selection: { kind: 'city', id: 7 } as never });
  usePhoneNextBuild.setState({ city: 7 });
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.useRealTimers(); vi.unstubAllGlobals(); });

const ring = () => host.querySelector('[data-testid="ring"]');

it("rings the advisor's build after a phone's Next opens an idle city, while the advisor is on and free to speak", () => {
  useAdvisor.setState({ enabled: true, quiet: false, showing: null });
  act(() => root.render(<PhoneNextBuildRing />));
  expect(ring()).not.toBeNull();
});

it('shows no ring while an advisor card is up (the card rings it itself)', () => {
  useAdvisor.setState({ enabled: true, quiet: false, showing: 'city:7' });
  act(() => root.render(<PhoneNextBuildRing />));
  expect(ring()).toBeNull();
});

it('shows no ring when the advisor is switched off or silent', () => {
  useAdvisor.setState({ enabled: false, quiet: true, showing: null });
  act(() => root.render(<PhoneNextBuildRing />));
  expect(ring()).toBeNull();
  act(() => useAdvisor.setState({ enabled: true, quiet: true }));
  expect(ring()).toBeNull();
});

it('places the full build card below the pinned head only for the selected city’s lesson (#1763)', () => {
  vi.useFakeTimers();
  useAdvisor.setState({ enabled: true, quiet: false, showing: 'city:8' });
  act(() => root.render(<>
    <PhoneNextBuildRing />
    <div className="phone-sheet-body city-panel">
      <div className="cp-head" style={{ position: 'sticky' }} />
      <div className="production-choice" data-item="u:Warrior"><button className="prod">Build</button><button>Queue</button></div>
    </div>
  </>));
  const sheet = host.querySelector<HTMLElement>('.phone-sheet-body')!;
  const card = host.querySelector<HTMLElement>('.production-choice')!;
  host.querySelector('.cp-head')!.getBoundingClientRect = () => new DOMRect(0, 324, 390, 39);
  card.getBoundingClientRect = () => new DOMRect(0, 531 - sheet.scrollTop, 390, 162);
  vi.advanceTimersByTime(700);
  expect(sheet.scrollTop).toBe(0);
  act(() => useAdvisor.setState({ showing: 'city:7' }));
  vi.advanceTimersByTime(700);
  expect(ring()).toBeNull();
  expect(card.getBoundingClientRect().top).toBe(371);
  expect(card.getBoundingClientRect().bottom).toBeLessThanOrEqual(604);
});
