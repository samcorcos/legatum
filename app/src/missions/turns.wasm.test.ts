// Missions through real engine turns, in a late save: what the app shows from the click is what the engine then does.
import { describe, expect, it } from 'vitest';
import { missionSave } from '../../e2e/missionSave';
import { sameItem } from '../data';
import { setProductionQueue } from '../orders';
import { FixtureClient } from '../test/fixtureEngine';
import type { PlayerView } from '../types';
import { beginIn, stopIn } from './plan';

describe('through real turns', () => {
  const game = () => { const c = new FixtureClient(); c.load((JSON.parse(missionSave()) as { game: string }).game); return c; };
  const cityOf = (v: PlayerView, id: number) => v.cities.find((c) => c.id === id)!.detail!;
  /** A mission that can begin, in a city busy with something else that has work to do for it. */
  const pick = (v: PlayerView) => {
    for (const m of v.missions!) if (m.player === v.me && m.status === 'available') for (const c of m.cities ?? []) {
      const d = v.cities.find((x) => x.id === c.city)?.detail;
      if (!c.blocker && c.next && d?.producing && !sameItem(d.producing, c.next)) return { slot: { chapter: m.chapter, route: m.route }, city: c.city, next: c.next, old: d.producing };
    }
    throw new Error('no mission of the save can begin in a busy city');
  };
  const at = (v: PlayerView, s: { chapter: number; route: number }) => v.missions!.find((m) => m.player === v.me && m.chapter === s.chapter && m.route === s.route)!;

  it('what the city shows from the click is what the engine then does', () => {
    const c = game(), v = c.view(0), p = pick(v), orders = beginIn([], v, p.slot, p.city);
    expect(c.validate(0, orders)).toEqual([]);
    c.endTurn({ 0: orders });
    const after = c.view(0);
    expect(at(after, p.slot)).toMatchObject({ status: 'active', city: p.city });
    const d = cityOf(after, p.city), line = [d.producing, ...d.production_queue ?? []];
    // Its item is being made, or is finished already; the old build is still in the queue.
    expect(line.some((x) => x && sameItem(x, p.old)) || p.old.kind === 'Project').toBe(true);
    expect(sameItem(d.producing, at(after, p.slot).next ?? null) || !at(after, p.slot).next).toBe(true);
  });
  it('a build picked by hand after it comes first, and the mission stays', () => {
    const c = game(), v = c.view(0), p = pick(v), begun = beginIn([], v, p.slot, p.city);
    const orders = setProductionQueue(begun, p.city, [p.old, p.next], [p.old]);
    c.endTurn({ 0: orders });
    expect(at(c.view(0), p.slot).status).toBe('active');
    expect(cityOf(c.view(0), p.city).producing).toEqual(p.old);
  });
  it('stopping frees the city, and the mission can begin again', () => {
    const c = game(), v = c.view(0), running = v.missions!.find((m) => m.player === 0 && m.status === 'active')!;
    const orders = stopIn([], v, running);
    expect(c.validate(0, orders)).toEqual([]);
    c.endTurn({ 0: orders });
    expect(at(c.view(0), running)).toMatchObject({ status: 'available' });
  });
});
