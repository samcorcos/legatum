// A Limited wars front laid over a checked-in save, for the peace table: a war two empires have fought to a standstill, with
// each side in some of the other's cities. Only the save's text is edited; the engine loads it like any other game.
interface City { id: number; name: string; owner: number; occupied_from?: number; pos: { q: number; r: number } }
interface Save {
  setup: { deals?: boolean; width?: number; rule_experiments?: Record<string, unknown>; players: { is_human: boolean }[] };
  turn: number; players: { gold: number }[]; cities: Record<string, City>; map: { width?: number; roaded?: boolean; tiles: { city?: number; owner?: number; road?: number }[] };
  units: Record<string, { owner: number; pos: { q: number; r: number } }>;
  diplomacy: { relations: { a: number; b: number; state: string; war_id: number | null; declarers: number[]; effective_turn: number; guarantee_until: number; security: unknown }[]; next_war_id: number; contacts: [number, number][]; proposals: unknown[]; next_proposal_id: number; limited?: unknown };
}
export interface Front {
  /** The player whose seat is played, and the one at War with it (each its own team). */
  me: number; enemy: number;
  /** Cities each side's army holds of the other's. */
  held?: number[]; lost?: number[];
  since?: number; unitsLost?: { mine: number; theirs: number };
  /** Conquest points you already carry. */
  conquests?: number;
  /** Turn the War's announced end falls on. */
  ends?: number;
  names?: Record<number, string>;
  edit?(save: Save): void;
}

/** Opens the engine's own text. Its 64-bit numbers don't fit a JavaScript number, so they travel as marked strings. */
const open = (game: string) => JSON.parse(game.replace(/([:[,]\s*)(\d{16,})(?=\s*[,\]}])/g, '$1"#$2"')) as Save;
const pack = (s: Save) => JSON.stringify(s).replace(/"#(\d{16,})"/g, '$1');

/** The game with this front laid over it. */
export function withFront(game: string, { me, enemy, held = [], lost = [], since, unitsLost = { mine: 4, theirs: 9 }, conquests = 0, ends, names = {}, edit }: Front): string {
  const s = open(game);
  s.setup.rule_experiments = { ...s.setup.rule_experiments, limited_wars: true };
  const begun = since ?? s.turn - 24;
  const [a, b] = me < enemy ? [me, enemy] : [enemy, me];
  const r = s.diplomacy.relations.find((x) => x.a === a && x.b === b)!;
  Object.assign(r, { state: 'War', war_id: r.war_id ?? s.diplomacy.next_war_id++, declarers: [enemy], effective_turn: begun, guarantee_until: 0, security: null });
  if (!s.diplomacy.contacts.some(([x, y]) => x === a && y === b)) s.diplomacy.contacts.push([a, b]);
  s.diplomacy.contacts.sort(([p, q], [x, y]) => p - x || q - y);
  s.diplomacy.proposals = [];
  const pair = (mine: number, theirs: number) => (me < enemy ? [mine, theirs] : [theirs, mine]);
  s.diplomacy.limited = {
    tolls: [{ a, b, since: begun, units_lost: pair(unitsLost.mine, unitsLost.theirs), cities_destroyed: [0, 0], ...(ends ? { countdown: { ends_turn: ends, tired: enemy,
      held: [...held.map((city) => ({ city, legal: enemy, holder: me })), ...lost.map((city) => ({ city, legal: me, holder: enemy }))].sort((x, y) => x.city - y.city) } } : {}) }],
    ...(conquests ? { conquests: [{ team: me, turn: s.turn - 6, points: conquests }] } : {}),
  };
  for (const [ids, holder, legal] of [[held, me, enemy], [lost, enemy, me]] as const) for (const id of ids) {
    const c = s.cities[id]!;
    Object.assign(c, { owner: holder, occupied_from: legal });
    for (const t of s.map.tiles) if (t.city === id) t.owner = holder;
    for (const [key, u] of Object.entries(s.units)) if (u.owner !== holder && u.pos.q === c.pos.q && u.pos.r === c.pos.r) delete s.units[key];
  }
  for (const [id, name] of Object.entries(names)) s.cities[id]!.name = name;
  edit?.(s);
  return pack(s);
}

/** India's war with Sparta on turn 119: two Spartan cities taken, one Indian city lost. */
export const INDIA_SPARTA: Front = { me: 2, enemy: 7, held: [10, 18], lost: [9], since: 104, unitsLost: { mine: 3, theirs: 10 }, names: { 2: 'Pataliputra', 9: 'Mathura', 10: 'Amyclae', 18: 'Mantinea', 25: 'Kashi', 29: 'Ujjain', 23: 'Tegea' } };

/** Neighbours in the engine's order: a road tile's bits name the ones it links to. */
const DIRS = [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]] as const;
/** The game with Gold trades on, some Gold, and a road from one city to another, so goods can move. */
export function withTrade(game: string, { me, from, to, gold }: { me: number; from: number; to: number; gold: number }): string {
  const s = open(game);
  s.setup.deals = true;
  s.players[me]!.gold = gold;
  s.map.roaded = true;
  const width = s.setup.width!, tile = (p: { q: number; r: number }) => s.map.tiles[p.r * width + p.q + Math.floor(p.r / 2)]!;
  const away = (p: { q: number; r: number }) => { const t = s.cities[to]!.pos, q = p.q - t.q, r = p.r - t.r; return Math.max(Math.abs(q), Math.abs(r), Math.abs(q + r)); };
  let at = s.cities[from]!.pos;
  while (away(at)) {
    const d = DIRS.findIndex(([q, r]) => away({ q: at.q + q, r: at.r + r }) < away(at)), next = { q: at.q + DIRS[d]![0], r: at.r + DIRS[d]![1] };
    tile(at).road = (tile(at).road ?? 64) | (1 << d);
    tile(next).road = (tile(next).road ?? 64) | (1 << ((d + 3) % 6));
    at = next;
  }
  return pack(s);
}
