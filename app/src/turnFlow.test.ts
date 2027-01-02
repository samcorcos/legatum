import { beforeEach, expect, it, vi } from 'vitest';
import { cancelWarPrompt, sleepSelected } from './commands';
import { fromOffset } from './hex';
import * as cityFire from './cityFire';
import * as rangedTargets from './rangedTargets';
import { pendingDecisions, nextDecision, nextStep } from './turnFlow';
import { FixtureClient } from './test/fixtureEngine';
import { turnFlowFixture } from './test/turnFlowFixture';
import { describeOrder, refusalLine, unitsNeedingOrders } from './orders';
import type { Event, Order, PlayerView } from './types';
import { useGame } from './store';
import { queueDiplomacy, teamName, unqueuedTeams, withoutOrdersTo } from './diplomacy';
import { replacesText } from './offerStatus';
import { releasedGarrison } from './releasedGarrison';
import { contextFromViews, releasedGarrisonLines } from './format';

let client: FixtureClient;
let view: PlayerView;
beforeEach(() => {
  client = new FixtureClient(); client.load(JSON.stringify(turnFlowFixture())); view = client.view(0);
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, humans: [0], views: [view], screen: 'game', seat: 0, orders: [[]], errors: [[]], ready: [false] });
});

it('starts a new game with capital production as the first decision', async () => {
  const fresh = new FixtureClient();
  await fresh.newGame(await fresh.standardSetup('4545', 'Rome', 'India', 'Ada', 'Bo'));
  const opening = fresh.view(0);
  const decisions = pendingDecisions(opening, []);
  expect(decisions[0].kind).toBe('city');
  expect(decisions[0]).toMatchObject({ id: opening.cities.find((c) => c.owner === opening.me)!.id });
  expect(nextDecision(decisions, decisions[0])?.kind).toBe('unit');
  expect(opening.units.filter((u) => u.owner === opening.me && u.kind === 'Settler')).toHaveLength(0);
});

it('a boxed unit waits without holding up End turn when a friend moves', () => {
  const [rear, front] = unitsNeedingOrders(view, []);
  rear.exit_path = [];
  const move: Order = { type: 'MoveUnit', unit: front.id, to: fromOffset(5, 4) };
  const asks = (orders: Order[]) => pendingDecisions(view, orders).find((d) => d.kind === 'unit' && d.id === rear.id);
  expect(asks([])).toBeUndefined();
  expect(asks([move])).toBeUndefined();
  rear.exit_path = [front.pos];
  expect(asks([])?.label).toContain('must leave closed land');
});

it('offers to fix a refused replacement until the saved exit resumes', () => {
  const [unit] = unitsNeedingOrders(view, []);
  const exit = fromOffset(5, 4);
  Object.assign(unit, { goto: exit, exit_path: [exit], needs_orders: false });
  const move: Order = { type: 'MoveUnit', unit: unit.id, to: unit.pos };
  const error = { index: 0, message: 'Move closer to an exit from closed land.' };
  const list = pendingDecisions(view, [move], [error]);
  expect(nextStep(list, null, view).next).toMatchObject({ kind: 'unit', id: unit.id, leaving: true, issue: error.message });
  expect(pendingDecisions(view, []).some((d) => d.kind === 'unit' && d.id === unit.id)).toBe(false);
});

it('cycles every pending unit, then idle cities, then research, and wraps without readying', () => {
  const list = pendingDecisions(view, []);
  expect(list.map((d) => d.kind)).toEqual(['unit', 'unit', 'city', 'research']);
  let current = nextDecision(list, null);
  expect(current).toBe(list[0]);
  for (const decision of [...list.slice(1), list[0]]) {
    current = nextDecision(list, current); expect(current).toBe(decision);
  }
  const s = useGame.getState();
  for (const decision of list) {
    s.nextDecision();
    const after = useGame.getState();
    if (decision.kind === 'research') expect(after.techOpen).toBe(true);
    else if (!('id' in decision)) throw new Error('fixture has no treasury decision');
    else {
      expect(after.selection).toEqual({ kind: decision.kind, id: decision.id });
      const item = decision.kind === 'unit' ? view.units.find((u) => u.id === decision.id) : view.cities.find((c) => c.id === decision.id);
      expect(after.focus?.hex).toEqual(item!.pos);
    }
    expect(after.ready).toEqual([false]); expect(after.views![0].turn).toBe(view.turn);
  }
});

