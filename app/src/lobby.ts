// The game lobby (staging room) as plain data: seats and game settings, and the
// GameSetup they produce. The Lobby screen renders this; the preference boundary is below.
import { FACTIONS, FACTION_INFO, RULES } from './data';
import { FACTION_SHEETS } from './factionSheets';
import { MAX_PLAYERS, factionChoiceIndex, teamTarget } from './gameSetup';
import { localGet, localSet } from './platform/storage';
import { OWN_EVERYTHING, canPlay, empireCap, owned, type Owned } from './purchases';
import { colorFactions } from './theme';
import type { AiDifficulty, Faction, GameSetup, PlayerSetup } from './types';

/** Solo: you and AI empires. Host: other humans join online. */
export type LobbyMode = 'solo' | 'host';
/** `you` is always the first seat: the person at this computer (the host in network games). */
export type SlotKind = 'you' | 'human' | 'ai' | 'closed';
export type FactionChoice = Faction | 'Random';
export type MapSizeId = 'Small' | 'Standard' | 'Large';
/** API-created rooms can use dimensions that do not match a preset. */
export type MapSize = MapSizeId | { width: number; height: number };

export interface Slot {
  kind: SlotKind;
  name: string;
  faction: FactionChoice;
  /** 0-based; shown as "Team n+1". Same team = permanent alliance, shared vision and victory. */
  team: number;
  difficulty: AiDifficulty;
  /** Training: a Hard AI whose battles are searched (the core's Hard with `search`). */
  search?: boolean;
}

export interface Lobby {
  mode: LobbyMode;
  /** Multiplayer planning time; absent or zero means unlimited. */
  turnTimerSeconds?: number;
  slots: Slot[];
  mapSize: MapSize;
  seed: string;
  /** Default for new AI seats; setting it applies to every AI seat. */
  difficulty: AiDifficulty;
  search?: boolean;
  /** Opt-in live game feedback (continuous voice narration during play; #1888). App-side only; never in the game setup. */
  liveFeedback?: boolean;
  /** AI-vs-AI observer mode: every seat is AI-controlled (solo lobby only). */
  observer?: boolean;
  /** Blitz: a short game decided by score (decision 2026-12/18). Solo only. */
  blitz?: boolean;
  /** What picking Blitz set (the map and the empire count), so picking Standard again undoes it only if the player has not changed them. */
  blitzApplied?: { mapSize: MapSizeId; empires: number };
}

export const MIN_SEATS = 2;
/**
 * A level a seat can be recorded with. Players are offered Easy, Normal and Hard.
 */
export type AiLevel = AiDifficulty | 'Training';
/** The levels every build offers. All three plan from the seat's own view of the map. */
export const PLAYER_LEVELS: readonly AiLevel[] = ['Easy', 'Normal', 'Hard'];
/** How a level is named on screen. */
export const LEVEL_LABEL: Record<AiLevel, string> = { Easy: 'Easy', Normal: 'Normal', Hard: 'Hard', Training: 'Training' };

/**
 * Training (the core's Hard with `search`) is a research tool: its battle study reads the true
 * state, including units the seat cannot see, so it is not a level players are offered. A
 * development build offers it with `?training=1` in the URL (remembered in this browser under
 * `legatum.dev.training`; `?training=0` forgets it). A production build never does.
 */
export const TRAINING_DEV_KEY = 'legatum.dev.training';
export function trainingSwitch(dev: boolean, search: string, storage: Pick<Storage, 'getItem' | 'setItem' | 'removeItem'> | null | undefined): boolean {
  if (!dev) return false;
  const flag = new URLSearchParams(search).get('training');
  try {
    if (flag === '1') storage?.setItem(TRAINING_DEV_KEY, '1');
    else if (flag === '0') storage?.removeItem(TRAINING_DEV_KEY);
    if (flag === '0' || flag === '1') return flag === '1';
    return storage?.getItem(TRAINING_DEV_KEY) === '1';
  } catch { return flag === '1'; }
}
const storage = () => { try { return globalThis.localStorage; } catch { return null; } };
export const trainingOffered = (): boolean => trainingSwitch(import.meta.env?.DEV === true, globalThis.location?.search ?? '', storage());

