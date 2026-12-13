// Paid factions (issue #1589). Starter factions are free; every other faction is bought separately or in a
// bundle, and any purchase raises the empire cap from 6 to 8. AI seats may always use every faction, and a
// host's purchases cover the guests in that host's room.
//
// Switched off by default: until purchases can be bought and restored, every build owns everything. A build
// turns the lock on with VITE_LEGATUM_PAYWALL=1. The lock only ever decides what a new game may start with;
// it never runs during a turn, and a saved or loaded game is never checked.
import { FACTIONS } from './data';
import { FACTION_SHEETS } from './factionSheets';
import { MAX_PLAYERS } from './gameSetup';
import type { Faction } from './types';

/** What this player may start a game with. */
export interface Owned {
  /** Factions a human seat may play. */
  factions: ReadonlySet<Faction>;
  /** Any purchase at all: unlocks 8-empire games. */
  anyPurchase: boolean;
}

/** Empires in a game without any purchase. */
export const FREE_EMPIRES = 6;

export const STARTER_FACTIONS: readonly Faction[] = FACTIONS.filter((f) => FACTION_SHEETS[f].tier === 'starter');

export const OWN_EVERYTHING: Owned = { factions: new Set(FACTIONS), anyPurchase: true };
export const STARTERS_ONLY: Owned = { factions: new Set(STARTER_FACTIONS), anyPurchase: false };

export function paywallOn(): boolean {
  return import.meta.env?.VITE_LEGATUM_PAYWALL === '1';
}

/** What this browser owns now. Until accounts exist (phase 2), a paywalled build owns only the starters. */
export function owned(): Owned {
  return paywallOn() ? STARTERS_ONLY : OWN_EVERYTHING;
}

export const empireCap = (o: Owned): number => (o.anyPurchase ? MAX_PLAYERS : FREE_EMPIRES);
export const canPlay = (o: Owned, f: Faction): boolean => o.factions.has(f);