it('names a unit whose Heal just finished in the queue, from the last resolution\'s notice', () => {
  const unit = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  unit.hp = 100; unit.needs_orders = true;
  const unitLabel = (local?: Parameters<typeof pendingDecisions>[3]) => pendingDecisions(view, [], [], local).find((d) => d.kind === 'unit' && d.id === unit.id)!.label;
  expect(unitLabel()).toMatch(/: needs orders$/);
  const healed: Event = { type: 'UnitHealed', unit: unit.id, owner: view.me, unit_kind: 'Spearman', at: unit.pos };
  const local = { humans: [0], orders: [[]], errors: [[]], seat: 0, report: { events: [[healed]] } };
  expect(unitLabel(local)).toMatch(/: healed to full, needs orders$/);
  // Another unit's notice, another seat's notice and a missing report never rename it.
  expect(unitLabel({ ...local, report: { events: [[{ ...healed, unit: unit.id + 99 }]] } })).toMatch(/: needs orders$/);
  expect(unitLabel({ ...local, humans: [0, 1], seat: 1, report: { events: [[healed], []] } })).toMatch(/: needs orders$/);
  expect(unitLabel({ ...local, report: null })).toMatch(/: needs orders$/);
  // Return (the next decision) lands on it, and the store passes its own report through.
  useGame.setState({ report: { turn: view.turn, lines: [[]], events: [[healed]], hash: '' } });
  useGame.getState().nextDecision(true);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: expect.any(Number) });
  const decisions = pendingDecisions(view, [], [], useGame.getState());
  expect(decisions.filter((d) => d.label.includes('healed to full')).map((d) => 'id' in d && d.id)).toEqual([unit.id]);
});

it('returns a garrison the occupation lock held to the queue once, when its city is secure', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const held = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  const other = view.units.find((u) => u.owner === view.me && u.id !== held.id)!;
  // Before: held in the city under the lock (the core fortified it). After: the lock lifted, still fortified.
  const before = structuredClone(view); const after = structuredClone(view);
  for (const v of [before, after]) {
    const u = v.units.find((x) => x.id === held.id)!;
    u.pos = city.pos; u.standing_order = 'Sleep'; u.needs_orders = false; u.occupation_lock = v === before ? 1 : null;
  }
  expect(unitsNeedingOrders(after, []).some((u) => u.id === held.id)).toBe(false);
  expect(releasedGarrison(before, after)).toEqual([{ unit: held.id, city: city.name }]);
  const released = releasedGarrison(before, after);
  const local = { humans: [0], orders: [[]], errors: [[]], seat: 0, report: { events: [[]], released: [released] } };
  const queued = (l: Parameters<typeof pendingDecisions>[3], orders: Order[] = []) => pendingDecisions(after, orders, [], l).filter((d) => d.kind === 'unit' && d.id === held.id);
  expect(queued(local)).toEqual([expect.objectContaining({ released: city.name, label: `Spearman: ${city.name} is secure, needs orders` })]);
  // Any order answers it: Fortify, Skip this turn or a move.
  for (const answer of [{ type: 'SleepUnit', unit: held.id }, { type: 'SkipUnit', unit: held.id }] as Order[]) expect(queued(local, [answer])).toEqual([]);
  // Only this seat's own released units, and only the turn the lock lifted.
  expect(queued({ ...local, humans: [0, 1], seat: 1, report: { events: [[], []], released: [released, []] } })).toEqual([]);
  expect(queued({ ...local, report: null })).toEqual([]);
  expect(queued({ ...local, report: { events: [[]], released: [[{ unit: other.id, city: city.name }]] } })).toEqual([]);
  // A unit still under the lock, one fortified by choice, and a teammate's unit are never released.
  expect(releasedGarrison(before, before)).toEqual([]);
  expect(releasedGarrison(after, after)).toEqual([]);
  const theirs = structuredClone(after); theirs.units.find((u) => u.id === held.id)!.owner = view.me + 1;
  expect(releasedGarrison(before, theirs)).toEqual([]);
  expect(releasedGarrison(null, after)).toEqual([]);
  // The report line names the city and says it needs orders, in the healed line's tone.
  const lines = releasedGarrisonLines(before, after, contextFromViews(before, after));
  expect(lines).toHaveLength(1);
  expect(lines[0]).toMatchObject({ text: expect.stringMatching(new RegExp(`: ${city.name} is secure\\. Needs orders\\.$`)), tone: 'good', category: 'orders' });
});

