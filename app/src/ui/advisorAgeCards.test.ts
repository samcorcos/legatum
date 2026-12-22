// @vitest-environment happy-dom
// The advisor leads with the next victory point: pay a card that is ready when it is safe, warn before paying while
// exposed, say what an open card still needs, and say that prices rise when a new Age is close. All of it is rationed.
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { describe, expect, it } from 'vitest';
import type { Order, PlayerView } from '../types';
import { ageEra, ageView } from '../celebrate/ageCardFixture';
import { payDanger, strategyTip, TIP_COOLDOWN, type TipLog } from './advisorTips';
import { targetElement } from './Advisor';
import { BARBARIAN } from '../barbarians';
import { pointsAvailable } from '../pointsAvailable';
import { ageCards as playCards } from '../ageCards';
import { leadCard } from './EraObjectives';
import { GoalTurnRow } from '../mobile/sheets/TurnExtras';
import { useGame } from '../store';

const tip = (view: PlayerView, log: TipLog = {}, orders: Order[] = [], plan: Order[] | null = null) => strategyTip(view, log, false, null, orders, null, {}, [], plan);
const pay = (era: number): Order => ({ type: 'Action', action: { action: 'PayAgeCard', era } } as Order);

describe('a card ready to pay', () => {
  it('names the card, the price, what paying costs and that waiting costs more, and rings its Pay button', () => {
    const t = tip(ageView())!;
    expect(t.id).toBe('tip:card:3');
    expect(t.title).toBe('+1\u00a0VP available');
    expect(t.why).toBe('You can pay the Tribute now: 450 Gold, for 1 VP kept for good. It leaves you 18 Gold.');
    expect(t.detail).toBe('Every rival sees what you paid. Wait for the next Age and it costs 600 Gold.');
    expect(t.steps).toEqual([{ instruction: 'Click Pay on the Medieval Age card in the Victory race.', target: { kind: 'control', name: 'ageCardPay', value: '3' } }]);
    // It explains and points; it never pays for you.
    expect(t).toMatchObject({ tip: true, acknowledge: true });
  });

  it('says what each kind of price costs you', () => {
    const levy = ageView({ eras: [ageEra(3, 'Medieval', 'Levy', 'Levy', 'Levy: give up all your Iron for 30 turns', { price: 'Supply', resources: ['Iron'], turns: 30 }, null)], progress: [{ era: 3, ready: true }] });
    expect(tip(levy)!.why).toBe('You can pay the Levy now: all your Iron for 30 turns, for 1 VP kept for good. Your units that need Iron fight weaker for 30 turns.');
  });

  it('a Food Tribute (the Inca) says their cities stop growing, not what Gold is left', () => {
    const food = ageView({ eras: [ageEra(3, 'Medieval', 'Tribute', 'Tribute', "Tribute: pay 450 Food. Your cities don't grow until it is paid", { price: 'Food', amount: 450 }, null)], progress: [{ era: 3, ready: true }] });
    expect(tip(food)!.why).toBe("You can pay the Tribute now: 450 Food, for 1 VP kept for good. Your cities don't grow until it is paid.");
  });

  it('is silent once you have queued the payment, and keeps its cooldown but not the gap after another tip', () => {
    const view = ageView();
    expect(tip(view, {}, [pay(3)])).toBeNull();
    // Shown this turn: it stays. Shown last turn: it waits out its cooldown, which doubles with each repeat.
    expect(tip(view, { 'card:3': view.turn, '#card': 1 })?.id).toBe('tip:card:3');
    expect(tip(view, { 'card:3': view.turn - 1, '#card': 1 })).toBeNull();
    expect(tip(view, { 'card:3': view.turn - TIP_COOLDOWN.card, '#card': 1 })?.id).toBe('tip:card:3');
    expect(tip(view, { 'card:3': view.turn - TIP_COOLDOWN.card, '#card': 2 })).toBeNull();
    // Another tip two turns ago: points on offer skip the gap between tips, so the advisor never says "End the turn"
    // on the turn the end-turn check stops on them (issue 2147).
    expect(tip(view, { food: view.turn - 2 })?.id).toBe('tip:card:3');
  });
});

