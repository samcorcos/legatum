import { describe, expect, it } from 'vitest';
import { JOIN_CODE_MAX, joinCodeProblem, typedJoinCode } from './joinCode';

describe('join code text', () => {
  it('keeps letters and digits only, up to the limit', () => {
    expect(typedJoinCode('wolf 42!')).toBe('wolf42');
    expect(typedJoinCode('é-ü_9')).toBe('9');
    expect(typedJoinCode('a'.repeat(30))).toHaveLength(JOIN_CODE_MAX);
  });

  it('accepts an empty or whitespace-only box (an open game) and trimmed 4-to-12-character codes', () => {
    expect(joinCodeProblem('')).toBeNull();
    expect(joinCodeProblem('    ')).toBeNull();
    expect(joinCodeProblem('abcd')).toBeNull();
    expect(joinCodeProblem(' WOLF42 ')).toBeNull();
    expect(joinCodeProblem('abc')).toMatch(/at least 4/);
    expect(joinCodeProblem('  abc  ')).toMatch(/at least 4/);
  });

  it('rejects codes over the max length or containing internal spaces or non-alphanumeric characters', () => {
    expect(joinCodeProblem('a'.repeat(JOIN_CODE_MAX))).toBeNull();
    expect(joinCodeProblem(` ${'a'.repeat(JOIN_CODE_MAX)} `)).toBeNull();
    expect(joinCodeProblem('a'.repeat(JOIN_CODE_MAX + 1))).toMatch(/at most 12/);
    for (const bad of ['!!!!', 'wolf 42', 'WOLF 42', 'abc\0def', 'éüöäß', 'ab-cd']) {
      expect(joinCodeProblem(bad), bad).toMatch(/letters and digits/i);
    }
  });
});