it('keeps an auto-firing garrison out of the Return queue', () => {
  const unit = view.units.find((u) => u.owner === view.me)!;
  unit.standing_order = 'AutoFire';
  unit.needs_orders = true;
  expect(unitsNeedingOrders(view, []).some((u) => u.id === unit.id)).toBe(false);
});

it('decision navigation alone does nothing with no remaining decisions and never readies', () => {
  const orders: Order[] = [
    ...view.units.filter((u) => u.owner === 0).map((u): Order => ({ type: 'SkipUnit', unit: u.id })),
    { type: 'SetProduction', city: view.cities[0].id, item: { kind: 'Unit', unit: 'Spearman' } },
    { type: 'SetResearchQueue', techs: ['BronzeWorking'] },
  ];
  useGame.setState({ orders: [orders] });
  expect(pendingDecisions(view, orders)).toEqual([]);
  for (let i = 0; i < 20; i++) useGame.getState().nextDecision();
  expect(useGame.getState()).toMatchObject({ ready: [false], busy: null, selection: null, techOpen: false });
});

it('a broken order is the next decision, ahead of other units, cities and research, from anywhere in the cycle', () => {
  const units = unitsNeedingOrders(view, []);
  const last = units[units.length - 1];
  const orders: Order[] = [{ type: 'RangedAttack', unit: last.id, target: last.pos }];
  const errors = [{ index: 0, message: 'no enemy unit or city to attack there' }];
  const list = pendingDecisions(view, orders, errors);
  const broken = list.find((d) => d.kind === 'unit' && d.id === last.id)!;
  expect(broken.issue).toBeDefined();
  expect(list[0]).not.toBe(broken);
  for (const current of [null, { kind: 'unit' as const, id: units[0].id }, { kind: 'city' as const, id: view.cities[0].id }, { kind: 'research' as const }])
    expect(nextDecision(list, current)).toBe(broken);
});

it.each([
  { goto: { q: 4, r: 3 } },
  { standing_order: 'Sleep' },
  { standing_order: 'Heal' },
  { standing_order: 'AutoFire' },
  { automation: 'Explore' },
] as const)('offers to fix a rejected move over %o only while it is pending', (standing) => {
  const unit = unitsNeedingOrders(view, [])[0];
  Object.assign(unit, standing, { needs_orders: false });
  const move: Order = { type: 'MoveUnit', unit: unit.id, to: unit.pos };
  const error = { index: 0, message: 'Destination is impassable.' };
  const list = pendingDecisions(view, [move], [error]);
  const forUnit = (d: (typeof list)[number]) => d.kind === 'unit' && d.id === unit.id;
  expect(list.filter(forUnit)).toEqual([expect.objectContaining({ issue: error.message })]);
  expect(list.find(forUnit)?.fix).not.toContain('#');
  expect(list.find(forUnit)?.label).not.toContain('#');
  expect(nextStep(list, null, view).next).toBe(list.find(forUnit));
  const hold: Order = { type: 'SkipUnit', unit: unit.id };
  expect(pendingDecisions(view, []).some(forUnit)).toBe(false);
  expect(pendingDecisions(view, [hold]).some(forUnit)).toBe(false);
  expect(pendingDecisions(view, [move, hold], [error]).some(forUnit)).toBe(false);
});

it('lists a released garrison once and shows the failed action rather than a free promotion', () => {
  const unit = unitsNeedingOrders(view, [])[0];
  unit.needs_orders = false;
  unit.standing_order = 'Sleep';
  unit.promotion_choices = ['Shock', 'Bulwark'];
  const orders: Order[] = [{ type: 'PromoteUnit', unit: unit.id, perk: 'Shock' }];
  const errors = [{ index: 0, message: 'Unavailable promotion' }];
  const decisions = pendingDecisions(view, orders, errors);
  expect(decisions).toContainEqual(expect.objectContaining({ kind: 'promotion', id: unit.id }));
  expect(decisions.some((d) => d.issue)).toBe(false);
  orders.push({ type: 'MoveUnit', unit: unit.id, to: unit.pos });
  errors.push({ index: 1, message: 'Impassable' });
  const report = { events: [[]], released: [[{ unit: unit.id, city: 'Rome' }]] };
  const list = pendingDecisions(view, orders, errors, { humans: [0], orders: [orders], errors: [errors], report });
  expect(list.filter((d) => d.kind === 'unit' && d.id === unit.id)).toEqual([expect.objectContaining({ issue: 'Impassable' })]);
});

