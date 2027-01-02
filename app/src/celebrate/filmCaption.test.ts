import { expect, it } from 'vitest';
import { filmCaption } from './filmCaption';
import type { Moment } from './moments';
import { unitIntroCopy, unitScene, unitSceneCaption, type UnitIntroCard } from './unitIntroModel';

const moment = (m: Partial<Moment>) => m as Moment;
const scene = (card: UnitIntroCard) => { const copy = unitIntroCopy(card); return { ...unitSceneCaption(card, copy), ...unitScene(card, copy) }; };
const numbers = (card: UnitIntroCard) => scene(card).stats.map((s) => `${s.value} ${s.label}`);

it('says what happened, not only a name', () => {
  expect(filmCaption(moment({ title: 'You meet Byzantium', meeting: {} as Moment['meeting'] }))).toEqual({ kicker: 'First contact', title: 'You met Byzantium' });
  expect(filmCaption(moment({ title: 'Marib Dam', wonder: 'MaribDam' }))).toEqual({ kicker: 'You built', title: 'Marib Dam' });
  expect(filmCaption(moment({ title: 'Mount Fuji', naturalWonder: 'MountFuji' }))).toEqual({ kicker: 'You discovered', title: 'Mount Fuji' });
  expect(filmCaption(moment({ title: 'Mount Fuji', naturalWonder: 'MountFuji', partner: true, kicker: 'Natural wonder discovered' })).kicker).toBe('Natural wonder discovered');
});

it('a first Archer reads as the approved scene', () => {
  const archer = { id: 'archer', kind: 'Archer', faction: 'Rome' } as const;
  expect(scene(archer)).toMatchObject({ kicker: 'You trained your first', title: 'Archer', line: "Strikes from 2 tiles away, and the target can't hit back." });
  expect(numbers(archer)).toEqual(['8 strength', '15 ranged', '2 moves']);
});

it('guns and aircraft are built, a purchase is bought, an upgrade is neither, and an aircraft says where it is', () => {
  expect(scene({ id: 'artillery', kind: 'Artillery', faction: 'Rome' }).kicker).toBe('You built your first');
  // The rule does not say how far a Howitzer shoots, so the numbers do.
  expect(numbers({ id: 'howitzer', kind: 'Howitzer', faction: 'Rome' })).toContain('2 range');
  expect(scene({ id: 'artillery', kind: 'Artillery', faction: 'Rome' }).line).toContain('3 tiles');
  expect(scene({ id: 'musketman', kind: 'Musketman', faction: 'Rome', via: 'upgraded' }).kicker).toBe('You now have your first');
  expect(scene({ id: 'artillery', kind: 'Artillery', faction: 'Rome', via: 'bought' }).kicker).toBe('You bought your first');
  const bomber = { id: 'bomber', kind: 'Bomber', faction: 'Rome' } as const;
  expect(scene(bomber).line).toBe("Strikes units or cities within 8 tiles. Stays in a city's hangar.");
  expect(numbers(bomber).join()).not.toMatch(/move/);
  expect(numbers({ id: 'settler', kind: 'Settler', faction: 'Rome' })).toEqual(['2 moves']);
});
