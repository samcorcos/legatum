// Deals (rules 61): the pure helpers, the order lines and the turn report lines.
import { describe, expect, it } from 'vitest';
import {
  bordersOpen,
  canGiftTo,
  clampDealGold,
  clampDealGpt,
  clampDealResource,
  eligibleTeamRecipients,
  freeExportableResource,
  freeGold,
  freeGpt,
  giftRecipient,
  goldForViewer,
  gptForViewer,
  incomingOfferHeadline,
  mutuallyRevealedResources,
  offerGoldForecast,
  offerGptForecast,
  offerResourcesForecast,
  sentOfferGold,
  theirExportableResource,
  withDealTerms,
} from './deals';
import { describeOrder } from './orders';
import { canEnter, endsOffers, sameDiplomaticAction } from './diplomacy';
import { diplomacySpends } from './ui/CostChip';
import { formatEvents, type ReportContext } from './format';
import type { DiplomaticAction, Event, PeaceProposal, PlayerView } from './types';

const view = (gold: number, open: [number, number][] = [], gpt = 15) => ({
  team: 0, me: 0, economy: { gold, gold_per_turn: { total: gpt, parts: [] } }, players: [{ id: 0, team: 0 }, { id: 1, team: 1 }, { id: 2, team: 2 }],
  courier_halls: [],
  diplomacy: { deals: true, open_borders: open, legacy: false,
    relations: [{ a: 0, b: 1, state: 'Peace' }, { a: 0, b: 2, state: 'Peace' }] },
}) as unknown as PlayerView;

it('shows food terms from the correct side and drops a removed shipment', () => {
  const order = { type: 'ProposeTreaty', to: 1, kind: 'Trade' } as const;
  expect(withDealTerms({ ...order, food_per_turn: -7 }, 0)).toEqual(order);
  expect(withDealTerms(order, 0, 0, [], 1200)).toEqual({ ...order, food_per_turn: 999 });
  expect(incomingOfferHeadline('Sparta', { kind: 'Trade', gold: 20, food_per_turn: -3 }))
    .toBe('Sparta offers 20 Gold for 3 Food a turn for 30 turns');
  expect(sentOfferGold({ food_per_turn: -3 })).toBe('You ask them for 3 Food a turn for 30 turns.');
});

it('reserves suspended outgoing payments without subtracting live transfers twice', () => {
  const v = view(50, [], 20);
  // Both roads look open; the view says the one to 2 is cut (#3695).
  v.diplomacy.commercial_partners = [1, 2];
  v.diplomacy.blocked_partners = [2];
  v.diplomacy.gpt_deals = [
    { from: 0, to: 1, gold_per_turn: 5, turns_left: 10 },
    { from: 0, to: 2, gold_per_turn: 6, turns_left: 10 },
    { from: 2, to: 0, gold_per_turn: 3, turns_left: 10 },
  ];
  expect(freeGpt(v, [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold_per_turn: 4 }])).toBe(10);
  // A deal that runs by a road we have not seen is already in the income.
  v.diplomacy.commercial_partners = [];
  v.diplomacy.blocked_partners = [];
  expect(freeGpt(v, [])).toBe(20);
  // But an offer is checked by the roads you know, so the core's cap holds.
  v.diplomacy.offer_gpt_cap = 7;
  expect(freeGpt(v, [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold_per_turn: 4 }])).toBe(3);
  expect(offerGptForecast(v, 8, [])?.error).toBe('You have 7 Gold a turn to spare, so offer at most 7.');
  v.diplomacy.offer_gpt_cap = 90;
  expect(freeGpt(v, [])).toBe(20);
});

it('describes both sides of queued shipments and recurring payments', () => {
  const v = view(50);
  v.diplomacy.actions = [];
  v.players[1].faction = 'Sparta';
  v.turn = 3;
  const line = describeOrder({ type: 'ProposeTreaty', to: 1, kind: 'Trade', food_per_turn: -3,
    gold_per_turn: 4, resources: [{ resource: 'Iron', amount: 1 }] }, v);
  expect(line).toContain('4 Gold a turn for 30 turns');
  expect(line).toContain('1 Iron for 30 turns');
  expect(line).toContain('ask them for 3 Food a turn for 30 turns');
});