/** What the AI-level controls offer: Easy, Normal and Hard, plus Training behind the developer switch. */
export function levelsFor(training: boolean): AiLevel[] {
  return training ? [...PLAYER_LEVELS, 'Training'] : [...PLAYER_LEVELS];
}
export const offeredLevels = (): AiLevel[] => levelsFor(trainingOffered());
/** Stable across releases: the previous lobby had no difficulty preference to carry forward. */
export const LOBBY_DIFFICULTY_KEY = 'legatum.lobby.difficulty';

interface DifficultyPreference { level: AiLevel }
const isLevel = (value: unknown): value is AiLevel => offeredLevels().includes(value as AiLevel);
/** A stored Training (or older `HardSearch`) reads as Hard unless the dev switch is on; older `HardExperimental` reads as Hard. */
const storedLevel = (value: unknown): unknown => {
  if (value === 'HardExperimental') return 'Hard';
  if (value === 'HardSearch' || value === 'Training') return trainingOffered() ? 'Training' : 'Hard';
  return value;
};

export function readDifficultyPreference(): DifficultyPreference | null {
  try {
    const raw = localGet(LOBBY_DIFFICULTY_KEY);
    if (raw) {
      const value = JSON.parse(raw) as DifficultyPreference;
      const level = storedLevel(value?.level);
      // Older preferences may have per-seat overrides. The saved game-wide level wins.
      if (value && isLevel(level)) return { level };
    }
  } catch { /* Malformed JSON. */ }
  return null;
}

export function rememberDifficulty(lobby: Lobby): boolean {
  return localSet(LOBBY_DIFFICULTY_KEY, JSON.stringify({ level: levelOf(lobby) })).ok;
}

export const DIFFICULTY_INFO: Record<AiLevel, string> = {
  Easy: 'Timid and inattentive: smaller armies, attacks only with a big edge, and misses some of its best moves.',
  Normal: 'The standard AI.',
  Hard: 'Looks ahead in battles, plans how to win, and keeps a bigger army. No bonuses: it just decides better.',
  Training: 'A research tool, not a fair opponent. It plays Hard, but it studies each battle using the true positions of nearby units, including ones it cannot see. Turns with battles can take up to 15 s. Every battle is saved.',
};

/**
 * The level a seat or the lobby default is set to. Training only counts on top of Hard, and only
 * with the developer switch: without it a lobby that says Training (a saved or online room) is Hard.
 */
export function levelOf(s: { difficulty: AiDifficulty; search?: boolean }, training = trainingOffered()): AiLevel {
  if (training && s.difficulty === 'Hard' && s.search) return 'Training';
  return s.difficulty;
}

/** The fields a level sets on a seat or the lobby default. */
export function levelFields(level: AiLevel, training = trainingOffered()): { difficulty: AiDifficulty; search: boolean } {
  if (level === 'Training') return { difficulty: 'Hard', search: training };
  return { difficulty: level, search: false };
}

/** `default` is the empire count a new free-for-all lobby starts with, and what a size change raises a too-small count to. */
export const MAP_SIZES: Record<MapSizeId, { width: number; height: number; min: number; max: number; default: number }> = {
  Small: { width: 40, height: 26, min: 2, max: 4, default: 4 },
  Standard: { width: 48, height: 32, min: 5, max: 8, default: 6 },
  Large: { width: 60, height: 40, min: 8, max: 8, default: 8 },
};

export function mapDimensions(size: MapSize): { width: number; height: number } {
  return typeof size === 'string' ? MAP_SIZES[size] : size;
}

