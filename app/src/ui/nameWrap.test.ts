import { expect, it } from 'vitest';
import { keepNameTogether } from './nameWrap';

it('keeps a twin empire’s number with its name', () => {
  expect(keepNameTogether('Switzerland · AI 5')).toBe('Switzerland · AI 5');
  expect(keepNameTogether('India & Switzerland · AI 2')).toBe('India & Switzerland · AI 2');
  expect(keepNameTogether('Sparta')).toBe('Sparta');
});
