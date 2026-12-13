// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { ageView } from './ageCardFixture';
import { AlarmScreen } from './AlarmScreen';

it.each([false, true])('offers a peaceful exit alongside Declare War (near: %s)', (near) => {
  const vp = near ? 8 : 10;
  const view = ageView({ vp: [4, 5, vp] });
  view.diplomacy.actions = [{ order: { type: 'DeclareWar', against: 2 }, cost: 0, effective_turn: view.turn, blocked_reason: null }];
  if (!near) view.standings[2].victory_hold = { turns_held: 1, turns_needed: 10 };
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  try {
    useGame.setState({ ...useGame.getInitialState(), seat: 0, views: [view], orders: [[]],
      holdReopen: { team: 2, vp, target: 10, turnsNeeded: 10, near } }, true);
    act(() => root.render(<AlarmScreen />));
    expect(host.querySelector('.alarm-primary')?.textContent).toContain('Declare War');
    const dismiss = Array.from(host.querySelectorAll('button')).find((b) => b.textContent === 'Continue');
    expect(dismiss).toBeDefined();
    act(() => dismiss!.click());
    expect(useGame.getState().holdReopen).toBeNull();
    expect(useGame.getState().orders[0]).toEqual([]);
  } finally {
    act(() => root.unmount());
    host.remove();
    useGame.setState(useGame.getInitialState(), true);
    vi.unstubAllGlobals();
  }
});
