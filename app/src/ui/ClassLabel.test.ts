import { expect, it } from 'vitest';
import { classSentence, classWord } from './ClassLabel';

it('names the class and what it beats for each side of the triangle', () => {
  expect(classWord('Arquebusier')).toBe('Ranged');
  expect(classWord('Knight')).toBe('Mounted');
  expect(classWord('Pikeman')).toBe('Melee line');
  expect(classWord('Settler')).toBeNull();
  expect(classSentence('Arquebusier')).toBe('Ranged. Beats the melee line; weak to mounted units.');
  expect(classSentence('Pikeman')).toBe('Melee line. Beats mounted units; weak to ranged units.');
  expect(classSentence('Tank')).toBe('Mounted. No class bonuses, for it or against it.');
  expect(classSentence('Scout')).toBeNull();
  expect(classSentence('Fighter')).toBeNull();
});
