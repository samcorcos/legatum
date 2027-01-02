import { DISCOVERY_IDS } from './advisorDiscovery';
import { withThe } from '../resources';
import { possessiveName } from '../plural';
import { describe, expect, it, vi } from 'vitest';
import { EMPIRE_INTRO } from './advisorTips';
import * as cityFire from '../cityFire';
import { beginWonder, FixtureClient, viewFromFixture } from '../test/fixtureEngine';
import { nextStep, pendingDecisions } from '../turnFlow';
import { siegeFixture } from '../test/siegeFixture';
import { researchFixture } from '../test/researchFixture';
import { improvementCity } from '../test/improvementsFixture';
import { advisor_orders } from '../wasm-pkg/legatum.js';
import { hexEq, neighbors, tileIndex } from '../hex';
import type { BuildingKind, Order, PlayerView, ProductionOption, TechId, Yields } from '../types';
import { TECH_NAME } from '../data';
import { itemKey, itemName } from '../data';
import { queueAfterBuild } from '../orders';
import { ownerName } from '../barbarians';
import { warForecast } from '../map/warForecast';
import { placeOverlayFor, placeSitesFor } from '../map/tilePickers';
import type { DiplomaticAction } from '../types';
import { ADVISOR_KEY, addTurnItems, advisorSuggestion, advisorWhy, EMPTY_TURN_SCOPE, eraEntryFromReport, itemsForTurn, practiceKind, PRACTICE_TURNS, readAdvisorPreferences, useAdvisor, type AdvisorContext } from './advisorModel';
import type { TurnReport } from '../store';

async function opening(faction: 'Athens' | 'Egypt' = 'Athens') {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', faction, 'India', 'Ada', 'Bo'));
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me)!;
  const build = city.detail!.options[0].item;
  const tech = view.research.available[0].tech;
  const plan: Order[] = [
    { type: 'SetProduction', city: city.id, item: build },
    { type: 'MoveUnit', unit: unit.id, to: neighbors(unit.pos)[0] },
    { type: 'SetResearch', tech },
  ];
  const ctx = (orders: Order[] = [], selection: AdvisorContext['selection'] = null, chosen: Order[] | null = plan): AdvisorContext =>
    ({ view, orders, selection, plan: chosen, humans: 1, touch: false });
  return { view, city, unit, build, tech, plan, ctx };
}

describe('Celtic soldiers for hire (#5295)', () => {
  it('leads to the camp, then to the soldier, until the camp has its order', async () => {
    const { view, ctx } = await opening();
    const at = neighbors(view.cities.find((c) => c.owner === view.me)!.pos)[0], hire: Order = { type: 'HireUnit', camp: at, kind: 'Spearman' };
    view.hire = { sites: [{ at, soldier_at: neighbors(at)[0] }], soldiers: [{ unit: 'Spearman', gold: 0 }] };
    view.units = []; view.cities = [];
    const ask = (orders: Order[], selection: AdvisorContext['selection'] = null) => advisorSuggestion(ctx([{ type: 'SetResearch', tech: view.research.available[0].tech }, ...orders], selection, [hire]),
      ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS], []);
    expect(ask([])).toMatchObject({ id: `hire:${tileIndex(at, view.width, view.height)}`, title: 'Hire a Spearman', current: 0 });
    expect(ask([], { kind: 'camp', id: tileIndex(at, view.width, view.height) })).toMatchObject({ current: 1 });
    expect(ask([hire])?.id ?? '').not.toMatch(/^hire:/);
  });
});

describe("India's Revenue Office", () => {
  it('says what a building really gives a city that loses yields to corruption (#4755)', async () => {
    const { view, city } = await opening();
    view.players.find((p) => p.id === view.me)!.faction = 'India';
    const why = (building: BuildingKind, total: Partial<Yields>, back: Partial<Yields> = {}, shares_food = false) => {
      const order: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Building', building } };
      const none = { food: 0, production: 0, gold: 0, science: 0 };
      const gain = { total: { ...none, ...total }, won_back: { ...none, ...back }, after: city.detail!.yields, shares_food };
      const corruption = { distance: 12, lost: none, at_minimum: false, at_limit: false, shares_food };
      return advisorWhy(order, view, { ...city, detail: { ...city.detail!, corruption, options: [{ item: order.item, gain } as ProductionOption] } });
    };
    const office: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Building', building: 'Market' } };
    expect(advisorWhy(office, view, city)).toBe(`Revenue Office adds 3 Gold in ${city.name}.`);
    expect(why('Market', { food: 2, production: 1, gold: 5 }, { food: 2, production: 1, gold: 2 })).toBe(`Revenue Office adds 3 Gold, and wins back 2 Food, 1 Production and 2 Gold in ${city.name}.`);
    // A building that adds nothing never falls back to its listed yields.
    expect(why('Workshop', {})).toBe(`Workshop adds no extra Production in ${city.name}, but you need it for a Forge.`);
    expect(why('Roadworks', {})).toBe(`Roadworks adds no extra Gold in ${city.name}, but it links cities within 8 tiles (12 with Railways).`);
    expect(why('FertilizerWorks', {})).toBe(`Fertilizer Works adds no extra Food in ${city.name}.`);
    expect(why('Granary', { food: 1 }, {}, true)).toBe(`Granary adds 1 Food in ${city.name}, before Food is shared.`);
    expect(why('Walls', {})).not.toContain('no extra');
  });
});

describe('welcome', () => {
  it('teaches how to move the map before anything else on desktop, and drops straight into the first live step on touch', async () => {
    const { view, city, ctx } = await opening();
    view.turn = 1;
    expect(advisorSuggestion(ctx(), [], [])).toMatchObject({ id: 'welcome', detail: 'Drag the map, or use WASD or the arrow keys, to look around. Scroll to zoom.' });
    const first = advisorSuggestion({ ...ctx(), touch: true }, [], []);
    expect(first).toMatchObject({ id: `city:${city.id}`, current: 0, detail: 'Drag to move the map. Pinch to zoom.' });
    // Once the player selects the city or submits an order, the pan/zoom line steps aside.
    expect(advisorSuggestion({ ...ctx([], { kind: 'city', id: city.id }), touch: true }, [], [])?.detail).toBeUndefined();
    // Later turns still show the Turn report lesson even if welcome was never manually clicked.
    view.turn = 2;
    expect(advisorSuggestion({ ...ctx(), touch: true }, [], [])).toMatchObject({ id: 'report' });
  });

  it('waits while Research is open on turn 1 so Research shows a current step (#5423)', async () => {
    const { view, city, tech, ctx } = await opening();
    view.turn = 1;
    // Turn 1 starts with the capital selected; opening Research covers it, so Research still comes first.
    for (const selection of [null, { kind: 'city', id: city.id }] as AdvisorContext['selection'][]) {
      const open = advisorSuggestion({ ...ctx([], selection), techOpen: true }, [], []);
      expect(open).toMatchObject({ id: 'research' });
      expect(open?.steps[open.current]).toBeDefined();
    }
    // Research closed on turn 1 still gives welcome.
    expect(advisorSuggestion(ctx([], { kind: 'city', id: city.id }), [], [])?.id).toBe('welcome');
    // After choosing a technology with Research still open, the card still has a current step.
    const afterPick = advisorSuggestion({ ...ctx([{ type: 'SetResearch', tech }], { kind: 'city', id: city.id }), techOpen: true }, [], []);
    expect(afterPick?.id).toBe('researchQueue');
    expect(afterPick?.steps[afterPick.current]).toBeDefined();
    const afterQueueSeen = advisorSuggestion({ ...ctx([{ type: 'SetResearch', tech }], { kind: 'city', id: city.id }), techOpen: true }, ['researchQueue'], []);
    expect(afterQueueSeen?.id).toBe('closeResearch');
    expect(afterQueueSeen?.steps[afterQueueSeen.current]).toBeDefined();
    // With "Only important tips" on, Research still shows no card.
    expect(advisorSuggestion({ ...ctx([], { kind: 'city', id: city.id }), techOpen: true, importantOnly: true }, [], [])).toBeNull();
  });
});

describe('advice about the turn button (#5116)', () => {
  const seen = ['welcome', 'report', 'howToWin', 'garrisonLock', 'promotion', 'rivers'];
  const offer = (v: PlayerView) => {
    const rival = v.players.find((p) => p.team !== v.team)!;
    return { id: 50, from: rival.team, to: v.team, proposer: rival.id, created_turn: v.turn, respond_by: v.turn + 2, relation_version: 0 };
  };
  const skipped = ['answer:diplomacy:50'];
  const failed = [{ index: 0, message: 'The move is blocked.' }];

  it.each(['OpenBorders', 'Peace'] as const)('follows the first %s offer through Not now, answering and undoing', async (kind) => {
    const { view, ctx } = await opening();
    const first = { ...offer(view), kind };
    view.diplomacy.proposals = [first];
    if (kind === 'Peace') {
      // The call expires first and has a lower ID, but the button opens the offer first.
      view.diplomacy.calls = [{ id: 49, team: view.team, ally: 2, target: 3, created_turn: view.turn, respond_by: view.turn + 1, alliance_version: 1, war_version: 1 }];
    } else {
      view.diplomacy.proposals.push({ ...first, id: 51, from: 2, proposer: 2 });
    }
    const check = (orders: Order[], id: number, dismissed: string[], techOpen = false) => {
      const { next } = nextStep(pendingDecisions(view, orders), null, view);
      expect(next).toMatchObject({ kind: 'diplomacy', id });
      const card = advisorSuggestion({ ...ctx(orders), techOpen }, seen, dismissed);
      if (dismissed.includes(`answer:diplomacy:${id}`)) {
        expect(card?.id ?? '').not.toMatch(/^answer:/);
      } else {
        expect(card).toMatchObject({ id: `answer:diplomacy:${id}`, why: next!.label });
      }
    };
    check([], 50, []);
    check([], 50, skipped);
    check([], 50, skipped, true);
    check([{ type: 'RespondToProposal', proposal: 50, accept: false }], kind === 'Peace' ? 49 : 51, skipped);
    check([], 50, skipped);
    if (kind === 'Peace') {
      view.diplomacy.proposals = [];
      check([], 49, skipped);
    }
  });

  it.each(['freeTechs', 'siege'])('does not send the player to a skipped offer for %s', async (kind) => {
    const { ctx } = await opening();
    const view = kind === 'siege' ? viewFromFixture(siegeFixture().fixture, 0) : ctx().view;
    view.diplomacy.proposals = [offer(view)];
    if (kind === 'freeTechs') view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    const decisions = pendingDecisions(view, []);
    expect(decisions[1]?.kind).toBe(kind);
    expect(nextStep(decisions, null, view).next).toMatchObject({ kind: 'diplomacy', id: 50 });
    expect(advisorSuggestion({ ...ctx(), view, plan: [] }, seen, skipped)?.id ?? '').not.toMatch(/^answer:/);
  });

  it.each(['freeTechs', 'promotion'])('does not point at Fix order for %s', async (kind) => {
    const { view, ctx, plan, city, unit } = await opening();
    view.turn = 5;
    if (kind === 'freeTechs') view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    else view.units.push({ ...unit, id: 900, pos: city.pos, occupation_lock: 1, promotion_choices: ['Bulwark', 'Shock'] });
    const orders = [plan[1]];
    const decisions = pendingDecisions(view, orders, failed);
    expect(decisions[0]?.kind).toBe(kind);
    expect(nextStep(decisions, null, view).next).toMatchObject({ kind: 'unit', id: unit.id, issue: failed[0].message });
    const trained = [...seen, ...DISCOVERY_IDS];
    if (kind === 'promotion') expect(advisorSuggestion(ctx([], null, []), trained, [])?.id).toBe('promotion:900');
    const card = advisorSuggestion({ ...ctx(orders, null, []), errors: failed, turnLabel: 'Fix order' }, trained, []);
    expect(card?.id ?? '').not.toMatch(/^(answer:|promotion:900$)/);
  });

  it('teaches the selected aircraft even when the button opens the other one', async () => {
    const { view, city, ctx } = await opening();
    view.turn = 5;
    view.units = [];
    view.aircraft = [500, 501].map((id) => ({ id, owner: view.me, kind: 'Biplane', city: city.id, hp: 100 }));
    const decisions = pendingDecisions(view, []);
    expect(nextStep(decisions, null, view).next).toMatchObject({ kind: 'air', id: 500 });
    expect(advisorSuggestion(ctx(), seen, [])?.id).toBe('answer:air:500');
    for (const [id, other] of [[500, 501], [501, 500]]) {
      const selection = { kind: 'air' as const, id };
      expect(nextStep(decisions, selection, view).next).toMatchObject({ kind: 'air', id: other });
      expect.soft(advisorSuggestion(ctx([], selection), seen, [])?.id).toBe('airOperations');
      expect.soft(advisorSuggestion(ctx([], selection), [...seen, 'airOperations'], [])?.id).toBe(`answer:air:${other}`);
    }
    expect(advisorSuggestion(ctx(), seen, ['answer:air:500'])?.id ?? '').not.toMatch(/^answer:/);
  });
});