describe('deal Gold', () => {
  it('clamps to whole Gold within 999 either way, and drops 0 from the order', () => {
    expect(clampDealGold(1500)).toBe(999);
    expect(clampDealGold(-1500)).toBe(-999);
    expect(clampDealGold(12.7)).toBe(12);
    expect(clampDealGold(NaN)).toBe(0);
    expect(withDealTerms({ type: 'ProposeTreaty', to: 1, kind: 'Peace' }, 40, 0)).toEqual({ type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: 40 });
    expect(withDealTerms({ type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: 40 }, 0, 0)).toEqual({ type: 'ProposeTreaty', to: 1, kind: 'Peace' });
  });

  it('forecasts who pays, when, and from which treasury', () => {
    expect(offerGoldForecast(view(120), 0, [])).toBeNull();
    expect(offerGoldForecast(view(120), 40, [])).toEqual({ tone: 'cost', text: 'You pay 40 Gold when they accept.' });
    // Gifts already queued come out of the same treasury.
    expect(offerGoldForecast(view(120), 40, [{ type: 'GiveGold', to: 1, amount: 100 }])).toEqual({
      tone: 'cost', text: 'You pay 40 Gold when they accept.', error: 'You have 20 Gold, so offer at most 20.' });
    // So is Gold promised in another queued offer.
    expect(offerGoldForecast(view(120), 40, [{ type: 'ProposeTreaty', to: 2, kind: 'OpenBorders', gold: 100 }])?.error).toBe('You have 20 Gold, so offer at most 20.');
    expect(freeGold(view(120), [{ type: 'ProposeTreaty', to: 2, kind: 'OpenBorders', gold: -100 }, { type: 'GiveGold', to: 1, amount: 30 }])).toBe(90);
    expect(offerGoldForecast(view(120), -40, [])).toEqual({ tone: 'gain', text: 'They pay you 40 Gold when they accept.' });
  });

  it('names an incoming offer by its Gold, from the reader’s side', () => {
    const p = { from: 1, kind: 'Peace' as const };
    expect(incomingOfferHeadline('Sparta', { ...p, gold: 40 })).toBe('Sparta offers Peace and 40 Gold');
    expect(incomingOfferHeadline('Sparta', { ...p, gold: -40 })).toBe('Sparta asks 40 Gold for Peace');
    expect(incomingOfferHeadline('Mongols', { ...p, gold: 40 })).toBe('The Mongols offer Peace and 40 Gold');
    expect(incomingOfferHeadline('Rome & Sparta', { ...p, gold: -40 })).toBe('Rome and Sparta ask 40 Gold for Peace');
    expect(incomingOfferHeadline('Sparta', { kind: 'Alliance' })).toBe('Sparta offers an Alliance');
    expect(incomingOfferHeadline('Sparta', { kind: 'OpenBorders', gold: -5 })).toBe('Sparta asks 5 Gold for Open Borders');
    expect(goldForViewer(view(0), { ...p, gold: 40 })).toBe(40);
    expect(goldForViewer(view(0), { from: 0, gold: 40 })).toBe(-40);
    expect(sentOfferGold({ gold: 40 })).toBe('You pay 40 Gold if they accept.');
    expect(sentOfferGold({ gold: -40 })).toBe('You ask them for 40 Gold.');
    expect(sentOfferGold({})).toBeNull();
  });

  it('treats the same treaty with other Gold as the same offer; closing borders ends no offer', () => {
    expect(sameDiplomaticAction({ type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: 40 }, { type: 'ProposeTreaty', to: 1, kind: 'Peace' })).toBe(true);
    expect(sameDiplomaticAction({ type: 'ProposeTreaty', to: 1, kind: 'Peace' }, { type: 'ProposeTreaty', to: 1, kind: 'OpenBorders' })).toBe(false);
    expect(endsOffers({ type: 'BreakTreaty', with: 1, agreement: 'OpenBorders' })).toBe(false);
    expect(endsOffers({ type: 'BreakTreaty', with: 1, agreement: 'Security' })).toBe(true);
  });
});