describe('a Treatise the stored Science cannot cover yet (review of 2107)', () => {
  const treatise = (tributeReady: boolean) => {
    const view = ageView({ gold: tributeReady ? 468 : 100, eras: [
      ageEra(2, 'Classical', 'Treatise', 'Treatise', 'Treatise: spend 486 Science', { price: 'Science', amount: 486 }, null),
      ageEra(3, 'Medieval', 'Tribute', 'Tribute', 'Tribute: pay 450 Gold', { price: 'Gold', amount: 450 }, null),
    ], progress: [{ era: 2, current: 125, target: 486, ready: true }] });
    (view.economy as { science_per_turn?: unknown }).science_per_turn = { total: 19 };
    return view;
  };

  it('recommends the card that scores this turn, as the top bar and the end-turn check do', () => {
    expect(tip(treatise(true))!.id).toBe('tip:card:3');
    expect(pointsAvailable(treatise(true), [], [], null).sources[0]).toMatchObject({ kind: 'age', title: 'Pay the Tribute' });
  });

  it('alone, says when it would score instead of calling it available', () => {
    const t = tip(treatise(false))!;
    expect(t.id).toBe('tip:card:2');
    expect(t.title).toBe('+1 VP in about 19 turns');
    expect(pointsAvailable(treatise(false), [], [], null).vp).toBe(0);
  });
});

describe('one pick for every surface (review of 2107)', () => {
  const emigration = () => {
    const view = ageView({ eras: [
      ageEra(2, 'Classical', 'Treatise', 'Treatise', 'Treatise: spend 486 Science', { price: 'Science', amount: 486 }, null),
      ageEra(3, 'Medieval', 'Emigration', 'Emigration', 'Emigration: halve your 2 largest cities', { price: 'People', cities: 2 }, null),
    ], progress: [{ era: 2, current: 125, target: 486, ready: true }, { era: 3, ready: true }] });
    (view.economy as { science_per_turn?: unknown }).science_per_turn = { total: 19 };
    return view;
  };

  it('names Emigration, which scores this turn, over a Treatise the stored Science cannot cover, without repeating its cost', () => {
    const t = tip(emigration())!;
    expect(t.id).toBe('tip:card:3');
    expect(t.why).toBe('You can pay the Emigration now: half the people of your 2 largest cities, for 1 VP kept for good.');
    expect(leadCard(emigration(), playCards(emigration()), null)?.name).toBe('Emigration');
  });

  it('the ring stays on the named card: its Pay button, else the card itself, never another card\'s Pay button', () => {
    const rects = () => { for (const el of document.body.querySelectorAll<HTMLElement>('*')) el.getClientRects = () => [{}] as unknown as DOMRectList; };
    document.body.innerHTML = '<div data-advisor="age-card" data-era="2"><button data-advisor="age-card-pay" id="treatise">Pay 486 Science</button></div><div data-advisor="age-card" data-era="3" id="emigration"><button data-advisor="age-card-pay" id="pay">Pay</button></div>';
    rects();
    expect(targetElement({ kind: 'control', name: 'ageCardPay', value: '3' })?.id).toBe('pay');
    document.body.innerHTML = '<div data-advisor="age-card" data-era="2"><button data-advisor="age-card-pay" id="treatise">Pay 486 Science</button></div><button class="agc-tab" data-advisor="age-card" data-era="3" id="emigration">Emigration</button>';
    rects();
    expect(targetElement({ kind: 'control', name: 'ageCardPay', value: '3' })?.id).toBe('emigration');
    document.body.innerHTML = '';
  });
});

