import { expect, it } from 'vitest';
import { treatyMoment } from './celebrate/moments';
import { formatEvent } from './format';
import { actButton, actHeadline, actTitle, askFront, backlash, backlashText, dealText, fallBacklash, fallenLines, imposeButtons, imposeText, lastCitiesOccupied, lastCityWarning, limitedWarLines, occupiedLine, ourAct, peaceCaptureWarning, razeBacklash, riskDetails, riskOf, settleButton, settlementFront, settlementSpeaker, settlementTerms, uniteText, wearinessCost, wearinessParts, wearyWarning, weDemand } from './limitedWars';
import cases from '../../crates/core/tests/fixtures/position-cases.json';
import { pointsText, positionOf, standingsAfter, weighed } from './position';
import type { ClaimView, Concession, PlayerView, WarFront } from './types';

const claim = (city: number, legal: number, holder: number, points = 400): ClaimView => ({ city, name: `City ${city}`, legal, holder, points });
const tired = (turns: number, units = 0, cities = 0) => ({ turns, units, cities, total: Math.min(150, turns + units + cities) });
function world(front: Partial<WarFront> = {}, conquests: { team: number; points: number; at_signing?: number; at_answer?: number }[] = []): PlayerView {
  const war = {
    enemy: 1, mine: tired(24, 16), theirs: tired(24, 4, 30), joiners: [2], enemy_joiners: [],
    cities: [claim(10, 1, 0), claim(11, 1, 0, 800), claim(12, 0, 1), claim(13, 1, 1, 800)], ...front,
  };
  return {
    me: 0, team: 0, turn: 40,
    players: [{ id: 0, team: 0, faction: 'Rome', name: 'You', alive: true }, { id: 1, team: 1, faction: 'Celts', name: 'AI 1', alive: true }, { id: 2, team: 2, faction: 'Egypt', name: 'AI 2', alive: true }],
    cities: war.cities.map((c) => ({ id: c.city, name: c.name, owner: c.holder })), standings: [], tiles: [],
    diplomacy: { relations: [], actions: [], proposals: [], limited: { target: 1200, memory: 20, gold_percent: 20, conquests: conquests.map((c) => ({ at_signing: c.points, at_answer: c.points, ...c })), wars: [war] } },
  } as unknown as PlayerView;
}
const front = (v: PlayerView) => v.diplomacy.limited!.wars![0]!;

it('counts only the cities each side would gain as its conquests', () => {
  const v = world({}, [{ team: 0, points: 400 }]);
  expect(backlash(v, front(v), [])).toEqual([]);
  expect(backlash(v, front(v), [10, 11])).toMatchObject([{ team: 0, before: 400, after: 1600, target: 1200, joiners: [2], cities: 1200, payment: 0 }]);
  expect(backlash(v, front(v), [12]).map((b) => [b.team, b.after])).toEqual([[1, 400]]);
});

it('says when greed would unite the neighbours', () => {
  const v = world();
  expect(backlashText(v, backlash(v, front(v), [10])[0]!)).toBe('Your conquest points: 0 → 4. At 12, neighbours may unite against you.');
  expect(backlashText(v, backlash(v, front(v), [10, 11])[0]!)).toMatch(/^Your conquest points: 0 → 12\. Neighbours in reach may unite against you: .+\.$/);
  const alone = world({ joiners: [] });
  expect(backlashText(alone, backlash(alone, front(alone), [10, 11])[0]!)).toBe('Your conquest points: 0 → 12. No known neighbour can join against you now.');
});

it('reads an offer as what you keep, give back and lose', () => {
  const v = world();
  const claims = front(v).cities!.map(({ city, legal, holder }) => ({ city, legal, holder }));
  const lines = settlementTerms(v, { from: 1, to: 0, proposer: 1, settlement: { cities: [10], claims: claims.slice(0, 3) } } as never);
  expect(lines.map((l) => l.text)).toEqual(expect.arrayContaining(['You keep City 10.', 'You give back City 11.', 'You get back City 12.']));
});

it('explains what weariness costs and whose city it is', () => {
  const v = world();
  expect(limitedWarLines(v, 1)).toEqual(['War weariness: you 40, they 58. Your cities make 20% less Gold.']);
  expect(wearinessParts(front(v).mine)).toBe('turns 24 · units lost 16');
  expect(wearinessParts(tired(120, 40, 30))).toBe('turns 120 · units lost 40 · cities lost 30 · counts up to 150');
  expect(occupiedLine(v, { owner: 1, occupied_from: 0 } as never)).toContain('belongs to you');
  expect(limitedWarLines({ ...v, diplomacy: { ...v.diplomacy, limited: undefined } } as PlayerView, 1)).toEqual([]);
});

it('counts a city they only ask for, even when no city is occupied', () => {
  const v = world();
  const lines = settlementTerms(v, { from: 1, to: 0, proposer: 1, settlement: { cities: [20], claims: [{ city: 20, legal: 0, holder: 0 }] } } as never).map((l) => l.text);
  expect(lines[0]).toBe('You also give up A city.');
  expect(lines[1]).toMatch(/conquest points: 0 → 8\./);
});

it('settles cities only while one is occupied, so Gold and Food can still buy an ordinary Peace', () => {
  const v = world(), free = world({ cities: [claim(13, 1, 1, 800)] });
  const deals = (x: PlayerView) => ({ ...x, diplomacy: { ...x.diplomacy, deals: true } }) as PlayerView;
  expect(settlementFront(deals(v), 1)).toBeDefined();
  expect(settlementFront(deals(free), 1)).toBeUndefined();
  expect(settlementFront(free, 1)).toBeDefined();
  expect(settlementFront(deals(free), 1, { settlement: { cities: [13], claims: [claim(13, 1, 1, 800)] } })).toBeDefined();
});

