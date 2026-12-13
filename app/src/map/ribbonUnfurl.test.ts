import { describe, expect, it } from 'vitest';
import { UNFURL_MS, newlyNamed, unfurlAt } from './ribbonUnfurl';

describe('veteran name ribbon unfurl', () => {
  it('unfurls only a name that appears on a unit seen without one', () => {
    const prev = [{ id: 1, name: null }, { id: 2, name: 'The 3rd Hoplites' }, { id: 3 }];
    const next = [{ id: 1, name: 'The 1st Spears' }, { id: 2, name: 'The Old Guard' }, { id: 3 }, { id: 4, name: 'Rival Veterans' }];
    expect(newlyNamed(prev, next)).toEqual([1]);
  });
  it('opens from closed to fully open over UNFURL_MS and stays open', () => {
    expect(unfurlAt(0)).toBe(0);
    expect(unfurlAt(UNFURL_MS / 2)).toBeGreaterThan(0.5);
    expect(unfurlAt(UNFURL_MS)).toBe(1);
    expect(unfurlAt(UNFURL_MS * 3)).toBe(1);
  });
});
