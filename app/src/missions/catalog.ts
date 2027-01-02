// The words of every people's mission tree (#3430). They live in the engine
// (`crates/core/src/missions/trees`), which returns them all from `mission_trees()`; no mission's words are typed in
// TypeScript. This is the only module that asks for them, once, and it knows where each mission's painting is.
import { useEffect, useState } from 'react';
import { ageName } from '../data';
import { RESOURCE_INFO } from '../resources';
import type { Faction, MissionDemand, MissionDrop, MissionPrize } from '../types';
import { loadedWasmModule, loadWasmModule } from '../wasmClient';

/** What a mission hands over, by name, with its rule in a few words. */
export type PrizeText = MissionPrize & { name: string; rule: string };

export interface MissionText {
  chapter: number;
  route: number;
  name: string;
  history: string;
  /** Why you want it, in one sentence, and what it hands over. */
  why: string;
  prize: PrizeText;
  /** Each rule about its city, in lower case: "at least 5 tiles from your capital". */
  site: string[];
  /** Each deed as a full instruction, in the order of `MissionView.deeds`. */
  deeds: string[];
  /** The same two lists as a rival reads them: "their capital" for "your capital". */
  rival_site: string[];
  rival_deeds: string[];
  /** Which of `deeds` is the people's great deed (its old faction goal); absent when none is. */
  great_deed?: number;
  /** Which of `deeds` is a saving of Gold; absent when none is. */
  treasury?: number;
  /** Index of the deed that counts gifts to other teams. */
  gift?: number;
  /** Only Gold for an empire at War with another empire counts for it. */
  subsidy?: boolean;
  /** Which of `deeds` is the city's growth; absent when none is. */
  grow?: number;
  /** Which of `deeds` names rival cities to take; absent when none does. */
  take?: number;
  choose_target?: boolean;
  raze?: boolean;
  /** Which of `deeds` asks a rival for a payment in a Peace; absent when none does. */
  concession?: number;
  /** What must happen to them once taken. */
  terms?: { kind: 'taken' | 'keep' | 'return' | 'triumph' } | { kind: 'hold'; turns: number };
  /** It cannot be done without fighting a rival empire. */
  fights?: boolean;
  /** Which deed is a world wonder: the player chooses which, and where. */
  wonder?: number;
  vp: number;
  /** The World Age (1-based) that opens it. */
  age: number;
  age_name: string;
  /** It scores only while its city is held. */
  held: boolean;
}
export interface MissionTreeText { faction: Faction; title: string; ambition: string; /** Two for each Age, in order. */ missions: MissionText[] }

/** One chapter for each World Age from the Classical; two missions in each, either of which opens the next. */
export const CHAPTERS = [1, 2, 3, 4, 5, 6, 7, 8] as const;
export const ROUTES = [1, 2] as const;

let trees: Map<Faction, MissionTreeText> | null = null;

/** Every tree by people, or null until the engine is loaded (or on an engine without missions). */
export function missionTrees(): Map<Faction, MissionTreeText> | null {
  if (trees) return trees;
  const ask = loadedWasmModule()?.mission_trees
    ?? (globalThis as { __legatumMissionTrees?: () => string }).__legatumMissionTrees;
  if (!ask) return null;
  trees = new Map((JSON.parse(ask()) as MissionTreeText[]).map((t) => [t.faction, t]));
  return trees;
}

/** A people's tree, for the screens: draws again once the engine is in. */
export function useMissionTree(faction: Faction | undefined): MissionTreeText | null {
  const [, again] = useState(0);
  const ready = !!missionTrees();
  useEffect(() => {
    if (ready) return;
    let live = true;
    loadWasmModule().then(() => { if (live) again((n) => n + 1); }, () => undefined);
    return () => { live = false; };
  }, [ready]);
  return faction ? missionTrees()?.get(faction) ?? null : null;
}

export const missionTree = (faction: Faction | undefined): MissionTreeText | null => (faction ? missionTrees()?.get(faction) ?? null : null);

/** These buildings require a mission even after the technology is researched. */
export function deedMission(faction: Faction): string {
  const mission = missionTree(faction)?.missions.find((m) => m.great_deed !== undefined);
  return mission ? `the ${ageName(mission.age_name)} mission “${mission.name}”` : 'the mission that asks for it';
}

export function missionText(faction: Faction | undefined, chapter: number, route: number): MissionText | null {
  return missionTree(faction)?.missions.find((m) => m.chapter === chapter && m.route === route) ?? null;
}

/** Why a mission can no longer ask for the city `name` (the words of `report/event.rs::dropped`). */
export function droppedWords(name: string, why: MissionDrop | 'found', watching = false): string {
  switch (why) {
    case 'changed': return `${name} belongs to another empire now`;
    case 'yours': return `${name} is ${watching ? 'theirs' : 'yours'} now`;
    case 'allied': return `${name} belongs to ${watching ? 'their' : 'your'} ally now`;
    case 'missed': return `${name} fell before the terms were met`;
    case 'victor': return `the unit that held ${name} was lost`;
    case 'fallen': return `${name} has fallen`;
    case 'barren': return `${name} has lost the deposits it was to pay from`;
    default: return `${name} was destroyed`;
  }
}

/** Why the empire `name` can never pay for a mission any more (the words of `report/event.rs::mission_trouble_line`). */
export const payerWords = (name: string, why: MissionDrop, watching = false): string =>
  why === 'allied' ? `${name} is ${watching ? 'their' : 'your'} ally now` : droppedWords(name, why, watching);

/** What a mission asks a rival to pay: "4 Iron a turn", "5 Gold a turn", "100 Gold, or 5 Gold a turn" (the words of `report/event.rs::mission_line`). */
export const askWords = ({ resource, gold, gold_per_turn: each }: Pick<MissionDemand, 'resource' | 'gold' | 'gold_per_turn'>): string =>
  [gold && `${gold} Gold`, each && `${each} Gold a turn`, resource && `${resource.amount} ${RESOURCE_INFO[resource.resource].name} a turn`].filter(Boolean).join(', or ');

/** What a completed mission really gave: its prize, or the Gold (for the Inca, Food) paid when that could not be handed over. */
export function prizeGiven(text: MissionText | null, prize: MissionPrize | undefined): string | null {
  if (!prize || !text) return null;
  return prize.kind === 'Gold' || prize.kind === 'Food' ? `${prize.amount.toLocaleString('en-US')} ${prize.kind}` : text.prize.name;
}

// The addresses only: a painting is fetched when its <img loading="lazy"> comes near the screen. `import.meta.glob` is
// Vite's; Playwright reads this module in Node, where there are no pictures.
const paintings: Record<string, string> = import.meta.env
  ? import.meta.glob<string>('../assets/missions/*.webp', { eager: true, query: '?url', import: 'default' }) : {};

/** The mission's painting, or null while none is made: the screens then draw the people's seal on parchment. */
export function missionPainting(faction: Faction, chapter: number, route: number): string | null {
  return paintings[`../assets/missions/${faction.toLowerCase()}-${chapter}-${route}.webp`] ?? null;
}
