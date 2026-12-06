import { expect, it } from 'vitest';
import { shownAiLevel } from './aiLevel';
import type { AiDifficulty } from './types';

const human = { is_human: true, search: false };
const ai = (difficulty: AiDifficulty, search = false) => ({ is_human: false, difficulty, search });

it('names an AI level only when the game mixes levels', () => {
  const same = [human, ai('Hard'), ai('Hard')];
  expect(shownAiLevel(same[1], same)).toBeNull();
  expect(shownAiLevel(human, same)).toBeNull();
  const mixed = [human, ai('Hard'), ai('Normal')];
  expect(shownAiLevel(mixed[1], mixed)).toBe('Hard');
  expect(shownAiLevel(mixed[2], mixed)).toBe('Normal');
});
