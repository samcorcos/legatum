import { afterEach, describe, expect, it, vi } from 'vitest';
import { FACTIONS } from './data';
import { addSlot, buildSetup, lockedFor, newLobby, problems, setSlot, type Lobby } from './lobby';
import { FREE_EMPIRES, OWN_EVERYTHING, STARTERS_ONLY, STARTER_FACTIONS, empireCap, owned } from './purchases';
import type { Faction } from './types';

afterEach(() => { vi.unstubAllGlobals(); vi.unstubAllEnvs(); });

function lobby(seed = '7'): Lobby {
  const data = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => data.set(k, v), removeItem: (k: string) => data.delete(k) });
  return newLobby('solo', seed);
}

const humanFactions = (l: Lobby, own = STARTERS_ONLY): Faction[] =>
  buildSetup(l, own).players.filter((p) => p.is_human).map((p) => p.faction);

describe('paid factions (issue #1589)', () => {
  it('has the six starters the maintainer chose', () => {
    expect([...STARTER_FACTIONS].sort()).toEqual(['Athens', 'Aztecs', 'Germany', 'India', 'Sparta', 'Switzerland']);
  });

  it('is off by default: every build owns everything until purchases exist', () => {
    expect(owned()).toBe(OWN_EVERYTHING);
    vi.stubEnv('VITE_LEGATUM_PAYWALL', '1');
    expect(owned()).toBe(STARTERS_ONLY);
  });

  it('blocks a human seat on a paid faction, but not an AI seat', () => {
    const l = setSlot(setSlot(lobby(), 0, { faction: 'Rome' }), 1, { faction: 'Egypt' });
    expect(problems(l, STARTERS_ONLY)).toEqual(['Rome is a paid faction. Buy it to play as it, or choose another. AI empires can use it.']);
    expect(problems(l, OWN_EVERYTHING)).toEqual([]);
    expect(problems(setSlot(l, 0, { faction: 'Athens' }), STARTERS_ONLY)).toEqual([]);
  });

  it('caps a game at six empires until any purchase', () => {
    let l = lobby();
    while (l.slots.length < 7) l = addSlot(l);
    expect(empireCap(STARTERS_ONLY)).toBe(FREE_EMPIRES);
    expect(problems(l, STARTERS_ONLY)).toEqual(['Free games have up to 6 empires. Any purchase unlocks 8.']);
    expect(problems(l, { factions: STARTERS_ONLY.factions, anyPurchase: true })).toEqual([]);
  });

  it('draws a human seat\'s Random from owned factions and leaves AI seats free', () => {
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

  it('draws exactly as before when everything is owned', () => {
    for (let seed = 1; seed <= 20; seed++) {
      const l = lobby(String(seed));
      expect(buildSetup(l, OWN_EVERYTHING)).toEqual(buildSetup(l));
    }
  });

  it('locks picker tiles only for human seats, and only when something is unowned', () => {
    expect(lockedFor({ kind: 'ai' }, STARTERS_ONLY)).toBeUndefined();
    expect(lockedFor({ kind: 'you' }, OWN_EVERYTHING)).toBeUndefined();
    const lock = lockedFor({ kind: 'human' }, STARTERS_ONLY)!;
    expect(FACTIONS.filter(lock).sort()).toEqual(['Byzantium', 'Celts', 'Egypt', 'Inca', 'Mongols', 'Rome', 'Russia']);
  });
});
