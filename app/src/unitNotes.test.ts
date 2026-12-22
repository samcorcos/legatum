import { expect, it } from 'vitest';
import { NO_CLASS_BONUS, UNIT_STATS } from './data';
import { lostClassBonus, rivalUnitLine } from './unitNotes';

it("a rival unit's line leads with its class and says the World War rule once, only where it applies", () => {
  expect(rivalUnitLine('Infantry', UNIT_STATS.Infantry.blurb)).toBe(`Melee line. ${UNIT_STATS.Infantry.blurb} ${NO_CLASS_BONUS}`);
  expect(rivalUnitLine('AutonomousArmour', UNIT_STATS.AutonomousArmour.blurb)).toBe(`Mounted. ${UNIT_STATS.AutonomousArmour.blurb} ${NO_CLASS_BONUS}`);
  // Before the World War era the blurb carries the class rule itself; a ranged unit never had a bonus to lose.
  expect(rivalUnitLine('Pikeman', UNIT_STATS.Pikeman.blurb)).toBe(`Melee line. ${UNIT_STATS.Pikeman.blurb}`);
  expect(rivalUnitLine('Artillery', UNIT_STATS.Artillery.blurb)).toBe(`Ranged. ${UNIT_STATS.Artillery.blurb}`);
  // A Scout or a civilian has no class word.
  expect(rivalUnitLine('Settler', UNIT_STATS.Settler.blurb)).toBe(UNIT_STATS.Settler.blurb);
  expect(['Infantry', 'Tank', 'HunterKiller', 'Cavalry', 'EarlyTank', 'Artillery', 'Fighter'].filter((k) => lostClassBonus(k as never))).toEqual(['Infantry', 'Tank', 'HunterKiller']);
});

it("a World War unit's blurb adds to its one-line summary instead of repeating it", () => {
  for (const kind of ['Infantry', 'AutonomousArmour'] as const) {
    const words = (text: string) => new Set(text.toLowerCase().match(/[a-z]{4,}/g));
    const summary = words(UNIT_STATS[kind].summary);
    const shared = [...words(UNIT_STATS[kind].blurb)].filter((w) => summary.has(w));
    expect(shared, kind).toEqual(kind === 'Infantry' ? ['infantry'] : ['armour']);
  }
});