describe('paying while exposed', () => {
  it('warns instead of recommending, naming the enemy and what the price would cost now', () => {
    const view = ageView({ war: [1], eras: [ageEra(3, 'Medieval', 'Levy', 'Levy', 'Levy: give up all your Iron for 30 turns', { price: 'Supply', resources: ['Iron'], turns: 30 }, null)], progress: [{ era: 3, ready: true }] });
    expect(payDanger(view)).toBe('You are at War with the Celts.');
    const t = tip(view)!;
    expect(t.id).toBe('tip:cardRisk:3');
    expect(t.title).toBe('Wait before you pay the Levy');
    expect(t.why).toBe('You are at War with the Celts. A Levy now would weaken your Iron units for 30 turns.');
    expect(t.detail).toBe('The card never expires. Pay it when you are safe.');
    expect(t.steps[0].target).toEqual({ kind: 'control', name: 'ageCard', value: '3' });
  });

  it('a Tribute at War says how little Gold would be left for defenders', () => {
    expect(tip(ageView({ war: [2] }))!.why).toBe('You are at War with the Athenians. Paying 450 Gold now would leave you 18 Gold to buy defenders.');
  });

  it('a Food Tribute at War says growth stops until the Food is paid', () => {
    const food = ageView({ war: [2], eras: [ageEra(3, 'Medieval', 'Tribute', 'Tribute', "Tribute: pay 450 Food. Your cities don't grow until it is paid", { price: 'Food', amount: 450 }, null)], progress: [{ era: 3, ready: true }] });
    expect(tip(food)!.why).toBe('You are at War with the Athenians. A Tribute now would stop your cities growing until 450 Food is paid.');
  });

  it('an Emigration at War takes its article, like the other cards (issue 2147)', () => {
    const people = ageView({ war: [2], eras: [ageEra(3, 'Medieval', 'Emigration', 'Emigration', 'Emigration: halve your 2 largest cities', { price: 'People', cities: 2 }, null)], progress: [{ era: 3, ready: true }] });
    expect(tip(people)!.why).toBe('You are at War with the Athenians. An Emigration now would halve the people of your largest cities.');
  });

  it('the top bar and the end-turn check hold the card too, unless the Hard plan pays it', () => {
    const levy = () => ageView({ war: [1], eras: [ageEra(3, 'Medieval', 'Levy', 'Levy', 'Levy: give up all your Iron for 30 turns', { price: 'Supply', resources: ['Iron'], turns: 30 }, null)], progress: [{ era: 3, ready: true }] });
    expect(pointsAvailable(levy(), [], [], null).vp).toBe(0);
    expect(tip(levy())?.id).toBe('tip:cardRisk:3');
    expect(pointsAvailable(levy(), [], [], [pay(3)]).sources[0]).toMatchObject({ kind: 'age', title: 'Pay the Levy' });
    expect(tip(levy(), {}, [], [pay(3)])?.id).toBe('tip:card:3');
  });

  it('follows the Hard plan when it pays the card anyway', () => {
    expect(tip(ageView({ war: [1] }), {}, [], [pay(3)])?.id).toBe('tip:card:3');
  });

  it('is safe at Peace with no enemy near', () => {
    expect(payDanger(ageView())).toBeNull();
    const camp = ageView();
    camp.cities = [{ id: 1, owner: 0, name: 'Rome', pos: { q: 1, r: 1 } }] as never;
    camp.units = [{ id: 9, owner: BARBARIAN, military: true, hp: 100, pos: { q: 1, r: 2 } }] as never;
    expect(payDanger(camp)).toBe('Barbarians have 1 military unit near Rome.');
  });
});

describe('a card that is open but not affordable', () => {
  it('says how much more Gold the Tribute needs, and what waiting will cost', () => {
    const t = tip(ageView({ gold: 310 }))!;
    expect(t.id).toBe('tip:cardSave:3');
    expect(t.title).toBe('Your next point: the Tribute');
    expect(t.why).toBe('Save 140 more Gold for the Tribute: 450 Gold for 1 VP.');
    expect(t.detail).toBe('It costs 600 Gold from the next Age.');
  });

  it('gives the engine’s own reason for any other card', () => {
    const view = ageView({ paid: [3], progress: [{ era: 2, blocker: 'Only your own units with 3 promotions or more can retire for a Triumph' }] });
    expect(tip(view)!.why).toBe('Only your own units with 3 promotions or more can retire for a Triumph. It is worth 1 VP.');
  });

  it('says nothing when every card is paid', () => {
    expect(tip(ageView({ paid: [2, 3] }))).toBeNull();
  });
});

describe('a new Age is close', () => {
  it('says prices rise, with the card and both prices, when you lead the era race with a technology or two left', () => {
    const t = tip(ageView({ gold: 310, research: { era: 2, era_total: 6, era_known: 5 } }))!;
    expect(t.id).toBe('tip:ageNear:4');
    expect(t.title).toBe('A new Age is close');
    expect(t.why).toBe('You are 1 technology from the Renaissance era. When it begins, unpaid Age cards cost more: the Tribute goes from 450 Gold to 600 Gold.');
  });

  it('not when a rival already began the next Age, and not with the era still far off', () => {
    expect(tip(ageView({ gold: 310, research: { era: 1, era_total: 6, era_known: 5 } }))!.id).toBe('tip:cardSave:3');
    expect(tip(ageView({ gold: 310, research: { era: 2, era_total: 6, era_known: 2 } }))!.id).toBe('tip:cardSave:3');
  });
});