it('does not ask a doomed unit to fix a route unless it still has a shot', () => {
  const unit = unitsNeedingOrders(view, [])[0];
  unit.needs_orders = false;
  unit.goto = { q: 4, r: 3 };
  const move: Order = { type: 'MoveUnit', unit: unit.id, to: unit.pos };
  const fire = vi.spyOn(cityFire, 'cityFireIsLethal').mockImplementation((_, u) => u.id === unit.id);
  const shot = vi.spyOn(rangedTargets, 'hasRangedShot').mockReturnValue(false);
  try {
    const fix = () => pendingDecisions(view, [move], [{ index: 0, message: 'Blocked' }]).find((d) => d.issue);
    expect(fix()).toBeUndefined();
    shot.mockReturnValue(true);
    expect(fix()).toMatchObject({ kind: 'unit', id: unit.id, issue: 'Blocked' });
  } finally { fire.mockRestore(); shot.mockRestore(); }
});

it('keeps an invalid ranged order on its fix path with the validation reason', () => {
  const unit = view.units.find((u) => u.owner === view.me)!;
  const orders: Order[] = [{ type: 'RangedAttack', unit: unit.id, target: unit.pos }];
  const errors = [{ index: 0, message: 'no enemy unit or city to attack there' }];
  useGame.setState({ orders: [orders], errors: [errors], selection: { kind: 'unit', id: unit.id } });
  const decision = nextDecision(pendingDecisions(view, orders, errors), { kind: 'unit', id: unit.id });
  expect(decision?.label).toContain('Change or remove its order');
  expect(decision).toMatchObject({ kind: 'unit', id: unit.id });
  useGame.getState().nextDecision();
  expect(useGame.getState()).toMatchObject({ selection: { kind: 'unit', id: unit.id }, mode: 'ranged', error: decision?.label });
});

it('an invalid attack on a team at Peace is fixed by the Declare War prompt; cancelling drops the attack', () => {
  const unit = view.units.find((u) => u.owner === view.me)!;
  const rival = view.players.find((p) => p.team !== view.team)!;
  // A rival city in sight (the fixture's view has none): a copy of ours, theirs, next to the unit.
  const city = { ...view.cities[0], id: 99, owner: rival.id, name: 'Epoch', detail: null, pos: { q: unit.pos.q + 1, r: unit.pos.r } };
  view.cities.push(city);
  expect(view.diplomacy.relations.find((r) => r.a === view.team || r.b === view.team)?.state).toBe('Peace');
  const orders: Order[] = [{ type: 'RangedAttack', unit: unit.id, target: city.pos }];
  const errors = [{ index: 0, message: 'you are not at War with its owner; declare War first to attack there' }];
  useGame.setState({ orders: [orders], errors: [errors], selection: { kind: 'unit', id: unit.id } });
  const label = pendingDecisions(view, orders, errors).find((d) => d.kind === 'unit' && d.id === unit.id)?.label;
  expect(label).toMatch(/declare War first to attack there\. Change or remove its order\.$/);
  useGame.getState().nextDecision();
  const team = view.players.find((p) => p.id === city.owner)!.team;
  expect(useGame.getState()).toMatchObject({ mode: 'normal', warPrompt: { unit: unit.id, target: city.pos, team, ranged: true } });
  cancelWarPrompt();
  expect(useGame.getState()).toMatchObject({ warPrompt: null, orders: [[]] });
});

