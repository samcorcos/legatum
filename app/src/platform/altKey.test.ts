import { expect, it } from 'vitest';
import { altKeyName } from './altKey';

it('names the key as the keyboard does', () => {
  expect(altKeyName('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)')).toBe('Option');
  expect(altKeyName('Mozilla/5.0 (Windows NT 10.0; Win64; x64)')).toBe('Alt');
  expect(altKeyName('Mozilla/5.0 (X11; Linux x86_64)')).toBe('Alt');
});