describe('Accept chip after-state', () => {
  it('counts down from the Gold the turn\'s other orders leave free, not the raw treasury', () => {
    const accept = { order: { type: 'RespondToProposal', proposal: 7, accept: true }, cost: 50 } as unknown as DiplomaticAction;
    const v = { ...view(370), diplomacy: { ...view(370).diplomacy, proposals: [{ id: 7, from: 1, kind: 'Trade', gold: -50 }] } } as unknown as PlayerView;
    expect(diplomacySpends(accept, v)).toEqual([{ unit: 'Gold', amount: 50, from: 370, to: 320 }]);
    // 140 Gold already promised elsewhere this turn comes off first, as in the top bar.
    expect(diplomacySpends(accept, v, [{ type: 'GiveGold', to: 2, amount: 140 }])).toEqual([{ unit: 'Gold', amount: 50, from: 230, to: 180 }]);
    // Short of the price: the chip runs into debt instead of showing a positive balance.
    expect(diplomacySpends(accept, v, [{ type: 'GiveGold', to: 2, amount: 340 }])[0]).toMatchObject({ from: 30, to: -20 });
  });
});

describe('Open Borders passage', () => {
  it('lets the viewer’s units into the land of an empire it has Open Borders with, not into its cities', () => {
    const v = view(0, [[0, 1]]);
    expect(bordersOpen(v, 1)).toBe(true);
    expect(bordersOpen(v, 2)).toBe(false);
    expect(canEnter(v, 'Spearman', 1)).toBe(true);
    expect(canEnter(v, 'Spearman', 2)).toBe(false);
    expect(canEnter(v, 'Spearman', 1, true)).toBe(false);
  });
});

describe('report lines', () => {
  const ctx = { me: 0, teamId: 0, team: [0], empireName: (t: number) => ['Rome', 'Sparta', 'Egypt'][t],
    playerName: (p: number) => ['Rome', 'Sparta', 'Egypt'][p], cityPos: () => undefined } as unknown as ReportContext;
  const proposal = (gold: number): PeaceProposal => ({ id: 3, from: 1, to: 0, proposer: 1, kind: 'OpenBorders', created_turn: 4, respond_by: 6, relation_version: 0, gold });
  const texts = (events: Event[]) => formatEvents(events, ctx).map((l) => l.text);

  it('a deal payment says what it paid for', () => {
    const lines = texts([
      { type: 'ProposalAccepted', proposal: proposal(-40), effective_turn: 6 },
      { type: 'GoldGiven', from: 0, to: 1, amount: 40 },
      { type: 'BordersOpened', a: 0, b: 1, effective_turn: 6 },
    ]);
    expect(lines.some((t) => /You gave .*Sparta 40 Gold for Open Borders/.test(t))).toBe(true);
    expect(lines, lines.join(' | ')).toContain('Open Borders with Sparta begin.');
    expect(formatEvents([{ type: 'BordersOpened', a: 0, b: 1, effective_turn: 6 }], ctx)[0].treaty).toBe('OpenBorders');
  });

  it('identifies a one-sided Trade payment in the report', () => {
    const lines = texts([
      { type: 'ProposalAccepted', proposal: { ...proposal(-100), kind: 'Trade' }, effective_turn: 6 },
      { type: 'GoldGiven', from: 0, to: 1, amount: 100 },
    ]);
    expect(lines.some((t) => t.includes('100 Gold for a Trade deal'))).toBe(true);
  });

  it('a plain gift says nothing about a deal; a closed border names who closed it', () => {
    const lines = texts([
      { type: 'GoldGiven', from: 1, to: 0, amount: 25 },
      { type: 'BordersClosed', a: 0, b: 1, effective_turn: 9, reason: 'Sparta closed the borders' },
    ]);
    expect(lines.some((t) => /gave you 25 Gold$/.test(t))).toBe(true);
    expect(lines).toContain('Sparta closed the borders.');
    expect(texts([{ type: 'BordersClosed', a: 0, b: 1, effective_turn: 9, reason: 'They went to War' }])).toEqual(['Open Borders with Sparta end: War.']);
  });

  it('an offer that arrives with Gold says so', () => {
    const lines = texts([{ type: 'ProposalCreated', proposal: proposal(-40) }]);
    expect(lines[0]).toContain('they ask 40 Gold');
  });

  it('never says "they" for both sides of an offer between two other empires', () => {
    const [line] = texts([{ type: 'ProposalCreated', proposal: { ...proposal(-40), from: 1, to: 2 } }]);
    expect(line).toMatch(/ · Sparta asks 40 Gold · answer due by turn \d+$/);
    const [mongols] = texts([{ type: 'ProposalCreated', proposal: { ...proposal(40), from: 2, to: 1 } }]);
    expect(mongols).toMatch(/ offers? 40 Gold · answer due by turn \d+$/);
  });
});

