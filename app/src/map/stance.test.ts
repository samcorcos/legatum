import { beforeEach, describe, expect, it } from 'vitest';
import { dragged, isNormal, LEAN_MAX, LEAN_MIN, NORMAL, setStance, settled, useStance } from './stance';

describe('the stance of the 3D table', () => {
  beforeEach(() => useStance.setState({ stance: null }));
  it('leans between straight down and the lowest view', () => {
    expect(settled(140, 0).lean).toBe(LEAN_MAX);
    expect(settled(-5, 0).lean).toBe(LEAN_MIN);
    expect([LEAN_MIN, LEAN_MAX]).toEqual([20, 90]);
  });
  it('turns freely and is caught at north from either side', () => {
    expect(settled(50, 4).turn).toBe(0);
    expect(settled(50, 357).turn).toBe(0);
    expect(settled(50, 8).turn).toBe(8);
    expect(settled(50, 190).turn).toBe(-170);
    expect(settled(50, -540).turn).toBe(-180);
  });
  it('a drag passes north, because it is measured from where it began', () => {
    const from = { x: 500, y: 500 };
    expect(dragged({ lean: 50, turn: 10 }, from, { x: 520, y: 500 }).turn).toBe(0);
    expect(dragged({ lean: 50, turn: 10 }, from, { x: 600, y: 500 }).turn).toBeCloseTo(-25);
    expect(dragged(NORMAL, from, { x: 500, y: 540 }).lean).toBe(60);
  });
  it('changes only while the table is on screen', () => {
    setStance({ lean: 30, turn: 40 });
    expect(useStance.getState().stance).toBeNull();
    useStance.setState({ stance: NORMAL });
    setStance({ lean: 30, turn: 40 });
    expect(isNormal(useStance.getState().stance!)).toBe(false);
    setStance(NORMAL);
    expect(isNormal(useStance.getState().stance!)).toBe(true);
  });
});