describe('one decision at a time', () => {
  it('teaches a new era from the AI\'s plan once, with its exact build and research unlocks', async () => {
    const { view, city, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const [knownTech, tech] = view.research.catalog.filter((option) => option.era === 1).map((option) => option.tech);
    const base = view.research.unlocks[0]!;
    view.research.known = [...view.research.known, knownTech];
    view.research.unlocks = [
      { ...base, tech: knownTech, item: { kind: 'Building', building: 'Walls' }, name: 'Walls' },
      { ...base, tech, item: { kind: 'Unit', unit: 'Spearman' }, name: 'Spearman' },
    ];
    const plan: Order[] = [
      { type: 'SetProduction', city: city.id, item: { kind: 'Building', building: 'Walls' } },
      { type: 'SetResearch', tech },
    ];
    const next = { ...ctx([], null, plan), eraUp: { era: 2, hash: 'new-game-turn' } };
    const seen = ['welcome', 'report', 'howToWin'];
    const card = advisorSuggestion(next, seen, []);
    expect(card).toEqual({ id: `era:${view.me}:2:new-game-turn`, title: "Classical era: what's new",
      why: `You can now build Walls in ${city.name}. Research ${TECH_NAME[tech]} for Spearman.`,
      steps: [{ instruction: `Click ${city.name} to build Walls.`, target: { kind: 'tile', hex: city.pos } }],
      current: 0, acknowledge: true });
    // Once the player has set that city's production, the card stops naming the build and points at Research.
    const built = advisorSuggestion({ ...next, orders: [plan[0]] }, seen, []);
    expect(built?.id).toBe(card!.id);
    expect(built?.steps[0].target).toEqual({ kind: 'control', name: 'research' });
    expect(advisorSuggestion(next, [...seen, card!.id], [])?.id).not.toBe(card!.id);
    expect(advisorSuggestion({ ...next, eraUp: undefined }, seen, [])?.id).not.toBe(card!.id);
    // The turn he introduces the Empire view, it waits.
    expect(advisorSuggestion(next, seen, [], {}, { [EMPIRE_INTRO]: view.turn })).toBeNull();
    expect(advisorSuggestion(next, seen, [], {}, { [EMPIRE_INTRO]: view.turn - 1 })?.id).toBe(card!.id);
    expect(advisorSuggestion({ ...next, eraUp: { era: 1, hash: 'first' } }, seen, [])?.id).not.toMatch(/^era:/);
    expect(advisorSuggestion({ ...next, eraUp: { era: 3, hash: 'other' } }, seen, [])?.id).not.toMatch(/^era:/);
  });

  it('adds a second known unlock to a single planned build', async () => {
    const { view, city, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const tech = view.research.catalog.find((option) => option.era === 1)!.tech;
    const base = view.research.unlocks[0]!;
    view.research.known = [...view.research.known, tech];
    view.research.unlocks = [
      { ...base, tech, item: { kind: 'Building', building: 'Walls' }, name: 'Walls' },
      { ...base, tech, item: { kind: 'Unit', unit: 'Spearman' }, name: 'Spearman' },
    ];
    const next = { ...ctx([], null, [{ type: 'SetProduction', city: city.id, item: { kind: 'Building', building: 'Walls' } }]), eraUp: { era: 2, hash: 'single-build' } };
    const card = advisorSuggestion(next, ['welcome', 'report', 'howToWin'], []);
    expect(card?.why).toBe(`You can now build Walls in ${city.name}. This era also brings Spearman.`);
    expect(card?.steps).toEqual([{ instruction: `Click ${city.name} to build Walls.`, target: { kind: 'tile', hex: city.pos } }]);
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin', card!.id], [])?.id).not.toBe(card!.id);
  });

  it('names three distinct choices from a build and planned research', async () => {
    const { view, city, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const [knownTech, tech] = view.research.catalog.filter((option) => option.era === 1).map((option) => option.tech);
    const base = view.research.unlocks[0]!;
    view.research.known = [...view.research.known, knownTech];
    view.research.unlocks = [
      { ...base, tech: knownTech, item: { kind: 'Building', building: 'Walls' }, name: 'Walls' },
      { ...base, tech, item: { kind: 'Unit', unit: 'Spearman' }, name: 'Spearman' },
      { ...base, tech, item: { kind: 'Unit', unit: 'Archer' }, name: 'Archer' },
    ];
    const next = { ...ctx([], null, [
      { type: 'SetProduction', city: city.id, item: { kind: 'Building', building: 'Walls' } },
      { type: 'SetResearch', tech },
    ]), eraUp: { era: 2, hash: 'three' } };
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin'], [])?.why)
      .toBe(`You can now build Walls in ${city.name}. Research ${TECH_NAME[tech]} for Spearman and Archer.`);
  });

  it('uses known new units and buildings when the plan has no new-era choice', async () => {
    const { view, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const tech = view.research.catalog.find((option) => option.era === 1)!.tech;
    const base = view.research.unlocks[0]!;
    view.research.known = [...view.research.known, tech];
    view.research.unlocks = [{ ...base, tech, item: { kind: 'Unit', unit: 'Spearman' }, name: 'Spearman' },
      { ...base, tech, item: { kind: 'Building', building: 'Walls' }, name: 'Walls' },
      { ...base, tech, item: { kind: 'Unit', unit: 'Archer' }, name: 'Archer' }];
    const next = { ...ctx([], null, []), eraUp: { era: 2, hash: 'fallback' }, touch: true };
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin'], [])).toEqual({
      id: `era:${view.me}:2:fallback`, title: "Classical era: what's new", why: 'This era brings Spearman, Walls and Archer.',
      steps: [{ instruction: 'Tap Research to choose a technology.', target: { kind: 'control', name: 'research', value: undefined } }],
      current: 0, acknowledge: true,
    });
    view.research.unlocks = view.research.unlocks.slice(0, 1);
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin'], [])?.why).toBe('This era brings Spearman.');
    view.research.known = view.research.known.filter((known) => known !== tech);
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin'], [])?.why).toBe('Choose a technology from the Classical era.');
  });

  it('points at Research when the AI\'s plan starts with a new-era technology', async () => {
    const { view, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const tech = view.research.catalog.find((option) => option.era === 1)!.tech;
    const base = view.research.unlocks[0]!;
    view.research.unlocks = [{ ...base, tech, item: { kind: 'Unit', unit: 'Spearman' }, name: 'Spearman' },
      { ...base, tech, item: { kind: 'Building', building: 'Walls' }, name: 'Walls' }];
    const next = { ...ctx([], null, [{ type: 'SetResearch', tech }]), eraUp: { era: 2, hash: 'research' } };
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin'], [])).toEqual({
      id: `era:${view.me}:2:research`, title: "Classical era: what's new", why: `Research ${TECH_NAME[tech]} for Walls and Spearman.`,
      steps: [{ instruction: `Click Research, then choose ${TECH_NAME[tech]}.`, target: { kind: 'control', name: 'research', value: undefined } }],
      current: 0, acknowledge: true,
    });
  });

  it('reads an era event from the resolved report and its following view', async () => {
    const { view, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const report = { turn: 7, hash: 'resolved-seven', events: [[{ type: 'EraEntered', player: view.me, era: 2, first: true }]] } as TurnReport;
    const eraUp = eraEntryFromReport(report, view, 0);
    expect(eraUp).toEqual({ era: 2, hash: 'resolved-seven' });
    expect(advisorSuggestion({ ...ctx([], null, []), eraUp }, ['welcome', 'report', 'howToWin'], [])?.id)
      .toBe(`era:${view.me}:2:resolved-seven`);
    expect(eraEntryFromReport({ ...report, turn: 8 }, view, 0)).toBeUndefined();
    view.turn = 9;
    expect(eraEntryFromReport(null, view, 0, [report])).toEqual(eraUp);
  });

  it('uses the planned technology effect when it unlocks no unit or building', async () => {
    const { view, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const next = { ...ctx([], null, [{ type: 'SetResearch', tech: 'CodeOfLaws' }]), eraUp: { era: 2, hash: 'laws' } };
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin'], [])).toEqual({
      id: `era:${view.me}:2:laws`, title: "Classical era: what's new",
      why: 'Research Code of Laws: Each city claims its best tile 2 tiles out.',
      steps: [{ instruction: 'Click Research, then choose Code of Laws.', target: { kind: 'control', name: 'research', value: undefined } }],
      current: 0, acknowledge: true,
    });
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin', `era:${view.me}:2:laws`], [])?.id).not.toMatch(/^era:/);
  });

  it('reviews queued research instead of asking the player to choose it again', async () => {
    const { view, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const tech = view.research.catalog.find((option) => option.era === 1)!.tech;
    view.research.queue = [tech];
    const next = { ...ctx([], null, []), eraUp: { era: 2, hash: 'queued' } };
    expect(advisorSuggestion(next, ['welcome', 'report', 'howToWin'], [])).toEqual({
      id: `era:${view.me}:2:queued`, title: "Classical era: what's new",
      why: `Your next technology is ${TECH_NAME[tech]}.`,
      steps: [{ instruction: `Click Research to review ${TECH_NAME[tech]}.`, target: { kind: 'control', name: 'research', value: undefined } }],
      current: 0, acknowledge: true,
    });
  });

  describe('new era research advice', () => {
    const engineering: Order = { type: 'SetResearch', tech: 'Engineering' };
    const clear: Order = { type: 'SetResearchQueue', techs: [] };
    const replace: Order = { type: 'SetResearch', tech: 'CodeOfLaws' };
    const review = 'Click Research to review Engineering.';
    const choose = 'Click Research, then choose Engineering.';

    async function lesson() {
      const { view, city, ctx } = await opening();
      view.turn = 48;
      view.research.era = 1;
      view.research.era_name = 'Classical';
      const card = (options: Partial<AdvisorContext> = {}) => advisorSuggestion({
        ...ctx([], null, [engineering]), eraUp: { era: 2, hash: 'entry' }, ...options,
      }, ['welcome', 'report', 'howToWin'], []);
      return { view, city, card };
    }

    it.each<Pick<PlayerView['research'], 'current' | 'queue'>>([
      { current: 'Engineering', queue: undefined },
      { current: 'Engineering', queue: ['Engineering', 'CodeOfLaws'] },
      { current: 'CodeOfLaws', queue: ['CodeOfLaws', 'Engineering'] },
    ])('reviews the planned unlock with %o', async ({ current, queue }) => {
      const { view, card } = await lesson();
      view.research.current = current;
      view.research.queue = queue;
      expect(card()).toMatchObject({
        id: `era:${view.me}:2:entry`, why: 'Research Engineering for Roadworks and Peltast.', acknowledge: true,
        steps: [{ instruction: review, target: { kind: 'control', name: 'research' } }],
      });
    });

    it('reviews a technology added this turn only if the order was accepted', async () => {
      const { card } = await lesson();
      // Refused, it still fills the shown queue, where a click on it does nothing (#5077).
      expect(card({ orders: [engineering], errors: [{ index: 0, message: 'Refused' }] })?.steps[0].instruction).toBe('Click Research to choose a technology.');
      expect.soft(card({ orders: [engineering] })?.steps[0].instruction).toBe(review);
      expect(card({ orders: [{ type: 'SetResearchQueue', techs: ['CodeOfLaws', 'Engineering'] }], touch: true })?.steps[0].instruction)
        .toBe('Tap Research to review Engineering.');
    });

    it('still suggests the technology after removing it or choosing something else', async () => {
      const { view, card } = await lesson();
      view.research.queue = ['Engineering'];
      expect(card({ orders: [clear] })?.steps[0].instruction).toBe(choose);
      expect(card({ orders: [replace] })?.steps[0].instruction).toBe(choose);
    });

    it('uses the edited queue for both lines when the plan names no technology', async () => {
      const { view, card } = await lesson();
      view.research.queue = ['Engineering'];
      expect.soft(card({ plan: [], orders: [replace] })).toMatchObject({
        why: 'Your next technology is Code of Laws.', steps: [{ instruction: 'Click Research to review Code of Laws.' }],
      });
      expect(card({ plan: [], orders: [clear] })).toMatchObject({
        why: 'Choose a technology from the Classical era.', steps: [{ instruction: 'Click Research to choose a technology.' }],
      });
    });

    it('keeps the city step when the planned research is queued', async () => {
      const { view, city, card } = await lesson();
      view.research.queue = ['Engineering'];
      view.research.known.push('IronWorking');
      const build: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Building', building: 'Forge' } };
      expect(card({ plan: [build, engineering] })?.steps[0])
        .toEqual({ instruction: `Click ${city.name} to build Forge.`, target: { kind: 'tile', hex: city.pos } });
    });
  });

  it('waits for Research to close and urgent choices to be answered', async () => {
    const { view, city, unit, ctx } = await opening();
    view.turn = 8;
    view.research.era = 1;
    view.research.era_name = 'Classical';
    const next = { ...ctx([], null, []), eraUp: { era: 2, hash: 'waiting' } };
    const seen = ['welcome', 'report', 'howToWin'];
    expect(advisorSuggestion({ ...next, techOpen: true }, seen, [])?.id).not.toMatch(/^era:/);
    expect(advisorSuggestion({ ...next, selection: { kind: 'city', id: city.id } }, seen, [])?.id).not.toMatch(/^era:/);
    expect(advisorSuggestion({ ...next, selection: { kind: 'unit', id: unit.id } }, seen, [])?.id).not.toMatch(/^era:/);
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advisorSuggestion(next, seen, [])?.id).toBe('answer:freeTechs:');
    view.actions.free_techs = null;
    expect(advisorSuggestion(next, seen, [])?.id).toBe(`era:${view.me}:2:waiting`);
  });

  it('stops asking for Peace only while it is under way with the garrison’s rival', async () => {
    const { view, city, unit, ctx } = await opening();
    view.turn = 5;
    const r = view.players.find((p) => p.team !== view.team)!;
    unit.occupation_lock = r.id;
    unit.pos = city.pos;
    const seen = ['welcome', 'report', 'howToWin'];
    const lesson = (orders: Order[] = [], refused = false) => advisorSuggestion({
      ...ctx(orders), errors: refused ? [{ index: 0, message: 'Refused' }] : [],
    }, seen, [])?.id === 'garrisonLock';
    const impose: Order = { type: 'ProposeSettlement', to: r.team, cities: [city.id], impose: true };
    expect(lesson([impose])).toBe(false);
    expect(lesson([impose], true)).toBe(true);
    expect(lesson([{ ...impose, to: r.team + 10 }])).toBe(true);
    expect(lesson([{ type: 'GiveGold', to: r.id, amount: 5 }])).toBe(true);
    expect(lesson([{ ...impose, impose: false }])).toBe(false);
    expect(lesson([{ type: 'ProposeTreaty', to: r.team, kind: 'Peace' }])).toBe(false);
    expect(lesson()).toBe(true); // Cancelled.
    view.turn++; // An imposition failed at resolution and the garrison is still locked.
    expect(lesson()).toBe(true);
    const offer = { id: 8, from: view.team, to: r.team, proposer: view.me, created_turn: 5, respond_by: 7, relation_version: 0 };
    view.diplomacy.proposals = [offer];
    expect(lesson()).toBe(false);
    view.diplomacy.proposals = [{ ...offer, kind: 'OpenBorders' }];
    expect(lesson()).toBe(true);
    const tired = { total: 0, turns: 0, units: 0, cities: 0 };
    view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0, wars: [{ enemy: r.team, mine: tired, theirs: tired, impose: true }] };
    view.diplomacy.proposals = [offer];
    expect(lesson()).toBe(true);
    view.diplomacy.proposals = [{ ...offer, from: r.team, to: view.team, proposer: r.id }];
    expect(lesson([{ type: 'RespondToProposal', proposal: offer.id, accept: true }])).toBe(false);
  });

  it('teaches the first locked garrison once, using the rival and city names', async () => {
    const { view, city, unit, ctx } = await opening();
    view.turn = 5;
    const seen = ['welcome', 'report', 'howToWin'];
    expect(advisorSuggestion(ctx(), seen, [])?.id).not.toBe('garrisonLock');
    const rival = view.players.find((p) => p.team !== view.team)!;
    unit.pos = city.pos;
    unit.occupation_lock = rival.id;
    city.occupation_lock = rival.id;
    city.original_capital = true;
    const people = withThe(ownerName(view, rival.id));
    const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === view.me)!.faction);
    expect(advisorSuggestion(ctx(), seen, [])).toEqual({
      id: 'garrisonLock', garrisonAt: city.pos, title: `Your ${name} is garrisoning ${city.name}`,
      why: `You occupy ${city.name}, but it isn’t yours until Peace with ${people} gives it to you. Until then your garrison can’t leave or shoot. If it dies, replace it by the end of movement or the city returns to ${people}.`,
      steps: [{ instruction: `Offer Peace to ${people} in Diplomacy and choose who keeps ${city.name}.`, target: { kind: 'control', name: 'diplomacy', value: String(rival.team) } }],
      current: 0, acknowledge: true,
    });
    view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0 };
    city.detail!.captured = true;
    city.original_capital = true;
    const occupied = advisorSuggestion(ctx(), seen, []);
    expect(occupied?.why).toBe(`You occupy ${city.name}, but it isn’t yours until Peace with ${people} gives it to you. Until then your garrison can’t leave or shoot. If it dies, replace it by the end of movement or the city returns to ${people}.`);
    city.original_capital = false;
    expect(advisorSuggestion(ctx(), seen, [])?.why).toContain(`Or select ${city.name} and raze it: your army is free once the city is destroyed.`);
    city.detail!.raze_blocker = 'Wait until the turn after capture';
    expect(advisorSuggestion(ctx(), seen, [])?.why).toBe(occupied?.why);
    delete city.detail!.raze_blocker;
    city.detail!.captured = false;
    expect(advisorSuggestion(ctx(), seen, [])?.why).toBe(occupied?.why);
    // Byzantium's cities are settled by its capital too; the way out it teaches stays the Peace.
    view.byzantine_capitals = [{ player: rival.id, capital: 990 }];
    expect(advisorSuggestion(ctx(), seen, [])?.why).toBe(`You occupy ${city.name}, but it isn’t yours until Peace with ${people} gives it to you or ${possessiveName(people)} capital falls. Until then your garrison can’t leave or shoot. If it dies, replace it by the end of movement or the city returns to ${people}.`);
    view.cities.push({ ...city, id: 990, name: 'Constantinople', owner: rival.id });
    const byz = advisorSuggestion(ctx(), seen, []);
    expect(byz?.why).toContain(`or ${possessiveName(people)} capital, Constantinople, falls. Until then`);
    expect(byz?.steps).toEqual(occupied?.steps);
    view.cities.pop();
    delete view.byzantine_capitals;
    const tired = { total: 0, turns: 0, units: 0, cities: 0 };
    view.diplomacy.limited.wars = [{ enemy: rival.team, mine: tired, theirs: tired, impose: true }];
    expect(advisorSuggestion(ctx(), seen, [])?.steps[0]!.instruction).toBe(`Impose Peace on ${people} in Diplomacy and choose whether to keep ${city.name}.`);
    view.diplomacy.limited.wars = [{ enemy: rival.team, mine: tired, theirs: tired }];
    expect(advisorSuggestion(ctx(), seen, [])?.steps[0]!.instruction).toBe(`Offer Peace to ${people} in Diplomacy and choose who keeps ${city.name}.`);
    delete view.diplomacy.limited;
    expect(advisorSuggestion(ctx(), [...seen, 'garrisonLock'], [])?.id).not.toBe('garrisonLock');
    // War weariness: said once, when it first takes a noticeable share of the Gold.
    const afterLock = [...seen, 'garrisonLock'];
    view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 14 };
    expect(advisorSuggestion(ctx(), afterLock, [])?.id).not.toBe('warWeariness');
    view.diplomacy.limited.gold_percent = 15;
    const weary = advisorSuggestion(ctx(), afterLock, []);
    expect(weary?.id).toBe('warWeariness');
    expect(weary?.why).toContain('takes 15% of your cities’ Gold');
    // The Inca use no Gold: it is their army's Food.
    const mine = view.players.find((p) => p.id === view.me)!, was = mine.faction;
    mine.faction = 'Inca';
    view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0, wars: [{ enemy: rival.team, mine: { ...tired, total: 52 }, theirs: tired }] };
    expect(advisorSuggestion(ctx(), afterLock, [])?.why).toContain('makes your army eat 26% more Food');
    // It points at the enemy whose War tires you most.
    view.diplomacy.limited.wars!.unshift({ enemy: 77, mine: { ...tired, total: 4 }, theirs: tired });
    expect(advisorSuggestion(ctx(), afterLock, [])?.steps[0]!.target).toMatchObject({ name: 'diplomacy', value: String(rival.team) });
    mine.faction = was;
    expect(advisorSuggestion(ctx(), [...afterLock, 'warWeariness'], [])?.id).not.toBe('warWeariness');
    delete view.diplomacy.limited;
    expect(advisorSuggestion({ ...ctx(), techOpen: true }, seen, [])?.id).not.toBe('garrisonLock');
    expect(advisorSuggestion(ctx([], { kind: 'unit', id: unit.id }), seen, [])?.id).not.toBe('garrisonLock');
    expect(advisorSuggestion(ctx([], { kind: 'city', id: city.id }), seen, [])?.id).not.toBe('garrisonLock');
    expect(advisorSuggestion({ ...ctx([{ type: 'SetResearch', tech: view.research.available[0].tech }]), techOpen: true }, [...seen, 'researchQueue'], [])?.id).toBe('closeResearch');
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advisorSuggestion({ ...ctx(), turnLabel: 'Choose 1 free technology' }, seen, [])?.id).toBe('answer:freeTechs:');
    view.actions.free_techs = { pending: 0, from: null, choices: [] };
    unit.occupation_lock = null;
    expect(advisorSuggestion(ctx(), seen, [])?.id).not.toBe('garrisonLock');
  });
  it('sends a held garrison to its promotion by the turn button, since it cannot be clicked', async () => {
    const { view, city, unit, ctx } = await opening();
    view.turn = 5;
    Object.assign(unit, { kind: 'Spearman', military: true, pos: city.pos, occupation_lock: view.players.find((p) => p.team !== view.team)!.id, promotions: [], promotion_choices: ['Bulwark', 'Shock'] });
    const seen = ['welcome', 'report', 'howToWin', 'garrisonLock', 'promotion', 'rivers'];
    const plan: Order[] = [{ type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' }];
    const prompt = advisorSuggestion({ ...ctx([], null, plan), turnLabel: 'Promote veteran' }, seen, []);
    expect(prompt).toMatchObject({ id: `promotion:${unit.id}`, steps: [{ instruction: 'Click Promote veteran.', target: { kind: 'control', name: 'turn' } }] });
    expect(advisorSuggestion(ctx([], null, plan), seen, [`promotion:${unit.id}`])?.id).not.toBe(`promotion:${unit.id}`);
    // Its choice is open: the perk itself, without saying it still acts.
    const open = advisorSuggestion(ctx([], { kind: 'unit', id: unit.id }, plan), seen, []);
    expect(open?.steps[open.current]?.target).toMatchObject({ kind: 'control', name: 'promote' });
    expect(open?.why).toMatch(/Promoting is a free action\.$/);
  });
  it('Not now on a promotion puts that promotion off', async () => {
    const { view, unit, ctx } = await opening();
    view.turn = 5;
    Object.assign(unit, { kind: 'Spearman', military: true, promotions: [], promotion_choices: ['Bulwark', 'Shock'] });
    const seen = ['welcome', 'report', 'howToWin', 'promotion', 'rivers'];
    const plan: Order[] = [{ type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' }];
    const card = advisorSuggestion(ctx([], null, plan), seen, [])!;
    expect(card.title).toMatch(/^Promote your /);
    expect(advisorSuggestion(ctx([], null, plan), seen, [card.id])?.title).not.toBe(card.title);
  });
  it('teaches once that barbarian guns fire over terrain, near a camp after half the empires know Steel', async () => {
    const { view, ctx } = await opening();
    view.turn = 150;
    const seen = ['welcome', 'report', 'howToWin'];
    const unit = view.units.find((u) => u.owner === view.me && u.military)!;
    const camp = { q: unit.pos.q + 4, r: unit.pos.r };
    view.barbarian_camps = [{ pos: camp, visible: false }];
    const steel = view.research.catalog.find((t) => t.tech === 'Steel')!;
    const alive = view.players.filter((p) => p.alive).length;
    // Below half: camps cannot field guns yet.
    steel.known_by = Math.ceil(alive / 2) - 1;
    expect(advisorSuggestion(ctx(), seen, [])?.id).not.toBe('barbarianGuns');
    // Your own Steel makes half.
    view.research.known = [...view.research.known, 'Steel'];
    const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === view.me)!.faction);
    expect(advisorSuggestion(ctx(), seen, [])).toEqual({
      id: 'barbarianGuns', title: 'Barbarian guns fire over hills',
      why: 'Half the empires know Steel, so barbarian guns now fire over hills and forests.',
      steps: [{ instruction: `Keep your ${name} back from the barbarians, or clear their camp.`, target: { kind: 'tile', hex: camp } }],
      current: 0, acknowledge: true,
    });
    expect(advisorSuggestion(ctx(), [...seen, 'barbarianGuns'], [])?.id).not.toBe('barbarianGuns');
    expect(advisorSuggestion({ ...ctx(), techOpen: true }, seen, [])?.id).not.toBe('barbarianGuns');
    expect(advisorSuggestion(ctx([], { kind: 'unit', id: unit.id }), seen, [])?.id).not.toBe('barbarianGuns');
    // Out of reach: a camp's roam (3) plus a Howitzer's range (2).
    view.barbarian_camps = [{ pos: { q: unit.pos.q + 6, r: unit.pos.r }, visible: true }];
    expect(advisorSuggestion(ctx(), seen, [])?.id).not.toBe('barbarianGuns');
    // A seen barbarian Howitzer away from any known camp counts by its own move and range.
    const gun = { ...unit, id: 9999, owner: 255, kind: 'Howitzer' as const, pos: { q: unit.pos.q, r: unit.pos.r + 4 } };
    view.units = [...view.units, gun];
    expect(advisorSuggestion(ctx(), seen, [])?.steps[0].target).toEqual({ kind: 'tile', hex: gun.pos });
    // Barbarians never attack the Celts.
    view.players.find((p) => p.id === view.me)!.faction = 'Celts';
    expect(advisorSuggestion(ctx(), seen, [])?.id).not.toBe('barbarianGuns');
  });
  it('welcomes once, then follows turn-one city, unit, research order', async () => {
    const { city, unit, plan, ctx } = await opening();
    expect(advisorSuggestion(ctx(), [], [])?.id).toBe('welcome');
    expect(advisorSuggestion(ctx(), ['welcome'], [])).toMatchObject({ id: `city:${city.id}`, current: 0 });
    expect(advisorSuggestion(ctx([], { kind: 'city', id: city.id }), ['welcome'], [])).toMatchObject({ id: `city:${city.id}`, current: 1 });
    const cityDone = [plan[0]];
    expect(advisorSuggestion(ctx(cityDone), ['welcome'], [])?.id).toBe(`unit:${unit.id}`);
    expect(advisorSuggestion(ctx(cityDone, { kind: 'unit', id: unit.id }), ['welcome'], [])).toMatchObject({ id: `unit:${unit.id}`, current: 1 });
    const unitDone = [...cityDone, ...plan.filter((o) => o.type === 'MoveUnit' || o.type === 'MoveUnitPath').map((o) => ({ ...o, type: 'SkipUnit' as const }))];
    expect(advisorSuggestion(ctx(unitDone), ['welcome'], [])?.id).not.toBe(`unit:${unit.id}`);
    expect(advisorSuggestion(ctx(unitDone), ['welcome'], [])?.title).toBeTruthy();
  });

  it('names Egypt’s Grow button and rings it on touch and desktop', async () => {
    const { city, ctx } = await opening('Egypt');
    const grow: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Project', project: 'Grow' } };
    const selected = ctx([], { kind: 'city', id: city.id }, [grow]);
    for (const touch of [true, false]) {
      const card = advisorSuggestion({ ...selected, touch }, ['welcome'], []);
      expect(card).toMatchObject({ title: `Grow ${city.name}`, why: `${city.name} uses its surplus Food to grow.`, current: 1 });
      expect(card?.steps[1]).toMatchObject({ instruction: touch ? 'Tap Grow.' : 'Click Grow.', target: { kind: 'control', name: 'build', value: 'p:Grow' } });
    }
  });

  it('never lets a discovery cooldown suppress core onboarding', async () => {
    const { view, city, unit, tech, plan, ctx } = await opening();
    const paused = (context: AdvisorContext) => ({ ...context, discoveryTurn: view.turn });
    expect(advisorSuggestion(paused(ctx()), [], [])?.id).toBe('welcome');
    expect(advisorSuggestion(paused(ctx()), ['welcome'], [])?.id).toBe(`city:${city.id}`);
    expect(advisorSuggestion(paused(ctx([plan[0]])), ['welcome'], [])?.id).toBe(`unit:${unit.id}`);
    const project: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Project', project: 'Gold' } };
    expect(advisorSuggestion({ ...ctx([project]), techOpen: true }, ['welcome'], [])?.id).toBe('research');
    const researched = { ...ctx([project, { type: 'SetResearch', tech }]), techOpen: true };
    expect(advisorSuggestion(paused(researched), ['welcome'], [])?.id).toBe('researchQueue');
    expect(advisorSuggestion(paused(researched), ['welcome', 'researchQueue'], [])?.id).toBe('closeResearch');
    const allDone: Order[] = [project, { type: 'SetResearch', tech }, ...view.units.filter((u) => u.owner === view.me).map((u): Order => ({ type: 'SkipUnit', unit: u.id }))];
    expect(advisorSuggestion(paused(ctx(allDone)), ['welcome'], [])?.id).toBe('endTurn');
  });

  it('follows the screen: the open Research panel or the selected unit comes first', async () => {
    const { city, unit, plan, ctx } = await opening();
    expect(advisorSuggestion({ ...ctx([plan[0]]), techOpen: true }, ['welcome'], [])?.id).toBe('research');
    expect(advisorSuggestion(ctx([], { kind: 'unit', id: unit.id }), ['welcome'], [])?.id).toBe(`unit:${unit.id}`);
    expect(advisorSuggestion(ctx([], { kind: 'city', id: city.id }), ['welcome'], [])?.id).toBe(`city:${city.id}`);
  });

  it('asks to close Research once research is chosen, before anything behind the panel', async () => {
    const { view, ctx } = await opening();
    const tech = view.research.available[0].tech;
    const s = advisorSuggestion({ ...ctx([{ type: 'SetResearch', tech }]), techOpen: true }, ['welcome'], []);
    expect(s).toMatchObject({ id: 'researchQueue', title: 'Queue your research' });
    expect(advisorSuggestion({ ...ctx([{ type: 'SetResearch', tech }]), techOpen: true }, ['welcome', 'researchQueue'], []))
      .toMatchObject({ id: 'closeResearch', steps: [{ key: 'Esc', target: { kind: 'control', name: 'closeResearch' } }] });
    expect(advisorSuggestion(ctx([{ type: 'SetResearch', tech }]), ['welcome'], [])?.id).not.toBe('closeResearch');
    expect(advisorSuggestion({ ...ctx([{ type: 'SetResearch', tech }]), techOpen: true }, ['welcome'], ['closeResearch'])?.id).not.toBe('closeResearch');
    expect(advisorSuggestion({ ...ctx([]), techOpen: true }, ['welcome'], [])?.id).not.toBe('closeResearch');
    // A touch screen has no Esc key to name.
    expect(advisorSuggestion({ ...ctx([{ type: 'SetResearch', tech }]), touch: true, techOpen: true }, ['welcome', 'researchQueue'], [])?.steps[0])
      .toMatchObject({ instruction: 'Tap Close.', key: undefined, target: { kind: 'control', name: 'closeResearch' } });
  });

  it('a research goal answers the empty queue: close Research if it is open, else nothing about research (#2777)', async () => {
    const { view, ctx } = await opening();
    const goal: Order = { type: 'SetResearchGoal', tech: 'Gunpowder' };
    const research = ['research', 'researchQueue', 'closeResearch'];
    expect(advisorSuggestion({ ...ctx([goal]), techOpen: true }, ['welcome'], []))
      .toMatchObject({ id: 'closeResearch', why: 'You are heading for Gunpowder. Your other decisions are on the map.' });
    expect(research).not.toContain(advisorSuggestion(ctx([goal]), ['welcome'], [])?.id);
    expect(research).not.toContain(advisorSuggestion({ ...ctx([goal]), researchQueueDrained: true }, ['welcome'], [])?.id);
    // A standing goal: clearing the queue under it still leaves nothing to choose; clearing the goal asks again.
    view.research.goal = 'Gunpowder';
    expect(advisorSuggestion({ ...ctx([{ type: 'SetResearchQueue', techs: [] }]), techOpen: true }, ['welcome'], [])?.id).toBe('closeResearch');
    expect(advisorSuggestion({ ...ctx([{ type: 'SetResearchGoal', tech: null }]), techOpen: true }, ['welcome'], [])?.id).toBe('research');
  });

  it('accepts a different build and research choice as that decision made', async () => {
    const { city, view, ctx } = await opening();
    const chosen = city.detail!.options.at(-1)!.item;
    expect(advisorSuggestion(ctx([{ type: 'SetProduction', city: city.id, item: chosen }]), ['welcome'], [])?.id).not.toBe(`city:${city.id}`);
    const available = view.research.available.map((t) => t.tech);
    const alternative = available.at(-1)!;
    const orders: Order[] = [{ type: 'SetProduction', city: city.id, item: chosen }, { type: 'SetResearch', tech: alternative }];
    expect(advisorSuggestion(ctx(orders), ['welcome'], [])?.id).not.toBe('research');
  });

  it('falls back to a basic instruction if the plan is unavailable', async () => {
    const { city, ctx } = await opening();
    const s = advisorSuggestion(ctx([], null, null), ['welcome'], []);
    expect(s).toMatchObject({ id: `city:${city.id}`, title: `Choose a build in ${city.name}` });
    expect(s!.steps[1].instruction).toBe('Choose a unit or building to build.');
  });

  it('never asks for a build, move or promotion the game has just refused: it is already chosen (#5077)', async () => {
    const { view, city, unit, build, plan, ctx } = await opening();
    const seen = ['welcome', 'report', 'howToWin', 'promotion', 'rivers'];
    /** The card past the "Fix order" decision, with `order` refused and `before` accepted. */
    const past = (order: Order, before: Order[] = [], chosen: Order[] = plan) =>
      advisorSuggestion({ ...ctx([...before, order], null, chosen), errors: [{ index: before.length, message: 'The game refused this.' }] }, seen, []);
    const rings = (card: ReturnType<typeof past>) => (card?.steps ?? []).map((s) => s.target);
    const first = { kind: 'control', name: 'build', value: itemKey(build) };
    expect(rings(advisorSuggestion(ctx(), seen, []))).toContainEqual(first);
    const card = past(plan[0]!);
    expect(card?.id).toBe(`city:${city.id}`);
    expect(rings(card)).not.toContainEqual(first);
    const change = { why: `The game refused your build order in ${city.name}.`, steps: [{}, { instruction: `Change what ${city.name} builds.`, target: null }] };
    expect(card).toMatchObject(change);
    // Another build refused there: the plan's is still good advice.
    const other = city.detail!.options.find((o) => itemKey(o.item) !== itemKey(build))!.item;
    expect(rings(past({ type: 'SetProduction', city: city.id, item: other }))).toContainEqual(first);
    // A later item can be what refuses the whole list. Build on the first item keeps that list as it is, so the card still doesn't ask for it.
    expect(past({ type: 'SetProductionQueue', city: city.id, queue: [build, other] })).toMatchObject(change);
    expect(queueAfterBuild([build, other], build, build)).toEqual([build, other]);

    const to = (plan[1] as Extract<Order, { type: 'MoveUnit' }>).to;
    expect(rings(advisorSuggestion(ctx([plan[0]!]), seen, []))).toContainEqual({ kind: 'tile', hex: to });
    expect(rings(past(plan[1]!, [plan[0]!]))).not.toContainEqual({ kind: 'tile', hex: to });
    expect(past({ type: 'SleepUnit', unit: unit.id }, [plan[0]!], [])?.id).not.toBe(`unit:${unit.id}`);

    view.turn = 5;
    Object.assign(unit, { kind: 'Spearman', military: true, promotions: [], promotion_choices: ['Bulwark', 'Shock'] });
    const promote: Order = { type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' };
    expect(advisorSuggestion(ctx([plan[0]!], null, [promote]), seen, [])?.id).toBe(`promotion:${unit.id}`);
    expect(past(promote, [plan[0]!], [promote])?.title ?? '').not.toMatch(/^Promote your /);
    expect(past({ ...promote, perk: 'Shock' } as Order, [plan[0]!], [promote])?.id).toBe(`promotion:${unit.id}`);
  });

  it('names no technology the shown queue already holds by a refused order (#5077)', async () => {
    const { view, plan, ctx } = await opening();
    const [a, b, c] = view.research.available.map((option) => option.tech) as [TechId, TechId, TechId];
    const queuePlan: Order[] = [{ type: 'SetResearchQueue', techs: [a, b, c] }];
    const card = (order: Order, chosen: Order[], seen: string[], drained = false) => advisorSuggestion(
      { ...ctx([order], null, chosen), techOpen: true, researchQueueDrained: drained, errors: [{ index: 0, message: 'The game refused this.' }] }, seen, []);
    const core = ['welcome', 'report', 'howToWin'];
    // The first outside the queue is named alone: a click on it replaces the refused order.
    for (const seen of [core, [...core, 'researchQueue']]) for (const drained of [false, true]) {
      expect(card({ type: 'SetResearch', tech: a }, queuePlan, seen, drained)).toMatchObject({ id: 'research', title: `Research ${TECH_NAME[b]}`, current: 1, steps: [{}, { target: { name: 'tech', value: b } }] });
      const last = card({ type: 'SetResearchQueue', techs: [a, b] }, queuePlan, seen, drained);
      expect(last).toMatchObject({ id: 'research', steps: [{}, { target: { name: 'tech', value: c } }] });
      expect(last?.steps).toHaveLength(2);
      // Nothing of the plan is left: the general advice.
      expect(card({ type: 'SetResearchQueue', techs: [a, b, c] }, queuePlan, seen, drained)).toMatchObject({ id: 'research', title: 'Choose research', steps: [{}, { instruction: 'Choose a technology.', target: null }] });
    }
    // Research already runs, and the order that would replace it is refused: + would add behind the refused one.
    view.research.current = c; view.research.queue = [c];
    expect(advisorSuggestion({ ...ctx([], null, plan), techOpen: true }, core, [])?.id).toBe('researchQueue');
    expect(card({ type: 'SetResearch', tech: a }, queuePlan, core)?.id).not.toBe('researchQueue');
    // A new era's card doesn't ask for it either.
    view.turn = 8; view.research.era = 1; view.research.era_name = 'Classical'; view.research.current = null; view.research.queue = [];
    const tech = view.research.catalog.find((option) => option.era === 1)!.tech;
    const era = (orders: Order[]) => advisorSuggestion({ ...ctx(orders, null, [{ type: 'SetResearch', tech }]), eraUp: { era: 2, hash: 'x' }, errors: orders.map((_, index) => ({ index, message: 'No.' })) }, core, []);
    expect(era([])?.steps[0]!.instruction).toBe(`Click Research, then choose ${TECH_NAME[tech]}.`);
    expect(era([{ type: 'SetResearch', tech }])?.steps[0]?.instruction ?? '').not.toContain(TECH_NAME[tech]);
  });

  it('leaves a destination to the unit already going there and restores advice on cancellation', async () => {
    const { view, unit, plan, ctx } = await opening();
    const scout = view.units.find((u) => u.owner === view.me && u.id !== unit.id)!;
    unit.kind = 'Horseman';
    scout.kind = 'Scout';
    const to = neighbors(unit.pos).find((h) => !view.cities.some((c) => hexEq(c.pos, h)) && !view.units.some((u) => hexEq(u.pos, h)))!;
    const move: Order = { type: 'MoveUnit', unit: unit.id, to };
    const queued: Order = { type: 'MoveUnitPath', unit: scout.id, path: [to], to };
    const advice = (orders: Order[], refused = false) => advisorSuggestion({
      ...ctx([plan[0], ...orders], { kind: 'unit', id: unit.id }, [move]),
      errors: refused ? [{ index: 1, message: 'Refused' }] : [],
    }, ['welcome', ...DISCOVERY_IDS], []);
    const target = { kind: 'tile', hex: to };
    expect(advice([queued])?.steps[1].target).toEqual({ kind: 'control', name: 'fortify' });
    expect(advice([])?.steps[1].target).toEqual(target);
    expect(advice([queued], true)?.steps[1].target).toEqual(target);
    scout.goto = to;
    expect(advice([])?.steps[1].target).toEqual({ kind: 'control', name: 'fortify' });
    expect(advice([{ type: 'PromoteUnit', unit: scout.id, perk: 'Shock' }])?.steps[1].target).toEqual({ kind: 'control', name: 'fortify' });
    const skip: Order = { type: 'SkipUnit', unit: scout.id };
    expect(advice([skip])?.steps[1].target).toEqual(target);
    expect(advice([skip], true)?.steps[1].target).toEqual({ kind: 'control', name: 'fortify' });
    scout.kind = 'Archer';
    expect(advice([{ type: 'RangedAttack', unit: scout.id, target: to }], true)?.steps[1].target).toEqual(target);
    scout.kind = 'Settler';
    scout.military = false;
    expect(advice([queued])?.steps[1].target).toEqual(target);
    unit.kind = 'Settler';
    unit.military = false;
    expect(advice([queued])?.title).toMatch(/^Move your Settler.* to a city site$/);
  });

  it('keeps joint attacks and shots on a tile another unit is moving to', async () => {
    const { view, unit, plan, ctx } = await opening();
    const other = view.units.find((u) => u.owner === view.me && u.id !== unit.id)!;
    const to = { q: unit.pos.q + 4, r: unit.pos.r };
    const orders: Order[] = [plan[0], { type: 'MoveUnit', unit: other.id, to }];
    const advice = (action: Order) => advisorSuggestion(ctx(orders, { kind: 'unit', id: unit.id }, [action]), ['welcome', ...DISCOVERY_IDS], []);
    const move: Order = { type: 'MoveUnitPath', unit: unit.id, to, path: [to] };
    view.units.push({ ...other, id: 912, owner: 255, pos: to });
    expect(advice(move)?.steps[1].target).toEqual({ kind: 'tile', hex: to });
    view.units.pop();
    view.cities.push({ ...view.cities[0], id: 913, owner: view.players.find((p) => p.team !== view.team)!.id, pos: to });
    expect(advice(move)?.steps[1].target).toEqual({ kind: 'tile', hex: to });
    unit.kind = 'Archer';
    expect(advice({ type: 'RangedAttack', unit: unit.id, target: to })?.steps[2].target).toEqual({ kind: 'tile', hex: to });
  });

  it.each(['SetAutoFire', 'UpgradeUnit'] as const)('keeps guiding a unit when the AI chooses %s', async (type) => {
    const { unit, plan, ctx } = await opening();
    unit.kind = 'Spearman';
    unit.military = true;
    const choice: Order = type === 'SetAutoFire' ? { type, unit: unit.id, enabled: true } : { type, unit: unit.id };
    const suggestion = advisorSuggestion({ ...ctx([plan[0]]), plan: [choice] }, ['welcome'], []);
    expect(suggestion).toMatchObject({ id: `unit:${unit.id}`, steps: [{ target: { kind: 'tile' } }, { target: { kind: 'control', name: 'fortify' } }] });
    expect(suggestion?.steps[1].instruction).toContain('Fortify, or move it');
  });

  it.each([
    ['Coast', 'Sleep', 'Put your Spearman to sleep', 'Sleeping keeps this unit in place. A nearby enemy can wake it.'],
    ['Grassland', 'Fortify', 'Fortify your Spearman', 'Fortified units defend better and heal.'],
  ] as const)('teaches %s idle orders with the actual unit control', async (terrain, action, title, why) => {
    const { view, unit, plan, ctx } = await opening();
    unit.kind = 'Spearman';
    unit.military = true;
    view.units = view.units.filter((u) => u.owner !== view.me || u.id === unit.id);
    const index = tileIndex(unit.pos, view.width, view.height);
    view.tiles[index] = { ...view.tiles[index]!, terrain };
    const selection = { kind: 'unit', id: unit.id };
    const planned = ctx([plan[0]], selection, [{ type: 'SleepUnit', unit: unit.id }]);
    const seen = ['welcome'];

    const suggestion = advisorSuggestion(planned, seen, []);
    expect(suggestion).toMatchObject({ id: `unit:${unit.id}`, title, why, current: 1 });
    expect(suggestion?.steps[1]).toEqual({ instruction: `Click ${action}.`, key: 'F', target: { kind: 'control', name: 'fortify' } });
    expect(advisorSuggestion({ ...planned, touch: true }, seen, [])?.steps[1])
      .toEqual({ instruction: `Tap ${action}.`, key: undefined, target: { kind: 'control', name: 'fortify' } });
    expect(advisorSuggestion({ ...planned, plan: null }, seen, [])?.steps[1])
      .toEqual({ instruction: `Click ${action}, or move it, or press Space to skip.`, target: { kind: 'control', name: 'fortify' } });
    expect(advisorSuggestion({ ...planned, plan: null, touch: true }, seen, [])?.steps[1])
      .toEqual({ instruction: `Tap ${action}, or move it, or tap Skip this turn.`, target: { kind: 'control', name: 'fortify' } });
  });

  it('teaches the Turn report in touch words on a touch screen', async () => {
    const { view, ctx } = await opening();
    expect(advisorSuggestion({ ...ctx(), touch: true }, [], [])?.steps[0]?.instruction).toMatch(/^Tap /);
    view.turn = 2;
    expect(advisorSuggestion(ctx(), ['welcome'], [])?.steps[0]).toMatchObject({ instruction: 'Press L to open the Turn report.', key: 'L' });
    expect(advisorSuggestion({ ...ctx(), touch: true }, ['welcome'], [])?.steps[0]).toEqual({ instruction: 'Tap This Turn, then Turn report.', key: undefined, target: null });
    // Under Research (a page) the tip waits.
    expect(advisorSuggestion({ ...ctx(), touch: true, techOpen: true }, ['welcome'], [])?.id).not.toBe('report');
    // How to win targets the map's Victory race, so it also waits while Research covers the screen.
    view.turn = 3;
    expect(advisorSuggestion({ ...ctx(), touch: true }, ['welcome', 'report'], [])?.id).toBe('howToWin');
    expect(advisorSuggestion({ ...ctx(), touch: true, techOpen: true }, ['welcome', 'report'], [])?.id).not.toBe('howToWin');
  });

  it('answers an earlier unsupported decision through the dock', async () => {
    const { view, ctx } = await opening();
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    const suggestion = advisorSuggestion({ ...ctx(), turnLabel: 'Choose 1 free technology' }, ['welcome'], []);
    expect(suggestion).toMatchObject({ title: 'Answer this first', why: 'Choose 1 free technology',
      steps: [{ instruction: 'Click Choose 1 free technology.', target: { kind: 'control', name: 'turn' } }] });
    // Inside Research the turn's button is under the takeover: the step names its Close instead.
    expect(advisorSuggestion({ ...ctx(), touch: true, techOpen: true, turnLabel: 'Next: Free tech' }, ['welcome', 'report'], [])?.steps[0])
      .toMatchObject({ instruction: 'Tap Close to leave Research.', target: { kind: 'control', name: 'closeResearch' } });
  });

  it('stays quiet while your last city is occupied, lessons included (#4448)', async () => {
    const { view, city, ctx } = await opening();
    view.turn = 69;
    expect(advisorSuggestion(ctx(), ['welcome'], [])).not.toBeNull();
    city.owner = view.players.find((p) => p.team !== view.team)!.id;
    city.occupied_from = view.me;
    for (const seen of [['welcome'], ['welcome', 'report'], ['welcome', 'report', 'howToWin']]) expect(advisorSuggestion({ ...ctx(), researchQueueDrained: true }, seen, [])).toBeNull();
  });

  it('guides to Next: Treasury before selection, hides the navigation prompt once the target opens, and restores it after cancellation', async () => {
    const { view, city, ctx } = await opening();
    const targetUnit = view.units.find((u) => u.owner === view.me && u.military)!;
    view.economy.bankruptcy = { gold: { total: -3, parts: [['Unit upkeep', -3]] },
      disband: { unit: targetUnit.id, kind: targetUnit.kind, pos: targetUnit.pos, city: null } };
    // Before selection: rings the turn button with the human-readable unit label (no #id).
    const before = advisorSuggestion({ ...ctx(), touch: true, turnLabel: 'Next: Treasury' }, ['welcome', 'report'], []);
    expect(before).toMatchObject({ title: 'Answer this first',
      steps: [{ instruction: 'Tap Next: Treasury.', target: { kind: 'control', name: 'turn' } }] });
    expect(before!.why).not.toMatch(/#\d+/);
    // Once the endangered unit is open, stop telling the player to tap Next: Treasury again.
    expect(advisorSuggestion({ ...ctx([], { kind: 'unit', id: targetUnit.id }), touch: true, turnLabel: 'Next: Treasury' }, ['welcome', 'report'], [])).toBeNull();
    // With Research open over the selection, still tell the player to leave Research.
    expect(advisorSuggestion({ ...ctx([], { kind: 'unit', id: targetUnit.id }), touch: true, techOpen: true, turnLabel: 'Next: Treasury' }, ['welcome', 'report'], [])?.steps[0])
      .toMatchObject({ instruction: 'Tap Close to leave Research.', target: { kind: 'control', name: 'closeResearch' } });
    // Queuing DisbandUnit clears the treasury prompt; cancelling and deselecting restores the ring.
    expect(advisorSuggestion({ ...ctx([{ type: 'DisbandUnit', unit: targetUnit.id }]), touch: true, turnLabel: 'Next: Unit' }, ['welcome', 'report'], [])?.id).not.toBe('answer:treasury:');
    const restored = advisorSuggestion({ ...ctx([]), touch: true, turnLabel: 'Next: Treasury' }, ['welcome', 'report'], []);
    expect(restored).toMatchObject({ id: 'answer:treasury:', steps: [{ instruction: 'Tap Next: Treasury.', target: { kind: 'control', name: 'turn' } }] });
    // Completing unit: suppresses the navigation prompt once the completing city opens.
    city.detail!.producing = { kind: 'Unit', unit: 'Archer' };
    city.detail!.production_queue = [];
    view.economy.bankruptcy = { gold: { total: -2, parts: [] },
      disband: { unit: null, kind: 'Archer', pos: city.pos, city: city.id } };
    expect(advisorSuggestion({ ...ctx([], { kind: 'city', id: city.id }), touch: true, turnLabel: 'Next: Treasury' }, ['welcome', 'report'], [])).toBeNull();
  });

  it('answers an incoming Open Borders offer by its own name, never as a Peace (advisor review of PR 184)', async () => {
    const { view, ctx } = await opening();
    const rival = view.players.find((p) => p.team !== view.team)!;
    view.diplomacy.proposals = [{ id: 50, from: rival.team, to: view.team, proposer: rival.id, kind: 'OpenBorders',
      created_turn: view.turn, respond_by: view.turn + 2, relation_version: 0, gold: -20 }];
    const s = advisorSuggestion(ctx(), ['welcome'], []);
    expect(s).toMatchObject({ title: 'Answer this first', steps: [{ target: { kind: 'control', name: 'turn' } }] });
    expect(s!.why).toMatch(new RegExp(`^Open Borders with .+: your units may enter each other’s land · asks 20 Gold · answer by turn ${view.turn + 2}$`));
    expect(s!.why).not.toContain('Peace');
  });

  it('uses plain facts and exact controls on touch', async () => {
    const { view, city, unit, tech, ctx } = await opening();
    const military: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } };
    const pick = advisorSuggestion({ ...ctx(), techOpen: true, touch: true }, ['welcome'], [])?.steps[1];
    expect(pick?.target).toMatchObject({ kind: 'control', name: 'tech' });
    expect(pick?.instruction).toBe(`Tap ${TECH_NAME[(pick!.target as { value: TechId }).value]}.`);
    const found = advisorSuggestion({ ...ctx([{ type: 'SetProduction', city: city.id, item: city.detail!.options[0].item }]),
      plan: [{ type: 'FoundCity', unit: unit.id }], touch: true }, ['welcome'], []);
    expect(found?.steps[1].instruction).toBe('Tap Found City.');
    const ownMilitary = view.units.find((u) => u.owner === view.me && u.military)!;
    view.units = view.units.filter((u) => u.owner !== view.me);
    expect(advisorWhy(military, view, city)).toBe(`You have no military units guarding ${city.name}.`);
    view.units.push(ownMilitary);
    expect(advisorWhy(military, view, city)).toBe('You have 1 military unit for 1 city.');
    view.units.push({ ...ownMilitary, id: ownMilitary.id + 1000 });
    view.cities.push({ ...city, id: city.id + 1000 });
    expect(advisorWhy(military, view, city)).toBe('You have 2 military units for 2 cities.');
    const wonder: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Wonder', building: 'GrandCanal', tile: city.pos } };
    expect(advisorWhy(wonder, view, city)).toBe(`${city.name} can put its Production to work.`);
    const egyptView = { ...view, players: view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Egypt' as const } : p)) };
    expect(advisorWhy(wonder, egyptView, city)).toBe(`${city.name} can put its Food to work.`);
    // Industry (Beta) (#3333): Egypt's Workshop/Forge/Factory have 0 Production and must explain
    // the strategic Steel/Machines prerequisite rather than promising 2/3/5 Production.
    const egyptIndustry = { ...egyptView, rule_experiments: { ...egyptView.rule_experiments, industry: true } };
    for (const building of ['Workshop', 'Forge', 'Factory'] as const) {
      const order: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Building', building } };
      const why = advisorWhy(order, egyptIndustry, city);
      expect(why).toContain('no Production for Egypt');
      expect(why).not.toMatch(/adds \d+ Production/);
      expect(advisorWhy(order, { ...view, rule_experiments: { ...view.rule_experiments, industry: true } }, city)).toMatch(/adds \d+ Production/);
    }
    // What works make.
    const why = (building: BuildingKind, v: PlayerView = egyptIndustry) => advisorWhy({ type: 'SetProduction', city: city.id, item: { kind: 'Building', building } }, v, city);
    expect(why('Forge')).toMatch(/ turns 2 Iron and 1 Coal into 3 Steel each turn in /);
    expect(why('Factory')).toMatch(/ makes Machines for armour and aircraft\.$/);
    expect(why('MunitionsWorks')).toBe('Each turn it turns 2 Niter and 1 Iron into 3 Munitions.');
    expect(why('ChipFab')).toBe('Each turn it turns 2 Silicon and 1 Machines into 3 Microchips.');
    expect(advisorWhy({ type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'Settler' } }, view, city))
      .toBe('A Settler founds a new city, and more cities grow your empire.');
    const upgrade: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Building', building: 'UpgradeWalls' } };
    expect(advisorWhy(upgrade, view, city)).toBe(`Upgrade Walls adds +10% health to ${city.name}'s Walls.`);
    const row = { item: upgrade.item, gain: { total: { food: 0, production: 0, gold: 0, science: 0 }, walls: { added: 15, most: 225 } } } as ProductionOption;
    expect(advisorWhy(upgrade, view, { ...city, detail: { ...city.detail!, options: [row] } })).toBe(`Upgrade Walls adds 15 health to ${city.name}'s Walls.`);
    const walled = { ...city, walls: true, walls_level: 2, walls_upgrades: 2 };
    view.cities = view.cities.map((c) => (c.id === city.id ? walled : c));
    expect(advisorSuggestion(ctx([], null, [upgrade]), ['welcome'], [])?.title).toBe(`Build Upgrade Walls (+30%) in ${city.name}`);
    // Breakable Walls: a damaged bar below max fortification (+50%) still upgrades, and the build restores it.
    const damaged = { ...walled, walls_hp: 60, walls_max_hp: 100 };
    view.cities = view.cities.map((c) => (c.id === city.id ? damaged : c));
    expect(advisorWhy(upgrade, view, damaged)).toBe(`This build repairs ${city.name}'s damaged Walls right away.`);
    expect(advisorSuggestion(ctx([], null, [upgrade]), ['welcome'], [])?.title).toBe(`Build Upgrade Walls (+30%) in ${city.name}`);
    const reinforce: Order = { ...upgrade, item: { kind: 'Building', building: 'Walls' } };
    expect(advisorSuggestion(ctx([], null, [reinforce]), ['welcome'], [])?.title).toBe(`Reinforce Walls in ${city.name}`);
    const capped = { ...damaged, walls_upgrades: 5 };
    const besieged = { ...capped, detail: { ...capped.detail!, walls_blocked: true } };
    expect(advisorWhy(upgrade, view, besieged)).toBe(`No Walls upgrade work can finish while ${city.name} is under attack. The build waits.`);
    expect(advisorWhy({ ...upgrade, item: { kind: 'Building', building: 'WallsOfConstantinople' } }, view, besieged)).toMatch(/^No Walls of Constantinople work can finish while /);
    const unlockable = view.research.available.find((option) => view.research.unlocks.some((u) => u.tech === option.tech))?.tech;
    expect(advisorWhy({ type: 'SetResearch', tech: unlockable ?? tech }, view))
      .toMatch(unlockable ? /^.+ unlocks the .+\.$/ : /^Research gives your empire new choices\.$/);
    const beta = { ...view, rule_experiments: { ...view.rule_experiments, industry: true } };
    expect(advisorWhy({ type: 'SetResearch', tech: 'ScientificMethod' }, beta)).toBe('Scientific Method adds 10% Science in cities with a University.');
    const gaining = (science: number[]) => ({ ...beta, research: { ...beta.research, known: [], catalog: [{ tech: 'ScientificMethod', income_change: science.map((n, i) => ({ label: `City ${i}`, yields: { food: 0, production: 0, gold: 0, science: n } })) }] } }) as unknown as typeof view;
    expect(advisorWhy({ type: 'SetResearch', tech: 'ScientificMethod' }, gaining([2, 4]))).toBe('Scientific Method adds 10% Science in cities with a University: +6 Science a turn with today’s cities.');
    expect(advisorWhy({ type: 'SetResearch', tech: 'ScientificMethod' }, gaining([]))).toBe('Scientific Method adds 10% Science in cities with a University: no extra Science with today’s cities.');
    expect(advisorWhy({ type: 'SetResearch', tech: 'Penicillin' }, beta)).toBe('Penicillin helps your resting land units heal faster.');
    expect(advisorWhy({ type: 'SetResearch', tech: 'Semiconductors' }, beta)).toBe('Semiconductors reveals Silicon and unlocks Chip Fabs for your advanced units.');
    const colonies = { ...view, research: { ...view.research, ocean_tech: 'Banking' as const } };
    expect(advisorWhy({ type: 'SetResearchQueue', techs: ['Banking'] }, colonies))
      .toBe('With Sailing and Banking, cross the Ocean to the east. Found a city there and it manages its own Production.');
    expect(advisorWhy({ type: 'SetResearch', tech: 'Sailing' }, view)).toBe('Sailing lets your land units cross Coast tiles.');
    expect(advisorWhy({ type: 'SetResearchQueue', techs: ['Sailing'] }, view)).toBe('Sailing lets your land units cross Coast tiles.');
    const irrigated = viewFromFixture(researchFixture('India'), 0);
    expect(advisorSuggestion({ ...ctx([], null, [{ type: 'SetResearch', tech: 'Sailing' }]), view: irrigated, techOpen: true }, ['welcome'], [])?.why)
      .toBe('Sailing lets your land units cross Coast tiles.');
  });

  it('guides the tile click during wonder placement while keeping terrain improvements two-step', async () => {
    const { view, city, ctx } = await opening();
    const base = city.detail!.options[0];
    const zeroYields = { food: 0, production: 0, gold: 0, science: 0 };
    const millHex = { q: city.pos.q + 1, r: city.pos.r };
    const resourceHex = { q: city.pos.q, r: city.pos.r + 1 };
    const wonderHex = { q: city.pos.q - 1, r: city.pos.r };
    const millItem = { kind: 'Improvement' as const, tile: millHex, improvement: 'LumberMill' as const };
    const ironItem = { kind: 'Improvement' as const, tile: resourceHex, improvement: 'Mine' as const };
    const wonderItem = { kind: 'Wonder' as const, tile: wonderHex, building: 'GreatLibrary' as const };
    city.detail!.options.push(
      { ...base, item: millItem, improvement: { tile: millHex, resource: null, gain: { ...zeroYields, production: 1 }, repair: false } },
      { ...base, item: ironItem, improvement: { tile: resourceHex, resource: 'Iron', gain: { ...zeroYields, production: 2 }, repair: false } },
      { ...base, item: wonderItem, wonder: { tile: wonderHex, lost: zeroYields } },
    );
    const seen = ['welcome', 'tileImprovements'];
    // Terrain improvements auto-select their tile on click, so both bare and resource improvements stay 2-step.
    const millOrder: Order = { type: 'SetProduction', city: city.id, item: millItem };
    expect(advisorSuggestion(ctx([], { kind: 'city', id: city.id }, [millOrder]), seen, [])?.steps).toHaveLength(2);
    const ironOrder: Order = { type: 'SetProduction', city: city.id, item: ironItem };
    expect(advisorSuggestion(ctx([], { kind: 'city', id: city.id }, [ironOrder]), seen, [])?.steps).toHaveLength(2);
    // World wonders add the 3rd tile-click step and advance during wonder placement.
    const wonderOrder: Order = { type: 'SetProduction', city: city.id, item: wonderItem };
    const duringWonder = advisorSuggestion({ ...ctx([], { kind: 'city', id: city.id }, [wonderOrder]), placingBuild: { city: city.id, building: 'GreatLibrary' } }, seen, []);
    expect(duringWonder).toMatchObject({ id: `city:${city.id}`, current: 2 });
    expect(duringWonder?.steps[2]).toEqual({ instruction: 'Click the ringed tile.', target: { kind: 'tile', hex: wonderHex } });
    const duringTouch = advisorSuggestion({ ...ctx([], { kind: 'city', id: city.id }, [wonderOrder]), touch: true, placingBuild: { city: city.id, building: 'GreatLibrary' } }, seen, []);
    expect(duringTouch?.steps[2].instruction).toBe('Tap the ringed tile.');
    const wrongWonder = advisorSuggestion({ ...ctx([], { kind: 'city', id: city.id }, [wonderOrder]), placingBuild: { city: city.id, building: 'MaribDam' } }, seen, []);
    expect(wrongWonder?.current).toBe(1);
    expect(view.turn).toBeGreaterThan(0);
  });

  it('rings the planned tile once the player chooses the wonder for a mission', () => {
    const save = improvementCity({ techs: ['Masonry', 'IronWorking'] });
    save.turn = 85;
    beginWonder(save, 0);
    const view = viewFromFixture(save, 0);
    const city = view.cities.find((c) => c.detail)!;
    const site = city.detail!.options.find((o) => o.item.kind === 'Wonder' && o.item.building === 'MaribDam')!.item;
    if (site.kind !== 'Wonder') throw new Error('Expected a wonder site');
    const ctx: AdvisorContext = { view, orders: [], selection: { kind: 'city', id: city.id }, humans: 1, touch: false,
      plan: [{ type: 'SetProduction', city: city.id, item: site }], placingBuild: { city: city.id, building: site.building } };
    const advice = advisorSuggestion(ctx, ['welcome', 'report', 'howToWin', 'tileImprovements'], []);
    expect(advice?.steps[advice.current]?.target).toEqual({ kind: 'tile', hex: site.tile });
  });

  it('sends a world wonder back to the tile that holds its progress, not the tile the plan picked', async () => {
    const { city, ctx } = await opening();
    const base = city.detail!.options[0];
    const lost = { food: 0, production: 0, gold: 0, science: 0 };
    const planned = { q: city.pos.q - 1, r: city.pos.r }, held = { q: city.pos.q + 1, r: city.pos.r }, other = { q: city.pos.q, r: city.pos.r + 1 };
    const site = (tile: typeof held, building: 'GreatLibrary' | 'MaribDam', banked: number) =>
      ({ ...base, item: { kind: 'Wonder' as const, tile, building }, wonder: { tile, lost }, cost: 360, production_stored: banked, production_banked: banked });
    const heldSite = site(held, 'GreatLibrary', 0);
    city.detail!.options.push(site(planned, 'GreatLibrary', 0), heldSite, site(other, 'MaribDam', 90));
    const order: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Wonder', tile: planned, building: 'GreatLibrary' } };
    const steps = () => advisorSuggestion({ ...ctx([], { kind: 'city', id: city.id }, [order]), placingBuild: { city: city.id, building: 'GreatLibrary' } }, ['welcome', 'tileImprovements'], [])?.steps;
    // With no progress on this wonder, the plan's tile stands (another wonder's progress doesn't count).
    expect(steps()?.[2].target).toEqual({ kind: 'tile', hex: planned });
    Object.assign(heldSite, { production_stored: 60, production_banked: 60 });
    expect(steps()?.[1].target).toMatchObject({ name: 'build', value: `w:GreatLibrary:${held.q},${held.r}` });
    expect(steps()?.[2].target).toEqual({ kind: 'tile', hex: held });
  });

  it('agrees with the map "By water" suggestion when a water wonder has two water tiles (#4542)', async () => {
    const { view, city, ctx } = await opening();
    const base = city.detail!.options[0];
    const [a, b] = neighbors(city.pos);
    // Mark both adjacent hexes as river-bordered so both are water-adjacent candidates.
    for (const h of [a, b]) {
      const idx = tileIndex(h, view.width, view.height);
      if (idx >= 0 && view.tiles[idx]) view.tiles[idx] = { ...view.tiles[idx], river: 1 };
    }
    const site = (tile: typeof a, building: 'MaribDam' | 'GrandCanal', food: number) => ({
      ...base,
      item: { kind: 'Wonder' as const, tile, building },
      wonder: { tile, lost: { food, production: 0, gold: 0, science: 0 } },
      cost: 360, production_stored: 0, production_banked: 0,
    });
    // AI plan picks water tile `a` (e.g. safer border), while `siteOption` / "By water" prefers `b` (lower yield loss).
    city.detail!.options.push(
      site(a, 'MaribDam', 3),
      site(b, 'MaribDam', 0),
      site(a, 'GrandCanal', 3),
      site(b, 'GrandCanal', 0),
    );
    const planOrder: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Wonder', tile: a, building: 'GrandCanal' } };
    const place = { city: city.id, building: 'GrandCanal' as const, intent: 'build' as const, pick: null };
    const overlay = placeOverlayFor(placeSitesFor(view, { kind: 'city', id: city.id }, place, [], []), null)!;
    const advice = advisorSuggestion(
      { ...ctx([], { kind: 'city', id: city.id }, [planOrder]), placingBuild: { city: city.id, building: 'GrandCanal' } },
      ['welcome', 'tileImprovements'], [],
    );
    // Both the map's "By water" suggestion and the advisor ring agree on tile `b`.
    expect(overlay.suggested).toEqual(b);
    expect(advice?.steps[2].target).toEqual({ kind: 'tile', hex: b });

    // If tile `a` already holds banked progress, both the map's progress chip and the advisor switch back to `a`.
    const optA = city.detail!.options.find((o) => o.item.kind === 'Wonder' && o.item.building === 'GrandCanal' && hexEq(o.item.tile, a))!;
    Object.assign(optA, { production_stored: 40, production_banked: 40 });
    const overlayKept = placeOverlayFor(placeSitesFor(view, { kind: 'city', id: city.id }, place, [], []), null)!;
    const adviceKept = advisorSuggestion(
      { ...ctx([], { kind: 'city', id: city.id }, [planOrder]), placingBuild: { city: city.id, building: 'GrandCanal' } },
      ['welcome', 'tileImprovements'], [],
    );
    expect(overlayKept.kept?.tile).toEqual(a);
    expect(overlayKept.suggested).toBeUndefined();
    expect(adviceKept?.steps[2].target).toEqual({ kind: 'tile', hex: a });
  });

  it('skips one suggestion for the turn without changing orders', async () => {
    const { city, ctx } = await opening();
    expect(advisorSuggestion(ctx(), ['welcome'], [`city:${city.id}`])?.id).not.toBe(`city:${city.id}`);
  });

  it.each(['first', 'last'])('keeps the failed move on a saved route when the error comes %s (#5122)', async (position) => {
    const { view, unit, plan, ctx } = await opening();
    unit.goto = neighbors(unit.pos)[0];
    unit.needs_orders = false;
    const others = view.units.filter((u) => u.owner === view.me && u.id !== unit.id);
    const orders: Order[] = [plan[1], ...others.map((u): Order => ({ type: 'SkipUnit', unit: u.id })), plan[0], plan[2]];
    if (position === 'last') orders.reverse();
    const errors = [{ index: orders.indexOf(plan[1]), message: 'Destination is impassable.' }];
    const suggestion = advisorSuggestion({ ...ctx(orders), errors }, ['welcome', ...DISCOVERY_IDS], []);
    expect(suggestion?.id).toBe(`unit:${unit.id}`);
  });

  it('points to End turn only when every pending decision is made', async () => {
    const { view, plan, ctx } = await opening();
    const orders: Order[] = [plan[0], plan[2], ...view.units.filter((u) => u.owner === view.me).map((u) => ({ type: 'SkipUnit' as const, unit: u.id }))];
    expect(advisorSuggestion(ctx(orders), ['welcome'], [])).toMatchObject({ id: 'endTurn', steps: [{ target: { kind: 'control', name: 'turn' } }] });
  });

  it('skips End turn or Ready without hiding a reopened decision', async () => {
    const { view, city, plan, ctx } = await opening();
    const orders: Order[] = [plan[0], plan[2], ...view.units.filter((u) => u.owner === view.me).map((u) => ({ type: 'SkipUnit' as const, unit: u.id }))];
    for (const mode of [{}, { remote: true }, { remote: true, paused: true }]) {
      expect(advisorSuggestion({ ...ctx(orders), ...mode }, ['welcome'], ['endTurn'])).toBeNull();
    }
    expect(advisorSuggestion(ctx(orders.slice(1)), ['welcome'], ['endTurn'])?.id).toBe(`city:${city.id}`);
  });

  it('online, it says Ready, as the turn button does', async () => {
    const { view, plan, ctx } = await opening();
    const orders: Order[] = [plan[0], plan[2], ...view.units.filter((u) => u.owner === view.me).map((u) => ({ type: 'SkipUnit' as const, unit: u.id }))];
    expect(advisorSuggestion({ ...ctx(orders), remote: true }, ['welcome'], [])).toMatchObject({ id: 'endTurn', why: 'Your orders are set. The turn ends when everyone is ready or the timer runs out.', steps: [{ instruction: 'Click Ready.' }] });
    expect(advisorSuggestion({ ...ctx(orders), remote: true, paused: true }, ['welcome'], [])).toMatchObject({ id: 'endTurn', why: 'Your orders are set. The game is paused, so the turn can’t end until someone chooses Resume.', steps: [{ instruction: 'Click Ready.' }] });
    expect(advisorSuggestion(ctx(orders), ['welcome'], [])).toMatchObject({ steps: [{ instruction: 'Click End turn.' }] });
  });

  it('shows report once after turn one and how to win from turn three', async () => {
    const { view, ctx } = await opening();
    view.turn = 2;
    expect(advisorSuggestion(ctx(), ['welcome'], [])?.id).toBe('report');
    expect(advisorSuggestion(ctx(), ['welcome', 'report'], [])?.id).not.toBe('howToWin');
    view.turn = 3;
    const win = advisorSuggestion(ctx(), ['welcome', 'report'], []);
    expect(win).toMatchObject({ id: 'howToWin', acknowledge: true, steps: [{ target: { kind: 'control', name: 'missionTree' } }] });
    expect(win?.why).toBe('Fight a rival and get 20 victory points (VP) with your team. Once you have done both, keep the VP for 10 turns to win. If nobody does by turn 500, the most VP wins, among teams that have fought a rival. You have fought once you deal or take damage in a battle with one.');
    expect(win?.steps[0].instruction).toBe('Rival capitals score VP now. Missions open in the Classical Age.');
    view.continued_after_victory = true;
    expect(advisorSuggestion(ctx(), ['welcome', 'report'], [])?.id).not.toBe('howToWin');
    view.continued_after_victory = false;
    expect(advisorSuggestion(ctx(), ['welcome', 'report', 'howToWin'], [])?.id).not.toBe('howToWin');
  });

  it('never invents battle odds', async () => {
    const { view, unit } = await opening();
    const to = neighbors(unit.pos)[0];
    const order: Order = { type: 'MoveUnit', unit: unit.id, to };
    const why = advisorWhy(order, view, undefined, unit);
    expect(why).not.toMatch(/%/);
  });

  it('uses the city name alone, but keeps the article for units and ringed tiles', async () => {
    const { view, city, unit, plan, ctx } = await opening();
    const rival = view.players.find((p) => p.team !== view.team)!;
    const to = neighbors(unit.pos)[0];
    const lastStep = (order: Order, touch: boolean) => {
      const selected = ctx([plan[0], plan[2]], { kind: 'unit', id: unit.id }, [order]);
      return advisorSuggestion({ ...selected, touch }, ['welcome', 'autoExplore'], [])?.steps.at(-1);
    };
    const move: Order = { type: 'MoveUnit', unit: unit.id, to };
    const shot: Order = { type: 'RangedAttack', unit: unit.id, target: to };
    expect(lastStep(move, true)?.instruction).toBe('Tap the ringed tile, then tap it again.');
    view.units.push({ ...unit, id: 9999, kind: 'Horseman', owner: rival.id, pos: to });
    expect(lastStep(move, true)?.instruction).toBe('Tap the Horseman, then tap it again.');
    expect(lastStep(shot, false)?.instruction).toBe('Click the Horseman.');
    view.cities.push({ ...city, id: 9998, owner: rival.id, pos: to, name: 'Karakorum' });
    expect(lastStep(move, true)).toEqual({ instruction: 'Tap Karakorum, then tap it again.', target: { kind: 'tile', hex: to } });
    expect(lastStep(move, false)?.instruction).toBe('Right-click Karakorum. On a trackpad, click with two fingers.');
    expect(lastStep(shot, true)?.instruction).toBe('Tap Karakorum.');
    expect(lastStep(shot, false)?.instruction).toBe('Click Karakorum.');
  });

  it('points to the escort when a civilian shares the target tile (#5105)', async () => {
    const { view, city, unit, plan, ctx } = await opening();
    const owner = view.players.find((p) => p.team !== view.team)!.id;
    const to = neighbors(unit.pos)[0];
    const settler = { ...unit, id: 9001, owner, pos: to, kind: 'Settler' as const, military: false };
    const archer = { ...unit, id: 9002, owner, pos: to, kind: 'Archer' as const, military: true };
    const move: Order = { type: 'MoveUnit', unit: unit.id, to };
    const shot: Order = { type: 'RangedAttack', unit: unit.id, target: to };
    const last = (order: Order, touch = false) => {
      const selected = ctx([plan[0], plan[2]], { kind: 'unit', id: unit.id }, [order]);
      return advisorSuggestion({ ...selected, touch }, ['welcome', 'autoExplore'], [])?.steps.at(-1);
    };
    view.units = [unit, settler];
    expect(last(move)?.instruction).toContain('Right-click the Settler.');
    view.units = [unit, archer];
    expect(last(move)?.instruction).toContain('Right-click the Archer.');
    for (const pair of [[settler, archer], [archer, settler]]) {
      view.units = [unit, ...pair];
      expect(last(move)).toMatchObject({ instruction: expect.stringContaining('Right-click the Archer.'), target: { kind: 'tile', hex: to } });
      expect(last(shot)?.instruction).toBe('Click the Archer.');
      expect(last(move, true)?.instruction).toBe('Tap the Archer, then tap it again.');
      view.units = [{ ...unit, max_moves: 0 }, ...pair];
      expect(advisorWhy(move, view, undefined, unit)).toContain("can't reach the enemy Archer");
    }
    view.units = [unit, settler, archer];
    const target = { ...city, id: 9003, owner, pos: to, name: 'Nara' };
    view.cities.push(target);
    expect(last(move)?.instruction).toContain('Right-click Nara.');
    target.hp = 0;
    expect(last(move)?.instruction).toContain('Right-click Nara.');
  });

  it('keeps the ring on the planned tile when a soldier leaves its city (#4983)', async () => {
    const { view, city, unit, plan, ctx } = await opening();
    const soldier = { ...unit, kind: 'Spearman' as const, military: true, pos: city.pos };
    view.units = [soldier];
    const move: Order = { type: 'MoveUnit', unit: soldier.id, to: neighbors(city.pos)[0] };
    const card = advisorSuggestion(ctx([plan[0], plan[2]], { kind: 'unit', id: soldier.id }, [move]), ['welcome', 'rivers'], []);
    expect(card?.steps[1]?.target).toEqual({ kind: 'tile', hex: move.to });
    expect(card?.why).toBe('Each unit needs an order this turn.');
  });

  it('only says a move brings a soldier closer when it does, and gives guard advice first', async () => {
    const { view, city, unit } = await opening();
    const [near, sideways] = neighbors(city.pos);
    const far = neighbors(near)[0];
    const soldier = { ...unit, kind: 'Spearman' as const, military: true, pos: near };
    view.units = [soldier];
    const why = (to: typeof near) => advisorWhy({ type: 'MoveUnit', unit: soldier.id, to }, view, undefined, soldier);
    expect(why(sideways)).toBe('Each unit needs an order this turn.');
    expect(why(far)).toBe('Each unit needs an order this turn.');
    soldier.pos = far;
    expect(why(near)).toBe(`Move closer to ${city.name}.`);
    view.units.push({ ...soldier, id: 9999, owner: 255, pos: sideways });
    expect(why(near)).toBe(`Guard ${city.name}: enemy units are near.`);
    view.cities = [];
    expect(why(near)).toBe('Each unit needs an order this turn.');
  });

  it('sends a ranged unit into an empty camp with a move, and says why', async () => {
    const { view, unit, plan, ctx } = await opening();
    const to = neighbors(unit.pos)[0];
    Object.assign(unit, { kind: 'Archer', military: true, ranged: 25, range: 2 });
    view.units = [unit];
    view.barbarian_camps = [{ pos: to, visible: true }];
    const move: Order = { type: 'MoveUnit', unit: unit.id, to };
    const step = advisorSuggestion(ctx([plan[0], plan[2]], { kind: 'unit', id: unit.id }, [move]), ['welcome', 'autoExplore'], []);
    expect(step?.steps.at(-1)).toEqual({ instruction: 'Right-click the ringed tile. On a trackpad, click with two fingers.', target: { kind: 'tile', hex: to } });
    expect(step?.why).toBe('Walking in clears the barbarian camp.');
  });

  it('gives the camp as the reason only for a soldier walking into one seen empty', async () => {
    const { view, unit } = await opening();
    const to = neighbors(unit.pos)[0], reason = 'Walking in clears the barbarian camp.';
    const soldier = { ...unit, kind: 'Spearman' as const, military: true };
    view.units = [soldier];
    const why = (u = soldier) => advisorWhy({ type: 'MoveUnit', unit: u.id, to }, view, undefined, u);
    expect(why()).not.toBe(reason);
    view.barbarian_camps = [{ pos: to, visible: true }];
    expect(why()).toBe(reason);
    expect(advisorWhy({ type: 'RangedAttack', unit: unit.id, target: to }, view, undefined, soldier)).not.toBe(reason);
    expect(why({ ...soldier, kind: 'Settler' as never, military: false })).not.toBe(reason);
    // Only remembered: its guard may stand there.
    view.barbarian_camps = [{ pos: to, visible: false }];
    expect(why()).not.toBe(reason);
    view.barbarian_camps = [{ pos: to, visible: true }];
    view.units = [soldier, { ...soldier, id: 9999, owner: 255, pos: to }];
    expect(why()).not.toBe(reason);
  });

  it('counts a War declared this turn: the outcome on a target at Peace is the forecast with that War (#2099, issue 2142)', async () => {
    const { view, unit } = await opening();
    const to = neighbors(unit.pos)[0];
    const rival = view.players.find((p) => p.id !== view.me)!;
    rival.team = (view.team ?? 0) + 99;
    view.units.push({ ...unit, id: 9999, owner: rival.id, pos: to });
    // At Peace, with War on the rival available this turn and queued.
    const declare: DiplomaticAction = { order: { type: 'DeclareWar', against: rival.team }, effective_turn: view.turn, cost: 0, blocked_reason: null };
    view.diplomacy = { ...view.diplomacy!, actions: [...view.diplomacy!.actions.filter((a) => !(a.order.type === 'DeclareWar' && a.order.against === rival.team)), declare] };
    const orders: Order[] = [{ type: 'DeclareWar', against: rival.team }];
    // The core forecasts a fight only once the War is in force: the queued wars arrive as its 6th argument.
    const calls: unknown[][] = [];
    const client = { forecast: (...args: unknown[]) => { calls.push(args); return args[5] ? { win_chance: 100 } : null; } } as never;
    const why = advisorWhy({ type: 'MoveUnit', unit: unit.id, to }, view, undefined, unit, warForecast(client, view, orders).forecast);
    expect(calls[0]?.[5]).toEqual([rival.team]);
    expect(why).toBe('This attack destroys the target.');
  });

  const stub = (win: number) => (() => ({ win_chance: win })) as unknown as AdvisorContext['forecast'];

  it('distinguishes a single strike from the combined attack on a garrison (#5083)', async () => {
    const { view, unit, city } = await opening();
    const rival = view.players.find((p) => p.team !== view.team)!;
    view.diplomacy = { ...view.diplomacy!, legacy: true };
    const to = neighbors(unit.pos)[0];
    const target = { ...city, pos: to, owner: rival.id, id: 9000, name: 'Piraeus', hp: 0 };
    const friend = { ...unit, id: 9001, pos: neighbors(to).find((p) => !hexEq(p, unit.pos))! };
    const guard = { ...unit, id: 9002, pos: to, owner: rival.id, military: true };
    view.cities.push(target);
    view.units.push(friend, guard);
    const order: Order = { type: 'MoveUnit', unit: unit.id, to };
    const other: Order = { ...order, unit: friend.id };
    const why = (orders: Order[], win?: number) => advisorWhy(order, view, undefined, unit,
      win == null ? undefined : stub(win), orders);
    const survives = 'The target survives this attack alone. Check the combined forecast with your other queued attack.';
    expect(why([other], 0)).toBe(survives);
    expect(why([other], 100)).toBe('This attack alone destroys the target. Check the combined forecast with your other queued attack.');
    expect(why([other])).toBe('Another unit already targets this enemy. Check the combined forecast for the full result.');
    expect(why([{ type: 'RangedAttack', unit: friend.id, target: to }], 0)).toBe(survives);
    expect(why([{ type: 'AirStrike', plane: 9003, target: to }], 0)).toBe(survives);
    expect(why([], 0)).toBe('The target survives this attack.');
    expect(why([order], 100)).toBe('This attack destroys the target.');
    friend.pos = { q: to.q + 6, r: to.r };
    expect(why([other], 0)).toBe('The target survives this attack.');
    friend.pos = neighbors(to).find((p) => !hexEq(p, unit.pos))!;
    target.hp = 50;
    expect(why([other], 0)).toBe('Piraeus keeps some health after this attack alone. Check the combined forecast for the full result.');
    expect(why([other])).toBe('This attacks Piraeus.');
    target.hp = 0;
    view.units.pop();
    expect(why([other], 100)).toBe('Walking in captures Piraeus.');
  });

  it.each([false, true])('qualifies a single hit only when another attack reaches the city this turn (garrison %s, #5143)', async (garrison) => {
    const { view, city, unit, plan, ctx } = await opening();
    const rival = view.players.find((p) => p.team !== view.team)!;
    const to = neighbors(unit.pos).find((p) => !view.cities.some((c) => hexEq(c.pos, p)))!;
    const target = { ...city, pos: to, owner: rival.id, id: 9000, name: 'Piraeus', hp: 50 };
    const friend = { ...unit, id: 9001, military: true, pos: neighbors(to).find((p) => !hexEq(p, unit.pos))! };
    view.cities.push(target);
    view.units = [unit, friend];
    if (garrison) view.units.push({ ...friend, id: 9002, pos: to, owner: rival.id });
    const move: Order = { type: 'MoveUnit', unit: unit.id, to };
    const other: Order = { ...move, unit: friend.id };
    const shot: Order = { type: 'RangedAttack', unit: friend.id, target: to };
    const why = (orders: Order[], order: Order = move, win = 0) => advisorWhy(order, view, undefined, unit, stub(win), orders);
    const alone = 'Piraeus keeps some health after this attack.';
    const combined = 'Piraeus keeps some health after this attack alone. Check the combined forecast for the full result.';
    const declare: DiplomaticAction = { order: { type: 'DeclareWar', against: rival.team }, effective_turn: view.turn, cost: 0, blocked_reason: null };
    view.diplomacy = { ...view.diplomacy!, actions: [declare] };
    expect(why([declare.order, other])).toBe(combined);
    view.diplomacy.legacy = true;
    expect(why([other])).toBe(combined);
    expect(why([shot])).toBe(combined);
    expect(why([{ type: 'AirStrike', plane: 9003, target: to }])).toBe(combined);
    expect(why([other], { ...shot, unit: unit.id })).toBe(combined);
    expect(why([other], move, 100)).toBe('This attack drops Piraeus to 0 health.');
    expect(why([])).toBe(alone);
    expect(why([move])).toBe(alone);
    expect(why([{ ...shot, unit: unit.id }])).toBe(alone);
    expect(why([{ ...other, to: unit.pos }])).toBe(alone);
    const refused = (order: Order) => advisorSuggestion({
      ...ctx([plan[0], order, plan[2]], { kind: 'unit', id: unit.id }, [move]),
      errors: [{ index: 1, message: 'Refused' }], forecast: stub(0),
    }, ['welcome', ...DISCOVERY_IDS], [])?.why;
    expect(refused(other)).toBe(alone);
    friend.goto = to;
    expect(why([])).toBe(combined);
    expect(why([{ type: 'SleepUnit', unit: friend.id }])).toBe(alone);
    expect(refused(shot)).toBe(alone);
    expect(refused(other)).toBe(combined);
    friend.pos = { q: to.q + 6, r: to.r };
    expect(why([])).toBe(alone);
    friend.pos = neighbors(to).find((p) => !hexEq(p, unit.pos))!;
    target.hp = 0;
    expect(why([])).toBe(garrison
      ? 'The target survives this attack alone. Check the combined forecast with your other queued attack.'
      : 'Walking in captures Piraeus.');
  });

  it('says the exact outcome of an attack, never a chance', async () => {
    const { view, unit } = await opening();
    const to = neighbors(unit.pos)[0];
    const rival = view.players.find((p) => p.id !== view.me)!;
    rival.team = (view.team ?? 0) + 99;
    view.units.push({ ...unit, id: 9999, owner: rival.id, pos: to });
    const order: Order = { type: 'MoveUnit', unit: unit.id, to };
    const kill = advisorWhy(order, view, undefined, unit, stub(100));
    const hold = advisorWhy(order, view, undefined, unit, stub(0));
    expect(kill).toBe('This attack destroys the target.');
    expect(hold).toBe('The target survives this attack.');
    for (const why of [kill, hold]) expect(why).not.toMatch(/%|chance|odds/);
    view.units.pop();
    const city = view.cities.find((c) => c.owner === rival.id) ?? { ...view.cities[0], id: 9998, owner: rival.id, name: 'Nara' };
    view.cities.push({ ...city, pos: to, hp: 50 });
    // A city's chance is to drop its health to 0, never a capture claim, for a charge or a shot alike.
    expect(advisorWhy(order, view, undefined, unit, stub(100))).toBe(`This attack drops ${city.name} to 0 health.`);
    expect(advisorWhy(order, view, undefined, unit, stub(0))).toBe(`${city.name} keeps some health after this attack.`);
    const shot: Order = { type: 'RangedAttack', unit: unit.id, target: to };
    expect(advisorWhy(shot, view, undefined, unit, stub(100))).toBe(`This attack drops ${city.name} to 0 health.`);
    for (const why of [advisorWhy(order, view, undefined, unit, stub(100)), advisorWhy(shot, view, undefined, unit, stub(100))]) expect(why).not.toMatch(/captur|falls/);
    // An empty city at 0 health: walking in captures it, it is never "destroyed".
    view.cities[view.cities.length - 1].hp = 0;
    expect(advisorWhy(order, view, undefined, unit, stub(100))).toBe(`Walking in captures ${city.name}.`);
    view.cities[view.cities.length - 1].population = 3;
    expect(advisorWhy(shot, view, undefined, unit, stub(100))).toBe(`This shot kills 1 population in ${city.name}. A melee unit captures it by walking in.`);
    // Another Archer's shot already takes a city of 2 to its last population: this one is wasted.
    view.cities[view.cities.length - 1].population = 2;
    expect(advisorWhy(shot, view, undefined, unit, stub(100), [{ type: 'RangedAttack', unit: 777, target: to }]))
      .toBe(`After your other attacks, this shot only hits an enemy who moves in. A melee unit captures ${city.name} by walking in.`);
    view.cities[view.cities.length - 1].population = 1;
    expect(advisorWhy(shot, view, undefined, unit, stub(100))).toBe(`${city.name} is at 1 population, so this shot only hits an enemy who moves in. A melee unit captures it by walking in.`);
    // A third empire's guard steps aside at Peace, so the shot still reaches only the city; at War it takes the shot itself (#4531).
    const relation = (state: 'War' | 'Peace') => ({ ...view, players: [...view.players, { ...rival, id: 88, team: 88 }], units: [...view.units, { ...unit, id: 9997, owner: 88, pos: to }],
      diplomacy: { ...view.diplomacy!, legacy: false, relations: [{ a: view.team, b: 88, state }] } }) as unknown as typeof view;
    expect(advisorWhy(shot, relation('Peace'), undefined, unit, stub(100))).toBe(`${city.name} is at 1 population, so this shot only hits an enemy who moves in. A melee unit captures it by walking in.`);
    expect(advisorWhy(order, relation('Peace'), undefined, unit, stub(100))).toBe(`Walking in captures ${city.name}.`);
    expect(advisorWhy(shot, relation('War'), undefined, unit, stub(100))).toBe('This attack destroys the target.');
    // A War queued this turn opens before the attack, for its target and an ally it draws in; one that starts next turn doesn't.
    const queued = (against: number, starts: number) => { const v = relation('Peace'); return { ...v, diplomacy: { ...v.diplomacy!, relations: [{ a: view.team, b: 88, state: 'Peace', guarantee_until: 0 }],
      actions: [{ order: { type: 'DeclareWar', against, breach: false }, effective_turn: starts, cost: 0, blocked_reason: null, new_wars: against === 88 ? [] : [{ team: 88, enemy: view.team }] }] } } as unknown as typeof view; };
    for (const against of [88, 99]) for (const o of [shot, order]) {
      const declare: Order = { type: 'DeclareWar', against, breach: false };
      expect(advisorWhy(o, queued(against, view.turn), undefined, unit, stub(100), [declare])).toBe('This attack destroys the target.');
      expect(advisorWhy(o, queued(against, view.turn + 1), undefined, unit, stub(100), [declare])).toMatch(/walking in\.$|^Walking in/);
    }
    // A civilian inside defends nothing.
    const civilian = { ...view, units: [...view.units, { ...unit, id: 9997, owner: rival.id, pos: to, military: false }] } as typeof view;
    expect(advisorWhy(order, civilian, undefined, unit, stub(100))).toBe(`Walking in captures ${city.name}.`);
    // An ally's city goes home (#4135): walking in frees it, for a charge or a shot's alternative, and for the Celts too.
    const last = view.cities.length - 1;
    const ally = 77;
    view.players.push({ ...rival, id: ally, team: 77 });
    view.cities[last] = { ...view.cities[last], freed_for: ally };
    for (const faction of ['Rome', 'Celts'] as const) {
      const v = { ...view, players: view.players.map((p) => (p.id === view.me ? { ...p, faction } : p)) };
      expect(advisorWhy(order, v, undefined, unit, stub(100))).toBe(`Walking in frees ${city.name}.`);
      expect(advisorWhy(shot, v, undefined, unit, stub(100))).toBe(`${city.name} is at 1 population, so this shot only hits an enemy who moves in. A melee unit frees it by walking in.`);
    }
    view.players.pop();
    view.cities[last] = { ...view.cities[last], freed_for: null };
    // The Celts burn a city they take: the advisor says "sacks", as the forecast does (#2180).
    const celts = { ...view, players: view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Celts' as const } : p)) };
    celts.cities[celts.cities.length - 1] = { ...celts.cities[celts.cities.length - 1], founder: rival.id, original_capital: false };
    expect(advisorWhy(order, celts, undefined, unit, stub(100))).toBe(`Walking in sacks ${city.name}.`);
    expect(advisorWhy(shot, celts, undefined, unit, stub(100))).toBe(`${city.name} is at 1 population, so this shot only hits an enemy who moves in. A melee unit sacks it by walking in.`);
    const keep = { ...celts, rule_experiments: { faction_rules_off: ['celts_no_keep'] } };
    expect(advisorWhy(order, keep, undefined, unit, stub(100))).toBe(`Walking in captures ${city.name}.`);
    // An original capital cannot burn: the Celts capture it.
    celts.cities[celts.cities.length - 1] = { ...celts.cities[celts.cities.length - 1], original_capital: true };
    expect(advisorWhy(order, celts, undefined, unit, stub(100))).toBe(`Walking in captures ${city.name}.`);
  });

  it("names the faction's own Walls in the Walls lines, with no verb to agree (#2174)", async () => {
    const { view, city } = await opening();
    const upgrade: Order = { type: 'SetProduction', city: city.id, item: { kind: 'Building', building: 'UpgradeWalls' } };
    const damaged = { ...city, walls: true, walls_level: 2, walls_upgrades: 2, walls_hp: 60, walls_max_hp: 100 };
    const besieged = { ...damaged, detail: { ...damaged.detail!, walls_blocked: true } };
    const me = view.players.find((p) => p.id === view.me)!;
    const lines = () => [advisorWhy(upgrade, view, { ...damaged, walls_hp: 100 }), advisorWhy(upgrade, view, damaged), advisorWhy(upgrade, view, besieged)];
    me.faction = 'Switzerland';
    expect(lines()).toEqual([
      `Upgrade Alpine Redoubt adds +10% health to ${city.name}'s Alpine Redoubt.`,
      `This build repairs ${city.name}'s damaged Alpine Redoubt right away.`,
      `No Alpine Redoubt upgrade work can finish while ${city.name} is under attack. The build waits.`,
    ]);
    me.faction = 'Rome';
    expect(lines()[1]).toBe(`This build repairs ${city.name}'s damaged Castrum right away.`);
    me.faction = 'Athens';
    expect(lines()[1]).toBe(`This build repairs ${city.name}'s damaged Walls right away.`);
  });

  it('says why to move into your own undefended city at 0 health', async () => {
    const { view } = await opening();
    const unit = view.units.find((u) => u.owner === view.me && u.military && u.kind !== 'Scout')!;
    const to = neighbors(unit.pos)[0];
    view.cities.push({ ...view.cities[0], id: 9997, owner: view.me, pos: to, hp: 0, visible: true, name: 'Ostia', population: 3 });
    const order: Order = { type: 'MoveUnit', unit: unit.id, to };
    expect(advisorWhy(order, view, undefined, unit)).toBe('Each hit on Ostia now kills 1 population, down to 1. A unit inside takes the hits first.');
    view.cities.at(-1)!.population = 1;
    expect(advisorWhy(order, view, undefined, unit)).toBe('Ostia is undefended: an enemy melee unit can capture it. A unit inside defends it.');
    // An ally that freed the city may still guard it, so it isn't called undefended (#4531).
    const guarded = { ...view, units: [...view.units, { ...unit, id: 9997, owner: view.players.find((p) => p.team !== view.team)!.id, pos: to }] } as typeof view;
    guarded.diplomacy = { ...view.diplomacy!, legacy: false, relations: view.players.map((p) => ({ a: view.team, b: p.team, state: 'Alliance' })) } as unknown as typeof view.diplomacy;
    expect(advisorWhy(order, guarded, undefined, unit)).toBe('Guard Ostia.');
  });

  it('the first-run tour seed has a move in the AI\'s plan to teach', async () => {
    const client = new FixtureClient();
    await client.newGame(await client.standardSetup('424242', 'Athens', 'India', 'Ada', 'Bo'));
    const plan = JSON.parse(advisor_orders(JSON.stringify(client.view(0)))) as Order[];
    expect(plan.some((o) => o.type === 'MoveUnit' || o.type === 'MoveUnitPath')).toBe(true);
  });

  it('skips a planned move that needs a War declaration it does not teach', async () => {
    const { view, unit, plan, ctx } = await opening();
    const rival = view.players.find((p) => p.team !== view.team)!;
    // Not your own city: a rival at Peace never stands in it.
    const to = neighbors(unit.pos).find((h) => !view.cities.some((c) => hexEq(c.pos, h)))!;
    view.tiles[tileIndex(to, view.width, view.height)].owner = rival.id;
    const done: Order[] = [plan[0], plan[2]];
    const move: Order = { type: 'MoveUnit', unit: unit.id, to };
    const selected = (chosen: Order[]) => advisorSuggestion(ctx(done, { kind: 'unit', id: unit.id }, chosen), ['welcome'], []);
    const own = selected([plan[0], plan[2]]);
    expect(selected([{ type: 'DeclareWar', against: rival.team }, move])).toEqual(own);
    expect(selected([move])).not.toEqual(own);
    // Onto a peaceful rival's unit the right-click opens the Declare War dialog, so the move is still taught.
    view.diplomacy!.legacy = false;
    view.units.push({ ...unit, id: 9999, owner: rival.id, pos: to });
    expect(selected([{ type: 'DeclareWar', against: rival.team }, move])).not.toEqual(own);
  });
});

describe('research queue advice', () => {
  it('keeps the first queue lesson and its ring on the recommended path (#5018)', async () => {
    const { view, ctx } = await opening();
    const [a, b, c] = view.research.available.map((option) => option.tech);
    const techs = [b, c, a];
    const plan: Order[] = [{ type: 'SetResearchQueue', techs }];
    for (const touch of [false, true]) {
      const queued: TechId[] = [];
      const hint = () => advisorSuggestion({
        ...ctx(queued.length ? [{ type: 'SetResearchQueue', techs: queued }] : [], null, plan), techOpen: true, touch,
      }, ['welcome'], []);
      for (const tech of techs) {
        const card = hint()!;
        const step = card.steps[card.current];
        expect(card.id).toBe(queued.length === 1 ? 'researchQueue' : 'research');
        expect(step.target).toEqual({ kind: 'control', name: queued.length ? 'queueTech' : 'tech', value: tech });
        expect(step.instruction).toBe(`${touch ? 'Tap' : 'Click'} ${queued.length ? '+ on ' : ''}${TECH_NAME[tech]}${queued.length ? ' to queue it next' : ''}.`);
        queued.push(tech);
      }
      expect(hint()?.id).toBe('closeResearch');
    }
  });

  it('resumes the plan after research finishes and skips unavailable picks', async () => {
    const { view, ctx } = await opening();
    const [, b, c] = view.research.available.map((option) => option.tech);
    const plan: Order[] = [{ type: 'SetResearchQueue', techs: [b, 'AutonomousSystems', c] }];
    const drained = advisorSuggestion({ ...ctx([], null, plan), researchQueueDrained: true }, ['welcome'], []);
    expect(drained?.steps[1]).toMatchObject({ instruction: `Click ${TECH_NAME[b]} to research it next.`, target: { value: b } });
    const first = ctx([{ type: 'SetResearch', tech: b }], null, plan);
    const lesson = advisorSuggestion({ ...first, techOpen: true }, ['welcome'], []);
    expect(lesson?.steps[1]).toMatchObject({ instruction: `Click + on ${TECH_NAME[c]} to queue it next.`, target: { value: c } });
  });

  it('keeps the general queue lesson for a different choice, a finished plan or no plan', async () => {
    const { view, ctx } = await opening();
    const [a, b, c] = view.research.available.map((option) => option.tech);
    for (const plan of [[c, b], [b], []]) {
      const first = ctx([{ type: 'SetResearch', tech: b }], null, plan.length ? [{ type: 'SetResearchQueue', techs: plan }] : null);
      const lesson = advisorSuggestion({ ...first, techOpen: true }, ['welcome'], []);
      expect(lesson?.steps[1]).toMatchObject({ instruction: `Click + on ${TECH_NAME[a]} to queue it next.`, target: { value: a } });
    }
  });

  it('recommends the first three available technologies and advances after each is queued', async () => {
    const { view, ctx } = await opening();
    const techs = view.research.available.slice(0, 3).map((option) => option.tech);
    expect(techs).toHaveLength(3);
    const plan: Order[] = [{ type: 'SetResearchQueue', techs: [...techs, 'AutonomousSystems'] }];
    const names = techs.map((tech) => TECH_NAME[tech]);
    const expectedTitle = `Queue research: ${names.join(', then ')}`;
    const open = (orders: Order[] = []) => ({ ...ctx(orders, null, plan), techOpen: true });
    const seen = ['welcome', 'researchQueue'];
    const first = advisorSuggestion(open(), seen, []);
    expect(first).toMatchObject({ id: 'research', title: expectedTitle, why: advisorWhy({ type: 'SetResearch', tech: techs[0] }, view), current: 1 });
    expect(first?.steps).toEqual([
      { instruction: 'Click Research at the top.', key: 'T', target: { kind: 'control', name: 'research', value: undefined } },
      { instruction: `Click ${names[0]}.`, target: { kind: 'control', name: 'tech', value: techs[0] } },
      { instruction: `Click + on ${names[1]} to queue it next.`, target: { kind: 'control', name: 'queueTech', value: techs[1] } },
      { instruction: `Click + on ${names[2]} to queue it next.`, target: { kind: 'control', name: 'queueTech', value: techs[2] } },
    ]);
    expect(advisorSuggestion({ ...open(), touch: true }, seen, [])?.steps[2].instruction)
      .toBe(`Tap + on ${names[1]} to queue it next.`);
    const one = [{ type: 'SetResearchQueue' as const, techs: techs.slice(0, 1) }];
    expect(advisorSuggestion(open(one), seen, [])).toMatchObject({ id: 'research', title: expectedTitle, current: 2, about: { tech: techs[1] }, why: advisorWhy({ type: 'SetResearch', tech: techs[1] }, view) });
    const two = [{ type: 'SetResearchQueue' as const, techs: techs.slice(0, 2) }];
    expect(advisorSuggestion(open(two), seen, [])).toMatchObject({ id: 'research', current: 3 });
    expect(advisorSuggestion(open([{ type: 'SetResearchQueue', techs }]), seen, [])?.id).toBe('closeResearch');
    expect(advisorSuggestion(open(one), seen, ['research'])?.id).not.toBe('research');
    expect(advisorSuggestion(open([{ type: 'SetResearchQueue', techs: [techs[1]] }]), seen, [])?.id).not.toBe('research');
  });

  it('keeps the single-technology title, skips unavailable picks, and stays quiet while a saved queue runs', async () => {
    const { view, ctx } = await opening();
    const tech = view.research.available[0].tech;
    const plan: Order[] = [{ type: 'SetResearchQueue', techs: ['AutonomousSystems', tech] }];
    const s = advisorSuggestion({ ...ctx([], null, plan), techOpen: true }, ['welcome', 'researchQueue'], []);
    expect(s).toMatchObject({ id: 'research', title: `Research ${TECH_NAME[tech]}`, current: 1 });
    expect(s?.steps[1]).toEqual({ instruction: `Click ${TECH_NAME[tech]}.`, target: { kind: 'control', name: 'tech', value: tech } });
    view.research.queue = [tech];
    view.research.current = tech;
    expect(advisorSuggestion(ctx([], null, plan), ['welcome', 'researchQueue'], [])?.id).not.toBe('research');
    expect(advisorSuggestion({ ...ctx([], null, plan), researchQueueDrained: true }, ['welcome'], [])?.id).not.toBe('researchQueue');
  });

  it('teaches the queue once after the first pick or when completed research drains it', async () => {
    const { view, ctx } = await opening();
    const tech = view.research.available[0].tech;
    const nextTech = view.research.available[1].tech;
    const nextName = TECH_NAME[nextTech];
    const chosen: Order[] = [{ type: 'SetResearchQueue', techs: [tech] }];
    const lesson = advisorSuggestion({ ...ctx(chosen), techOpen: true }, ['welcome'], []);
    expect(lesson).toEqual({ id: 'researchQueue', title: 'Queue your research', acknowledge: true, current: 1,
      why: 'Queued technologies keep research moving. Clicking a later technology sets your path there; Shift+click or + adds to your queue.',
      steps: [{ instruction: 'Click Research at the top.', target: { kind: 'control', name: 'research', value: undefined } },
        { instruction: `Click + on ${nextName} to queue it next.`, target: { kind: 'control', name: 'queueTech', value: nextTech } }] });
    expect(advisorSuggestion({ ...ctx(chosen), techOpen: true, touch: true }, ['welcome'], [])?.steps[1])
      .toEqual({ instruction: `Tap + on ${nextName} to queue it next.`, target: { kind: 'control', name: 'queueTech', value: nextTech } });
    expect(advisorSuggestion({ ...ctx(chosen), techOpen: true }, ['welcome', 'researchQueue'], [])?.id).not.toBe('researchQueue');
    expect(advisorSuggestion({ ...ctx(chosen), techOpen: true }, ['welcome'], ['researchQueue'])?.id).not.toBe('researchQueue');
    expect(advisorSuggestion(ctx(), ['welcome'], [])?.id).not.toBe('researchQueue');
    view.turn = 2;
    expect(advisorSuggestion({ ...ctx(), researchQueueDrained: true }, ['welcome', 'report'], [])).toEqual({
      id: 'researchQueue', title: 'Queue your research', acknowledge: true, current: 0,
      why: 'Choose a technology to resume research.',
      steps: [{ instruction: 'Click Research at the top.', target: { kind: 'control', name: 'research', value: undefined } },
        { instruction: `Click ${TECH_NAME[tech]} to research it next.`, target: { kind: 'control', name: 'queueTech', value: tech } }],
    });
    expect(advisorSuggestion({ ...ctx(), researchQueueDrained: true }, ['welcome', 'report', 'researchQueue'], [])?.id).not.toBe('researchQueue');
    view.research.available = [view.research.available[0]];
    expect(advisorSuggestion({ ...ctx(chosen), techOpen: true }, ['welcome'], [])?.id).not.toBe('researchQueue');
    view.research.available = [];
    expect(advisorSuggestion({ ...ctx(), researchQueueDrained: true }, ['welcome', 'report'], [])?.id).not.toBe('researchQueue');
  });

  it('recommends a researchable later-era branch technology and skips prerequisite-locked ones', async () => {
    const { view, ctx } = await opening();
    const openClassical = {
      ...view.research.catalog.find((o) => o.tech === 'Mathematics')!,
      researchable: true,
      prerequisites: ['Writing', 'Irrigation'] as TechId[],
      missing_prerequisites: [] as TechId[],
      foundation_era: null,
      missing_foundations: [] as TechId[],
    };
    const lockedMedieval = {
      ...view.research.catalog.find((o) => o.tech === 'Feudalism')!,
      researchable: false,
      prerequisites: ['Mathematics', 'IronWorking'] as TechId[],
      missing_prerequisites: ['Mathematics', 'IronWorking'] as TechId[],
      foundation_era: 0,
      missing_foundations: ['Masonry'] as TechId[],
    };
    view.research.available = [openClassical];
    view.research.catalog = view.research.catalog.map((o) => o.tech === 'Mathematics' ? openClassical : o.tech === 'Feudalism' ? lockedMedieval : o);
    const plan: Order[] = [{ type: 'SetResearchQueue', techs: ['Feudalism', 'Mathematics'] }];
    const s = advisorSuggestion({ ...ctx([], null, plan), techOpen: true }, ['welcome', 'researchQueue'], []);
    expect(s).toMatchObject({ id: 'research', title: 'Research Mathematics', current: 1 });
    expect(s?.steps[1]).toEqual({ instruction: 'Click Mathematics.', target: { kind: 'control', name: 'tech', value: 'Mathematics' } });
  });

  it('does not compare your army with that of an empire you have not met', async () => {
    const { view, city, unit } = await opening();
    const [me, rival] = [view.players.find((p) => p.id === view.me)!, view.players.find((p) => p.team !== view.team)!];
    view.players = [{ ...me, army: 50 }, { ...rival, army: 90 }];
    view.units.push({ ...unit, id: 9001, owner: rival.id, pos: city.pos, military: true });
    const near = /^A foreign military unit is near one of your cities/;
    view.diplomacy = { ...view.diplomacy, met: [rival.team] };
    expect(advisorWhy({ type: 'SetResearch', tech: 'Masonry' }, view)).toMatch(near);
    view.diplomacy = { ...view.diplomacy, met: [], legacy: false, relations: [] };
    expect(advisorWhy({ type: 'SetResearch', tech: 'Masonry' }, view)).not.toMatch(near);
  });

  it('uses visible threat or a resource reveal only when the technology provides it', async () => {
    const { view, city, unit } = await opening();
    const rival = view.players.find((p) => p.team !== view.team)!;
    view.players = view.players.map((p) => p.id === rival.id ? { ...p, army: 100 } : p);
    view.diplomacy = { ...view.diplomacy, met: [rival.team] };
    view.units.push({ ...unit, id: 9001, owner: rival.id, pos: city.pos, military: true });
    expect(advisorWhy({ type: 'SetResearch', tech: 'Masonry' }, view)).toBe('A foreign military unit is near one of your cities: Masonry unlocks Walls.');
    expect(advisorWhy({ type: 'SetResearch', tech: 'IronWorking' }, view)).toBe('Iron Working shows Iron on the map.');
    view.units = view.units.filter((u) => u.id !== 9001);
    expect(advisorWhy({ type: 'SetResearch', tech: 'Masonry' }, view)).not.toMatch(/^A foreign military unit is near one of your cities/);
    view.players = view.players.map((p) => p.id === rival.id ? { ...p, era: view.research.era + 2 } : p);
    view.cities.push({ ...city, id: 9002, owner: rival.id });
    expect(advisorWhy({ type: 'SetResearch', tech: 'Masonry' }, view)).toBe('A rival is ahead in research: Masonry unlocks Walls.');
    view.players = view.players.map((p) => p.id === rival.id ? { ...p, era: view.research.era + 1 } : p);
    expect(advisorWhy({ type: 'SetResearch', tech: 'Masonry' }, view)).not.toMatch(/^A rival is ahead in research/);
  });
});

describe('only new things once the basics are known', () => {
  it('stops pointing at a routine unit move after a few turns of practice, but keeps builds, research and settlers', async () => {
    const { city, unit, plan, ctx, view } = await opening();
    const cityDone = [plan[0]];
    expect(practiceKind(plan[1], view)).toBe(unit.kind === 'Settler' ? null : 'move');
    if (unit.kind === 'Settler') return;
    expect(advisorSuggestion(ctx(cityDone), ['welcome'], [], { move: PRACTICE_TURNS - 1 })?.id).toBe(`unit:${unit.id}`);
    expect(advisorSuggestion(ctx(cityDone), ['welcome'], [], { move: PRACTICE_TURNS })?.id).not.toBe(`unit:${unit.id}`);
    const known = { move: PRACTICE_TURNS, fortify: PRACTICE_TURNS, skip: PRACTICE_TURNS, explore: PRACTICE_TURNS, endTurn: PRACTICE_TURNS };
    expect(advisorSuggestion(ctx(), ['welcome'], [], known)?.id).toBe(`city:${city.id}`);
    expect(advisorSuggestion({ ...ctx(cityDone), techOpen: true }, ['welcome'], [], known)?.id).toBe('research');
  });

  it('keeps attacks, settler moves and Found City as advice', async () => {
    const { view } = await opening();
    const own = view.units.find((u) => u.owner === view.me)!;
    const settler = { ...own, id: 9001, kind: 'Settler' as const, military: false };
    const rival = view.players.find((p) => p.id !== view.me && p.team !== view.team)!;
    const enemy = { ...own, id: 9002, owner: rival.id, pos: neighbors(own.pos)[1] };
    view.units.push(enemy);
    view.units.push(settler);
    expect(practiceKind({ type: 'MoveUnit', unit: settler.id, to: neighbors(settler.pos)[0] }, view)).toBeNull();
    expect(practiceKind({ type: 'FoundCity', unit: settler.id }, view)).toBeNull();
    expect(practiceKind({ type: 'RangedAttack', unit: own.id, target: enemy.pos }, view)).toBeNull();
    expect(practiceKind({ type: 'MoveUnit', unit: own.id, to: enemy.pos }, view)).toBeNull();
    expect(practiceKind({ type: 'SleepUnit', unit: own.id }, view)).toBe('fortify');
    expect(practiceKind({ type: 'SkipUnit', unit: own.id }, view)).toBe('skip');
  });

  it('stays quiet about End turn and Close Research once practised', async () => {
    const { view, plan, ctx } = await opening();
    const orders: Order[] = [plan[0], plan[2], ...view.units.filter((u) => u.owner === view.me).map((u) => ({ type: 'SkipUnit' as const, unit: u.id }))];
    expect(advisorSuggestion(ctx(orders), ['welcome'], [], { endTurn: PRACTICE_TURNS - 1 })?.id).toBe('endTurn');
    expect(advisorSuggestion(ctx(orders), ['welcome'], [], { endTurn: PRACTICE_TURNS })?.id).toBe('commandBar');
    expect(advisorSuggestion(ctx(orders), ['welcome', 'commandBar'], [], { endTurn: PRACTICE_TURNS })).toBeNull();
    const research: Order[] = [{ type: 'SetResearch', tech: view.research.available[0].tech }];
    expect(advisorSuggestion({ ...ctx(research), techOpen: true }, ['welcome'], [], { closeResearch: PRACTICE_TURNS })?.id).not.toBe('closeResearch');
  });
});

describe('deals in the AI\'s plan', () => {
  // Deals are optional (advisor review of PR 184): the advisor teaches no deal, so Gold in an offer, a
  // gift to another empire or closing borders in the plan changes nothing it suggests.
  it('makes no suggestion for Gold offers, gifts to a rival or closing borders', async () => {
    const { view, plan, ctx } = await opening();
    const rival = view.players.find((p) => p.team !== view.team)!;
    const deals: Order[] = [
      { type: 'ProposeTreaty', to: rival.team, kind: 'OpenBorders', gold: -40 },
      { type: 'GiveGold', to: rival.id, amount: 30 },
      { type: 'BreakTreaty', with: rival.team, agreement: 'OpenBorders' },
    ];
    for (const done of [[], plan.slice(0, 1), plan]) {
      const without = advisorSuggestion(ctx(done, null, plan), ['welcome'], []);
      const withDeals = advisorSuggestion(ctx(done, null, [...deals, ...plan]), ['welcome'], []);
      expect(withDeals).toEqual(without);
      expect(JSON.stringify(withDeals ?? {})).not.toMatch(/Open Borders|Give Gold|Close borders|ProposeTreaty|GiveGold|BreakTreaty/);
    }
    // With only deal orders in the plan, the advisor falls back to the basics, never to a deal.
    const only = advisorSuggestion(ctx([], null, deals), ['welcome'], []);
    expect(JSON.stringify(only ?? {})).not.toMatch(/Open Borders|Give Gold|Close borders/);
  });
});

describe('practice counting', () => {
  it('counts each routine once per turn, persists it, and can be reset', () => {
    const store = new Map<string, string>();
    vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) });
    useAdvisor.setState({ practice: {}, turnPractised: { kind: 'empty' } });
    const { practise } = useAdvisor.getState();
    practise(['move', 'move'], 3);
    practise(['move', 'skip'], 3);
    practise(['move'], 4);
    expect(useAdvisor.getState().practice).toEqual({ move: 2, skip: 1 });
    expect(readAdvisorPreferences().practice).toEqual({ move: 2, skip: 1 });
    practise(['move'], 5); practise(['move'], 6);
    expect(useAdvisor.getState().practice.move).toBe(PRACTICE_TURNS);
    useAdvisor.getState().resetPractice();
    expect(readAdvisorPreferences().practice).toEqual({});
    vi.unstubAllGlobals();
  });
});