export function mapSizeLabel(size: MapSize): string {
  return typeof size === 'string' ? size : `Custom ${size.width}×${size.height}`;
}

function defaultName(kind: SlotKind, index: number): string {
  if (kind === 'ai') return `AI ${index + 1}`;
  if (kind === 'closed') return '';
  return `Player ${index + 1}`;
}

function isDefaultName(name: string): boolean {
  return /^(AI|Player) \d+$/.test(name) || name === '';
}

const humanKind = (k: SlotKind) => k === 'you' || k === 'human';
const isActive = (s: Slot) => s.kind !== 'closed';

/** Seat kinds offered in a mode (the first seat is always `you`). */
export function slotKinds(mode: LobbyMode): SlotKind[] {
  return mode === 'solo' ? ['ai'] : ['human', 'ai', 'closed'];
}

function ai(i: number, team: number, level: AiLevel): Slot {
  const { difficulty, search } = levelFields(level);
  return { kind: 'ai', name: defaultName('ai', i), faction: 'Random', team, difficulty, ...(search ? { search } : {}) };
}

/**
 * The starting seats: a free-for-all at the map size's default empire count, every seat on its
 * own team. Solo seats you (or no one, when observing); Host Game seats you and one other person.
 */
function freeForAll(l: Lobby): Lobby {
  const humans = l.mode === 'host' ? 2 : Number(!l.observer);
  const seats = Math.max(MAP_SIZES[typeof l.mapSize === 'string' ? l.mapSize : 'Standard'].default, humans);
  const slots: Slot[] = [];
  for (let i = 0; i < seats; i++) {
    const kind: SlotKind = i === 0 ? 'you' : 'human';
    slots.push(i < humans ? { kind, name: defaultName(kind, i), faction: FACTIONS[i], team: i, difficulty: l.difficulty } : ai(i, i, levelOf(l)));
  }
  return { ...l, slots };
}

export function newLobby(mode: LobbyMode, seed: string): Lobby {
  const preference = readDifficultyPreference();
  const lobby = freeForAll({ mode, slots: [], mapSize: 'Standard', seed, ...levelFields(preference?.level ?? 'Hard') });
  rememberDifficulty(lobby);
  return lobby;
}

/** Edit one seat. In a solo lobby, making every active seat AI automatically enters observer mode. */
export function setSlot(l: Lobby, i: number, patch: Partial<Slot>): Lobby {
  const slots = l.slots.map((s, j) => {
    if (j !== i) return s;
    const next = { ...s, ...(patch.kind === 'ai' && s.kind !== 'ai' ? levelFields(levelOf(l)) : {}), ...patch };
    if (patch.kind && patch.kind !== s.kind && isDefaultName(s.name)) next.name = defaultName(patch.kind, i);
    return next;
  });
  if (l.mode === 'solo') {
    const observer = !slots.some((s) => humanKind(s.kind));
    return { ...l, slots, observer, liveFeedback: observer ? false : l.liveFeedback };
  }
  return { ...l, slots };
}

/** Add an AI seat on its own new team. */
export function addSlot(l: Lobby): Lobby {
  if (l.slots.length >= MAX_PLAYERS) return l;
  const used = new Set(l.slots.map((s) => s.team));
  let team = 0;
  while (used.has(team) && team < MAX_PLAYERS - 1) team++;
  return { ...l, slots: [...l.slots, ai(l.slots.length, team, levelOf(l))] };
}

export function removeSlot(l: Lobby, i: number): Lobby {
  if (i === 0 || l.slots.length <= MIN_SEATS) return l;
  // Network reservations belong to stable slots. Never shift another player's slot ID.
  if (l.mode === 'host') return setSlot(l, i, { kind: 'closed' });
  return { ...l, slots: l.slots.filter((_, j) => j !== i) };
}