it('incoming offers lead the decision cycle; only a valid team response clears them', () => {
  const offer = { id: 30, from: 1, to: view.team, proposer: 1, kind: 'Alliance' as const, created_turn: view.turn,
    respond_by: view.turn + 2, relation_version: 0 };
  view.diplomacy.proposals = [offer, { ...offer, id: 31, from: view.team, to: 1, proposer: view.me }];
  const pending = () => pendingDecisions(view, []);
  expect(pending().filter((d) => d.kind === 'diplomacy')).toEqual([
    { kind: 'diplomacy', id: 30, team: 1, label: `Alliance offer from ${teamName(view, 1)} · answer by turn ${view.turn + 2}` },
  ]);
  expect(nextDecision(pending(), { kind: 'unit', id: 0 })?.kind).toBe('diplomacy');
  useGame.getState().nextDecision();
  expect(useGame.getState()).toMatchObject({ diplomacyTakeover: { mode: 'offer', id: 30 }, ready: [false] });
  const response: Order = { type: 'RespondToProposal', proposal: 30, accept: true };
  // Named by the empire that sent it, never by the internal offer id.
  expect(describeOrder(response, view)).toMatch(/^Accept Alliance offer from [A-Z][^#]+ · takes effect turn \d+$/);
  expect(describeOrder({ type: 'WithdrawProposal', proposal: 31 }, view)).toMatch(/^Withdraw Alliance offer to [A-Z][^#]+ · takes effect turn \d+$/);
  expect(pendingDecisions(view, [response])[0].kind).toBe('unit');
  expect(pendingDecisions(view, [response], [{ index: 0, message: 'Invalid' }])[0].kind).toBe('diplomacy');
  view.players.push({ ...view.players[0], id: 9 });
  const local = { humans: [view.me, 9], orders: [[], [response]], errors: [[], []] };
  expect(pendingDecisions(view, [], [], local)[0].kind).toBe('unit');
  expect(pendingDecisions(view, [], [], { ...local, errors: [[], [{ index: 0, message: 'Invalid' }]] })[0].kind).toBe('diplomacy');
});

it('labels an incoming offer by its kind and Gold: Open Borders is never a Peace (advisor review of PR 184)', () => {
  const offer = { id: 40, from: 1, to: view.team, proposer: 1, kind: 'OpenBorders' as const, created_turn: view.turn,
    respond_by: view.turn + 2, relation_version: 0 };
  view.diplomacy.proposals = [offer];
  const [d] = pendingDecisions(view, []).filter((x) => x.kind === 'diplomacy');
  expect(d.label).toMatch(new RegExp(`^Open Borders with [A-Z][^:]+: your units may enter each other’s land · answer by turn ${view.turn + 2}$`));
  expect(d.label).not.toContain('Peace');
  view.diplomacy.proposals = [{ ...offer, gold: -40 }];
  expect(pendingDecisions(view, []).find((x) => x.kind === 'diplomacy')!.label).toContain('land · asks 40 Gold · answer by turn');
  view.diplomacy.proposals = [{ ...offer, kind: 'Peace', gold: 25 }];
  const peace = pendingDecisions(view, []).find((x) => x.kind === 'diplomacy')!.label;
  expect(peace).toMatch(/^Peace with .* · pays 25 Gold · answer by turn \d+$/);
  view.diplomacy.proposals = [{ ...offer, kind: 'Peace', gold: -30 }];
  expect(pendingDecisions(view, []).find((x) => x.kind === 'diplomacy')!.label).toContain(' · asks 30 Gold · answer by turn');
});

function warCall(id: number, ally: number, target: number) {
  return { id, team: view.team, ally, target, created_turn: view.turn, respond_by: view.turn + 1, alliance_version: 1, war_version: 1 };
}

it.each([[5, 6], [6, 5]])('answers calls from one ally in order %i then %i and changes only one reply', (first, second) => {
  view.diplomacy.calls = [warCall(5, 1, 2), warCall(6, 1, 3)];
  const pending = (orders: Order[]) => pendingDecisions(view, orders).filter((d) => d.kind === 'diplomacy').map((d) => d.id);
  const join: Order = { type: 'RespondToProposal', proposal: first, accept: true };
  const decline: Order = { type: 'RespondToProposal', proposal: second, accept: false };
  const war: Order = { type: 'DeclareWar', against: 2, breach: false };
  const trade: Order = { type: 'ProposeTreaty', to: 1, kind: 'Trade' };
  const one = queueDiplomacy([], join, view);
  expect(pending(one)).toEqual([second]);
  expect(replacesText(view, one, trade)).toBeNull();
  one.unshift(war);
  expect(unqueuedTeams(view, one, [1, 2])).toEqual([1]);
  const both = queueDiplomacy(queueDiplomacy(one, trade, view), decline, view);
  expect(both).toEqual([war, join, trade, decline]);
  expect(withoutOrdersTo(view, both, 1)).toEqual([war, join, decline]);
  expect(pending(both)).toEqual([]);
  const change = { ...join, accept: false };
  expect(replacesText(view, both, change)).toBe('Replaces your reply to the call to arms');
  const changed = queueDiplomacy(both, change, view);
  expect(changed).toEqual([war, trade, decline, change]);
  expect(pending(changed)).toEqual([]);
});

it('can decline two allies calling against the same target', () => {
  view.diplomacy.calls = [warCall(5, 1, 2), warCall(6, 3, 2)];
  const replies: Order[] = view.diplomacy.calls.map((c) => ({ type: 'RespondToProposal', proposal: c.id, accept: false }));
  const orders = queueDiplomacy([replies[0]], replies[1], view);
  expect(orders).toEqual(replies);
  expect(pendingDecisions(view, orders).filter((d) => d.kind === 'diplomacy')).toEqual([]);
});

// Playtest 8.9.2 T20: Switzerland offered an Alliance, he declined, then declared War on it to
// attack. The war replaced the decline (one diplomatic order per empire), so the offer came back as
// "Answer offer"; answering it replaced the war, and his attacks failed. A war or an Alliance left
// toward the sender ends the offer at resolution, so it is no longer a decision.
it('a queued war or exit toward the sender settles its offer, and declining keeps the war', () => {
  const offer = { id: 30, from: 1, to: view.team, proposer: 1, kind: 'Alliance' as const, created_turn: view.turn,
    respond_by: view.turn + 2, relation_version: 0 };
  view.diplomacy.proposals = [offer];
  const offers = (orders: Order[]) => pendingDecisions(view, orders).filter((d) => d.kind === 'diplomacy');
  const decline: Order = { type: 'RespondToProposal', proposal: 30, accept: false };
  const war: Order = { type: 'DeclareWar', against: 1, breach: false };
  const attack: Order = { type: 'MoveUnit', unit: 7, to: { q: 3, r: 3 } };
  expect(offers([])).toHaveLength(1);
  expect(offers([decline])).toEqual([]);
  // Decline, then declare War: the war replaces the reply and still settles the offer.
  const declared = queueDiplomacy([decline], war, view);
  expect(declared).toEqual([war]);
  expect(offers([...declared, attack])).toEqual([]);
  // Answering the offer again (inbox, A/D keys) must never discard the war or the attacks.
  expect(queueDiplomacy([war, attack], decline, view)).toEqual([war, attack]);
  for (const o of [{ type: 'BreakTreaty', with: 1, agreement: 'Security' }] as Order[]) expect(offers([o])).toEqual([]);
  // A war on someone else, or an invalid war, leaves the offer open.
  expect(offers([{ type: 'DeclareWar', against: 2, breach: false }])).toHaveLength(1);
  expect(pendingDecisions(view, [war], [{ index: 0, message: 'Invalid' }]).filter((d) => d.kind === 'diplomacy')).toHaveLength(1);
  // Accepting is still an explicit choice that replaces the war.
  const accept: Order = { type: 'RespondToProposal', proposal: 30, accept: true };
  expect(queueDiplomacy([war, attack], accept, view)).toEqual([attack, accept]);
});

it('treats a blocked-only queue as a pending city decision until a valid build is chosen', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  city.population = 1;
  city.detail!.producing = null;
  city.detail!.production_queue = [{ kind: 'Unit', unit: 'Settler' }];
  // Say what the queue waits for; it isn't empty, and "choose a build" would be wrong.
  const decision = { kind: 'city', id: city.id, label: `${city.name} can't start its Settler: it needs population 2` };
  expect(pendingDecisions(view, [])).toContainEqual(decision);
  const orders: Order[] = [{ type: 'SetProductionQueue', city: city.id, queue: [{ kind: 'Unit', unit: 'Spearman' }, ...city.detail!.production_queue] }];
  expect(pendingDecisions(view, orders)).not.toContainEqual(decision);
  expect(pendingDecisions(view, orders, [{ index: 0, message: 'Invalid' }])).toContainEqual(decision);
  expect(pendingDecisions(view, [])).toContainEqual(decision);
  city.population = 2;
  city.detail!.production_queue = [{ kind: 'Unit', unit: 'Spearman' }];
  const spearman = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  spearman.no_room = true;
  expect(pendingDecisions(view, [])).toContainEqual({ ...decision, label: `${city.name} can't start its Spearman: no room for it` });
  spearman.no_room = undefined;
  spearman.resource_blocker = 'Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.';
  expect(pendingDecisions(view, [])).toContainEqual({ ...decision, label: `${city.name} can't start its Spearman: needs 10 Iron` });
  // A queued item the city can no longer build is dropped at the end of the turn: the city needs a new choice.
  city.detail!.production_queue = [{ kind: 'Building', building: 'StockExchange' }];
  expect(city.detail!.options.some((o) => o.item.kind === 'Building' && o.item.building === 'StockExchange')).toBe(false);
  expect(pendingDecisions(view, [])).toContainEqual({ ...decision, label: `${city.name} can't start its Stock Exchange: choose another build` });
  city.detail!.production_queue = [];
  expect(pendingDecisions(view, [])).toContainEqual({ ...decision, label: `Choose what ${city.name} builds` });
});

it('leaves out a city whose queue starts by itself when the turn ends (#2045)', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const granary = city.detail!.options.find((o) => o.item.kind === 'Building' && !o.resource_blocker)!;
  city.detail!.producing = null;
  city.detail!.production_queue = [granary.item];
  const mine = () => pendingDecisions(view, []).filter((d) => d.kind === 'city' && d.id === city.id);
  // Nothing blocks the queued building: it is not a decision, and nothing says it can't start.
  expect(mine()).toEqual([]);
});

it('names why a picked build was refused, so the Choose production prompt does not ignore the pick', () => {
  const city = view.cities.find((c) => c.owner === view.me && c.detail && !c.detail.producing)!;
  // Orders are checked in list order: another city's Musketman took the last 10 Niter.
  const orders: Order[] = [{ type: 'SetProductionQueue', city: city.id, queue: [{ kind: 'Unit', unit: 'Musketman' }] }];
  const message = `${city.name} cannot start Musketman: Needs 10 Niter: you have 4. +2 a turn, ready in 3 turns.`;
  expect(pendingDecisions(view, orders, [{ index: 0, message }])).toContainEqual(
    { kind: 'city', id: city.id, label: `${city.name}: Musketman can't start: Needs 10 Niter`, refused: "Musketman can't start: Needs 10 Niter" });
  expect(pendingDecisions(view, orders).some((d) => d.kind === 'city' && d.id === city.id)).toBe(false);
  // The panel line drops the queue prefix and always ends its sentence before "Choose another build."
  expect(refusalLine('Queue item 1: Thun cannot produce Musketman: Requires Gunpowder')).toBe('Thun cannot produce Musketman: Requires Gunpowder.');
  expect(refusalLine(message)).toBe(message);
});

it('invalid production, research and unit orders cannot hide decisions; a cleared queue needs attention', () => {
  const orders: Order[] = [
    { type: 'SleepUnit', unit: 0 },
    { type: 'SetProduction', city: view.cities[0].id, item: { kind: 'Unit', unit: 'Pikeman' } },
    { type: 'SetResearchQueue', techs: ['Feudalism'] },
  ];
  expect(pendingDecisions(view, orders, orders.map((_, index) => ({ index, message: 'Invalid' })))).toHaveLength(4);
  view.research.current = 'BronzeWorking'; view.research.queue = ['BronzeWorking'];
  expect(pendingDecisions(view, []).some((d) => d.kind === 'research')).toBe(false);
  expect(pendingDecisions(view, [{ type: 'SetResearchQueue', techs: [] }]).at(-1)?.kind).toBe('research');
});

it('skipped and unordered units return next turn, Sleep persists until another order, and needs_orders overrides automation', () => {
  const orders: Order[] = [{ type: 'SkipUnit', unit: 0 }, { type: 'SleepUnit', unit: 4 }];
  expect(unitsNeedingOrders(view, orders)).toHaveLength(0);
  client.endTurn({ 0: orders });
  view = client.view(0);
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).toEqual([0]);
  expect(view.units.find((u) => u.id === 0)!.fortify).toBeGreaterThan(0);
  client.endTurn({});
  view = client.view(0);
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).toEqual([0]);
  client.endTurn({ 0: [{ type: 'SkipUnit', unit: 4 }] });
  view = client.view(0);
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).toEqual([0, 4]);
  const scout = view.units.find((u) => u.id === 4)!;
  scout.automation = 'Explore'; scout.needs_orders = true;
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).toEqual([0, 4]);
});