it('remembers when each garrison was first seen and clears it on release', async () => {
  const { view, unit, city } = await opening();
  const store = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) });
  useAdvisor.setState({ locks: {} });
  const rival = view.players.find((p) => p.team !== view.team)!;
  unit.pos = city.pos;
  unit.occupation_lock = rival.id;
  view.turn = 10;
  const key = `${unit.id}:${rival.id}`;
  useAdvisor.getState().observeLocks(view);
  expect(readAdvisorPreferences().locks).toEqual({ [key]: 10 });
  view.turn = 19;
  useAdvisor.getState().observeLocks(view);
  expect(useAdvisor.getState().locks).toEqual({ [key]: 10 });
  unit.occupation_lock = null;
  useAdvisor.getState().observeLocks(view);
  expect(readAdvisorPreferences().locks).toEqual({});
  unit.occupation_lock = rival.id;
  useAdvisor.getState().observeLocks(view);
  expect(useAdvisor.getState().locks).toEqual({ [key]: 19 });
  useAdvisor.setState({ locks: {} });
  vi.unstubAllGlobals();
});

it('a Settler with no planned order still gets a card when moving is learned', async () => {
  const { view, plan, ctx } = await opening();
  const own = view.units.find((u) => u.owner === view.me)!;
  const settler = { ...own, id: 9101, kind: 'Settler' as const, military: false };
  view.units = [...view.units.filter((u) => u.owner !== view.me), settler];
  const s = advisorSuggestion({ ...ctx([plan[0], plan[2]]), plan: [] }, ['welcome'], [], { move: PRACTICE_TURNS });
  expect(s?.id).toBe(`unit:${settler.id}`);
});