/** Set the default difficulty and apply it to every AI seat. */
export function setDifficulty(l: Lobby, level: AiLevel): Lobby {
  const fields = levelFields(level);
  return { ...l, ...fields, slots: l.slots.map((s) => (s.kind === 'ai' ? { ...s, ...fields } : s)) };
}

export function activeCount(l: Lobby): number {
  return l.slots.filter(isActive).length;
}

function recommendedSize(players: number): MapSizeId {
  return players <= MAP_SIZES.Small.max ? 'Small' : 'Standard';
}

/** An AI seat the player has changed from its defaults: a chosen faction or a name of their own. */
function isCustomised(s: Slot): boolean {
  return s.faction !== 'Random' || !isDefaultName(s.name);
}

/**
 * Choose a map size and snap the number of empires into its recommended range: trim to the
 * default when every AI seat still has its default name and Random faction. Otherwise trim to the
 * maximum, or, below the minimum, raise to the size's default count (a count already in range is left alone). Trimming takes default AI seats from the bottom, never a
 * human seat, a customised AI (named or with a chosen faction), or a seat whose removal would
 * leave fewer than two teams; if only those are left the count stays and `notes` warns.
 * Raising appends default AI seats (reopening a closed seat when all eight are used). In a
 * network room trimmed seats are closed rather than removed, so no seat's id shifts.
 * Afterwards the player may still go outside the range with the × and add-seat controls.
 */
export function setMapSize(l: Lobby, size: MapSizeId): Lobby {
  let next: Lobby = { ...l, mapSize: size };
  const { min, max, default: target } = MAP_SIZES[size];
  const aiSeats = l.slots.filter((s) => s.kind === 'ai');
  const untouched = aiSeats.length > 0 && aiSeats.every((s) => !isCustomised(s));
  const ceiling = untouched ? target : max;
  while (activeCount(next) > ceiling) {
    let cut = -1;
    for (let i = next.slots.length - 1; i > 0; i--) {
      const s = next.slots[i];
      if (s.kind !== 'ai' || isCustomised(s)) continue;
      const without = next.mode === 'host' ? setSlot(next, i, { kind: 'closed' }) : { ...next, slots: next.slots.filter((_, j) => j !== i) };
      if (teams(without).length < 2) continue;
      cut = i;
      break;
    }
    if (cut < 0) break;
    next = removeSeatForSize(next, cut);
  }
  if (activeCount(next) >= (untouched ? target : min)) return next;
  while (activeCount(next) < target) {
    if (next.slots.length < MAX_PLAYERS) next = addSlot(next);
    else {
      const closed = next.slots.findIndex((s) => s.kind === 'closed');
      if (closed < 0) break;
      next = setSlot(next, closed, { kind: 'ai', ...levelFields(levelOf(next)), name: defaultName('ai', closed), faction: 'Random' });
    }
  }
  return next;
}

/**
 * Choose Standard or Blitz. Blitz sets the Small map and at most four empires; Standard puts the Standard map and its
 * default count back only if the player has not changed them since.
 */
export function setBlitz(l: Lobby, on: boolean): Lobby {
  if (on === !!l.blitz) return l;
  if (on) {
    const next = setMapSize({ ...l, blitz: true }, 'Small');
    return { ...next, blitzApplied: { mapSize: 'Small', empires: activeCount(next) } };
  }
  const { blitzApplied, ...rest } = l;
  const unchanged = !!blitzApplied && l.mapSize === blitzApplied.mapSize && activeCount(l) === blitzApplied.empires;
  const off: Lobby = { ...rest, blitz: false };
  return unchanged ? setMapSize(off, 'Standard') : off;
}

function removeSeatForSize(l: Lobby, i: number): Lobby {
  if (l.mode === 'host') return setSlot(l, i, { kind: 'closed' });
  return { ...l, slots: l.slots.filter((_, j) => j !== i) };
}

function sizeFits(size: MapSizeId, players: number): boolean {
  const s = MAP_SIZES[size];
  return players >= s.min && players <= s.max;
}

