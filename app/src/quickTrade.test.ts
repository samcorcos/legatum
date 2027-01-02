import { describe, expect, it } from 'vitest';
import type { DealQuoteCapabilities, QueryResult } from './client';
import { ROAD_REQUIRED } from './deals';
import { aiDealTargetForTerms, buildQuickTradeRows, buildResourceTradeRows, buyableResources, canQuoteDeal, dealPrice, type DealQuoteClient } from './quickTrade';
import type { DealSuggestion, Order, PlayerView, ResourceTerm, TreatyKind } from './types';
import { priceSummary } from './ui/dealQuotes';

const ALL_CAPS: DealQuoteCapabilities = { deals: true, gpt: true, trade: true, teammates: true };

function quoteClient(
  fn: (
    from: number,
    to: number,
    kind: TreatyKind,
    gpt?: number,
    resources?: readonly ResourceTerm[],
    food?: number,
    retry?: boolean,
  ) => DealSuggestion | QueryResult<DealSuggestion>,
  caps: Partial<DealQuoteCapabilities> = {},
): DealQuoteClient {
  const fullCaps: DealQuoteCapabilities = { ...ALL_CAPS, ...caps };
  return {
    dealQuoteCapabilities: () => fullCaps,
    dealQuote: (from, to, kind, gpt = 0, resources = [], food = 0, retry = false) => {
      const res = fn(from, to, kind, gpt, resources, food, retry);
      return 'status' in res ? res : { status: 'done', value: res };
    },
  };
}

