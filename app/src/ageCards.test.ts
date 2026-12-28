import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { withV2, withWorldAges } from './test/vpV2Fixture';
import {
  tributeFoodPerTurn, ageCards, ageEffects, agePaymentRefusal, cancelAgePayment, cardAsk, cardHint, cardName, cardVp,
  nextPriceLine, payAgeCard, payLabel, paymentWords, pendingAgePayment, priceWords, riskLine, turnsLeft,
} from './ageCards';
import type { AgePrice, Order, PlayerView } from './types';
import { recommendedCard } from './pointsAvailable';

it('counts domestic harvest before sharing for an Inca Tribute', async () => {
  const view = await baseView();
  const city = view.cities.find((c) => c.owner === view.me)!;
  const make = (food: number, shared_food: number) => ({
    ...city, population: 3, detail: {
      ...city.detail!, shared_food,
      yields: { ...city.detail!.yields, total: { ...city.detail!.yields.total, food } },
    },
  });
  // Exporter produced 16 and sent 5. Importer produced 4 and received 5.
  expect(tributeFoodPerTurn({ ...view, cities: [make(11, -5), make(9, 5)] })).toBe(10);
});

async function baseView(): Promise<PlayerView> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  return structuredClone(client.view(0));
}

describe('Age card wording', () => {
  it('names a card and says its rule as a sentence', () => {
    expect(cardName('Tribute: pay 320 Gold')).toBe('Tribute');
    expect(cardName('Humble the mighty: capture a city from a rival ahead of you on VP')).toBe('Humble the mighty');
    expect(cardAsk('Tribute: pay 320 Gold')).toBe('Pay 320 Gold.');
    expect(cardAsk('Treatise: spend 360 Science. Research waits until it is paid')).toBe('Spend 360 Science. Research waits until it is paid.');
  });

  it('says every price in a few plain words', () => {
    const words = (p: AgePrice) => priceWords(p);
    expect(words({ price: 'Gold', amount: 450 })).toBe('450 Gold');
    expect(words({ price: 'Science', amount: 360 })).toBe('360 Science');
    expect(words({ price: 'Veterans', units: 1, level: 3 })).toBe('1 veteran');
    expect(words({ price: 'Veterans', units: 3, level: 3 })).toBe('3 veterans');
    expect(words({ price: 'Supply', resources: ['Iron'], turns: 30 })).toBe('all your Iron');
    expect(words({ price: 'Supply', resources: ['Iron', 'Niter', 'Coal', 'Oil', 'Silicon'], turns: 30 })).toBe('every strategic resource');
    expect(words({ price: 'People', cities: 1 })).toBe('half of your largest city');
    expect(words({ price: 'People', cities: 2 })).toBe('half of your 2 largest cities');
    expect(words({ price: 'Captures', cities: 2 })).toBe('2 captures');
  });

  it('a card is worth 1 VP, then 2 VP from the Modern Age on: 10 VP across the eight Ages', () => {
    expect([2, 3, 4, 5, 6, 7, 8, 9].map(cardVp)).toEqual([1, 1, 1, 1, 1, 1, 2, 2]);
  });

  it('only the two capture cards carry the capture hint', () => {
    expect(cardHint('Breach')).toBe('Captures count after the Age begins. Capitals and wonder cities do not count.');
    expect(cardHint('Tribute')).toBe('');
  });
});