describe('the ring', () => {
  const mount = (html: string) => {
    document.body.innerHTML = html;
    for (const el of document.body.querySelectorAll<HTMLElement>('*')) el.getClientRects = () => [{}] as unknown as DOMRectList;
  };
  it('lands on the Pay button of the card for that Age, else that card, else the Victory race', () => {
    mount('<div data-advisor="age-card" data-era="2"><button data-advisor="age-card-pay" id="old">Pay</button></div><div data-advisor="age-card" data-era="3"><button data-advisor="age-card-pay" id="pay">Pay</button></div>');
    expect(targetElement({ kind: 'control', name: 'ageCardPay', value: '3' })?.id).toBe('pay');
    expect(targetElement({ kind: 'control', name: 'ageCard', value: '3' })?.dataset.era).toBe('3');
    mount('<div data-advisor="age-card" id="card"><button data-advisor="age-card-pay" id="only">Pay</button></div>');
    // Another Age's card (or one with no Age) is never a stand-in for the named card.
    expect(targetElement({ kind: 'control', name: 'ageCardPay', value: '3' })).toBeNull();
    expect(targetElement({ kind: 'control', name: 'ageCardPay' })?.id).toBe('only');
    expect(targetElement({ kind: 'control', name: 'ageCard' })?.id).toBe('card');
    mount('<div class="game"><div class="panel vp"><div class="rivals" id="race"></div></div></div>');
    expect(targetElement({ kind: 'control', name: 'ageCardPay', value: '3' })?.id).toBe('race');
    document.body.innerHTML = '';
  });

  it('lands on the faction act\'s button, else the top bar chip that opens it', () => {
    mount('<button data-testid="point-ready" id="chip">+2 VP available</button>');
    expect(targetElement({ kind: 'control', name: 'goalAction' })?.id).toBe('chip');
    mount('<section data-goal-action="ScorchedEarth"><button class="goal-action-btn" id="act">Enact Scorched Earth</button></section><button data-testid="point-ready">+2 VP available</button>');
    expect(targetElement({ kind: 'control', name: 'goalAction' })?.id).toBe('act');
    document.body.innerHTML = '';
  });
});