describe('deal Gold per turn (GPT)', () => {
  it('clamps GPT within 999 either way and serializes non-zero gold_per_turn cleanly', () => {
    expect(clampDealGpt(1500)).toBe(999);
    expect(clampDealGpt(-1500)).toBe(-999);
    expect(clampDealGpt(7.9)).toBe(7);
    expect(withDealTerms({ type: 'ProposeTreaty', to: 1, kind: 'Peace' }, 0, 10)).toEqual({
      type: 'ProposeTreaty', to: 1, kind: 'Peace', gold_per_turn: 10,
    });
    expect(withDealTerms({ type: 'ProposeTreaty', to: 1, kind: 'Peace' }, 50, -8)).toEqual({
      type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: 50, gold_per_turn: -8,
    });
    expect(withDealTerms({ type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: 50, gold_per_turn: 10 }, 0, 0)).toEqual({
      type: 'ProposeTreaty', to: 1, kind: 'Peace',
    });
  });

  it('forecasts GPT against positive net GPT solvency cap and tracks queued GPT', () => {
    expect(offerGptForecast(view(120, [], 10), 0, [])).toBeNull();
    expect(offerGptForecast(view(120, [], 10), 6, [])).toEqual({
      tone: 'cost', text: 'You pay 6 Gold a turn for 30 turns (180 total). You have 10 Gold a turn to spare.',
    });
    // Over the cap the error alone says what is spare: a table that shows both never says it twice.
    expect(offerGptForecast(view(120, [], 10), 12, [])).toEqual({
      tone: 'cost', text: 'You pay 12 Gold a turn for 30 turns (360 total).', error: 'You have 10 Gold a turn to spare, so offer at most 10.',
    });
    expect(offerGptForecast(view(120, [], 0), 5, [])?.error).toBe(
      'You have no spare Gold income to promise.',
    );
    expect(freeGpt(view(120, [], 10), [{ type: 'ProposeTreaty', to: 2, kind: 'OpenBorders', gold_per_turn: 6 }])).toBe(4);
    expect(offerGptForecast(view(120, [], 10), -8, [])).toEqual({
      tone: 'gain', text: 'They pay you 8 Gold a turn for 30 turns (240 total).',
    });
  });

  it('formats incoming and sent offer headlines with GPT terms', () => {
    expect(incomingOfferHeadline('Sparta', { kind: 'Peace', gold_per_turn: 10 })).toBe('Sparta offers Peace and 10 Gold a turn for 30 turns');
    expect(incomingOfferHeadline('Sparta', { kind: 'Peace', gold_per_turn: -10 })).toBe('Sparta asks 10 Gold a turn for 30 turns for Peace');
    expect(incomingOfferHeadline('Sparta', { kind: 'Peace', gold: 50, gold_per_turn: 5 })).toBe('Sparta offers Peace and 50 Gold and 5 Gold a turn for 30 turns');
    expect(gptForViewer(view(0), { from: 1, gold_per_turn: 10 })).toBe(10);
    expect(gptForViewer(view(0), { from: 0, gold_per_turn: 10 })).toBe(-10);
    expect(sentOfferGold({ gold_per_turn: 5 })).toBe('You pay 5 Gold a turn for 30 turns if they accept.');
    expect(sentOfferGold({ gold_per_turn: -5 })).toBe('You ask them for 5 Gold a turn for 30 turns.');
    expect(incomingOfferHeadline('Sparta', {
      kind: 'Trade',
      gold_per_turn: -5,
      resources: [{ resource: 'Iron', amount: 1 }],
    })).toBe('Sparta offers 1 Iron for 30 turns for 5 Gold a turn for 30 turns');
    expect(incomingOfferHeadline('Sparta', { kind: 'Trade', gold: 50 })).toBe('Sparta offers 50 Gold');
  });
});