it('a quick Return after an order is not undone by the delayed auto-advance', () => {
  vi.useFakeTimers();
  try {
    // The queue sweeps the map (sweep.ts), so answer the first unit and let the move-on reach the other one, the last
    // needing orders, whatever their ids.
    useGame.getState().nextDecision();
    const first = useGame.getState().selection;
    sleepSelected();
    vi.advanceTimersByTime(200);
    const last = useGame.getState().selection;
    expect(last?.kind).toBe('unit');
    expect(last).not.toEqual(first);
    sleepSelected();
    useGame.getState().nextDecision(); // Return within 120 ms: the idle city
    const city = useGame.getState().selection;
    expect(city?.kind).toBe('city');
    vi.advanceTimersByTime(200);
    expect(useGame.getState().selection).toBe(city);
  } finally { vi.useRealTimers(); }
});


it('a forecast disband is a pending decision until production or upkeep changes', () => {
  const city = view.cities.find((c) => c.owner === view.me && c.detail)!;
  const v = structuredClone(view);
  const c = v.cities.find((x) => x.id === city.id)!;
  c.detail!.producing = { kind: 'Unit', unit: 'Spearman' }; c.detail!.production_queue = [];
  v.economy.bankruptcy = { gold: { total: -12, parts: [['Unit upkeep', -12]] }, disband: { unit: null, kind: 'Spearman', pos: c.pos, city: c.id } };
  const treasury = pendingDecisions(v, []).find((d) => d.kind === 'treasury');
  expect(treasury).toMatchObject({ target: { kind: 'city', id: c.id } });
  expect(treasury!.label).toBe(`Treasury -12 next turn: Spearman (completing in ${c.name}) will be disbanded; change production or upkeep`);
  // It comes first after diplomacy, and Return opens the city whose build causes it.
  expect(pendingDecisions(v, [])[0].kind).toBe('treasury');
  useGame.setState({ views: [v] });
  useGame.getState().nextDecision();
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: c.id });
  // Changing that city's build, or disbanding a unit, deals with it.
  expect(pendingDecisions(v, [{ type: 'SetProduction', city: c.id, item: { kind: 'Building', building: 'Granary' } }]).some((d) => d.kind === 'treasury')).toBe(false);
  const unit = v.units.find((u) => u.owner === v.me)!;
  expect(pendingDecisions(v, [{ type: 'DisbandUnit', unit: unit.id }]).some((d) => d.kind === 'treasury')).toBe(false);
  v.aircraft = [{ id: 900, owner: v.me, kind: 'Bomber', city: c.id, hp: 100 }];
  expect(pendingDecisions(v, [{ type: 'DisbandUnit', unit: 900 }]).some((d) => d.kind === 'treasury')).toBe(true);
  // An existing unit at risk targets that unit.
  v.economy.bankruptcy.disband = { unit: unit.id, kind: unit.kind, pos: unit.pos, city: null };
  expect(pendingDecisions(v, []).find((d) => d.kind === 'treasury')).toMatchObject({ target: { kind: 'unit', id: unit.id } });
});

