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
  /** Cities' worth of conquest points you already carry: 4 each. */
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
    ...(conquests ? { conquests: [{ team: me, turn: s.turn - 6, points: 400 * conquests, cities: 400 * conquests, weight: 100 }] } : {}),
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

const GERMAN = ['Dresden', 'Munich', 'Hamburg', 'Cologne', 'Leipzig', 'Essen', 'Frankfurt', 'Stuttgart', 'Bremen', 'Dortmund', 'Nuremberg', 'Berlin'];
export const PAY_WAR = { winner: 2, loser: 4, kept: 12, turn: 119 } as const;
/** India's war with Germany near its announced end, for the peace table with payments: Germany has lost all its cities but one,
 *  and has coal, iron, niter and some Gold. `seat` plays the winner or the loser. City ids are 4 and 12, then the others' in order. */
export function paymentWar(game: string, { seat = 'winner', held = 8, free = 1, lost = [], known = false, gold = 340, conquests = 0, ends = PAY_WAR.turn + 12, edit }: {
  seat?: 'winner' | 'loser'; held?: number; /** Cities Germany still has, and whether India has seen them. */ free?: number; known?: boolean; /** Indian cities Germany holds. */ lost?: number[];
  gold?: number; conquests?: number; ends?: number; edit?(s: Save, held: number[]): void;
} = {}): { game: string; held: number[]; free: number[] } {
  const { winner, loser } = PAY_WAR, s = open(game);
  // Its towns come from its neighbours, who keep their capitals.
  const towns = [12, 4, 14, 24, 28, 15, 27, 3, 19, 26, 16, 17, 20, 10, 18, 23], taken = towns.slice(0, held);
  // The last ones lie out of India's sight.
  const left = known ? towns.slice(held, held + free) : towns.slice(11, 11 + free), pool = [...taken, ...left];
  pool.forEach((id, i) => {
    const c = s.cities[id]!;
    for (const [key, u] of Object.entries(s.units)) if (u.owner !== loser && u.pos.q === c.pos.q && u.pos.r === c.pos.r) delete s.units[key];
    Object.assign(c, { owner: loser, founder: loser, name: i < held ? GERMAN[i] ?? c.name : GERMAN[GERMAN.length - 1 - (i - held)] });
    for (const t of s.map.tiles) if (t.city === id) t.owner = loser;
  });
  s.setup.deals = true;
  const width = s.setup.width!, at = (p: { q: number; r: number }) => p.r * width + p.q + Math.floor(p.r / 2);
  const both = [winner, loser].map((p) => s.players[p] as unknown as { is_human: boolean; techs: string[]; stock: Record<string, number>; gold: number; explored: { words: unknown[] } });
  // Both have seen the whole map, except that the winner may not know the cities Germany still has.
  for (const p of both) {
    p.techs = [...new Set([...p.techs, 'Industrialization'])];
    p.explored.words = p.explored.words.map(() => '#18446744073709551615');
  }
  if (!known) for (const id of left) {
    const i = at(s.cities[id]!.pos), word = Math.floor(i / 64);
    both[0]!.explored.words[word] = `#${BigInt(String(both[0]!.explored.words[word]).slice(1)) & ~(1n << BigInt(i % 64))}`;
  }
  both[1]!.gold = gold;
  both[1]!.stock = { Iron: 30, Niter: 12, Coal: 55 };
  // Mines near towns that go back, or stay free: 4 a turn from each pair, as Germany gets double. Both have seen them.
  const tiles = s.map.tiles as { city?: number; owner?: number; resource?: string; improved?: boolean; terrain?: string }[];
  for (const t of tiles) if (pool.includes(t.city!)) delete t.resource;
  const centres = new Set(pool.map((id) => at(s.cities[id]!.pos)));
  (['Coal', 'Iron', 'Coal', 'Niter'] as const).forEach((resource, i) => {
    const town = taken[Math.min(i + 1, taken.length - 1)];
    const land = tiles.flatMap((t, n) => (t.city === town && !t.resource && !centres.has(n) && !/Coast|Ocean|Lake|Mountain/.test(t.terrain ?? '') ? [n] : []));
    for (const n of land.slice(0, 2)) {
      Object.assign(tiles[n]!, { resource, improved: true });
      delete (tiles[n] as { terrain_improvement?: string }).terrain_improvement;
      for (const p of both) (p as unknown as { tile_memory: unknown[] }).tile_memory[n] = { owner: tiles[n]!.owner, ruin: false, improved: true, city: null };
    }
  });
  s.setup.players.forEach((p, i) => { p.is_human = i === (seat === 'winner' ? winner : loser); });
  s.players.forEach((p, i) => { (p as unknown as { is_human: boolean }).is_human = s.setup.players[i]!.is_human; });
  const front: Front = { me: winner, enemy: loser, held: taken, lost, since: PAY_WAR.turn - 15, unitsLost: { mine: 5, theirs: 22 }, conquests, ends, edit: (x) => edit?.(x, taken) };
  return { game: withFront(pack(s), front), held: taken, free: left };
}