describe('a one-time faction act ready to score (issue 2107)', () => {
  const scorched = (blocker: string | null = null) => {
    const view = ageView({ progress: [{ era: 3, ready: false }] });
    view.players.find((p) => p.id === view.me)!.faction = 'Russia';
    view.actions = { ...view.actions, scorched_earth: { required: 20, standing: 23, improvements: 23, strategic_deposits: 0, blocker } };
    // Its 2 VP would win: the window the turn's offer and the Hard plan use for a destructive act.
    view.standings.find((s) => s.team === view.team)!.vp = 8;
    return view;
  };

  it('says the VP, the cost and that it can wait, and rings the act', () => {
    const t = tip(scorched())!;
    expect(t.id).toBe('tip:goal:ScorchedEarth');
    expect(t.title).toBe('+2\u00a0VP available');
    expect(t.why).toBe('You can enact Scorched Earth for 2 VP, kept for good. It destroys all 23 of your tile improvements.');
    expect(t.detail).toBe('You can wait: it stays ready.');
    expect(t.steps).toEqual([{ instruction: 'Click Enact Scorched Earth, then confirm.', target: { kind: 'control', name: 'goalAction' } }]);
  });

  it('on the phone shell, says to open the Turn medallion and tap the act (no goal button there)', () => {
    const v = scorched();
    const t = strategyTip(v, {}, true, null, [], null, {}, [], null, true, { team: null })!;
    expect(t.id).toBe('tip:goal:ScorchedEarth');
    // The closed Turn medallion (it reads the turn number), then the act's row in This turn; one line at 320.
    expect(t.steps).toEqual([{ instruction: `Tap Turn ${v.turn} for +2\u00a0VP.`, target: { kind: 'control', name: 'goalAction' } }]);
    // A timed game's medallion shows its clock, not "Turn": the step names the medallion instead.
    expect(strategyTip(v, {}, true, null, [], null, {}, [], null, true, { team: null, clock: true })!.steps[0]!.instruction).toBe('Tap the turn medallion for +2\u00a0VP.');
    // A phone without the shell keeps the goal button's wording.
    expect(strategyTip(scorched(), {}, true, null, [], null, {}, [], null, true, null)!.steps[0]!.instruction).toBe('Tap Enact Scorched Earth, then confirm.');
  });

  it("rings the goal button, else This turn's goal row (or the goal's decision row), else the This turn plaque, else the VP chip", () => {
    const rects = () => { for (const el of document.body.querySelectorAll<HTMLElement>('*')) el.getClientRects = () => [{}] as unknown as DOMRectList; };
    const ring = (html: string) => { document.body.innerHTML = html; rects(); return targetElement({ kind: 'control', name: 'goalAction' })?.id; };
    const chip = '<button data-testid="point-ready" id="chip">+2 VP available</button>';
    const plaque = '<button class="m-fl m-turn" id="plaque">Turn 1</button>';
    const row = '<li data-testid="goal-row"><button class="m-row" id="row">Enact Scorched Earth</button></li>';
    const decision = '<li data-goal-decision=""><button class="m-row" id="decision">Scorched Earth</button></li>';
    expect(ring(`<div data-goal-action><button class="goal-action-btn" id="desk">Enact</button></div>${row}${plaque}${chip}`)).toBe('desk');
    expect(ring(`${chip}${plaque}${row}`)).toBe('row');
    expect(ring(`${chip}${plaque}${decision}`)).toBe('decision');
    expect(ring(`${chip}${plaque}`)).toBe('plaque');
    expect(ring(chip)).toBe('chip');
    document.body.innerHTML = '';
  });

  it("rings the mounted goal row's button in This turn", () => {
    const view = scorched();
    useGame.setState({ seat: 0, orders: [[]], ready: [false], busy: null });
    const host = document.body.appendChild(document.createElement('ul'));
    const root = createRoot(host);
    act(() => root.render(createElement(GoalTurnRow, { view, decisions: [], onLeave: () => {} })));
    for (const el of document.body.querySelectorAll<HTMLElement>('*')) el.getClientRects = () => [{}] as unknown as DOMRectList;
    const el = targetElement({ kind: 'control', name: 'goalAction' });
    expect(el?.closest('[data-testid="goal-row"]')).not.toBeNull();
    expect(el?.textContent).toContain('Enact Scorched Earth');
    act(() => root.unmount());
    host.remove();
  });

  it('is silent until its VP would win', () => {
    const view = scorched();
    view.standings.find((s) => s.team === view.team)!.vp = 0;
    expect(tip(view)?.id).not.toBe('tip:goal:ScorchedEarth');
  });

  it('is silent while blocked or once ordered, and is rationed', () => {
    expect(tip(scorched('Needs 20 standing tile improvements'))?.id).not.toBe('tip:goal:ScorchedEarth');
    expect(tip(scorched(), {}, [{ type: 'Action', action: { action: 'ScorchedEarth' } } as Order])?.id).not.toBe('tip:goal:ScorchedEarth');
    const view = scorched();
    expect(tip(view, { 'goal:ScorchedEarth': view.turn - 1, '#goal': 1 })).toBeNull();
    expect(TIP_COOLDOWN.goal).toBe(20);
  });

  it('shows right after another tip: the end-turn check stops on these points, so the advisor names them first (issue 2147)', () => {
    const view = scorched();
    expect(tip(view, { 'card:2': view.turn - 1, '#card': 1 })?.id).toBe('tip:goal:ScorchedEarth');
  });

  it('says the New Fire takes its population from the whole empire, biggest cities first', () => {
    const view = ageView({ progress: [{ era: 3, ready: false }] });
    view.players.find((p) => p.id === view.me)!.faction = 'Aztecs';
    view.actions = { ...view.actions, swarm: { population: 6, spare: 6, blocker: null, cities: [] } };
    const t = tip(view)!;
    expect(t.id).toBe('tip:goal:Swarm');
    expect(t.title).toBe('+2\u00a0VP available');
    expect(t.why).toMatch(/^You can kindle the New Fire for 2 VP, kept for good\. You give up \d+ population in all, from your biggest cities first\.$/);
    expect(t.steps[0]).toEqual({ instruction: 'Click Kindle the New Fire, then confirm.', target: { kind: 'control', name: 'goalAction' } });
  });

  it('waits to suggest Share the Learning until its VP would win, since it gifts every rival technologies', () => {
    const view = ageView({ progress: [{ era: 3, ready: false }] });
    view.players.find((p) => p.id === view.me)!.faction = 'Athens';
    view.actions = { ...view.actions, broadcast: { techs_each: 2, blocker: null, receivers: [] } };
    expect(tip(view)?.id).not.toBe('tip:goal:Broadcast');
    const mine = view.standings.find((x) => x.team === view.team)!;
    mine.vp = mine.target - 2;
    expect(tip(view)?.id).toBe('tip:goal:Broadcast');
  });
});
