import { afterEach, describe, expect, it, vi } from 'vitest';
import { FACTIONS } from './data';
import { addSlot, buildSetup, lockedFor, newLobby, problems, setMapSize, setSlot, type Lobby } from './lobby';
import { EVERYTHING, STARTERS_ONLY, STARTER_EMPIRES, STARTER_FACTIONS, currentAccess, empireCap } from './access';
import { resetAccountStateForTest, setAccountsUrlForTest } from './platform/accounts';
import { configFromLobby, isValidStagingSnapshot, settingsAcknowledged, type StagingState } from './staging';
import type { Faction } from './types';

afterEach(() => { setAccountsUrlForTest(null); vi.unstubAllGlobals(); resetAccountStateForTest(); });

function lobby(seed = '7'): Lobby {
  const data = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => data.set(k, v), removeItem: (k: string) => data.delete(k) });
  return newLobby('solo', seed);
}

const humanFactions = (l: Lobby, own = STARTERS_ONLY): Faction[] =>
  buildSetup(l, own).players.filter((p) => p.is_human).map((p) => p.faction);

describe('what a free account opens', () => {
  it('has the six starters the maintainer chose', () => {
    expect([...STARTER_FACTIONS].sort()).toEqual(['Athens', 'Aztecs', 'Germany', 'India', 'Sparta', 'Switzerland']);
  });

  it('asks for an account only where there is an accounts service, and a saved sign-in is enough', () => {
    lobby();
    resetAccountStateForTest();
    expect(currentAccess()).toBe(EVERYTHING);
    setAccountsUrlForTest('https://accounts.example');
    expect(currentAccess()).toBe(STARTERS_ONLY);
    localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'a'.repeat(64), account: { id: 'me', email: 'me@example.com' } }));
    resetAccountStateForTest();
    expect(currentAccess()).toBe(EVERYTHING);
  });

  it('blocks your seat on a faction that needs an account, but not an AI or guest seat', () => {
    const l = setSlot(setSlot(lobby(), 0, { faction: 'Rome' }), 1, { faction: 'Egypt' });
    expect(problems(l, STARTERS_ONLY)).toEqual(['Playing as Rome needs a free account.']);
    expect(problems(l, EVERYTHING)).toEqual([]);
    const own = setSlot(l, 0, { faction: 'Athens' });
    expect(problems(own, STARTERS_ONLY)).toEqual([]);
    // A guest with an account may play any faction in a room whose host has none.
    const guest: Lobby = { ...own, mode: 'host', slots: own.slots.map((s, i) => (i === 1 ? { ...s, kind: 'human', faction: 'Rome' } : s)) };
    expect(problems(guest, STARTERS_ONLY)).toEqual([]);
  });

  it('keeps seven empires and Large maps for accounts', () => {
    let l = lobby();
    while (l.slots.length < 7) l = addSlot(l);
    expect(empireCap(STARTERS_ONLY)).toBe(STARTER_EMPIRES);
    expect(problems(l, STARTERS_ONLY)).toEqual(['Games with more than 6 empires need a free account.']);
    expect(problems(l, EVERYTHING)).toEqual([]);
    expect(problems(setMapSize(lobby(), 'Large'), STARTERS_ONLY)).toEqual([
      'Games with more than 6 empires need a free account.', 'Large maps need a free account.',
    ]);
    for (const size of ['Small', 'Standard'] as const) expect(problems(setMapSize(lobby(), size), STARTERS_ONLY)).toEqual([]);
  });

  it('draws a human seat\'s Random from the starters and leaves AI seats free', () => {
    for (let seed = 1; seed <= 40; seed++) {
      const l = lobby(String(seed));
      const setup = buildSetup(setSlot(l, 0, { faction: 'Random' }), STARTERS_ONLY);
      expect(STARTER_FACTIONS).toContain(setup.players[0].faction);
    }
    const ais = new Set<Faction>();
    for (let seed = 1; seed <= 40; seed++) buildSetup(lobby(String(seed)), STARTERS_ONLY).players.filter((p) => !p.is_human).forEach((p) => ais.add(p.faction));
    expect([...ais].some((f) => !STARTER_FACTIONS.includes(f))).toBe(true);
  });

  it('repeats a starter deterministically when there are more human seats than starters', () => {
    let l: Lobby = { ...lobby('11'), mode: 'host' };
    while (l.slots.length < 8) l = addSlot(l);
    l = { ...l, slots: l.slots.map((s, i) => ({ ...s, kind: i === 0 ? 'you' : 'human', faction: 'Random', team: i })) };
    const first = humanFactions(l);
    expect(first).toHaveLength(8);
    expect(first.every((f) => STARTER_FACTIONS.includes(f))).toBe(true);
    expect(humanFactions(l)).toEqual(first);
  });

  it('draws from every faction when all are open', () => {
    for (let seed = 1; seed <= 20; seed++) {
      const l = lobby(String(seed));
      expect(buildSetup(l, EVERYTHING)).toEqual(buildSetup(l));
    }
  });

  it('locks picker tiles only for human seats, and only without an account', () => {
    expect(lockedFor({ kind: 'ai' }, STARTERS_ONLY)).toBeUndefined();
    expect(lockedFor({ kind: 'you' }, EVERYTHING)).toBeUndefined();
    const lock = lockedFor({ kind: 'human' }, STARTERS_ONLY)!;
    expect(FACTIONS.filter(lock).sort()).toEqual(['Byzantium', 'Celts', 'Egypt', 'Inca', 'Mali', 'Mongols', 'Rome', 'Russia']);
  });

  it('tells an online room which factions its guests may pick, and only while the host has no account', () => {
    const l: Lobby = { ...lobby(), mode: 'host' };
    expect(configFromLobby(l, EVERYTHING)).not.toHaveProperty('human_factions');
    const config = configFromLobby(l, STARTERS_ONLY);
    expect([...config.human_factions!].sort()).toEqual([...STARTER_FACTIONS].sort());
    const { seed, ...settings } = config;
    const state = (human_factions?: Faction[]): StagingState => ({
      room_id: 'r', seed, config: { ...settings, human_factions },
      occupants: config.seats.map((s, i) => (i === 0 ? { name: s.name, faction: s.faction, connected: true, ready: false, is_host: true } : null)),
    });
    expect(isValidStagingSnapshot(state(config.human_factions))).toBe(true);
    for (const bad of ['Nowhere', 'Random']) expect(isValidStagingSnapshot(state([bad as Faction]))).toBe(false);
    // The room is not up to date until it holds the same list.
    expect(settingsAcknowledged(config, config, state(config.human_factions))).toBe(true);
    expect(settingsAcknowledged(config, config, state())).toBe(false);
  });
});