function makeView(gold = 100): PlayerView {
  return {
    me: 0,
    team: 0,
    turn: 10,
    finished: false,
    economy: { gold, gold_per_turn: { total: 10 } },
    players: [
      { id: 0, team: 0, name: 'Ada', faction: 'India', alive: true, is_human: true },
      { id: 1, team: 1, name: 'Bo', faction: 'Byzantium', alive: true, is_human: false },
      { id: 2, team: 2, name: 'Cy', faction: 'Athens', alive: true, is_human: false },
    ],
    standings: [
      { team: 0, vp: 0 },
      { team: 1, vp: 0 },
      { team: 2, vp: 0 },
    ],
    diplomacy: {
      deals: true,
      legacy: false,
      met: [0, 1, 2],
      open_borders: [],
      proposals: [],
      queued: [],
      relations: [
        { a: 0, b: 1, state: 'Peace' },
        { a: 0, b: 2, state: 'Peace' },
      ],
      actions: [
        { order: { type: 'ProposeTreaty', to: 1, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: null },
        { order: { type: 'ProposeTreaty', to: 1, kind: 'Alliance' }, effective_turn: 11, cost: 0, blocked_reason: null },
        { order: { type: 'ProposeTreaty', to: 2, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: null },
        { order: { type: 'ProposeTreaty', to: 2, kind: 'Alliance' }, effective_turn: 11, cost: 0, blocked_reason: null },
      ],
    },
  } as unknown as PlayerView;
}

it('prices Food against a connected AI teammate and keeps a fallback for diplomacy', () => {
  const view = makeView();
  view.players[2].team = 1;
  view.diplomacy.commercial_partners = [2];
  expect(aiDealTargetForTerms(view, 1, [])?.id).toBe(2);
  view.diplomacy.commercial_partners = [];
  expect(aiDealTargetForTerms(view, 1, [])?.id).toBe(1);
});

it('Limited wars: quotes no Gold for a Peace that settles occupied cities', () => {
  const view = makeView();
  view.diplomacy.relations[0].state = 'War';
  view.diplomacy.actions = [{ order: { type: 'ProposeTreaty', to: 1, kind: 'Peace' }, effective_turn: 11, cost: 0, blocked_reason: null }] as never;
  const client = quoteClient(() => ({ acceptable: true, gold: -42, affordable: true }));
  const row = () => buildQuickTradeRows(view, [], client, 'buy', 'Peace').find((r) => r.team === 1)!;
  expect(row()).toMatchObject({ status: 'willing', gold: -42 });
  view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0, wars: [{ enemy: 1, cities: [{ city: 9, name: 'Bern', legal: 1, holder: 0, points: 1 }] }] } as never;
  expect(row()).toMatchObject({ status: 'unavailable', gold: null, reason: 'Choose who keeps each city.', canOpenDeal: true });
  expect(priceSummary(row()).headline).toBe('Settles cities');
  expect(priceSummary({ ...row(), settlesCities: undefined, reason: ROAD_REQUIRED }).headline).toBe('Not now');
  view.cities = [];
  const sent = { type: 'ProposeSettlement', to: 1, cities: [9] } as never;
  expect(buildQuickTradeRows(view, [sent], client, 'buy', 'Peace').find((r) => r.team === 1)).toMatchObject({ status: 'queued', queuedOrder: sent });
});

it('asks the connected teammate for paid Alliance and Open Borders prices, and guards older hosts without teammates support', () => {
  const view = makeView();
  view.players[2].team = 1;
  view.diplomacy.commercial_partners = [2];
  const client = quoteClient((_from, to) => ({
    acceptable: to === 2, gold: 10, affordable: true,
  }));
  for (const kind of ['Alliance', 'OpenBorders'] as const) {
    expect(dealPrice(client, view, [], 1, kind)).toBe(10);
    const rows = buildQuickTradeRows(view, [], client, 'buy', kind);
    expect(rows.find((r) => r.team === 1)?.status).toBe('willing');
  }

  // Older host (`teammates: false`): never queries the secondary seat and never reports a false refusal.
  const asked: number[] = [];
  const oldHost = quoteClient((_from, to) => {
    asked.push(to);
    return { acceptable: false, gold: 0, affordable: false };
  }, { teammates: false });
  for (const kind of ['Alliance', 'OpenBorders'] as const) {
    expect(dealPrice(oldHost, view, [], 1, kind)).toBeNull();
    const row = buildQuickTradeRows(view, [], oldHost, 'buy', kind).find((r) => r.team === 1);
    expect(row).toMatchObject({ status: 'no_quotes', reason: 'Live quotes unavailable here.', canOpenDeal: true });
  }
  expect(asked).toEqual([]);
});

describe('buildQuickTradeRows target-specific replacement budget', () => {
  it('allows an affordable replacement offer to the same empire by excluding the replaced order commitment', () => {
    const view = makeView(100);
    const orders: Order[] = [
      { type: 'ProposeTreaty', to: 1, kind: 'OpenBorders', gold: 80 },
    ];
    const client = quoteClient((_from, to, kind) => {
      if (to === 1 && kind === 'Alliance') return { acceptable: true, gold: 50, affordable: true };
      return { acceptable: false, gold: 0, affordable: false };
    });

    const rows = buildQuickTradeRows(view, orders, client, 'buy', 'Alliance');
    const row1 = rows.find((r) => r.team === 1)!;
    expect(row1.status).toBe('willing');
    expect(row1.gold).toBe(50);
    expect(row1.canQuickOffer).toBe(true);
    expect(row1.reason).toBeNull();
    expect(row1.replaces).toContain('Open Borders');
  });

  it('still subtracts queued Gold commitments to other empires and non-replaced gifts', () => {
    const view = makeView(100);
    const orders: Order[] = [
      { type: 'ProposeTreaty', to: 1, kind: 'OpenBorders', gold: 80 },
      { type: 'ProposeTreaty', to: 2, kind: 'OpenBorders', gold: 60 },
    ];
    const client = quoteClient((_from, to, kind) => {
      if (to === 1 && kind === 'Alliance') return { acceptable: true, gold: 50, affordable: true };
      return { acceptable: false, gold: 0, affordable: false };
    });

    // Replacing team 1's 80-Gold offer leaves 100 - 60 = 40 Gold (team 2's offer stays).
    const rows = buildQuickTradeRows(view, orders, client, 'buy', 'Alliance');
    const row1 = rows.find((r) => r.team === 1)!;
    expect(row1.status).toBe('unaffordable');
    expect(row1.canQuickOffer).toBe(false);
    expect(row1.reason).toBe('Need 10 more Gold (you have 40).');

    // A queued GiveGold is not replaced by queueDiplomacy, so it remains subtracted.
    const withGift: Order[] = [
      { type: 'ProposeTreaty', to: 1, kind: 'OpenBorders', gold: 80 },
      { type: 'GiveGold', to: 1, amount: 70 },
    ];
    const giftRow = buildQuickTradeRows(view, withGift, client, 'buy', 'Alliance').find((r) => r.team === 1)!;
    expect(giftRow.status).toBe('unaffordable');
    expect(giftRow.reason).toBe('Need 20 more Gold (you have 30).');
  });
});

describe('canQuoteDeal', () => {
  it('reads dealQuoteCapabilities().deals cleanly for local and online clients', () => {
    expect(canQuoteDeal(null)).toBe(false);
    expect(canQuoteDeal(undefined)).toBe(false);
    expect(canQuoteDeal({ dealQuoteCapabilities: () => ALL_CAPS })).toBe(true);
    expect(canQuoteDeal({ dealQuoteCapabilities: () => ({ ...ALL_CAPS, deals: false }) })).toBe(false);
  });
});

describe('buildResourceTradeRows unavailable quotes', () => {
  it('maps unavailable quotes to no_quotes (not refused) across sell/buy and lump/gpt modes', () => {
    const base = makeView(100);
    const view: PlayerView = {
      ...base,
      economy: { ...base.economy, gold: 100, gold_per_turn: { total: 10 } },
      diplomacy: {
        ...base.diplomacy,
        spare_supply: {
          0: { Iron: 20 },
          1: { Iron: 20 },
        },
        actions: [
          ...base.diplomacy.actions,
          { order: { type: 'ProposeTreaty', to: 1, kind: 'Trade' }, effective_turn: 11, cost: 0, blocked_reason: null },
        ],
      },
    } as unknown as PlayerView;
    const client = quoteClient(() => ({ acceptable: false, gold: 0, affordable: false, unavailable: true }));

    for (const side of ['sell', 'buy'] as const) {
      for (const paymentMode of ['lump', 'gpt'] as const) {
        const rows = buildResourceTradeRows(view, [], client, side, 'Iron', paymentMode);
        const row = rows.find((r) => r.team === 1)!;
        expect(row, `${side}/${paymentMode}`).toBeTruthy();
        expect(row.status, `${side}/${paymentMode}`).toBe('no_quotes');
        expect(row.canQuickOffer, `${side}/${paymentMode}`).toBe(false);
        expect(row.canOpenDeal, `${side}/${paymentMode}`).toBe(true);
        expect(row.reason, `${side}/${paymentMode}`).toBe('Live resource quotes unavailable here.');
      }
    }
  });
});

describe('buildResourceTradeRows without a road', () => {
  const client = quoteClient(() => ({ acceptable: true, gold: 0, affordable: true }));
  const roadless = (partners: number[]): PlayerView => {
    const view = makeView();
    view.diplomacy.commercial_partners = partners;
    // Empire 1 has revealed Iron; empire 2 has not.
    view.diplomacy.spare_supply = { 0: { Iron: 40 }, 1: { Iron: 20 } };
    return view;
  };
  const reasonFor = (view: PlayerView, side: 'sell' | 'buy', team: number) =>
    buildResourceTradeRows(view, [], client, side, 'Iron', 'lump').find((r) => r.team === team)?.reason;

  it('blames the missing road, and the technology only when it is really missing', () => {
    const view = roadless([]);
    expect(reasonFor(view, 'sell', 1)).toBe(ROAD_REQUIRED);
    expect(reasonFor(view, 'sell', 2)).toBe('They have not revealed Iron yet.');
  });

  it('says At War before the missing road', () => {
    const view = roadless([]);
    view.diplomacy.relations[0].state = 'War';
    expect(reasonFor(view, 'sell', 1)).toBe('At War: make Peace first.');
  });

  it('keeps a seller without a road in the list, with no offer to send', () => {
    const view = roadless([]);
    expect(buyableResources(view)).toEqual(['Iron']);
    const rows = buildResourceTradeRows(view, [], client, 'buy', 'Iron', 'lump');
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ team: 1, status: 'unavailable', theirSpare: 20, reason: ROAD_REQUIRED, canQuickOffer: false, canOpenDeal: false });
  });

  it('says At War before a missing technology', () => {
    const view = roadless([]);
    view.diplomacy.relations[1].state = 'War';
    expect(reasonFor(view, 'sell', 2)).toBe('At War: make Peace first.');
  });

  it('asks for a road to the right teammate when ours reaches only one without the resource', () => {
    const view = roadless([2]);
    view.players[2].team = 1;
    const why = 'You need a road to their teammate who can trade Iron.';
    expect(reasonFor(view, 'sell', 1)).toBe(why);
    expect(buyableResources(view)).toEqual(['Iron']);
    const [row] = buildResourceTradeRows(view, [], client, 'buy', 'Iron', 'lump');
    expect(row).toMatchObject({ reason: why, canQuickOffer: false, canOpenDeal: false });
  });

  it('asks an online host about a secondary AI teammate when it advertises deal_quote_teammates, and falls back safely for older hosts', () => {
    const view = roadless([2]);
    view.players[2].team = 1;
    view.diplomacy.spare_supply = { 0: { Iron: 40 }, 2: { Iron: 20 } };
    const asked: number[] = [];
    // Older host (null / teammates: false): never asks the secondary seat, keeps Change terms open.
    const oldHost = quoteClient((_from, to, _kind, gpt = 0) => {
      asked.push(to);
      return { acceptable: true, gold: -40 - gpt * 24, affordable: true };
    }, { teammates: false });
    for (const oldClient of [null, oldHost] as const) {
      for (const side of ['sell', 'buy'] as const) for (const mode of ['lump', 'gpt'] as const) {
        const row = buildResourceTradeRows(view, [], oldClient, side, 'Iron', mode).find((r) => r.team === 1);
        expect(row).toMatchObject({ status: 'no_quotes', reason: 'Live resource quotes unavailable here.', canQuickOffer: false, canOpenDeal: true });
      }
    }
    expect(asked).toEqual([]);
    // Newer host advertising `deal_quote_teammates`: prices the secondary AI teammate just like a local engine.
    for (const side of ['sell', 'buy'] as const) for (const mode of ['lump', 'gpt'] as const) {
      const onlineClient = quoteClient((_from, to, _kind, gpt = 0) => {
        asked.push(to);
        return { acceptable: true, gold: (side === 'sell' ? -40 : 40) - gpt * 24, affordable: true };
      });
      const localClient = quoteClient((_from, to, _kind, gpt = 0) => {
        expect(to).toBe(2);
        return { acceptable: true, gold: (side === 'sell' ? -40 : 40) - gpt * 24, affordable: true };
      });
      const onlineRow = buildResourceTradeRows(view, [], onlineClient, side, 'Iron', mode).find((r) => r.team === 1);
      const localRow = buildResourceTradeRows(view, [], localClient, side, 'Iron', mode).find((r) => r.team === 1);
      expect(onlineRow).toEqual(localRow);
      expect(onlineRow?.status).toBe('willing');
    }
    expect(asked.length).toBeGreaterThan(0);
    expect(asked.every((id) => id === 2)).toBe(true);
  });
});