it('never tells the player to skip: a planned skip falls back to an order card, and a Settler card holds without a Best spot', async () => {
  const { view, plan, unit, ctx } = await opening();
  const skipPlan: Order[] = [plan[0], { type: 'SkipUnit', unit: unit.id }, plan[2]];
  const garrison = advisorSuggestion(ctx([plan[0], plan[2]], null, skipPlan), ['welcome'], []);
  expect(garrison).toMatchObject({ id: `unit:${unit.id}`, why: 'Each unit needs an order this turn.' });
  expect(garrison?.title).toMatch(/^Give your .+ an order$/);
  expect(garrison?.steps[1]).toMatchObject({ target: { kind: 'control', name: 'fortify' } });
  // Skip practice is not what hides a planned skip's card.
  expect(advisorSuggestion(ctx([plan[0], plan[2]], null, skipPlan), ['welcome'], [], { skip: PRACTICE_TURNS })?.id).toBe(`unit:${unit.id}`);

  const settler = { ...unit, id: 9102, kind: 'Settler' as const, military: false };
  view.units = [...view.units.filter((u) => u.owner !== view.me), settler];
  const card = advisorSuggestion(ctx([plan[0], plan[2]], null, [plan[0], { type: 'SkipUnit', unit: settler.id }, plan[2]]), ['welcome'], []);
  expect(card).toMatchObject({ id: `unit:${settler.id}`, title: 'Move your Settler to a city site', why: 'A Settler founds a new city, and more cities grow your empire.',
    steps: [{ target: { kind: 'tile', hex: settler.pos } }, { instruction: 'Move your Settler to a safe city site and found a city there. If the map marks a Best spot, try that first.', target: null }] });
});

