import { describe, expect, it } from 'vitest';
import { cardHint, cardMeter, cardName, cardNameAndAsk } from './ageCards';

describe('World Age cards', () => {
  it('names a card shortly', () => {
    expect(cardName('Veterans: earn 4 promotions in battle (a promotion is a level a unit gains from combat experience after this Age began)')).toBe('Veterans');
    expect(cardName('Humble the mighty: capture a city from an empire ahead of you on VP or, if you lead, from the rival with the most VP')).toBe('Humble the mighty');
    expect(cardName('Dominion: hold 3 cities')).toBe('Dominion');
  });

  it('words the Veterans meter, never a count above the target', () => {
    expect(cardMeter({ kind: 'Veterans', n: 4 }, 2, 4)?.label).toBe('Promotions earned since the Age began: 2 of 4');
    expect(cardMeter({ kind: 'Veterans', n: 4 }, 6, 4)?.label).toBe('Promotions earned since the Age began: 4 of 4');
    expect(cardHint('Veterans')).toContain('promotions your units earn in battle');
  });

  it('words the meters of the capture kinds', () => {
    expect(cardMeter({ kind: 'Breach' }, 0, 1)?.label).toBe('Walled cities captured since the Age began: 0 of 1');
    expect(cardHint('Breach')).toBe('Captures count after the Age begins. Capitals and wonder cities do not count.');
    expect(cardMeter({ kind: 'Population', n: 9 }, 6, 9)?.label).toBe('Population: 6 of 9');
    expect(cardMeter({ kind: 'Cities', n: 4 }, 3, 4)?.label).toBe('Cities: 3 of 4');
    expect(cardMeter({ kind: 'Territory', n: 8 }, 5, 8)?.label).toBe('Tiles of territory: 5 of 8');
    expect(cardHint('Cities')).toBe('');
    expect(cardMeter({ kind: 'Buildings', building: 'ResearchLab', cities: 2 }, 1, 2)?.label).toBe('Cities with a Research Lab: 1 of 2');
    expect(cardNameAndAsk('Dominion: hold 4 cities')).toBe('Dominion, hold 4 cities');
  });
});