describe('Quick deals quantities', () => {
  it('quotes the whole amount to one eligible seller and keeps smaller sellers visible', () => {
    const view = makeView();
    view.players.push({ ...view.players[1], id: 3 });
    view.diplomacy.spare_supply = { 0: { Coal: 0 }, 1: { Coal: 10 }, 2: { Coal: 20 }, 3: { Coal: 40 } };
    const seen: number[] = [];
    const rows = buildResourceTradeRows(view, [], quoteClient((_, to, kind, gpt, terms) => {
      seen.push(to);
      expect([kind, gpt, terms]).toEqual(['Trade', 0, [{ resource: 'Coal', amount: -30 }]]);
      return { acceptable: true, gold: 72, affordable: true };
    }), 'buy', 'Coal', 'lump', 30);
    expect(seen).toEqual([3]);
    expect(rows[0]).toMatchObject({ team: 1, gold: 72, canQuickOffer: true });
    expect(rows[1]).toMatchObject({ team: 2, reason: 'They have only 20 Coal free.', canQuickOffer: false });
  });

  it('uses the connected Food limit per seat, including every Gold-a-turn probe', () => {
    const view = makeView();
    view.players.push({ ...view.players[1], id: 3 });
    view.diplomacy.commercial_partners = [1, 2, 3];
    view.diplomacy.exportable_food = [[1, 1], [2, 2], [3, 5]];
    const rows = buildResourceTradeRows(view, [], quoteClient((_, to, kind, gpt = 0, terms, food) => {
      expect([to, kind, terms, food]).toEqual([3, 'Trade', [], 4]);
      return { acceptable: true, gold: -80 - gpt * 24, affordable: true };
    }), 'sell', 'Food', 'gpt', 4);
    expect(rows[0]).toMatchObject({ team: 1, gpt: -3, canQuickOffer: true });
    expect(rows[1]).toMatchObject({ team: 2, reason: 'You can supply up to 2 Food a turn.', canQuickOffer: false });
    const onlineOld = buildResourceTradeRows(view, [], quoteClient(() => {
      throw Error('Older host cannot quote a secondary seat');
    }, { teammates: false }), 'sell', 'Food', 'lump', 4);
    expect(onlineOld.find((r) => r.team === 1)).toMatchObject({ status: 'no_quotes', canOpenDeal: true });
    const onlineNew = buildResourceTradeRows(view, [], quoteClient((_, to, _kind, gpt = 0, terms, food) => {
      expect([to, terms, food]).toEqual([3, [], 4]);
      return { acceptable: true, gold: -80 - gpt * 24, affordable: true };
    }), 'sell', 'Food', 'gpt', 4);
    expect(onlineNew[0]).toEqual(rows[0]);
  });

  it('allows barter but never quotes Gold when either empire uses none', () => {
    for (const id of [0, 1]) {
      const view = makeView();
      view.players[id].faction = 'Inca';
      view.diplomacy.met = [0, 1];
      const [row] = buildResourceTradeRows(view, [], quoteClient(() => { throw Error('Gold quote'); }), 'buy', 'Food', 'lump');
      expect(row).toMatchObject({ gold: null, canOpenDeal: true, canQuickOffer: false });
      expect(row.reason).toContain('no Gold');
    }
  });
});