it('the Settler card never promises a Best spot marker, since the map shows none when no safe site is reachable', async () => {
  const { view, plan, unit, ctx } = await opening();
  const settler = { ...unit, id: 9103, kind: 'Settler' as const, military: false };
  view.units = [...view.units.filter((u) => u.owner !== view.me), settler];
  for (const p of [[plan[0], { type: 'SkipUnit', unit: settler.id } as Order, plan[2]], []]) {
    const step = advisorSuggestion(ctx([plan[0], plan[2]], null, p), ['welcome'], [])?.steps[1];
    expect(step?.target).toBeNull();
    expect(step?.instruction).toMatch(/^Move your Settler to a safe city site and found a city there\. If the map marks a Best spot/);
  }
});

it('skips doomed units in unitSuggestion and names the place when two units share a name (#1632 item 22)', async () => {
  const { view, city, unit, plan, ctx } = await opening();
  const doomedPos = neighbors(city.pos)[0]!;
  const doomedUnit = { ...unit, id: 9201, kind: 'Spearman' as const, military: true, hp: 5, pos: doomedPos };
  const safeUnit = { ...unit, id: 9202, kind: 'Spearman' as const, military: true, hp: 100, pos: city.pos };
  view.units = [...view.units.filter((u) => u.owner !== view.me), doomedUnit, safeUnit];

  const spy = vi.spyOn(cityFire, 'cityFireIsLethal').mockImplementation((_v, u) => u.id === doomedUnit.id);
  try {
    // Even when the doomed unit is selected and has a planned MoveUnit, unitSuggestion skips it and advises the surviving Spearman,
    // naming its place ("in <city>") because two own units share the name.
    const movePlan: Order[] = [
      plan[0],
      { type: 'MoveUnit', unit: doomedUnit.id, to: neighbors(doomedPos)[0]! },
      { type: 'MoveUnit', unit: safeUnit.id, to: neighbors(city.pos)[0]! },
      plan[2],
    ];
    const card = advisorSuggestion(ctx([plan[0], plan[2]], { kind: 'unit', id: doomedUnit.id }, movePlan), ['welcome', 'report', 'howToWin', 'rivers'], []);
    expect(card?.id).toBe(`unit:${safeUnit.id}`);
    expect(card?.title).toContain(`in ${city.name}`);
    expect(card?.steps[0].instruction).toContain(`in ${city.name}`);
  } finally {
    spy.mockRestore();
  }
});

