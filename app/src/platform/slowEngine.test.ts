import { afterEach, describe, expect, it } from 'vitest';
import { engineRunsSlow, resetEngineSpeedCheck } from './slowEngine';

/** A clock that advances by `step` ms on every second read (start, end of each timing). */
function clock(step: number) {
  let t = 0, reads = 0;
  return () => (reads++ % 2 === 0 ? t : (t += step));
}

describe('engineRunsSlow', () => {
  afterEach(() => resetEngineSpeedCheck());

  it('is false when the loop runs at compiled speed', () => {
    expect(engineRunsSlow(clock(5))).toBe(false);
  });

  it('is true when every timing is in the interpreter range', () => {
    expect(engineRunsSlow(clock(300))).toBe(true);
  });

  it('is measured once', () => {
    expect(engineRunsSlow(clock(300))).toBe(true);
    expect(engineRunsSlow(clock(5))).toBe(true);
  });

  it('runs fast in this test runner', () => {
    expect(engineRunsSlow()).toBe(false);
  });
});
