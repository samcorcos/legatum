import { describe, expect, it } from 'vitest';
import type { AgePrice } from '../types';
import { ageCards, cardRule, cardStatus, cardTitle, goldShort, howSentence, priceLabel, theCard, unpaidCards } from './ageCardText';
import { ageBoard } from './scoreCheckCards';
import { ageEra, ageView } from '../test/ageCardFixture';

describe('Age card wording', () => {
  it('names every kind of price in a few plain words', () => {
    const prices: [AgePrice, string][] = [
      [{ price: 'Gold', amount: 450 }, '450 Gold'],
      [{ price: 'Science', amount: 620 }, '620 Science'],
      [{ price: 'Veterans', units: 1, level: 3 }, '1 unit with 3 promotions'],
      [{ price: 'Veterans', units: 2, level: 3 }, '2 units with 3 promotions'],
      [{ price: 'Supply', resources: ['Iron'], turns: 30 }, 'All your Iron for 30 turns'],
      [{ price: 'Supply', resources: ['Iron', 'Niter'], turns: 30 }, 'Every strategic resource for 30 turns'],
      [{ price: 'People', cities: 1 }, 'Half the people of your largest city'],
      [{ price: 'People', cities: 2 }, 'Half the people of your 2 largest cities'],
      [{ price: 'Captures', cities: 2 }, '2 captures'],
    ];
    for (const [price, text] of prices) expect(priceLabel(price)).toBe(text);
  });

  it('splits the rule text into the card name and its one-sentence rule', () => {
    expect(cardTitle('Tribute: pay 450 Gold')).toBe('Tribute');
    expect(cardRule('Tribute: pay 450 Gold')).toBe('Pay 450 Gold.');
    expect(theCard('Tribute')).toBe('the Tribute');
    expect(theCard('Emigration')).toBe('the Emigration');
    // The two capture cards read as phrases of their own: no article.
    expect(theCard('Breach')).toBe('Breach');
    expect(theCard('Humble the mighty')).toBe('Humble the mighty');
  });

  it('tells how a card was paid about you or about a named empire', () => {
    expect(howSentence('Paid 320 Gold', null)).toBe('You paid 320 Gold.');
    expect(howSentence('Gave up all its Iron for 30 turns', null)).toBe('You gave up all your Iron for 30 turns.');
    expect(howSentence('12 people left its largest city', null)).toBe('12 people left your largest city.');
    expect(howSentence('Gave up all its Iron for 30 turns', 'Rome')).toBe('Rome gave up all its Iron for 30 turns.');
    expect(howSentence(undefined, null)).toBe('You scored it.');
  });
});

describe('the viewer’s Age cards', () => {
  it('lists every Age begun with its price, the next price and whether it can be paid now', () => {
    const cards = ageCards(ageView());
    expect(cards.map((c) => [c.era, c.age, c.name, c.vp, c.rule])).toEqual([
      [2, 'Classical Age', 'Triumph', 1, 'Retire 1 unit with 3 promotions.'],
      [3, 'Medieval Age', 'Tribute', 1, 'Pay 450 Gold.'],
    ]);
    expect(cards[1]).toMatchObject({ ready: true, paidTurn: null, price: { price: 'Gold', amount: 450 }, nextPrice: { price: 'Gold', amount: 600 } });
    expect(ageCards(ageView({ paid: [3] }))[1]).toMatchObject({ ready: false, paidTurn: 61 });
  });

  it('puts a card ready to pay first, and says where you stand with each', () => {
    const rich = ageView();
    expect(unpaidCards(rich).map((c) => c.name)).toEqual(['Tribute', 'Triumph']);
    expect(cardStatus(rich, unpaidCards(rich)[0])).toBe('Ready to pay');
    const poor = ageView({ gold: 310 });
    const tribute = unpaidCards(poor).find((c) => c.name === 'Tribute')!;
    expect(cardStatus(poor, tribute)).toBe('You have 310 of 450 Gold');
    expect(goldShort(poor, tribute)).toBe(140);
    expect(goldShort(rich, unpaidCards(rich)[0])).toBeNull();
    expect(cardStatus(ageView({ paid: [3] }), ageCards(ageView({ paid: [3] }))[1])).toBe('Paid on turn 61');
  });

  it('a card worth 2 VP says so, and a capture card says it scores by itself', () => {
    const view = ageView({ eras: [ageEra(8, 'Modern', 'Breach', 'Breach', 'Breach: capture 2 cities with Walls', { price: 'Captures', cities: 2 }, null)],
      progress: [{ era: 8, current: 1, target: 2 }] });
    const [card] = ageCards(view);
    expect(card).toMatchObject({ vp: 2, age: 'Modern Age' });
    expect(cardStatus(view, card)).toBe('1 of 2 captured');
    const met = ageView({ eras: view.eras, progress: [{ era: 8, current: 2, target: 2, ready: true }] });
    expect(cardStatus(met, ageCards(met)[0])).toBe('Met: it scores when the turn ends');
  });
});