describe('the Age cards of a seat', () => {
  it('a Tribute you can afford is ready, with your Gold, the Pay label and what waiting costs', async () => {
    const view = withWorldAges(await baseView());
    const cards = ageCards(view);
    expect(cards.map((c) => [c.era, c.name, c.status])).toEqual([[2, 'Tribute', 'ready'], [3, 'Triumph', 'open']]);
    const tribute = cards[0];
    expect(tribute).toMatchObject({ age: 'Classical Age', kind: 'Tribute', vp: 1, paid: true, rule: 'Pay 450 Gold.', current: 468, target: 450, blocker: null });
    expect(tribute.facts).toEqual(['You have 468 Gold.']);
    expect(payLabel(tribute)).toBe('Pay 450 Gold');
    expect(nextPriceLine(tribute)).toBe('Next Age: 600 Gold');
    expect(riskLine(tribute)).toBe('You will have 18 Gold left. Rivals will see this.');
    expect(paymentWords(tribute)).toBe('Classical Age: pay the Tribute (450 Gold) for 1 VP');
    expect(recommendedCard(view, cards, null)).toBe(tribute);
  });

  it('a card you cannot pay carries the reason in the core’s words', async () => {
    const triumph = ageCards(withWorldAges(await baseView()))[1];
    // The count says what is missing, so the core's sentence is not repeated under it.
    expect(triumph).toMatchObject({ status: 'open', need: 1, veterans: [], blocker: null });
    expect(triumph.facts).toEqual(['You have 0 of 1 unit with 3 promotions.']);
    expect(nextPriceLine(triumph)).toBe('Next Age: 2 veterans');
  });

  it('a Triumph names the units that would retire, a Levy the units hit, Emigration the cities', async () => {
    const base = await baseView();
    const unit = base.units.find((u) => u.owner === base.me)!;
    const city = base.cities.find((c) => c.owner === base.me)!;
    const one = (era: number, slot: number, extra: object) => {
      const view = withV2(base, { era: 7, scored: [], progress: { [`${era}:0`]: [1, 1] }, cards: { [`${era}:0`]: extra } });
      // The fixture carries three cards per Age; the game draws one, so keep the one under test in slot 0.
      view.eras = view.eras.map((e) => (e.era === era ? { ...e, objectives: [{ ...e.objectives[slot], slot: 0 }] } : e));
      return ageCards(view).find((c) => c.era === era)!;
    };
    const triumph = one(4, 1, { veterans: [unit.id] });
    expect(triumph.veterans).toHaveLength(1);
    expect(triumph.facts[0]).toMatch(/^Retires: .+\.$/);
    expect(riskLine(triumph)).toBe('The unit leaves your army for good. Rivals will see this.');

    const levy = one(3, 0, { units_hit: 3 });
    expect(levy.facts).toEqual(['3 units of yours use Iron. They fight 25% weaker for 30 turns.']);
    expect(riskLine(levy)).toBe('Your Iron units fight at 25% less for 30 turns. Rivals will see this.');
    expect(payLabel(levy)).toBe('Pay all your Iron');
    const bigLevy = one(6, 0, { units_hit: 1 });
    expect(bigLevy.vp).toBe(2);
    expect(bigLevy.facts).toEqual(['1 unit of yours uses a strategic resource. It fights 25% weaker for 30 turns.']);
    expect(riskLine(bigLevy)).toBe('Your units that use a strategic resource fight at 25% less for 30 turns. Rivals will see this.');

    const emigration = one(2, 1, { cities: [[city.id, 3]] });
    expect(emigration.facts).toEqual([`${city.name}: ${city.population} people, loses 3.`]);
  });

  it('a capture card is never paid: it counts captures and scores by itself', async () => {
    const base = await baseView();
    const view = withV2(base, { era: 2, scored: [], progress: { '2:0': [0, 1] } });
    view.eras = view.eras.map((e) => (e.era === 2 ? { ...e, objectives: [{ ...e.objectives[2], slot: 0 }] } : e));
    const breach = ageCards(view).find((c) => c.era === 2)!;
    expect(breach).toMatchObject({ name: 'Breach', paid: false, status: 'open', current: 0, target: 1, blocker: null });
    expect(recommendedCard(view, [breach], null)).toBeNull();
    view.objective_progress = view.objective_progress.map((p) => (p.era === 2 ? { ...p, current: 1, ready: true } : p));
    expect(ageCards(view).find((c) => c.era === 2)!.status).toBe('met');
  });

  it('keeps the core’s reason when the card’s own count does not say it', async () => {
    const view = withWorldAges(await baseView());
    view.eras = view.eras.map((e) => (e.era === 3 ? { ...e, objectives: [{ ...e.objectives[0], name: 'Levy', text: 'Levy: give up all your Iron for 30 turns', target: 2, price: { price: 'Supply', resources: ['Iron'], turns: 30 }, next_price: null, objective: { kind: 'Levy' } }] } : e));
    view.objective_progress = view.objective_progress.map((p) => (p.era === 3 ? { ...p, blocker: 'The Levy needs a deposit of Iron in your land' } : p));
    expect(ageCards(view)[1]).toMatchObject({ name: 'Levy', status: 'open', blocker: 'The Levy needs a deposit of Iron in your land' });
  });

  it('a Treatise or Food Tribute in progress keeps its locked price even after the World Age escalates (#1749)', async () => {
    const base = await baseView();
    const view = withV2(base, { era: 3, scored: [], progress: { '3:0': [0, 1500] } });
    // Escalated live text/price (1500 Science) while the active payment is locked at 748 Science (743 paid, +47/turn => 1 more turn).
    view.eras = view.eras.map((e) => (e.era === 3
      ? {
          ...e,
          objectives: [{
            ...e.objectives[1],
            slot: 0,
            text: 'Treatise: spend 1500 Science. Research waits until it is paid',
            target: 1500,
            price: { price: 'Science', amount: 1500 },
          }],
        }
      : e));
    view.economy = { ...view.economy, science_per_turn: { ...view.economy.science_per_turn, total: 47 } };
    // Before paying: card shows the current escalated price (1500).
    const openTreatise = ageCards(view).find((c) => c.era === 3)!;
    expect(openTreatise.rule).toBe('Spend 1500 Science. Research waits until it is paid.');
    expect(openTreatise.target).toBe(1500);

    // While paying: description, meter, price, and remaining research delay all agree on the locked 748.
    view.players = view.players.map((p) => (p.id === view.me ? { ...p, treatise: { era: 3, price: 748, paid: 743 } } : p));
    const treatise = ageCards(view).find((c) => c.era === 3)!;
    expect(treatise).toMatchObject({
      status: 'paying',
      rule: 'Spend 748 Science. Research waits until it is paid.',
      price: { price: 'Science', amount: 748 },
      current: 743,
      target: 748,
    });
    expect(treatise.facts).toEqual(['Your research waits until it is paid, about 1 more turn.']);
    expect(nextPriceLine(treatise)).toBeNull();

    // Shared Food Tribute path: escalated live text/price (900 Food) vs locked active payment (450 Food, 400 paid).
    const foodView = withV2(base, { era: 2, scored: [] });
    foodView.eras = foodView.eras.map((e) => (e.era === 2
      ? {
          ...e,
          objectives: [{
            ...e.objectives[0],
            slot: 0,
            text: "Tribute: pay 900 Food. Your cities don't grow until it is paid",
            target: 900,
            price: { price: 'Food', amount: 900 },
          }],
        }
      : e));
    foodView.players = foodView.players.map((p) => (p.id === foodView.me ? { ...p, food_tribute: { era: 2, price: 1450, paid: 400 } } : p));
    const foodTribute = ageCards(foodView).find((c) => c.era === 2)!;
    expect(foodTribute).toMatchObject({
      status: 'paying',
      rule: "Pay 1,450 Food. Your cities don't grow until it is paid.",
      price: { price: 'Food', amount: 1450 },
      current: 400,
      target: 1450,
    });
    expect(nextPriceLine(foodTribute)).toBeNull();
  });

  it('a scored Age keeps its turn and drops its price talk', async () => {
    const view = withV2(await baseView(), { era: 2, scored: [2] });
    view.eras = view.eras.map((e) => ({ ...e, scored_by: e.scored_by.map((s) => ({ ...s, slot: 0 })) }));
    const card = ageCards(view).find((c) => c.era === 2)!;
    expect(card).toMatchObject({ status: 'scored', scoredTurn: 40, facts: [], blocker: null });
    expect(nextPriceLine(card)).toBeNull();
  });
});

