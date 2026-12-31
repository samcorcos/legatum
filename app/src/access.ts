// What a player can start a new game with. Anyone can play the six starter factions in games of up to six
// empires, on Small and Standard maps. A free account opens every faction, Large maps and games of up to eight.
// AI empires may always use every faction, and a host's account covers the guests in that host's room.
//
// Only builds with an accounts service (`accountsEnabled`) ask for one: source builds and tests have everything open.
// The check runs in the lobby alone, never during a turn, and a saved or loaded game is never checked. It is a
// sign-up prompt in the player's own browser, not a security boundary: nothing private is behind it.
import { FACTIONS } from './data';
import { FACTION_SHEETS } from './factionSheets';
import { MAX_PLAYERS } from './gameSetup';
import { accountsEnabled, getAccountSession, useAccount } from './platform/accounts';
import type { Faction } from './types';

export interface Access {
  /** Factions a human seat may play. */
  factions: ReadonlySet<Faction>;
  /** Large maps and games with more than `STARTER_EMPIRES` empires. */
  bigGames: boolean;
}

/** Most empires in a game without an account. */
export const STARTER_EMPIRES = 6;

export const STARTER_FACTIONS: readonly Faction[] = FACTIONS.filter((f) => FACTION_SHEETS[f].tier === 'starter');

export const EVERYTHING: Access = { factions: new Set(FACTIONS), bigGames: true };
export const STARTERS_ONLY: Access = { factions: new Set(STARTER_FACTIONS), bigGames: false };

const accessFor = (signedIn: boolean): Access => (signedIn || !accountsEnabled() ? EVERYTHING : STARTERS_ONLY);

/** What this browser can start now. A saved sign-in counts while offline. */
export const currentAccess = (): Access => accessFor(getAccountSession() !== null);

/** The same, updating as the player signs in or out. */
export const useAccess = (): Access => accessFor(useAccount().session !== null);

export const empireCap = (a: Access): number => (a.bigGames ? MAX_PLAYERS : STARTER_EMPIRES);
export const canPlay = (a: Access, f: Faction): boolean => a.factions.has(f);
/** The factions human seats are limited to, or undefined when every faction is open. */
export const humanFactions = (a: Access): Faction[] | undefined =>
  a.factions.size < FACTIONS.length ? FACTIONS.filter((f) => canPlay(a, f)) : undefined;