it('omits internal unit IDs from unit decision labels and keeps two units of one type separate', () => {
  const city = view.cities.find((c) => c.owner === view.me)!;
  const base = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  const second = { ...structuredClone(base), id: 901, pos: fromOffset(5, 4), needs_orders: true };
  const leaving = { ...structuredClone(base), id: 902, pos: fromOffset(5, 5), exit_path: [fromOffset(5, 4)], needs_orders: true };
  const healed = { ...structuredClone(base), id: 903, pos: fromOffset(5, 6), hp: 100, needs_orders: true };
  const released = { ...structuredClone(base), id: 904, pos: city.pos, standing_order: 'Sleep' as const, needs_orders: false, occupation_lock: null };
  const v = structuredClone(view);
  v.units = [base, second, leaving, healed, released];
  const healEvent: Event = { type: 'UnitHealed', unit: healed.id, owner: v.me, unit_kind: 'Spearman', at: healed.pos };
  const local = { humans: [0], orders: [[]], errors: [[]], seat: 0, report: { events: [[healEvent]], released: [[{ unit: released.id, city: city.name }]] } };
  const unitDecisions = pendingDecisions(v, [], [], local).flatMap((d) => (d.kind === 'unit' ? [d] : []));
  expect(unitDecisions.map((d) => [d.id, d.label])).toEqual([
    [base.id, 'Spearman: needs orders'],
    [second.id, 'Spearman: needs orders'],
    [leaving.id, 'Spearman: must leave closed land'],
    [healed.id, 'Spearman: healed to full, needs orders'],
    [released.id, `Spearman: ${city.name} is secure, needs orders`],
  ]);
  for (const d of unitDecisions) expect(d.label).not.toMatch(/#\d+/);
});