describe('the new-Age board', () => {
  it('shows the new card with its price, and each unpaid older card with its old price beside the new one', () => {
    const before = ageView({ turn: 117, eras: [ageEra(2, 'Classical', 'Triumph', 'Triumph', 'Triumph: retire 1 unit with 3 promotions', { price: 'Veterans', units: 1, level: 3 }, null),
      ageEra(3, 'Medieval', 'Tribute', 'Tribute', 'Tribute: pay 450 Gold', { price: 'Gold', amount: 450 }, { price: 'Gold', amount: 600 })] });
    const after = ageView({ eras: [
      ageEra(2, 'Classical', 'Triumph', 'Triumph', 'Triumph: retire 2 units with 3 promotions', { price: 'Veterans', units: 2, level: 3 }, null),
      ageEra(3, 'Medieval', 'Tribute', 'Tribute', 'Tribute: pay 600 Gold', { price: 'Gold', amount: 600 }, { price: 'Gold', amount: 760 }),
      ageEra(4, 'Renaissance', 'Levy', 'Levy', 'Levy: give up all your Niter for 30 turns', { price: 'Supply', resources: ['Niter'], turns: 30 }, null, { entered_by: [2] }),
    ] });
    // Medieval and Renaissance together: even the first announcement uses the final prices.
    const first = ageBoard(after, 3, { ...before, eras: before.eras.slice(0, 1) });
    expect(first.priceEra).toBe(4);
    expect(first.fresh).toMatchObject({ name: 'Tribute', price: '600 Gold' });
    expect(first.unpaid.map((c) => c.price)).toEqual(['2 units with 3 promotions']);
    const board = ageBoard(after, 4, before);
    expect(board.fresh).toMatchObject({ era: 4, age: 'Renaissance Age', name: 'Levy', vp: 1, price: 'All your Niter for 30 turns', paid: false, was: null });
    expect(board.unpaid.map((c) => [c.name, c.was, c.price])).toEqual([
      ['Tribute', '450 Gold', '600 Gold'],
      ['Triumph', '1 unit with 3 promotions', '2 units with 3 promotions'],
    ]);
    expect(board.unpaid[0]).toMatchObject({ status: 'You have 468 of 600 Gold', later: '760 Gold' });
    expect(board.paid).toEqual([]);
  });

  it('a paid card leaves the unpaid list and counts its VP as kept; with no earlier view there is no old price', () => {
    const board = ageBoard(ageView({ paid: [2] }), 3, null);
    expect(board.paid).toEqual([{ age: 'Classical Age', name: 'Triumph', vp: 1, turn: 61 }]);
    expect(board.unpaid).toEqual([]);
    expect(board.fresh).toMatchObject({ name: 'Tribute', price: '450 Gold', was: null, later: '600 Gold', status: 'Ready to pay' });
  });
});
