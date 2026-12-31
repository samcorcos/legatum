import { expect, test } from 'vitest';
import { peaceOfferLine } from './greetings';

const quiet = { units: 0, cities: 0, turns: 4, total: 4 };

test('time at war and missing war records are no evidence of losses', () => {
  const line = 'We propose Peace. Will you agree to these terms?';
  expect(peaceOfferLine('Russia', { mine: quiet, theirs: quiet })).toBe(line);
  expect(peaceOfferLine('Russia')).toBe(line);
});

test('losses on either side bring back the leader’s own line', () => {
  expect(peaceOfferLine('Russia', { mine: { ...quiet, units: 4 }, theirs: quiet })).toContain('snow');
  expect(peaceOfferLine('Egypt', { mine: quiet, theirs: { ...quiet, cities: 10 } })).toContain('river');
});
