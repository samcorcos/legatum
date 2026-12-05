// @vitest-environment happy-dom
import { beforeEach, describe, expect, it } from 'vitest';
import { initial } from './perfOverlayState';

describe('frame-rate readout switch', () => {
  beforeEach(() => localStorage.clear());

  it('starts off and clears a value stored by the removed Settings toggle', () => {
    localStorage.setItem('legatum.perf', '1');
    expect(initial()).toBe(false);
    expect(localStorage.getItem('legatum.perf')).toBe('0');
  });
});
