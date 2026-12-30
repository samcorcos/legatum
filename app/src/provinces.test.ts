import { expect, it } from 'vitest';
import { provincePattern } from './map/provinceDots';
import { effectiveFocus, joinsText, onlyGovernor, runByHandAnswer, withProvinceFocus, withRunByHand } from './provinces';
import type { Order, ProductionItem, Province } from './types';

const P: Province = { id: 7, name: 'Raetia', focus: 'Food', cities: [3] };

it('says who will run a city founded on a tile', () => {
  expect(joinsText('HandRun')).toBe('You will run this city yourself.');
  expect(joinsText({ Province: { id: 1, name: 'Gallia Narbonensis' } })).toBe('Joins Gallia Narbonensis. Its governor will choose what to build.');
  expect(joinsText({ NewProvince: { name: 'Hispania' } })).toContain('Starts a new province, Hispania.');
  expect(joinsText({ NewProvince: { name: null } })).toContain('Starts a new province.');
});

it('keeps one focus order a province, and none for the focus it already has', () => {
  const gold = withProvinceFocus([], P, 'Gold'), science = withProvinceFocus(gold, P, 'Science');
  expect(science).toEqual([{ type: 'SetProvinceFocus', province: 7, focus: 'Science' }]);
  expect(effectiveFocus(P, science)).toBe('Science');
  expect(withProvinceFocus(science, P, 'Food')).toEqual([]);
});

it('tells a refused offer from an unanswered one', () => {
  const none: Order[] = [];
  expect(runByHandAnswer(none)).toBeUndefined();
  expect(runByHandAnswer(withRunByHand(none, null))).toBeNull();
  expect(withRunByHand(withRunByHand(none, null), 3)).toEqual([{ type: 'RunByHand', city: 3 }]);
});

it('knows a queue that holds only the governor’s pick', () => {
  const pick: ProductionItem = { kind: 'Building', building: 'Library' }, city = { detail: { governed: true, producing: pick } } as never;
  expect(onlyGovernor(city, [pick])).toBe(true);
  expect(onlyGovernor(city, [pick, pick])).toBe(false);
});

it('gives neighbouring provinces different dots', () => {
  expect(new Set([0, 1, 2, 3, 4].map((id) => provincePattern(id).join())).size).toBe(5);
});
