import { describe, expect, it } from 'vitest';
import { hoardReadout, tombReadout } from './factionReadouts';
import type { PlayerView } from './types';

const view = (faction: string, extra: Partial<PlayerView>) => ({ me: 0, players: [{ id: 0, faction }], ...extra }) as unknown as PlayerView;

describe('faction readouts', () => {
  it("Egypt's tomb shows only while the work is on, as a count and a share", () => {
    const working = tombReadout(view('Egypt', { actions: { tomb: { working: true, turns: 6, target: 15 } } as unknown as PlayerView['actions'] }));
    expect(working).toMatchObject({ chip: '6/15', title: 'Royal Tomb · 6 of 15 turns', percent: 40, status: { left: 9 } });
    expect(tombReadout(view('Egypt', { actions: { tomb: { working: false, turns: 6, target: 15 } } as unknown as PlayerView['actions'] }))).toBeNull();
    expect(tombReadout(view('Egypt', { actions: null as unknown as PlayerView['actions'] }))).toBeNull();
  });

  it("Switzerland's Reserve reads the treasury against the target, and only for the Swiss", () => {
    const goal = { value: 1234, target: 2000, label: '', live: true, done: false };
    const swiss = hoardReadout(view('Switzerland', { faction_goal: goal }));
    expect(swiss).toMatchObject({ value: 1234, target: 2000, label: 'Reserve 1,234 / 2,000', held: false });
    expect(swiss!.rule).toMatch(/Gold in your treasury/);
    // The treasury left after this turn's purchases overrides the core's count.
    expect(hoardReadout(view('Switzerland', { faction_goal: goal }), 2400)).toMatchObject({ label: 'Reserve 2,400 / 2,000', held: true });
    expect(hoardReadout(view('Rome', { faction_goal: goal }))).toBeNull();
    expect(hoardReadout(view('Switzerland', { faction_goal: null }))).toBeNull();
  });
});