// The JSON core sends (`Event::WarSettled`): both lists always.
it('reports what a Peace settled, whichever list is empty', () => {
  const ctx = { me: 0, team: [0], playerName: (id: number) => `AI ${id}`, unitKind: () => null, cityName: () => 'Cologne', cityPos: () => null } as never;
  const row = { city: 10, name: 'Cologne', legal: 1, holder: 0, to: 1 };
  expect(formatEvent({ type: 'WarSettled', ceded: [], returned: [row] } as never, ctx)?.text).toContain('Cologne');
  expect(formatEvent({ type: 'WarSettled', ceded: [{ ...row, to: 0 }], returned: [] } as never, ctx)?.text).toContain('Cologne');
});

it('counts only the conquests still remembered when the Peace takes effect', () => {
  const v = world({}, [{ team: 0, points: 400, at_signing: 400, at_answer: 0 }]);
  expect(backlash(v, front(v), [11])[0]).toMatchObject({ before: 400, after: 800 });
  expect(backlash(v, front(v), [11], 'at_signing')[0]).toMatchObject({ before: 400, after: 1200 });
});

it('asks a living AI for its team’s answer, never one that has fallen', () => {
  const v = world();
  const [me, first, second] = v.players;
  const team = (alive: boolean): PlayerView => ({ ...v, players: [me!, { ...first!, alive }, { ...second!, team: 1 }] });
  expect(settlementSpeaker(team(true), 1)?.id).toBe(1);
  expect(settlementSpeaker(team(false), 1)?.id).toBe(2);
});

it('says what taking Constantinople adds to your conquests, as the peace table would', () => {
  const v = world({}, [{ team: 0, points: 400, at_signing: 400 }]);
  const fall = { player: 1, capital: 7, towns: 2, camps: true };
  const charge = (cities: number, weight = 100) => ({ cities, payments: 0, position: { ...positionOf([], 0), weight }, points: weighed(cities, weight) });
  v.byzantine_capitals = [{ ...fall, conquests: 1200, charge: charge(1200), joiners: [2] }];
  expect(fallBacklash(v, 7)).toMatchObject({ team: 0, before: 400, after: 1600, target: 1200, joiners: [2], cities: 1200 });
  expect(backlashText(v, fallBacklash(v, 7)!)).toMatch(/^Your conquest points: 4 → 16\. Neighbours in reach may unite against you: .+\.$/);
  // Reach that depends on cities you haven't seen is never ruled out.
  v.byzantine_capitals = [{ ...fall, conquests: 1200, charge: charge(1200), joiners: [2], others: true }];
  expect(backlashText(v, fallBacklash(v, 7)!)).toMatch(/ Others may be in reach too\.$/);
  v.byzantine_capitals = [{ ...fall, conquests: 1200, charge: charge(1200), others: true }];
  expect(backlashText(v, fallBacklash(v, 7)!)).toBe('Your conquest points: 4 → 16. Neighbours in reach may unite against you, but you can’t see who is.');
  // Where the fall leaves you weighs it, as at a Peace.
  v.byzantine_capitals = [{ ...fall, conquests: 1200, charge: charge(1200, 125), joiners: [2] }];
  expect(backlashText(v, fallBacklash(v, 7)!)).toMatch(/^Your conquest points: 4 → 19\. You are well ahead of the empires you know, so this counts 1\.25 times\. /);
  // Before contact the line would say who holds the city (#4553).
  const { met, relations } = v.diplomacy;
  Object.assign(v.diplomacy, { met: [2], relations: [] });
  expect(fallBacklash(v, 7)).toBeNull();
  Object.assign(v.diplomacy, { met, relations });
  expect(fallBacklash(v, 7)).not.toBeNull();
  // Another city, or a capital that costs nothing (your own team's): no line.
  expect(fallBacklash(v, 8)).toBeNull();
  v.byzantine_capitals = [fall];
  expect(fallBacklash(v, 7)).toBeNull();
});

it('counts razing an occupied city as a conquest, with the others already burning', () => {
  const v = world({}, [{ team: 0, points: 400 }]);
  expect(razeBacklash(v, { occupied_from: 1 }, 2)).toMatchObject({ team: 0, before: 400, after: 800, target: 1200, joiners: [2] });
  // One gone before it, or after it: both count.
  for (const other of [1, 4]) {
    expect(backlashText(v, razeBacklash(v, { occupied_from: 1 }, 2, [{ turns: other, from: 1 }])!)).toMatch(/^Your conquest points: 4 → 12\. Neighbours in reach may unite against you: .+\.$/);
  }
  expect(razeBacklash(v, { occupied_from: null }, 2)).toBeNull();
});

it('weighs the cities razed in one turn together, each taken from its own owner', () => {
  const v = world();
  const row = (player: number, team: number, cities: number) => ({ player, team, power: 100, army: 100, cities });
  v.diplomacy.limited!.standings = [row(0, 0, 4), row(1, 1, 4), row(2, 2, 4)];
  const others = [{ turns: 3, from: 2 }, { turns: 3, from: 1 }];
  const all = positionOf([row(0, 0, 4), row(1, 1, 2), row(2, 2, 3)], 0), first = positionOf([row(0, 0, 4), row(1, 1, 3), row(2, 2, 4)], 0);
  // All three on turn 3: one sum, weighed once with all of them gone.
  expect(razeBacklash(v, { occupied_from: 1 }, 3, others)).toMatchObject({ after: weighed(1200, all.weight), position: all });
  // This one on turn 1 and the others later: two sums.
  expect(razeBacklash(v, { occupied_from: 1 }, 1, others)).toMatchObject({ after: weighed(400, first.weight) + weighed(800, all.weight), position: first });
});

