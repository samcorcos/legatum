// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { largePortraitUrl } from '../brand/ornaments';
import { ageView } from '../celebrate/ageCardFixture';
import { useGame } from '../store';
import { AlarmLayer } from '../mobile/pages/race/AlarmPlate';
import { Icon } from '../ui/bits';

// Either race alarm can be about an empire you haven't met: its headline hides the name, so the picture must too.
it.each([[true, true], [true, false], [false, true], [false, false]])('shows the leader only of an empire you have met (near: %s, met: %s)', (near, met) => {
  const vp = near ? 8 : 10;
  const view = ageView({ vp: [4, 5, vp] });
  view.diplomacy.actions = [];
  if (!met) view.diplomacy.met = [1];
  if (!near) view.standings[2].victory_hold = { turns_held: 1, turns_needed: 10 };
  const host = document.body.appendChild(document.createElement('div'));
  const root = createRoot(host);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  try {
    useGame.setState({ ...useGame.getInitialState(), seat: 0, views: [view], orders: [[]],
      holdReopen: { team: 2, vp, target: 10, turnsNeeded: 10, near } }, true);
    act(() => root.render(<AlarmLayer />));
    const hero = host.querySelector('[data-testid="alarm-plate"] .m-war-hero')!;
    const pictures = [...hero.querySelectorAll('img')].map((i) => i.getAttribute('src'));
    expect(pictures).toEqual(met ? [largePortraitUrl('Athens')] : []);
    expect(hero.querySelector('.m-vr-unknown')?.textContent).toBe(met ? undefined : '?');
    if (!met) expect(host.textContent).not.toContain('Athen');
    // A race alarm's plain rows carry the VP laurel, never the war plate's shield.
    const icons = [...host.querySelectorAll('[data-testid="alarm-facts"] .m-emblem:not(.bad)')].map((e) => e.innerHTML);
    expect(icons.length).toBeGreaterThan(0);
    const laurel = document.createElement('i'), shield = document.createElement('i');
    act(() => { createRoot(laurel).render(<Icon name="vp" size={18} />); createRoot(shield).render(<Icon name="fortify" size={18} />); });
    expect(laurel.innerHTML).not.toBe(shield.innerHTML);
    for (const icon of icons) expect(icon).toBe(laurel.innerHTML);
  } finally {
    act(() => root.unmount());
    host.remove();
    useGame.setState(useGame.getInitialState(), true);
    vi.unstubAllGlobals();
  }
});
