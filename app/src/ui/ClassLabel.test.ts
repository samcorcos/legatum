import { expect, it } from 'vitest';
import { classSentence, classWord } from './ClassLabel';

it('names the class and what it beats for each side of the triangle', () => {
  expect(classWord('Arquebusier')).toBe('Ranged');
  expect(classWord('Knight')).toBe('Mounted');
  expect(classWord('Pikeman')).toBe('Melee line');
  expect(classWord('Settler')).toBeNull();
  expect(classSentence('Arquebusier')).toMatch(/^Ranged\. Shoots the melee line/);
  expect(classSentence('Pikeman')).toMatch(/^Melee line\. Holds off mounted units/);
  expect(classSentence('Tank')).toMatch(/No class bonuses/);
  expect(classSentence('Scout')).toBeNull();
});