/**
 * Slot indices in player-id order: the humans first (the network server expects human seats
 * first), then the AIs, each group in seat order. Closed seats are left out.
 */
function playerOrder(l: Lobby): number[] {
  const idx = l.slots.map((_, i) => i).filter((i) => isActive(l.slots[i]));
  return [...idx.filter((i) => humanKind(l.slots[i].kind)), ...idx.filter((i) => !humanKind(l.slots[i].kind))];
}

const seedKnown = (seed: string) => { try { BigInt(seed); return true; } catch { return false; } };

/**
 * The faction whose colour each seat will wear in game: its own, or a free one when two seats share
 * a faction. Null for closed seats, and for Random seats when the seed is hidden (a guest's view of
 * a network room), since their faction is not known yet.
 */
export function slotColorFactions(l: Lobby, own: Owned = owned()): (Faction | null)[] {
  const resolved = seedKnown(l.seed) ? resolveFactions(l, own) : l.slots.map((s) => (s.faction === 'Random' ? undefined : s.faction));
  const order = playerOrder(l).filter((slot) => resolved[slot] !== undefined);
  const colored = colorFactions(order.map((slot) => resolved[slot]!));
  const out: (Faction | null)[] = l.slots.map(() => null);
  order.forEach((slot, i) => (out[slot] = colored[i]));
  return out;
}

/**
 * Each seat's faction, with Random drawn from the map seed. A human seat's Random draws only from the
 * factions the host owns (`purchases.ts`); AI seats may be given any faction by hand. Random excludes Beta
 * factions for every seat. When everything is owned
 * (the default) the draw is exactly the old one.
 */
function resolveFactions(l: Lobby, own: Owned = OWN_EVERYTHING): Faction[] {
  const active = new Set(playerOrder(l));
  const resolved: (Faction | undefined)[] = l.slots.map((s, i) => !active.has(i) || s.faction === 'Random' ? undefined : s.faction);
  const used = new Set(resolved.filter((f): f is Faction => f !== undefined));
  const randomPool = FACTIONS.filter((f) => !FACTION_SHEETS[f].beta);
  const pool = randomPool.filter((f) => !used.has(f));
  for (const slot of playerOrder(l)) {
    if (resolved[slot] !== undefined) continue;
    const eligible = (f: Faction) => !humanKind(l.slots[slot].kind) || canPlay(own, f);
    const seatPool = randomPool.filter(eligible);
    const counts = seatPool.map((f) => resolved.filter((x) => x === f).length);
    const least = Math.min(...counts);
    const unused = pool.filter(eligible);
    const available = unused.length ? unused : seatPool.filter((_, i) => counts[i] === least);
    const f = available[factionChoiceIndex(l.seed, slot, available.length)];
    resolved[slot] = f;
    const at = pool.indexOf(f);
    if (at >= 0) pool.splice(at, 1);
  }
  return resolved as Faction[];
}

export interface TeamSummary {
  /** The team id in the game (compacted, in player order). */
  team: number;
  /** The lobby's team number (0-based). */
  lobbyTeam: number;
  slots: number[];
  target: number;
}

/** The line under the Game choice: what each game is played to. */
export function gameLine(l: Lobby): string {
  if (l.blitz) return `${RULES.blitz.turnLimit} turns. The highest score wins.`;
  const ts = teams(l);
  const first = ts[0];
  return first && ts.every((t) => t.target === first.target) ? `Play to ${first.target} VP.`
    // Watching, no team is the watcher's.
    : l.observer ? 'Each team plays to its own VP target.' : 'Play to your team\'s VP target.';
}