describe('strategic resource leases', () => {
  const spareView = () => ({
    team: 0,
    me: 0,
    economy: { gold: 100, gold_per_turn: { total: 12, parts: [] } },
    players: [
      { id: 0, team: 0, alive: true },
      { id: 1, team: 1, alive: true },
      { id: 2, team: 2, alive: true },
    ],
    courier_halls: [],
    diplomacy: {
      deals: true,
      open_borders: [],
      legacy: false,
      relations: [{ a: 0, b: 1, state: 'Peace' }, { a: 0, b: 2, state: 'Peace' }],
      spare_supply: {
        0: { Iron: 2, Niter: 1 },
        1: { Iron: 0, Niter: 3 },
        2: { Iron: 1 },
      },
    },
  }) as unknown as PlayerView;

  it('clamps resource amounts and serializes non-zero resource terms cleanly', () => {
    expect(clampDealResource(150)).toBe(99);
    expect(clampDealResource(-150)).toBe(-99);
    expect(clampDealResource(2.8)).toBe(2);
    expect(withDealTerms({ type: 'ProposeTreaty', to: 1, kind: 'Trade' }, -45, 0, [{ resource: 'Iron', amount: 1 }])).toEqual({
      type: 'ProposeTreaty',
      to: 1,
      kind: 'Trade',
      gold: -45,
      resources: [{ resource: 'Iron', amount: 1 }],
    });
    expect(withDealTerms({ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 1 }] }, 0, 0, [{ resource: 'Iron', amount: 0 }])).toEqual({
      type: 'ProposeTreaty',
      to: 1,
      kind: 'Trade',
    });
  });

  it('tracks mutually revealed resources, free spare capacity, and forecasts cap errors', () => {
    const v = spareView();
    expect(mutuallyRevealedResources(v, 1)).toEqual(['Iron', 'Niter']);
    expect(mutuallyRevealedResources(v, 2)).toEqual(['Iron']);
    expect(theirExportableResource(v, 1, 'Niter')).toBe(3);
    expect(freeExportableResource(v, [], 'Iron')).toBe(2);
    expect(
      freeExportableResource(
        v,
        [{ type: 'ProposeTreaty', to: 2, kind: 'Trade', resources: [{ resource: 'Iron', amount: 1 }] }],
        'Iron',
      ),
    ).toBe(1);

    expect(offerResourcesForecast(v, 1, [{ resource: 'Iron', amount: 1 }], [])).toEqual([
      { tone: 'cost', text: 'You supply 1 Iron for 30 turns. You have 2 spare.' },
    ]);
    expect(offerResourcesForecast(v, 1, [{ resource: 'Iron', amount: 3 }], [])[0]?.error).toBe(
      'You have 2 spare Iron, so offer at most 2.',
    );
    expect(offerResourcesForecast(v, 1, [{ resource: 'Niter', amount: -2 }], [])).toEqual([
      { tone: 'gain', text: 'They supply 2 Niter for 30 turns.' },
    ]);
    expect(offerResourcesForecast(v, 1, [{ resource: 'Niter', amount: -5 }], [])[0]?.error).toBe(
      'They have 3 spare Niter, so ask for at most 3.',
    );
  });

  it('subtracts open outgoing proposals from free spare and checks multi-seat team single-recipient rules', () => {
    const teamView = {
      team: 0,
      me: 0,
      economy: { gold: 100, gold_per_turn: { total: 12, parts: [] } },
      players: [
        { id: 0, team: 0, alive: true },
        { id: 1, team: 1, alive: true },
        { id: 2, team: 1, alive: true },
      ],
      courier_halls: [],
      diplomacy: {
        deals: true,
        open_borders: [],
        legacy: false,
        relations: [{ a: 0, b: 1, state: 'Peace' }],
        proposals: [
          {
            id: 7,
            kind: 'Trade',
            from: 0,
            to: 2,
            proposer: 0,
            created_turn: 5,
            respond_by: 7,
            relation_version: 0,
            resources: [{ resource: 'Iron', amount: 1 }],
          },
        ],
        spare_supply: {
          0: { Iron: 1 },
          // Seat 1 only knows Iron (1 spare); seat 2 only knows Niter (2 spare).
          1: { Iron: 1 },
          2: { Niter: 2 },
        },
      },
    } as unknown as PlayerView;

    // 1 spare Iron already pledged in an open outgoing proposal -> 0 free.
    expect(freeExportableResource(teamView, [], 'Iron')).toBe(0);
    expect(offerResourcesForecast(teamView, 1, [{ resource: 'Iron', amount: 1 }], [])[0]?.error).toBe(
      'Your spare Iron is already pledged in an open offer.',
    );

    // Seat 2's Niter is exposed even though seat 1 has not revealed Niter.
    expect(mutuallyRevealedResources(teamView, 1)).toEqual(['Iron', 'Niter']);
    expect(theirExportableResource(teamView, 1, 'Niter')).toBe(2);

    // A bundle asking for both Iron (only seat 1) and Niter (only seat 2) fails core's single-recipient rule.
    const bundleForecasts = offerResourcesForecast(
      teamView,
      1,
      [{ resource: 'Iron', amount: -1 }, { resource: 'Niter', amount: -1 }],
      [],
    );
    expect(bundleForecasts.some((f) => f.error?.includes('No single empire on that team'))).toBe(true);

    // Positive-term renewal credit must also bind to the same single recipient (Astra #3):
    // seller has 0 ordinary Oil spare, 1 Oil renewal credit only for teammate 1, while only
    // teammate 2 holds spare Iron. Offering +1 Oil / -1 Iron has no valid single recipient.
    const splitRenewalView = {
      team: 0,
      me: 0,
      players: [
        { id: 0, team: 0, alive: true, faction: 'Rome' },
        { id: 1, team: 1, alive: true, faction: 'Sparta' },
        { id: 2, team: 1, alive: true, faction: 'Athens' },
      ],
      diplomacy: {
        deals: true,
        commercial_partners: [1, 2],
        proposals: [],
        spare_supply: {
          0: { Oil: 0, Iron: 0 },
          1: { Oil: 0, Iron: 0 },
          2: { Oil: 0, Iron: 1 },
        },
        renewable_export_credit: {
          1: { Oil: 1 },
        },
      },
    } as unknown as PlayerView;
    expect(
      eligibleTeamRecipients(splitRenewalView, 1, [
        { resource: 'Oil', amount: 1 },
        { resource: 'Iron', amount: -1 },
      ]),
    ).toHaveLength(0);
    const splitForecasts = offerResourcesForecast(
      splitRenewalView,
      1,
      [{ resource: 'Oil', amount: 1 }, { resource: 'Iron', amount: -1 }],
      [],
    );
    expect(splitForecasts.some((f) => f.error?.includes('No single empire on that team'))).toBe(true);

    // Renewal forecast explicitly states replacement when seller has 0 ordinary spare (Opus #2).
    const renewOnlyView = {
      team: 0,
      me: 0,
      players: [
        { id: 0, team: 0, alive: true, faction: 'Germany' },
        { id: 1, team: 1, alive: true, faction: 'Switzerland' },
      ],
      diplomacy: {
        deals: true,
        commercial_partners: [1],
        proposals: [],
        spare_supply: { 0: { Oil: 0 }, 1: { Oil: 0 } },
        renewable_import_spare: { 1: { Oil: 2 } },
      },
    } as unknown as PlayerView;
    const renewForecasts = offerResourcesForecast(renewOnlyView, 1, [{ resource: 'Oil', amount: -2 }], []);
    expect(renewForecasts[0]?.text).toContain('replaces your expiring lease; no extra Oil now');

    // Multi-member team replacement disclosure evaluates ONLY candidates eligible for the full
    // bundle (Astra R2 #1): A has 0 ordinary Oil, 2 renewable Oil, 1 Iron; B has 1 ordinary Oil, 0 Iron.
    const teamEligibleRenewal = {
      team: 0,
      me: 0,
      players: [
        { id: 0, team: 0, alive: true, faction: 'Germany' },
        { id: 1, team: 1, alive: true, faction: 'Switzerland' },
        { id: 2, team: 1, alive: true, faction: 'Sparta' },
      ],
      diplomacy: {
        deals: true,
        commercial_partners: [1, 2],
        proposals: [],
        spare_supply: {
          0: { Oil: 0, Iron: 0 },
          1: { Oil: 0, Iron: 1 },
          2: { Oil: 1, Iron: 0 },
        },
        renewable_import_spare: {
          1: { Oil: 2 },
        },
      },
    } as unknown as PlayerView;
    // Requesting -2 Oil (even without Iron): only player 1 can supply 2, so replacement is 2/2.
    const twoOil = offerResourcesForecast(teamEligibleRenewal, 1, [{ resource: 'Oil', amount: -2 }], []);
    expect(twoOil[0]?.text).toContain('replaces your expiring lease; no extra Oil now');
    // Requesting -2 Oil and -1 Iron: only player 1 qualifies, so replacement is 2/2.
    const oilAndIron = offerResourcesForecast(
      teamEligibleRenewal,
      1,
      [{ resource: 'Oil', amount: -2 }, { resource: 'Iron', amount: -1 }],
      [],
    );
    expect(oilAndIron[0]?.text).toContain('replaces your expiring lease; no extra Oil now');
    // Requesting -1 Oil: both 1 (replaces 1) and 2 (adds 1) qualify -> discloses depending on who accepts.
    const oneOilAmbiguous = offerResourcesForecast(teamEligibleRenewal, 1, [{ resource: 'Oil', amount: -1 }], []);
    expect(oneOilAmbiguous[0]?.text).toContain('up to 1 replaces your expiring lease depending on who accepts');
  });

  it('selects a living Gold-using recipient on a mixed Inca team and blocks gifts from or to pure Inca', () => {
    const mixed = {
      team: 0,
      me: 0,
      economy: { gold: 100, gold_per_turn: { total: 10, parts: [] } },
      players: [
        { id: 0, team: 0, faction: 'Rome', alive: true },
        { id: 1, team: 1, faction: 'Inca', alive: true },
        { id: 2, team: 1, faction: 'Switzerland', alive: true },
        { id: 3, team: 2, faction: 'Inca', alive: true },
      ],
      diplomacy: {
        deals: true,
        met: [1, 2],
        relations: [
          { a: 0, b: 1, state: 'Peace' },
          { a: 0, b: 2, state: 'Peace' },
        ],
      },
    } as unknown as PlayerView;
    expect(giftRecipient(mixed, 1)).toBe(2);
    expect(canGiftTo(mixed, 1)).toBe(true);
    expect(giftRecipient(mixed, 2)).toBeNull();
    expect(canGiftTo(mixed, 2)).toBe(false);
    // When the viewer is Inca, no Gold gift is allowed.
    const incaViewer = { ...mixed, me: 3, team: 2 } as unknown as PlayerView;
    expect(canGiftTo(incaViewer, 1)).toBe(false);
  });
});
