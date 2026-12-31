import { expect, it, vi } from 'vitest';
import { pendingDecisions } from './turnFlow';
import type { PlayerView, WarFront } from './types';

// Whether a unit can found a city where it stands is the engine's answer: here a Settler on `q: 9` stands too close.
vi.mock('./settlement', async (load) => ({ ...await load<object>(), foundCityUnitBlocker: (_: unknown, u: { pos: { q: number } }) => (u.pos.q === 9 ? 'close' : null) }));

/** India (0) at War with Byzantium (1), which holds Agra, India's only city, and can impose Peace this turn. */
function world({ front = {}, units = [], human = false, offered = false }: { front?: Partial<WarFront>; units?: object[]; human?: boolean; offered?: boolean } = {}): PlayerView {
  return {
    me: 0, team: 0, turn: 69,
    players: [{ id: 0, team: 0, faction: 'India', name: 'Alice', alive: true, is_human: true }, { id: 1, team: 1, faction: 'Byzantium', name: 'AI 3', alive: true, is_human: human }],
    cities: [{ id: 5, name: 'Agra', owner: 1, occupied_from: 0, pos: { q: 9, r: 9 }, visible: true }], units, tiles: [], standings: [],
    research: { available: [{ tech: 'Writing' }], queue: [] }, economy: {},
    diplomacy: { relations: [{ a: 0, b: 1, state: 'War', effective_turn: 60 }], actions: [], queued: [], proposals: offered ? [{ id: 1, kind: 'Peace', from: 0, to: 1 }] : [],
      limited: { target: 3, memory: 20, gold_percent: 50, wars: [{ enemy: 1, mine: { total: 100 }, theirs: { total: 20 }, imposed_on: true, ...front }] } },
  } as unknown as PlayerView;
}
const local = (cities: number[] = []) => ({ humans: [0], orders: [[]], errors: [[]], siegeSeen: { 0: { turn: 69, cities } } });
const first = (o: Parameters<typeof world>[0], opened?: number[]) => pendingDecisions(world(o), [], [], local(opened))[0];
const unit = (kind: string, q = 1) => ({ id: 1, owner: 0, kind, military: kind === 'Spearman' || kind === 'Scout', pos: { q, r: 1 }, occupation_lock: null as number | null });

it('leads the turn with the occupied last city while an order could still save you (#4448)', () => {
  const leads = { kind: 'siege', id: 5, occupied: true };
  expect(first({ units: [unit('Spearman')] })).toMatchObject({ ...leads, label: expect.stringContaining('Your last city is occupied. The Byzantines may impose Peace this turn') });
  expect(first({ units: [unit('Settler')] })).toMatchObject(leads);
  expect(first({ human: true })).toMatchObject(leads);
  expect(first({ front: { imposed_on: false } })).toMatchObject(leads);
  // There is still time to move a Settler to a site.
  expect(first({ units: [unit('Settler', 9)], front: { imposed_on: false }, offered: true })).toMatchObject(leads);
  // Opened once this turn, it no longer leads.
  expect(first({ human: true }, [5])?.kind).toBe('research');
});

it('leaves the button as it was when no order of yours can help', () => {
  // An AI about to impose its terms signs nothing, a Scout can't fight, and a Settler too close to a city is too late.
  // A unit holding a captured city can't leave it or shoot.
  for (const o of [{}, { units: [{ ...unit('Spearman'), occupation_lock: 2 }] }, { units: [unit('Settler', 9)] }, { front: { imposed_on: false, ends_turn: 69 } }, { front: { imposed_on: false }, offered: true }])
    expect(first(o)?.kind).not.toBe('siege');
  expect(pendingDecisions(world({ units: [unit('Scout')] }), [], [], local()).some((d) => d.kind === 'siege')).toBe(false);
});
