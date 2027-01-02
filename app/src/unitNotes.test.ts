import { expect, it } from 'vitest';
import { CLASS_NOTE, NO_CLASS_BONUS, UNIT_STATS } from './data';
import { classRule, lostClassBonus } from './unitNotes';

it('only melee-line units from the Electronic Age on have lost their class bonus', () => {
  expect(['Infantry', 'Tank', 'HunterKiller', 'Cavalry', 'EarlyTank', 'Artillery', 'Fighter'].filter((k) => lostClassBonus(k as never))).toEqual(['Infantry', 'HunterKiller']);
});

it("an Electronic Age unit's blurb adds to its one-line summary instead of repeating it", () => {
  for (const kind of ['Infantry', 'AutonomousArmour'] as const) {
    const words = (text: string) => new Set(text.toLowerCase().match(/[a-z]{4,}/g));
    const summary = words(UNIT_STATS[kind].summary);
    const shared = [...words(UNIT_STATS[kind].blurb)].filter((w) => summary.has(w));
    expect(shared, kind).toEqual(kind === 'Infantry' ? ['infantry'] : ['armour', 'ranged', 'units']);
  }
});

it('explains the class bonus and close-terrain rule by unit class', () => {
  expect(classRule('Settler')).toBeNull();
  expect(classRule('Cavalry')).toEqual({ name: 'Mounted', rule: CLASS_NOTE.Mounted });
  expect(classRule('Infantry')).toEqual({ name: 'Melee line', rule: NO_CLASS_BONUS });
  expect(classRule('Tank')).toEqual({ name: 'Mounted', rule: 'Beats ranged: +40% strength charging ranged units; −25% attacking cities, Hills or Forest.' });
  expect(classRule('Artillery')).toEqual({ name: 'Ranged', rule: CLASS_NOTE.Ranged });
});