it('names enemy units using the enemy owner faction rather than the viewer faction (#1946)', async () => {
  const seen = ['welcome', 'report', 'howToWin', 'rivers'];

  // Sparta attacking an Athenian Spearman (melee and ranged): enemy is "Spearman", not "Spartan Hoplite".
  const spartaClient = new FixtureClient();
  await spartaClient.newGame(await spartaClient.standardSetup('4545', 'Sparta', 'India', 'Ada', 'Bo'));
  const spartaView = spartaClient.view(0);
  const spartaCity = spartaView.cities.find((c) => c.owner === spartaView.me)!;
  const spartaOwn = spartaView.units.find((u) => u.owner === spartaView.me)!;
  const athensRival = spartaView.players.find((p) => p.team !== spartaView.team)!;
  athensRival.faction = 'Athens';
  const targetPos = neighbors(spartaOwn.pos)[0]!;
  const spartanMelee = { ...spartaOwn, id: 9301, kind: 'Spearman' as const, military: true };
  const spartanArcher = { ...spartaOwn, id: 9302, kind: 'Archer' as const, military: true, ranged: 10, range: 2 };
  const athenianSpearman = { ...spartaOwn, id: 9303, owner: athensRival.id, kind: 'Spearman' as const, military: true, pos: targetPos };
  const spartaBuild: Order = { type: 'SetProduction', city: spartaCity.id, item: spartaCity.detail!.options[0].item };
  const spartaTech: Order = { type: 'SetResearch', tech: spartaView.research.available[0].tech };

  spartaView.units = [spartanMelee, athenianSpearman];
  const spartaMeleeCard = advisorSuggestion(
    { view: spartaView, orders: [spartaBuild, spartaTech], selection: null, plan: [spartaBuild, { type: 'MoveUnit', unit: spartanMelee.id, to: targetPos }, spartaTech], humans: 1, touch: false },
    seen,
    [],
  );
  expect(spartaMeleeCard?.title).toBe('Attack with your Spartan Hoplite');
  expect(spartaMeleeCard?.steps[1].instruction).toContain('the Spearman.');
  expect(spartaMeleeCard?.steps[1].instruction).not.toContain('Spartan Hoplite');

  spartaView.units = [spartanArcher, athenianSpearman];
  const spartaRangedCard = advisorSuggestion(
    { view: spartaView, orders: [spartaBuild, spartaTech], selection: null, plan: [spartaBuild, { type: 'RangedAttack', unit: spartanArcher.id, target: targetPos }, spartaTech], humans: 1, touch: false },
    seen,
    [],
  );
  expect(spartaRangedCard?.steps[2].instruction).toBe('Click the Spearman.');
  expect(spartaRangedCard?.steps[2].instruction).not.toContain('Spartan Hoplite');

  // Reverse matchup: Athens attacking a Spartan Spearman (melee and ranged) names "Spartan Hoplite".
  const athensClient = new FixtureClient();
  await athensClient.newGame(await athensClient.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  const athensView = athensClient.view(0);
  const athensCity = athensView.cities.find((c) => c.owner === athensView.me)!;
  const athensOwn = athensView.units.find((u) => u.owner === athensView.me)!;
  const spartaRival = athensView.players.find((p) => p.team !== athensView.team)!;
  spartaRival.faction = 'Sparta';
  const reversePos = neighbors(athensOwn.pos)[0]!;
  const athensMelee = { ...athensOwn, id: 9304, kind: 'Spearman' as const, military: true };
  const athensArcher = { ...athensOwn, id: 9305, kind: 'Archer' as const, military: true, ranged: 10, range: 2 };
  const spartanSpearman = { ...athensOwn, id: 9306, owner: spartaRival.id, kind: 'Spearman' as const, military: true, pos: reversePos };
  const athensBuild: Order = { type: 'SetProduction', city: athensCity.id, item: athensCity.detail!.options[0].item };
  const athensTech: Order = { type: 'SetResearch', tech: athensView.research.available[0].tech };

  athensView.units = [athensMelee, spartanSpearman];
  const athensMeleeCard = advisorSuggestion(
    { view: athensView, orders: [athensBuild, athensTech], selection: null, plan: [athensBuild, { type: 'MoveUnit', unit: athensMelee.id, to: reversePos }, athensTech], humans: 1, touch: false },
    seen,
    [],
  );
  expect(athensMeleeCard?.title).toBe('Attack with your Spearman');
  expect(athensMeleeCard?.steps[1].instruction).toContain('the Spartan Hoplite.');

  athensView.units = [athensArcher, spartanSpearman];
  const athensRangedCard = advisorSuggestion(
    { view: athensView, orders: [athensBuild, athensTech], selection: null, plan: [athensBuild, { type: 'RangedAttack', unit: athensArcher.id, target: reversePos }, athensTech], humans: 1, touch: false },
    seen,
    [],
  );
  expect(athensRangedCard?.steps[2].instruction).toBe('Click the Spartan Hoplite.');
});

describe('turn-scoped advisor state & new-game resets', () => {
  it('ignores a browser-wide opt-out and remembers the switch separately for each game', async () => {
    const { view } = await opening();
    const store = new Map([[ADVISOR_KEY, JSON.stringify({
      gameKey: 'campaign:a', enabled: false, seen: ['welcome'], practice: { move: 3 },
    })]]);
    vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v) });
    const initial = useAdvisor.getState();
    try {
      const reload = () => useAdvisor.setState({ ...readAdvisorPreferences(), enabled: true, lastObservedTurn: null });
      const observe = (key: string | null, turn = 1) => {
        useAdvisor.getState().observeGame({ ...view, turn }, key);
        return useAdvisor.getState().enabled;
      };
      reload();
      expect(observe('campaign:a')).toBe(true);
      expect(useAdvisor.getState()).toMatchObject({ seen: ['welcome'], practice: { move: 3 } });
      useAdvisor.getState().setEnabled(false);
      expect(observe('campaign:b')).toBe(true);
      expect(observe('campaign:a', 3)).toBe(false);
      expect(observe('campaign:a', 1)).toBe(false);
      reload();
      expect(observe('campaign:a')).toBe(false);
      useAdvisor.getState().setEnabled(true);
      useAdvisor.setState({ tips: { gold: 1 }, locks: { old: 1 } });
      expect(observe(null)).toBe(true);
      expect(useAdvisor.getState()).toMatchObject({ tips: {}, locks: {} });
      useAdvisor.getState().setEnabled(false);
      expect(observe('online:room')).toBe(false);
      expect(observe('campaign:a')).toBe(true);
      expect(observe('online:room')).toBe(false);
      observe(null);
      useAdvisor.getState().setEnabled(false);
      expect(observe('campaign:c')).toBe(true);
    } finally {
      useAdvisor.setState(initial);
      vi.unstubAllGlobals();
    }
  });

  it('remembers “Only important tips” for one game, and waits for an online game’s id', async () => {
    const { view } = await opening();
    const store = new Map<string, string>();
    vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => store.set(k, v) });
    const initial = useAdvisor.getState();
    try {
      const reload = () => useAdvisor.setState({ ...readAdvisorPreferences(), enabled: true, importantOnly: false, lastObservedTurn: null });
      const observe = (key: string | null) => {
        useAdvisor.getState().observeGame({ ...view, turn: 1 }, key);
        return useAdvisor.getState().importantOnly;
      };
      reload();
      expect(observe('campaign:a')).toBe(false);
      useAdvisor.getState().setImportantOnly(true);
      expect(observe('campaign:b')).toBe(false);
      expect(observe('campaign:a')).toBe(true);
      reload();
      expect(observe('campaign:a')).toBe(true);
      useAdvisor.getState().setImportantOnly(false);
      reload();
      expect(observe('campaign:a')).toBe(false);
      observe(null);
      useAdvisor.getState().setImportantOnly(true);
      expect(observe('online:room')).toBe(true);
      observe('campaign:a');
      expect(observe('online:room')).toBe(true);
      expect(useAdvisor.getState().enabled).toBe(true);
    } finally {
      useAdvisor.setState(initial);
      vi.unstubAllGlobals();
    }
  });

  it('pairs skipped and practised items with their turn and expires them on other turns', () => {
    let scope = addTurnItems(EMPTY_TURN_SCOPE, 4, ['a', 'a']);
    expect(scope).toEqual({ kind: 'active', turn: 4, items: ['a'] });
    expect(itemsForTurn(scope, 4)).toEqual(['a']);
    expect(itemsForTurn(scope, 5)).toEqual([]);
    scope = addTurnItems(scope, 4, ['b']);
    expect(itemsForTurn(scope, 4)).toEqual(['a', 'b']);
    // Moving to a new turn replaces prior turn items atomically.
    scope = addTurnItems(scope, 5, ['c']);
    expect(scope).toEqual({ kind: 'active', turn: 5, items: ['c'] });
  });

  it('preserves occupation lock start when resuming the same game and clears per-game history when switching games on the same turn', async () => {
    const { view, unit, city } = await opening();
    const store = new Map<string, string>();
    vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) });
    try {
      const rival = view.players.find((p) => p.team !== view.team)!;
      view.diplomacy.relations = [{ ...view.diplomacy.relations[0], a: view.team, b: rival.team, state: 'War' as const, declarers: [view.team] }];
      unit.pos = city.pos;
      unit.occupation_lock = rival.id;
      const lockKey = `${unit.id}:${rival.id}`;

      useAdvisor.setState({ seen: [], tips: {}, locks: {}, discoveryTurn: -1, turnSkipped: EMPTY_TURN_SCOPE, turnPractised: EMPTY_TURN_SCOPE, gameKey: null, lastObservedTurn: null });
      useAdvisor.getState().observeGame({ ...view, turn: 10 }, 'campaign:c1');
      expect(useAdvisor.getState().locks).toEqual({ [lockKey]: 10 });
      expect(readAdvisorPreferences().gameKey).toBe('campaign:c1');

      // Resuming the same campaign on turn 19 (even after reload / fresh in-memory state) preserves turn 10 start.
      useAdvisor.setState({ ...readAdvisorPreferences(), lastObservedTurn: null });
      useAdvisor.getState().observeGame({ ...view, turn: 19 }, 'campaign:c1');
      expect(useAdvisor.getState().locks).toEqual({ [lockKey]: 10 });
      const { strategyTip } = await import('./advisorTips');
      expect(strategyTip({ ...view, turn: 19 }, {}, false, null, [], null, useAdvisor.getState().locks)?.id).not.toBe(`tip:garrison:${rival.id}`);

      // Reaching turn 20 triggers "Free your army" at the documented 10-turn mark.
      useAdvisor.getState().observeGame({ ...view, turn: 20 }, 'campaign:c1');
      expect(useAdvisor.getState().locks).toEqual({ [lockKey]: 10 });
      expect(strategyTip({ ...view, turn: 20 }, {}, false, null, [], null, useAdvisor.getState().locks)).toMatchObject({
        id: `tip:garrison:${rival.id}`,
        title: 'Free your army',
      });

      // Record tips, discoveryTurn, skips, and practice in campaign:c1 on turn 20.
      useAdvisor.getState().noteTip('gold', 20);
      useAdvisor.getState().markSeen('cities', 20);
      useAdvisor.getState().skip('city:1', 20);
      useAdvisor.getState().practise(['move'], 20);
      expect(useAdvisor.getState().tips).toEqual({ gold: 20, '#gold': 1 });
      expect(useAdvisor.getState().discoveryTurn).toBe(20);
      expect(itemsForTurn(useAdvisor.getState().turnSkipped, 20)).toEqual(['city:1']);
      expect(itemsForTurn(useAdvisor.getState().turnPractised, 20)).toEqual(['move']);

      // Switching to a different game on the SAME turn (turn 20 -> turn 20) clears tips, locks, discoveryTurn, and turn scopes.
      useAdvisor.getState().observeGame({ ...view, turn: 20 }, 'campaign:c2');
      expect(useAdvisor.getState().gameKey).toBe('campaign:c2');
      expect(useAdvisor.getState().tips).toEqual({});
      expect(readAdvisorPreferences().tips).toEqual({});
      expect(useAdvisor.getState().locks).toEqual({ [lockKey]: 20 });
      expect(useAdvisor.getState().discoveryTurn).toBe(-1);
      expect(useAdvisor.getState().turnSkipped).toEqual(EMPTY_TURN_SCOPE);
      expect(useAdvisor.getState().turnPractised).toEqual(EMPTY_TURN_SCOPE);

      // Turn regression within the same game also resets discoveryTurn and turn scopes.
      useAdvisor.getState().markSeen('mapYields', 20);
      useAdvisor.getState().skip('city:1', 20);
      useAdvisor.getState().practise(['skip'], 20);
      useAdvisor.getState().observeGame({ ...view, turn: 1 }, 'campaign:c2');
      expect(useAdvisor.getState().discoveryTurn).toBe(-1);
      expect(useAdvisor.getState().turnSkipped).toEqual(EMPTY_TURN_SCOPE);
      expect(useAdvisor.getState().turnPractised).toEqual(EMPTY_TURN_SCOPE);
    } finally {
      useAdvisor.setState({ locks: {}, tips: {}, gameKey: null, lastObservedTurn: null });
      vi.unstubAllGlobals();
    }
  });

  it('waits on map tiles and hidden map/unit controls while the full-screen workspace is open, but keeps open city-panel steps', async () => {
    const { city, unit, plan, ctx } = await opening();
    const open = ctx();
    // On turn 1 with nothing selected, welcome (about panning the map) and city/unit tile steps wait while the workspace covers the map;
    // Research (in the top bar) is still reachable and takes its place.
    const inWs = advisorSuggestion({ ...open, workspaceOpen: true }, [], []);
    expect(inWs?.id).toBe('research');
    expect(inWs?.steps[inWs.current]?.target).toEqual({ kind: 'control', name: 'research' });

    // Once research is chosen, with nothing selected and only unit/city map-tile steps left, no covered tile step shows.
    const researchOrder = plan.find((o) => o.type === 'SetResearch')!;
    const afterResearch = advisorSuggestion({ ...ctx([researchOrder]), workspaceOpen: true }, ['welcome', 'report', 'howToWin', 'researchQueue'], []);
    expect(afterResearch?.steps[afterResearch.current]?.target?.kind).not.toBe('tile');
    expect(afterResearch?.id).not.toBe(`unit:${unit.id}`);
    expect(afterResearch?.id).not.toBe(`city:${city.id}`);

    // With the city panel open beside Cities, step 1 targets a build button in the visible city panel and stays shown.
    const withCity = advisorSuggestion({ ...ctx([researchOrder], { kind: 'city', id: city.id }), workspaceOpen: true }, ['welcome', 'report', 'howToWin', 'researchQueue'], []);
    expect(withCity?.id).toBe(`city:${city.id}`);
    expect(withCity?.steps[withCity.current]?.target).toMatchObject({ kind: 'control', name: 'build' });

    // A Diplomacy-targeted suggestion (such as war weariness) stays active while the workspace is open (so Relations can ring the Empires tab).
    const rival = open.view.players.find((p) => p.team !== open.view.team)!;
    const wearyView = { ...open.view, diplomacy: { ...open.view.diplomacy, limited: { target: 3, memory: 20, gold_percent: 20, wars: [{ enemy: rival.team, mine: { total: 40, turns: 10, units: 0, cities: 0 }, theirs: { total: 0, turns: 0, units: 0, cities: 0 } }] } } };
    const inDiplomacy = advisorSuggestion({ ...ctx([researchOrder]), view: wearyView, workspaceOpen: true }, ['welcome', 'report', 'howToWin', 'researchQueue'], []);
    expect(inDiplomacy?.id).toBe('warWeariness');
    expect(inDiplomacy?.steps[inDiplomacy.current]?.target).toMatchObject({ kind: 'control', name: 'diplomacy', value: String(rival.team) });
  });
});

