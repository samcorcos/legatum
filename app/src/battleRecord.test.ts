import { describe, expect, it } from 'vitest';
import { deedStory, recordLine } from './battleRecord';

describe('battle record', () => {
  it('reads as one short line, leaving out what the unit has not done', () => {
    expect(recordLine(undefined)).toBeNull();
    expect(recordLine({})).toBeNull();
    expect(recordLine({ battles: 1 })).toBe('1 battle');
    expect(recordLine({ cities: 1 })).toBe('1 city taken');
    expect(recordLine({ battles: 4, kills: 1 })).toBe('4 battles · 1 enemy destroyed');
    expect(recordLine({ battles: 6, kills: 3, cities: 2 })).toBe('6 battles · 3 enemies destroyed · 2 cities taken');
  });

  it('tells the story behind each kind of earned name', () => {
    expect(deedStory('TookCity', 'Amyclae')).toBe('Named for the taking of Amyclae.');
    expect(deedStory('Destroyed', 'Amyclae')).toBe('Named for the enemies it destroyed near Amyclae.');
    expect(deedStory('HeldGround', 'Amyclae')).toBe('Named for its stand at Amyclae.');
  });
});