describe('the Pay order', () => {
  const move: Order = { type: 'SkipUnit', unit: 7 };
  it('is an Action the core reads, with the veterans only for a Triumph', () => {
    expect(payAgeCard([move], 3)).toEqual([move, { type: 'Action', action: { action: 'PayAgeCard', era: 3 } }]);
    expect(payAgeCard([], 4, [11, 12])).toEqual([{ type: 'Action', action: { action: 'PayAgeCard', era: 4, units: [11, 12] } }]);
  });

  it('one Age card a turn: a second payment replaces the first, and cancelling leaves other orders alone', () => {
    const orders = payAgeCard(payAgeCard([move], 2), 3);
    expect(orders).toEqual([move, { type: 'Action', action: { action: 'PayAgeCard', era: 3 } }]);
    expect(pendingAgePayment(orders)?.action.era).toBe(3);
    expect(cancelAgePayment(orders)).toEqual([move]);
    expect(pendingAgePayment([move])).toBeNull();
  });

  it('a payment the engine refused is not pending, and its reason is kept for the card', () => {
    const orders = payAgeCard([move], 2);
    const errors = [{ index: 1, message: 'The Tribute costs 450 Gold; you have 120' }];
    expect(pendingAgePayment(orders, errors)).toBeNull();
    expect(agePaymentRefusal(orders, errors)).toEqual({ era: 2, message: 'The Tribute costs 450 Gold; you have 120' });
    expect(agePaymentRefusal(orders, [{ index: 0, message: 'no' }])).toBeNull();
  });

  it('a payment ordered this turn marks its card as ordered and no longer ready', async () => {
    const view = withWorldAges(await baseView());
    const cards = ageCards(view, payAgeCard([], 2));
    expect(cards[0].status).toBe('queued');
    expect(recommendedCard(view, cards, null)).toBeNull();
  });

  it('the engine takes the order as an Action and answers with its own rule, not a decoding error', async () => {
    const client = new FixtureClient();
    await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
    const errors = await client.validate(0, payAgeCard([], 2));
    expect(errors).toEqual([{ index: 0, message: 'That Age has not begun' }]);
  });
});

describe('what a paid card costs in public', () => {
  it('labels a Levy with the resource and the last turn', () => {
    expect(ageEffects({ levy: { until: 143, resources: ['Iron'] } }, 'Rome')).toEqual([
      { kind: 'levy', label: 'Levy', title: 'Levy: no Iron until turn 144. Rome’s units that use it fight 25% weaker.' }]);
    expect(ageEffects({ levy: { until: 90, resources: ['Iron', 'Oil'] } }, '', true)[0].title).toBe('Levy: no strategic resources until turn 91. Your units that use them fight 25% weaker.');
    expect(ageEffects({ treatise: { era: 3, price: 360, paid: 120 } }, 'Rome')[0].title).toBe('Treatise: 120 of 360 Science paid. Its research waits until it is paid.');
    expect(ageEffects({}, 'Rome')).toEqual([]);
  });

  it('counts the turns left, this one included', () => {
    expect(turnsLeft(143, 131)).toBe(13);
    expect(turnsLeft(143, 142)).toBe(2);
    expect(turnsLeft(143, 143)).toBe(1);
  });
});