/** Teams in play with their members and VP target (the core's scoring::team_target). */
export function teams(l: Lobby): TeamSummary[] {
  const out: TeamSummary[] = [];
  for (const slot of playerOrder(l)) {
    const lobbyTeam = l.slots[slot].team;
    let t = out.find((x) => x.lobbyTeam === lobbyTeam);
    if (!t) {
      t = { team: out.length, lobbyTeam, slots: [], target: 0 };
      out.push(t);
    }
    t.slots.push(slot);
  }
  for (const t of out) t.target = teamTarget(t.slots.length);
  return out;
}

/** Problems that block starting the game, locally or on the online host. */
export function problems(l: Lobby, own: Owned = owned()): string[] {
  const p: string[] = [];
  const active = l.slots.filter(isActive);
  if (active.length < MIN_SEATS) p.push('A game needs at least two empires.');
  const cap = empireCap(own);
  if (active.length > cap) p.push(`Choose up to ${cap} empires to start this game.`);
  for (const s of active) {
    if (humanKind(s.kind) && s.faction !== 'Random' && !canPlay(own, s.faction)) {
      p.push(`${FACTION_INFO[s.faction].name} is a paid faction. Choose a starter faction or Random.`);
    }
  }
  if (teams(l).length < 2) p.push('Everyone is on one team: put at least one empire on another team.');
  if (active.some((s) => humanKind(s.kind) && !s.name.trim())) p.push('Every human seat needs a name.');
  if (!/^\d{1,20}$/.test(l.seed) || BigInt(l.seed) >= 2n ** 64n) p.push('The map seed must be a whole number.');
  return p;
}

/** Advice that doesn't block starting. */
export function notes(l: Lobby): string[] {
  if (typeof l.mapSize !== 'string') return [];
  const n = activeCount(l);
  if (sizeFits(l.mapSize, n)) return [];
  const s = MAP_SIZES[l.mapSize];
  const rec = s.min === s.max ? `${s.min}` : `${s.min}-${s.max}`;
  // Watching, the empires are not the watcher's.
  if (l.observer) return [`${l.mapSize} maps suit ${rec} empires; this game has ${n}. ${recommendedSize(n)} is recommended.`];
  return [`${l.mapSize} maps suit ${rec} empires; you have ${n}. ${recommendedSize(n)} is recommended.`];
}

export function buildSetup(l: Lobby, own: Owned = owned()): GameSetup {
  const ts = teams(l);
  const factions = resolveFactions(l, own);
  const teamOf = (slot: number) => ts.find((t) => t.slots.includes(slot))!.team;
  const players: PlayerSetup[] = playerOrder(l).map((slot) => {
    const s = l.slots[slot];
    const p: PlayerSetup = {
      name: s.name.trim() || defaultName(s.kind, slot),
      faction: factions[slot],
      team: teamOf(slot),
      is_human: humanKind(s.kind),
    };
    if (s.kind === 'ai' && s.difficulty !== 'Normal') p.difficulty = s.difficulty;
    if (s.kind === 'ai' && levelOf(s) === 'Training') p.search = true;
    return p;
  });
  const size = mapDimensions(l.mapSize);
  const setup: GameSetup = { seed: l.seed, width: size.width, height: size.height, players, turn_limit: null, barbarians: true,
    // Teams chosen in the lobby are the only starting alliances: new setups never set `ai_alliances`.
    // Deals (rules 61): Gold in offers, gifts to met empires, Open Borders. On in every new game; a loaded save keeps its own setup.
    deals: true };
  // Blitz: the engine sets the turn limit and the rules itself, so the setup says only that.
  if (l.blitz) setup.blitz = true;
  return setup;
}

/**
 * For the faction picker: which factions a seat may not start with. Undefined (nothing locked) for AI seats,
 * which may use every faction, and whenever everything is owned.
 */
export function lockedFor(s: Pick<Slot, 'kind'>, own: Owned = owned()): ((f: Faction) => boolean) | undefined {
  if (!humanKind(s.kind) || own.factions.size === FACTIONS.length) return undefined;
  return (f) => !canPlay(own, f);
}