it('leaves out the conquests forgotten before a razed city is gone', () => {
  const v = world({}, [{ team: 0, points: 800 }]);
  v.diplomacy.limited!.conquests![0]!.earned = [{ team: 0, turn: v.turn + 2 - 20, points: 800, cities: 800, weight: 100 }];
  expect(razeBacklash(v, { occupied_from: 1 }, 1)?.after).toBe(1200);
  expect(razeBacklash(v, { occupied_from: 1 }, 2)?.after).toBe(400);
});

it('says why a neighbour may not join yet, and whom they turn on first', () => {
  const v = world({ joiners: [2] });
  const text = (w: PlayerView) => backlashText(w, backlash(w, front(w), [10, 11])[0]!);
  const relations = (state: string, guarantee_until = 0) => ({ ...v, diplomacy: { ...v.diplomacy, relations: [{ a: 0, b: 2, state, guarantee_until }] } }) as unknown as PlayerView;
  expect(text(relations('War'))).toContain('(already at War).');
  expect(text(relations('Peace', 57))).toContain('(truce until turn 57).');
  expect(text(relations('Peace', 40))).not.toContain('truce');
  const near = { ...v, diplomacy: { ...v.diplomacy, limited: { ...v.diplomacy.limited!, first_target: 1 } } } as PlayerView;
  expect(text(near)).toMatch(/\. The Celts are near victory and take priority as a coalition target\.$/);
  const us = { ...near, diplomacy: { ...near.diplomacy, limited: { ...near.diplomacy.limited!, first_target: 0 } } } as PlayerView;
  expect(backlashText(us, { ...backlash(us, front(us), [10, 11])[0]!, team: 1 })).toMatch(/\. You are near victory and take priority as a coalition target\.$/);
  // On a card with little room the names stand alone, and truces are said once.
  const brief = (w: PlayerView, others = false) => backlashText(w, { ...backlash(w, front(w), [10, 11])[0]!, others }, true);
  expect(brief(relations('War'))).toMatch(/^Conquest points: 0 → 12\. Possible coalition: [^(,]+\.$/);
  expect(brief(relations('Peace', 57), true)).toMatch(/ and maybe others\. Truces may delay it\.$/);
  expect(brief(near)).not.toContain('near victory');
  expect(backlashText(near, { ...backlash(near, front(near), [10, 11])[0]!, joiners: [], others: true }, true)).toBe('Your conquest points: 0 → 12. Neighbours in reach may unite against you, but you can’t see who is.');
});

it('tells both sides of a War that can be imposed, and where to break out', () => {
  const won = world({ impose: true });
  expect(limitedWarLines(won, 1)[0]).toBe('All their cities are occupied. You can impose Peace: they can’t refuse.');
  expect(imposeText(won, world().diplomacy.limited!.wars![0]!)).toBeNull();
  const lost = world({ imposed_on: true });
  lost.cities = [{ id: 12, name: 'Ostia', owner: 1, occupied_from: 0, pos: { q: 1, r: 1 } }, { id: 13, name: 'Capua', owner: 1, occupied_from: 0, pos: { q: 4, r: 1 } }, { id: 14, name: 'Roma', owner: 1, occupied_from: 0, pos: { q: 8, r: 1 } }] as never;
  // A civilian with the garrison holds nothing, whichever comes first.
  const at = (id: number, kind: string, hp: number, q: number) => ({ id, owner: 1, kind, hp, military: kind !== 'Settler', pos: { q, r: 1 } });
  lost.units = [at(1, 'Settler', 100, 1), at(2, 'Spearman', 90, 1), at(3, 'Spearman', 30, 4), at(4, 'Settler', 10, 4), at(5, 'Settler', 100, 8)] as never;
  expect(limitedWarLines(lost, 1).slice(0, 2)).toEqual([
    expect.stringMatching(/^.+ may impose Peace this turn\. Retake one city to stop it\.$/),
    expect.stringMatching(/^Garrisons: Capua \(.+, 30 health\), Ostia \(.+, 90 health\) and Roma \(none seen\)\.$/),
  ]);
});

it('reports an imposed Peace from each side', () => {
  const proposal = { id: 1, kind: 'Peace', from: 1, to: 0, proposer: 1, settlement: { cities: [], claims: [], imposed: true } };
  const said = (teamId: number) => formatEvent({ type: 'ProposalAccepted', proposal, effective_turn: 41 } as never, { me: teamId, team: [teamId], teamId, playerName: String, empireName: (t: number) => (t === 1 ? 'Celts' : 'Rome'), teamPlayers: (t: number) => [t] } as never);
  expect(said(0)).toMatchObject({ tone: 'bad', text: 'The Celts imposed Peace on you: all your cities were occupied, so you couldn’t refuse · turn 41' });
  expect(said(1).text).toBe('You imposed Peace on Rome · turn 41');
});

it('offers to ask for a city only in a War with one to ask for', () => {
  const v = world({ cities: [claim(13, 1, 1, 800)] });
  expect(askFront(v, 1)).toBeDefined();
  expect(askFront(world({ cities: [] }), 1)).toBeUndefined();
  expect(askFront(v, 2)).toBeUndefined();
});

// Egypt (you) against Germany, or against Germany and the Mongols as one team.
const rivals = (second: boolean, last: number[], impose = true): PlayerView => {
  const v = world({ impose, last_cities: last, cities: [claim(10, 1, 0), claim(11, 1, 0), ...(second ? [claim(20, 2, 0)] : [])] });
  v.players = [{ ...v.players[0]!, faction: 'Egypt' }, { ...v.players[1]!, faction: 'Germany' }, { ...v.players[2]!, faction: 'Mongols', team: second ? 1 : 2 }];
  v.cities = [{ id: 1, name: 'Thebes', owner: 0 }] as never;
  return v;
};
const named = (v: PlayerView, cities: number[], impose?: boolean) => {
  const act = ourAct(v, { to: 1, cities, impose });
  return [act, actButton(v, 1, act), actTitle(v, 1, act)];
};

it('names your terms by what they do', () => {
  const v = rivals(false, [1]);
  expect(named(v, [10, 11], true)).toEqual(['annex', 'Annex Germany', 'Annex Germany']);
  expect(named(v, [10, 11])).toEqual(['surrender', 'Demand Germany’s surrender', 'Demand Germany’s surrender']);
  expect(named(v, [10], true)).toEqual(['impose', 'Impose Peace', 'Impose Peace on Germany']);
  expect(named(v, [], true)[0]).toBe('impose');
  expect(named(v, [10])).toEqual(['demand', 'Send demands', 'Demand cities from Germany']);
  expect(named(v, [])).toEqual(['offer', 'Offer Peace', 'Offer Peace to Germany']);
  // Another army holds a city of theirs: they stay in the game.
  expect(named(rivals(false, []), [10, 11], true)[0]).toBe('impose');
  // The table opens with only that city kept, so the button promises no more than that.
  expect([imposeButtons(v, 1), settleButton(v, 1), settleButton(v, 1, 10)]).toEqual(['Impose Peace or Annex Germany', 'Impose Peace', 'Impose Peace']);
  expect([imposeButtons(rivals(false, []), 1), settleButton(rivals(false, []), 1)]).toEqual(['Impose Peace', 'Impose Peace']);
  expect(settleButton(rivals(false, [1], false), 1)).toBe('Settle it at Peace');
});

it('counts a team of two as out only when both are', () => {
  const v = rivals(true, [1, 2]);
  expect(named(v, [10, 11, 20], true)).toEqual(['annex', 'Annex Germany and the Mongols', 'Annex Germany and the Mongols']);
  expect(named(v, [10, 11], true)[0]).toBe('impose');
  expect(named(v, [10, 11])[0]).toBe('demand');
  const lines = (cities: number[]) => fallenLines(v, 1, { cities, claims: v.diplomacy.limited!.wars![0]!.cities!, proposer: 0 }).map((l) => l.text);
  expect(lines([10, 11, 20])).toEqual(['Germany loses all its cities and is out of the game.', 'The Mongols lose their last city and are out of the game.']);
  expect(lines([20])).toEqual(['The Mongols lose their last city and are out of the game.']);
  expect(lines([10])).toEqual([]);
});

it('names their terms the same way, and warns when you would be out', () => {
  const v = rivals(false, [], false);
  v.cities = [{ id: 1, name: 'Thebes', owner: 1, occupied_from: 0 }, { id: 2, name: 'Giza', owner: 1, occupied_from: 0 }] as never;
  const offer = (cities: number[]) => ({ id: 1, kind: 'Peace', from: 1, to: 0, proposer: 1, settlement: { cities, claims: [{ city: 1, legal: 0, holder: 1 }, { city: 2, legal: 0, holder: 1 }] } }) as never;
  expect(actHeadline(v, offer([1, 2]))).toBe('Germany demands your surrender');
  expect(settlementTerms(v, offer([1, 2])).map((t) => t.text)).toContain('You lose all your cities and are out of the game.');
  expect(actHeadline(v, offer([1]))).toBe('Germany demands cities');
  expect(settlementTerms(v, offer([1])).map((t) => t.text).join()).not.toContain('out of the game');
  expect(actHeadline(v, offer([]))).toBeNull();
  // A free city of yours, or one you would gain, keeps you in.
  v.cities = [...v.cities, { id: 3, name: 'Luxor', owner: 0 }] as never;
  expect(actHeadline(v, offer([1, 2]))).toBe('Germany demands cities');
  // Yours, as you sent it.
  const sent = rivals(false, [1]);
  const mine = (cities: number[]) => ({ id: 1, kind: 'Peace', from: 0, to: 1, proposer: 0, settlement: { cities, claims: sent.diplomacy.limited!.wars![0]!.cities } }) as never;
  expect(actHeadline(sent, mine([10, 11]))).toBe('You demanded Germany’s surrender');
  expect(actHeadline(sent, mine([10]))).toBe('You demanded cities from Germany');
});

it('reports demands, a surrender and an annexation as such', () => {
  const said = (type: string, act: string, us: 0 | 1, imposed = false, what = 'cities') => formatEvent({ type, effective_turn: 41, proposal: { id: 1, kind: 'Peace', from: 1, to: 0, proposer: 1, respond_by: 44, settlement: { cities: [], claims: [], imposed } } } as never,
    { me: us, team: [us], teamId: us, playerName: String, empireName: (t: number) => (t === 1 ? 'Mongols' : 'Rome'), teamPlayers: (t: number) => [t], peaceAct: () => act, demanded: () => what } as never).text;
  expect(said('ProposalCreated', 'surrender', 0)).toBe('The Mongols demand your surrender · answer by turn 44');
  expect(said('ProposalCreated', 'demand', 0)).toBe('The Mongols demand cities · answer by turn 44');
  expect(said('ProposalCreated', 'demand', 0, false, 'payment')).toBe('The Mongols demand payment · answer by turn 44');
  expect(said('ProposalCreated', 'demand', 1, false, 'cities and payment')).toBe('You demanded cities and payment from Rome · they answer by turn 44');
  expect(said('ProposalCreated', 'demand', 1)).toBe('You demanded cities from Rome · they answer by turn 44');
  expect(said('ProposalCreated', 'surrender', 1)).toBe('You demanded Rome’s surrender · they answer by turn 44');
  expect(said('ProposalCreated', 'offer', 0)).toBe('Peace offer from the Mongols · answer by turn 44');
  expect(said('ProposalRejected', 'demand', 0)).toBe('The Mongols’ demands declined · turn 41');
  expect(said('ProposalExpired', 'surrender', 0)).toBe('The Mongols’ demand for your surrender expired · turn 41');
  expect(said('ProposalRejected', 'offer', 0)).toBe('Peace with the Mongols declined · turn 41');
  expect(said('ProposalAccepted', 'surrender', 1)).toBe('Rome surrendered to you · turn 41');
  expect(said('ProposalAccepted', 'surrender', 0)).toBe('You surrendered to the Mongols · turn 41');
  expect(said('ProposalAccepted', 'annex', 1, true)).toBe('You annexed Rome · turn 41');
  expect(said('ProposalAccepted', 'impose', 1, true)).toBe('You imposed Peace on Rome · turn 41');
});

it('tells the end of an empire on the turn’s card', () => {
  const v = rivals(false, [1]);
  const card = (cities: number[], imposed: boolean) => {
    const e = { type: 'ProposalAccepted', effective_turn: 41, proposal: { id: 1, kind: 'Peace', from: 0, to: 1, proposer: 0, settlement: { cities, imposed, claims: v.diplomacy.limited!.wars![0]!.cities } } };
    const m = treatyMoment([e] as never, 0, 0, v, v)!;
    return [m.title, m.effect];
  };
  expect(card([10, 11], true)).toEqual(['You annexed Germany', 'Germany is out of the game.']);
  expect(card([10, 11], false)).toEqual(['Germany surrendered', 'Germany is out of the game.']);
  expect(card([10], true)[0]).toBe('Peace imposed on Germany');
});

it('warns when armies occupy every city you own, and says what can save you (#4422)', () => {
  const all = (cities: object[], over: Partial<WarFront> = {}) => ({ ...world(over), cities }) as unknown as PlayerView;
  const held = { id: 12, name: 'Agra', owner: 1, occupied_from: 0 };
  const last = all([held]);
  expect(lastCitiesOccupied(last)).toEqual([held]);
  expect(lastCityWarning(last, [held] as never)).toEqual({ city: held, title: 'Your last city is occupied',
    danger: 'If Peace takes Agra, you are out of the game.', hope: 'You stay in if you found a city or get it back before or at Peace.' });
  // A teammate's free city: they can't impose Peace.
  const v = all([held, { id: 17, name: 'Pataliputra', owner: 3 }], { imposed_on: false });
  const mate = { ...v.players[0]!, id: 3, name: 'Mate' };
  const notYet = lastCityWarning({ ...v, players: [...v.players, mate] }, [held] as never);
  expect(notYet.hope).toBe('You stay in if you found a city or get it back before or at Peace.');
  const now = lastCityWarning(all([held], { imposed_on: true }), [held] as never);
  expect(now.danger).toBe('The Celts may impose Peace this turn and keep Agra. You would be out of the game.');
  expect(now.hope).toBe('To stop that this turn, retake it, have an ally retake it, or found a city.');
  // Another empire's army holds the second city, so this Peace cannot take both.
  const split = [held, { ...held, id: 16, name: 'Delhi', owner: 2 }];
  expect(lastCityWarning(all(split, { imposed_on: true }), split as never).danger)
    .toBe('The Celts may impose Peace this turn and keep Agra. You are out of the game once Peace takes your last city.');
  const both = [held, { ...held, id: 16, name: 'Delhi' }];
  expect(lastCityWarning(all(both, { imposed_on: true }), both as never).danger)
    .toBe('The Celts may impose Peace this turn and keep your cities. You would be out of the game.');
  const capital = { ...held, id: 13, original_capital: true };
  expect(lastCitiesOccupied(all([held, capital])).map((c) => c.id)).toEqual([13, 12]);
  expect(lastCityWarning(last, [capital, held] as never).title).toBe('All your cities are occupied');
  // A free city, a city you only occupy beside it, or having fallen already: no warning.
  expect(lastCitiesOccupied(all([held, { id: 14, name: 'Delhi', owner: 0 }]))).toEqual([]);
  expect(lastCitiesOccupied(all([held, { id: 15, name: 'Rome', owner: 0, occupied_from: 2 }])).map((c) => c.id)).toEqual([12]);
  expect(lastCitiesOccupied({ ...last, players: last.players.map((p) => ({ ...p, alive: false })) } as PlayerView)).toEqual([]);
});

it('warns what a War costs, why, and how to end it (#4606)', () => {
  const v = world({ mine: tired(36, 16, 0) });
  expect(wearyWarning(v, front(v))).toEqual({
    title: 'Your war with the Celts is wearing you down', cost: 'Your cities make 20% less Gold.',
    why: 'War weariness 52: 12 turns at War and 4 units lost.', advice: 'It keeps rising until you make Peace. Try to agree terms with them.',
  });
  const spent = world({ mine: tired(120, 4, 45) });
  expect(wearyWarning(spent, front(spent))).toMatchObject({
    why: 'War weariness 150: 40 turns at War, 1 unit lost and 3 cities lost.', advice: 'It is at its most, and stays there until you make Peace. Try to agree terms with them.' });
});

it('says when another War sets the cost, so ending this one would not', () => {
  const v = world({ mine: tired(36, 16, 0) });
  v.diplomacy.limited!.wars!.push({ ...front(v), enemy: 2, mine: tired(60, 60, 0) });
  v.diplomacy.limited!.gold_percent = 60;
  expect(wearinessCost(v, front(v))).toBe('Your cities make 60% less Gold because of another War. This War alone would take 26%.');
  expect(wearinessCost(v, v.diplomacy.limited!.wars![1]!)).toBe('Your cities make 60% less Gold.');
  v.players[0]!.faction = 'Inca';
  expect(wearinessCost(v, front(v))).toBe('Your army eats 60% more Food because of another War. This War alone would add 26%.');
});

it('counts the cost to the Inca in Food, for they use no Gold', () => {
  const v = world({ mine: tired(36, 16, 0) });
  v.players[0]!.faction = 'Inca';
  v.diplomacy.limited!.gold_percent = 0;
  expect(wearinessCost(v, front(v))).toBe('Your army eats 26% more Food.');
  expect(limitedWarLines(v, 1)[0]).toBe('War weariness: you 52, they 58. Your army eats 26% more Food.');
});

// Core checks the same cases (`position::tests`).
it.each(cases)('weighs conquests as the engine does: $name', ({ rows, moves, team, points, weight, counts }) => {
  const p = positionOf(standingsAfter(rows, moves), team);
  expect([p.weight, weighed(points, p.weight)]).toEqual([weight, counts]);
});

it('writes hundredths of a point as a player reads them', () => {
  expect([1200, 560, 25, 1205].map(pointsText)).toEqual(['12', '5.6', '0.25', '12.05']);
});

it('counts a payment for cities handed back, less than a city and never for the payer', () => {
  const v = world();
  const pay = (terms: Partial<Concession>): Concession => ({ payer: 1, recipient: 0, ...terms });
  const after = (terms: Partial<Concession>) => backlash(v, front(v), [], 'at_answer', pay(terms)).map((b) => [b.team, b.after]);
  const iron = (amount: number) => ({ resource: { resource: 'Iron' as const, amount } });
  expect(after({})).toEqual([]);
  // Gold each turn counts as all 30 payments.
  for (const small of [{ gold: 200 }, { gold_per_turn: 5 }, { gold_per_turn: 6 }, iron(2), { ...iron(20), at_once: true }]) expect(after(small)).toEqual([[0, 100]]);
  for (const harsh of [{ gold: 201 }, { gold_per_turn: 7 }, { gold_per_turn: 1, ...iron(1) }, iron(3), { ...iron(21), at_once: true }, { gold: 1, ...iron(1) }]) expect(after(harsh)).toEqual([[0, 200]]);
});

it('says why your own conquests count more, and never how another team compares', () => {
  const v = world();
  const row = (player: number, cities: number) => ({ player, team: player, power: 50, army: 80, cities });
  v.diplomacy.limited!.standings = [row(0, 10), row(1, 4), row(2, 4), row(3, 2)];
  expect(backlashText(v, backlash(v, front(v), [10])[0]!)).toBe('Your conquest points: 0 → 5.6. You are well ahead of the empires you know, so this counts 1.40 times. At 12, neighbours may unite against you.');
  expect(backlashText(v, backlash(v, front(v), [12])[0]!)).not.toContain('empires you know');
});

it('lists what is paid with the cities, as a gain or a cost', () => {
  const v = world(), claims = [{ city: 10, legal: 1, holder: 0 }];
  const offer = (concession: Concession, proposer = 0) => settlementTerms(v, { from: proposer, to: 1 - proposer, proposer, settlement: { cities: [], claims, concession } } as never).map((t) => [t.tone, t.text]);
  const goods = { gold: 200, resource: { resource: 'Iron' as const, amount: 3 } };
  expect(offer({ payer: 1, recipient: 0, ...goods })).toContainEqual(['gain', 'They pay you 200 Gold at once and 3 Iron a turn for 30 turns. War between the two sides ends it.']);
  expect(offer({ payer: 0, recipient: 1, resource: { resource: 'Iron', amount: 40 }, at_once: true })).toContainEqual(['cost', 'You pay 40 Iron.']);
  expect(offer({ payer: 1, recipient: 0, gold_per_turn: 5 })).toContainEqual(['gain', 'They pay you 5 Gold a turn for 30 turns. War between the two sides ends it.']);
  expect(offer({ payer: 1, recipient: 0, gold_per_turn: 5, resource: goods.resource })).toContainEqual(['gain', 'They pay you 5 Gold and 3 Iron a turn for 30 turns. War between the two sides ends it.']);
  expect(offer({ payer: 0, recipient: 1, gold_per_turn: 5, resource: { resource: 'Iron', amount: 40 }, at_once: true })).toContainEqual(['cost', 'You pay 40 Iron at once and 5 Gold a turn for 30 turns. War between the two sides ends it.']);
});

it('names a demand by what it asks for: cities, a payment or both', () => {
  const v = rivals(false, [], false), pay: Concession = { payer: 1, recipient: 0, gold: 100 };
  const title = (cities: number[], concession?: Concession) => { const o = { to: 1, cities, concession }; return actTitle(v, 1, ourAct(v, o), weDemand(v, o)); };
  expect(title([10])).toBe('Demand cities from Germany');
  expect(title([], pay)).toBe('Demand payment from Germany');
  expect(title([10], pay)).toBe('Demand cities and payment from Germany');
  // A payment of yours asks nothing of them.
  expect(title([], { ...pay, payer: 0, recipient: 1 })).toBe('Offer Peace to Germany');
  const claims = [{ city: 12, legal: 0, holder: 1 }], sent = (cities: number[], concession?: Concession) => actHeadline(v, { from: 1, to: 0, proposer: 1, settlement: { cities, claims, concession } } as never);
  v.cities = [{ id: 1, name: 'Thebes', owner: 0 }] as never;
  expect(sent([], { payer: 0, recipient: 1, gold: 100 })).toBe('Germany demands payment');
  expect(sent([12], { payer: 0, recipient: 1, gold: 100 })).toBe('Germany demands cities and payment');
});

it('adds the coalition risk up in tenths, rounded down, so that 12 means the line is crossed', () => {
  const v = world({}, [{ team: 0, points: 205 }]), f = front(v), pay: Concession = { payer: 1, recipient: 0, gold: 300 };
  const row = (player: number, cities: number) => ({ player, team: player, power: 50, army: 80, cities });
  v.diplomacy.limited!.standings = [row(0, 10), row(1, 4), row(2, 4), row(3, 2)];
  const of = (cities: number[], c?: Concession) => riskOf(v, f, 0, backlash(v, f, cities, 'at_answer', c)[0], 'at_answer');
  const both = of([10], pay);
  expect(both).toMatchObject({ now: 20, line: 120, over: false });
  expect(both.now + both.cities + both.payment).toBe(both.total);
  expect(both.payment).toBeGreaterThan(0);
  expect(of([])).toMatchObject({ now: 20, cities: 0, payment: 0, total: 20 });
  // One hundredth short of the line shows 11.9.
  expect(riskOf(v, f, 0, { ...both.backlash, after: 1199 }, 'at_answer')).toMatchObject({ total: 119, over: false });
  expect(riskOf(v, f, 0, { ...both.backlash, after: 1200 }, 'at_answer')).toMatchObject({ total: 120, over: true });
  expect(riskDetails(v, both)[0]).toBe('Before your position counts, this deal is 4 for cities and 2 for the payment.');
  // Their risk shows the points alone.
  const theirs = riskOf(v, f, 1, backlash(v, f, [12])[0], 'at_answer');
  expect(riskDetails(v, theirs).join(' ')).not.toMatch(/Compared|empires you know/);
  expect(uniteText(v, { ...both.backlash, joiners: [] })).toBe('No known neighbour can join against you now.');
});

it('says in one line what signing their offer gives and gets (#5029)', () => {
  const claims = [{ city: 12, legal: 0, holder: 1 }, { city: 14, legal: 0, holder: 1 }, { city: 10, legal: 1, holder: 0 }, { city: 15, legal: 0, holder: 0 }];
  const v = world();
  v.cities.push({ id: 14, name: 'City 14', owner: 1 } as never, { id: 15, name: 'City 15', owner: 0 } as never);
  const read = (take: number, cities: number[], concession?: Concession) => dealText(v, { from: 1, to: 0, proposer: 1, settlement: { cities, claims: claims.slice(0, take), concession } } as never);
  const me = { payer: 0, recipient: 1 }, them = { payer: 1, recipient: 0 }, niter = (amount: number) => ({ resource: { resource: 'Niter' as const, amount } });
  expect(read(1, [], { ...me, gold: 521, ...niter(20), at_once: true })).toBe('You pay 521 Gold and 20 Niter to get City 12 back.');
  expect(read(2, [], { ...me, gold_per_turn: 5, ...niter(4) })).toBe('You pay 5 Gold and 4 Niter a turn for 30 turns to get City 12 and City 14 back.');
  expect(read(1, [], { ...me, gold: 1200, ...niter(4) })).toBe('You pay 1,200 Gold at once and 4 Niter a turn for 30 turns to get City 12 back.');
  // One cost, one benefit and the payment, however much is in the offer: the rows say what happens to each city.
  expect(read(4, [14, 15], { ...them, gold: 90 })).toBe('You give up City 15 to get City 12 back and receive 90 Gold.');
  expect(read(1, [], { ...them, gold: 90, ...niter(4) })).toBe('You get City 12 back and receive 90 Gold at once and 4 Niter a turn for 30 turns.');
  expect(read(3, [], { ...them, gold: 90 })).toBe('You give back City 10 to get City 12 and City 14 back and receive 90 Gold.');
  expect(read(4, [15], { ...me, gold: 90 })).toBe('You pay 90 Gold and give up City 15 to get City 12 and City 14 back.');
  expect(read(3, [10])).toBe('You get City 12 and City 14 back.');
  expect(read(2, [14])).toBe('You get City 12 back, and they keep City 14.');
  expect(read(1, [12], { ...them, gold: 90 })).toBe('You get 90 Gold, and they keep City 12.');
  expect(read(0, [], { ...me, gold: 90 })).toBe('You pay 90 Gold.');
  expect(read(0, [])).toBe('');
});

it('counts the cities when there are many, and names whose they are on a team of two (#5029)', () => {
  const v = world();
  v.players.push({ id: 3, team: 0, faction: 'Sparta', name: 'Bo', alive: true } as never);
  v.cities.push({ id: 33, name: 'City 33', owner: 1 } as never);
  const claims = [20, 21, 22, 23].map((city) => ({ city, legal: 0, holder: 1 }));
  const read = (list: object[], concession?: Concession) => dealText(v, { from: 1, to: 0, proposer: 1, settlement: { cities: [], claims: list, concession } } as never);
  expect(read(claims)).toBe('You get 4 cities back.');
  expect(read([{ city: 33, legal: 3, holder: 1 }], { payer: 3, recipient: 1, gold: 40 })).toBe('Sparta pays the Celts 40 Gold to get City 33 back.');
  expect(read([{ city: 33, legal: 3, holder: 1 }], { payer: 0, recipient: 1, gold: 40 })).toBe('You pay 40 Gold, and City 33 returns to Sparta.');
  // A payment to the teammate, or to you for their city, is said too.
  expect(read([{ city: 12, legal: 0, holder: 1 }], { payer: 1, recipient: 3, gold: 40 })).toBe('You get City 12 back, and the Celts pay Sparta 40 Gold.');
  expect(read([{ city: 33, legal: 3, holder: 1 }], { payer: 1, recipient: 0, gold: 40 })).toBe('You get 40 Gold, and City 33 returns to Sparta.');
  expect(read([{ city: 33, legal: 3, holder: 1 }], { payer: 1, recipient: 3, gold: 40 })).toBe('City 33 returns to Sparta, and the Celts pay Sparta 40 Gold.');
  expect(read([{ city: 33, legal: 3, holder: 1 }, { city: 12, legal: 0, holder: 1 }])).toBe('City 33 and City 12 return to your team.');
});

it('warns only when an accepted melee move could cancel the Peace (#5446)', () => {
  const v = world();
  v.diplomacy.relations = [
    { a: 0, b: 1, state: 'War', effective_turn: 10, guarantee_until: 0 },
    { a: 0, b: 2, state: 'War', effective_turn: 10, guarantee_until: 0 },
  ] as never;
  v.cities = [
    { id: 10, name: 'Ariminum', owner: 1, pos: { q: 2, r: 0 } },
    { id: 11, name: 'Brundisium', owner: 1, pos: { q: 3, r: 0 }, original_capital: true },
    { id: 12, name: 'Ostia', owner: 1, occupied_from: 0, pos: { q: 4, r: 0 } },
    { id: 13, name: 'Memphis', owner: 1, occupied_from: 2, pos: { q: 5, r: 0 } },
    { id: 14, name: 'Capua', owner: 2, occupied_from: 1, pos: { q: 6, r: 0 } },
  ] as never;
  v.units = [
    { id: 1, owner: 0, kind: 'Spearman', military: true, pos: { q: 1, r: 0 } },
    { id: 2, owner: 0, kind: 'Knight', military: true, pos: { q: 2, r: 1 } },
    { id: 3, owner: 0, kind: 'Archer', military: true, pos: { q: 1, r: 1 } },
    { id: 4, owner: 0, kind: 'Settler', military: false, pos: { q: 1, r: 2 } },
  ] as never;

  const move = (unit: number, q: number) => ({ type: 'MoveUnit' as const, unit, to: { q, r: 0 } });
  const path = (unit: number, q: number) => ({ type: 'MoveUnitPath' as const, unit, to: { q, r: 0 }, path: [{ q, r: 0 }] });

  // Melee moves onto enemy cities warn conditionally (taking, not merely attacking, cancels Peace).
  expect(peaceCaptureWarning(v, 1, [move(1, 2)])).toBe('If you take Ariminum this turn, this Peace is cancelled.');
  expect(peaceCaptureWarning(v, 1, [path(1, 2)], [], { offer: true })).toBe('If you take Ariminum this turn, this Peace offer is cancelled.');
  expect(peaceCaptureWarning(v, 1, [move(1, 2), move(2, 2)])).toBe('If you take Ariminum this turn, this Peace is cancelled.');
  expect(peaceCaptureWarning(v, 1, [move(1, 2), move(2, 3)])).toBe('If you take Ariminum or Brundisium this turn, this Peace is cancelled.');
  // Retaking your own city from them cancels Peace too.
  expect(peaceCaptureWarning(v, 1, [move(1, 4)])).toBe('If you retake Ostia this turn, this Peace is cancelled.');
  // Taking their city from a third enemy adds an occupation between you and them, cancelling Peace.
  expect(peaceCaptureWarning(v, 1, [move(1, 6)])).toBe('If you take Capua this turn, this Peace is cancelled.');
  // Taking a third empire's city they only occupy does not change occupations between you and them.
  expect(peaceCaptureWarning(v, 1, [move(1, 5)])).toBeNull();
  // Ranged fire alone, ranged units, civilians, and refused moves never capture a city.
  expect(peaceCaptureWarning(v, 1, [{ type: 'RangedAttack', unit: 3, target: { q: 2, r: 0 } }])).toBeNull();
  expect(peaceCaptureWarning(v, 1, [move(3, 2)])).toBeNull();
  expect(peaceCaptureWarning(v, 1, [move(4, 2)])).toBeNull();
  expect(peaceCaptureWarning(v, 1, [move(1, 2)], [{ index: 0, message: 'Blocked' }])).toBeNull();

  // Celts burn free non-capital cities: safe unless demanded, last city, or funding a per-turn resource payment.
  const celts: PlayerView = { ...v, players: [{ ...v.players[0]!, faction: 'Celts' }, v.players[1]!, v.players[2]!] };
  expect(peaceCaptureWarning(celts, 1, [move(1, 2)])).toBeNull();
  expect(peaceCaptureWarning(celts, 1, [move(1, 2)], [], { cities: [10] })).toBe('If you sack Ariminum this turn, this Peace is cancelled.');
  expect(peaceCaptureWarning(celts, 1, [move(1, 3)])).toBe('If you take Brundisium this turn, this Peace is cancelled.');
  expect(peaceCaptureWarning(celts, 1, [move(1, 4)])).toBe('If you retake Ostia this turn, this Peace is cancelled.');
  const lastCity: PlayerView = { ...celts, cities: celts.cities.map((c) => (c.id === 10 ? { ...c, last_city: true } : c)) };
  expect(peaceCaptureWarning(lastCity, 1, [move(1, 2)])).toBe('If you sack Ariminum this turn, this Peace is cancelled.');
  const ironTiles = Array.from({ length: 100 }, (_, i) => ({ owner: i === 2 ? 1 : null, resource: i === 2 ? 'Iron' : null }));
  const celtsWithIron: PlayerView = { ...celts, width: 10, height: 10, tiles: ironTiles as never };
  expect(peaceCaptureWarning(celtsWithIron, 1, [move(1, 2)], [], { concession: { payer: 1, recipient: 0, gold: 0, resource: { resource: 'Iron', amount: 1 } } })).toBe('If you sack Ariminum this turn, this Peace is cancelled.');
  expect(peaceCaptureWarning(celtsWithIron, 1, [move(1, 2)], [], { concession: { payer: 1, recipient: 0, gold: 0, resource: { resource: 'Coal', amount: 1 } } })).toBeNull();
});
