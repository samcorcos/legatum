// @vitest-environment jsdom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import type { PlayerView } from '../types';
const query = vi.hoisted(() => vi.fn());
vi.mock('../store', () => ({ useGame: (select: (s: unknown) => unknown) => select({ client: { dealCounterOffer: query } }) }));
import { DealCounterOffer } from './DealCounterOffer';
const host = document.createElement('div');
const root = createRoot(host);
const view = { me: 0, team: 0, turn: 50, economy: { gold: 50 }, players: [{ id: 1, team: 1, alive: true, is_human: false }], diplomacy: { deals: true, proposals: [] } } as unknown as PlayerView;
vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
afterEach(() => { act(() => root.render(null)); query.mockReset(); });
it('fills an exact quote without sending and explains affordability', () => {
  const fill = vi.fn(); query.mockReturnValue(63);
  act(() => root.render(<DealCounterOffer view={view} team={1} kind="Peace" orders={[]} onQuote={fill} />));
  act(() => host.querySelector('button')!.click());
  expect(query).toHaveBeenCalledWith(0, 1, 'Peace');
  expect(fill).toHaveBeenCalledWith(63);
  expect(host.textContent).toContain('They need 63 Gold. You have 50 available.');
  expect(host.textContent).toContain('may change');
});
it('distinguishes a demand, zero price, and refusal without overwriting terms', () => {
  const fill = vi.fn();
  act(() => root.render(<DealCounterOffer view={view} team={1} kind="Peace" orders={[]} onQuote={fill} />));
  for (const [value, text] of [[-33, 'pay up to 33 Gold'], [0, 'No Gold is needed'], [null, 'refuse these terms']] as const) {
    query.mockReturnValue(value);
    act(() => host.querySelector('button')!.click());
    expect(host.textContent).toContain(text);
  }
  expect(fill.mock.calls).toEqual([[-33], [0]]);
});
it('does not quote human terms', () => {
  act(() => root.render(<DealCounterOffer view={{ ...view, players: view.players.map((p) => ({ ...p, is_human: true })) }} team={1} kind="Peace" orders={[]} onQuote={vi.fn()} />));
  expect(host.querySelector('button')).toBeNull();
});
