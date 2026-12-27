// The words of every people's mission tree (Mission trees beta, #3430). They live in the engine
// (`crates/core/src/missions/trees`), which returns them all from `mission_trees()`; no mission's words are typed in
// TypeScript. This is the only module that asks for them, once, and it knows where each mission's painting is.
import { useEffect, useState } from 'react';
import type { Faction } from '../types';
import { loadedWasmModule, loadWasmModule } from '../wasmClient';

export interface MissionText {
  chapter: number;
  route: number;
  name: string;
  history: string;
  /** Each rule about its city, in lower case: "at least 5 tiles from your capital". */
  site: string[];
  /** Each deed as a full instruction, in the order of `MissionView.deeds`. */
  deeds: string[];
  /** The same two lists as a rival reads them: "their capital" for "your capital". */
  rival_site: string[];
  rival_deeds: string[];
  /** Which of `deeds` is the people's great deed (its old faction goal); absent when none is. */
  great_deed?: number;
  vp: number;
  /** The World Age (1-based) that opens it. */
  age: number;
  age_name: string;
  /** It scores only while its city is held. */
  held: boolean;
}
export interface MissionBranch { name: string; missions: MissionText[] }
export interface MissionTreeText { faction: Faction; title: string; ambition: string; branches: MissionBranch[] }

export const CHAPTERS = [1, 2, 3, 4] as const;
export const ROUTES = [1, 2, 3] as const;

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
export function missionText(faction: Faction | undefined, chapter: number, route: number): MissionText | null {
  return missionTree(faction)?.branches[route - 1]?.missions.find((m) => m.chapter === chapter) ?? null;
}

// The addresses only: a painting is fetched when its <img loading="lazy"> comes near the screen. `import.meta.glob` is
// Vite's; Playwright reads this module in Node, where there are no pictures.
const paintings: Record<string, string> = import.meta.env
  ? import.meta.glob<string>('../assets/missions/*.webp', { eager: true, query: '?url', import: 'default' }) : {};

/** The mission's painting, or null while none is made: the screens then draw the people's seal on parchment. */
export function missionPainting(faction: Faction, route: number, chapter: number): string | null {
  return paintings[`../assets/missions/${faction.toLowerCase()}-${route}-${chapter}.webp`] ?? null;
}
