import { expect, it } from 'vitest';
import { alarmSummary } from './siege';

it('says how many cities are ringed, in one sentence', () => {
  const attack = { kind: 'attack' } as const, approach = { kind: 'approach' } as const;
  expect(alarmSummary([attack])).toBe('1 city under attack');
  expect(alarmSummary([approach, approach])).toBe('Army closing on 2 cities');
  expect(alarmSummary([attack, approach, attack])).toBe('2 cities under attack, army closing on 1 city');
});
