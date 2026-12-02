// The painted unit set (`assets/units`, art direction A): a hand-painted miniature on a stone base
// for the normal map zoom and the unit panel, and a class roundel (silhouette plus owner rim) for
// the far zoom. Everything falls back to the engraved glyph token while an image loads.
import type { Faction, UnitKind } from './types';
import { iconLoaded } from './icons';

const miniatureUrls = import.meta.glob<string>('./assets/units/*-256.png', { eager: true, query: '?url', import: 'default' });
const panelUrls = import.meta.glob<string>('./assets/units/*-panel.png', { eager: true, query: '?url', import: 'default' });
const thumbUrls = import.meta.glob<string>('./assets/units/*-64.png', { eager: true, query: '?url', import: 'default' });
const midUrls = import.meta.glob<string>('./assets/units/*-128.png', { eager: true, query: '?url', import: 'default' });
const cardUrls = import.meta.glob<string>('./assets/units/*-card.png', { eager: true, query: '?url', import: 'default' });
const roundelSources = import.meta.glob<string>('./assets/units/*-roundel.svg', { eager: true, query: '?raw', import: 'default' });

const airPlanUrls = import.meta.glob<string>('./assets/units/air/*-plan.png', { eager: true, query: '?url', import: 'default' });

const slugOf = (path: string) => path.split('/').pop()!.replace(/-(256|128|64|card|panel|roundel)\..*$/, '');
const bySlug = <T,>(files: Record<string, T>) => new Map(Object.entries(files).map(([path, v]) => [slugOf(path), v]));
const miniatures = bySlug(miniatureUrls);
const panels = bySlug(panelUrls);
const thumbs = bySlug(thumbUrls);
const mids = bySlug(midUrls);
const cards = bySlug(cardUrls);
const roundels = bySlug(roundelSources);

/** The art of each unit kind, by art slug (the file stem under `assets/units`). */
const UNIT_ART: Record<UnitKind, string> = {
  Scout: 'scout', Settler: 'settler',
  Phalangite: 'phalangite', CompositeArcher: 'composite-archer', Cataphract: 'cataphract', Arquebusier: 'arquebusier', Cuirassier: 'cuirassier',
  Spearman: 'spearman', Pikeman: 'pikeman', Musketman: 'musketman', Rifleman: 'rifleman', Infantry: 'infantry', HunterKiller: 'hunter-killer',
  Archer: 'archer', Crossbowman: 'crossbowman', FieldCannon: 'field-cannon', Artillery: 'artillery', CombatDrone: 'drone-swarm',
  Horseman: 'horseman', Knight: 'knight', Cavalry: 'cavalry', Tank: 'tank', AutonomousArmour: 'autonomous-armour',
  Fighter: 'fighter', Bomber: 'bomber', StealthFighter: 'stealth-fighter', StealthBomber: 'stealth-bomber',
  TrenchInfantry: 'trench-infantry', Howitzer: 'howitzer', EarlyTank: 'landship', Biplane: 'biplane',
  // The Modern era's own paintings (the Main Battle Tank is the present-day tank that the Tank's WWII repaint replaced).
  MechanisedInfantry: 'mechanised-infantry', MainBattleTank: 'main-battle-tank', RocketArtillery: 'rocket-artillery', JetFighter: 'jet-fighter', JetBomber: 'jet-bomber',
};

/** Faction pieces with their own painted figure: every faction's special unit (a piece without a painting yet shows the plain unit's). */
const FACTION_ART: Partial<Record<Faction, Partial<Record<UnitKind, string>>>> = {
  Sparta: { Spearman: 'spartan-hoplite' },
  Mongols: { Cataphract: 'keshig' },
  Byzantium: { Pikeman: 'tagmatic-soldier' },
  Rome: { Phalangite: 'legionary' },
  Aztecs: { Spearman: 'eagle-warrior' },
  Egypt: { Archer: 'chariot-archer' },
  Celts: { Phalangite: 'gaesatae' },
  Athens: { CompositeArcher: 'peltast' },
  India: { Knight: 'war-elephant' },
  Switzerland: { Pikeman: 'reislaufer' },
  Germany: { Tank: 'panzer' },
};

export function unitArtSlug(kind: UnitKind, faction?: Faction): string {
  return (faction && FACTION_ART[faction]?.[kind]) || UNIT_ART[kind];
}

/** The 64 px miniature, for small badges (the unit panel's head, production cards). */
export const unitThumbUrl = (kind: UnitKind, faction?: Faction): string | null => thumbs.get(unitArtSlug(kind, faction)) ?? null;

/** The 128 px miniature (the 256 scaled down, `tools/art/unit-derivatives.py --mid`): the 2x file of a 48-64 px slot. */
export const unitMidUrl = (kind: UnitKind, faction?: Faction): string | null => mids.get(unitArtSlug(kind, faction)) ?? null;

/** The 256 px painted miniature (figure on its stone base), for unlock art on cards. */
export const unitMiniatureUrl = (kind: UnitKind, faction?: Faction): string | null => miniatures.get(unitArtSlug(kind, faction)) ?? null;
/** The build-card thumbnail: 64 px, cropped to the figure's upper body so it fills a 30 px card slot (`tools/art/unit-derivatives.py --card`). */
export const unitCardUrl = (kind: UnitKind, faction?: Faction): string | null => cards.get(unitArtSlug(kind, faction)) ?? thumbs.get(unitArtSlug(kind, faction)) ?? null;

/** The 512 px full-figure portrait for the unit panel and cards, or null. */
export const unitPanelUrl = (kind: UnitKind, faction?: Faction): string | null => panels.get(unitArtSlug(kind, faction)) ?? null;

const images = new Map<string, HTMLImageElement | null>();
function load(key: string, url: string | undefined): HTMLImageElement | null {
  if (images.has(key)) {
    const img = images.get(key)!;
    return img && img.complete && img.naturalWidth > 0 ? img : null;
  }
  if (!url || typeof Image === 'undefined') {
    images.set(key, null);
    return null;
  }
  const img = new Image();
  img.onload = () => iconLoaded();
  img.src = url;
  images.set(key, img);
  return null;
}

/** The painted miniature (256 px) once loaded. */
export function miniatureImage(kind: UnitKind, faction?: Faction): HTMLImageElement | null {
  const slug = unitArtSlug(kind, faction);
  return load(`m|${slug}`, miniatures.get(slug));
}

/**
 * Barbarians' own painted raiders (`barbarian-<slug>`) where one exists (Spearman, Pikeman, Musketman, Archer, Crossbowman,
 * Scout). Any other kind the camps field keeps its ordinary figure on the barbarian base.
 */
export const barbarianArtSlug = (kind: UnitKind): string => miniatures.has(`barbarian-${UNIT_ART[kind]}`) ? `barbarian-${UNIT_ART[kind]}` : UNIT_ART[kind];

/**
 * The miniature URL a map draws for a unit: a barbarian's own raider, else the art of its owner's faction. Every map renderer picks unit art through this, never
 * through a seat's colour faction (art review, PR 139).
 */
export function mapUnitMiniatureUrl(u: { kind: UnitKind; owner: number }, factionOf: ReadonlyMap<number, Faction>, barbarian: boolean): string | null {
  return miniatures.get(mapUnitArtSlug(u, factionOf, barbarian)) ?? null;
}

/** The art slug behind mapUnitMiniatureUrl; the 3D map also keys its unit models by it, so a model stands in only for its own painting. */
export function mapUnitArtSlug(u: { kind: UnitKind; owner: number }, factionOf: ReadonlyMap<number, Faction>, barbarian: boolean): string {
  return barbarian ? barbarianArtSlug(u.kind) : unitArtSlug(u.kind, factionOf.get(u.owner));
}

/** A barbarian's painted miniature (256 px) once loaded. */
export function barbarianMiniatureImage(kind: UnitKind): HTMLImageElement | null {
  const slug = barbarianArtSlug(kind);
  return load(`m|${slug}`, miniatures.get(slug));
}

/** The far-zoom roundel in the owner's colour: the SVG's `currentColor` is its disc wash and rim. */
export function roundelImage(kind: UnitKind, faction: Faction | undefined, color: string): HTMLImageElement | null {
  const slug = unitArtSlug(kind, faction);
  const key = `r|${slug}|${color}`;
  if (!images.has(key)) {
    const svg = roundels.get(slug);
    if (!svg || typeof URL === 'undefined' || typeof Blob === 'undefined') {
      images.set(key, null);
      return null;
    }
    return load(key, URL.createObjectURL(new Blob([svg.replace(/currentColor/g, color)], { type: 'image/svg+xml' })));
  }
  return load(key, undefined);
}

/**
 * The painted top-down sprite the combat animation flies (`assets/units/air/<name>-plan.png`, nose to the right): an
 * aircraft kind's plan view, or `drone` for a Drone Swarm's. Null while it loads.
 */
export type AirPlanName = 'Biplane' | 'Bomber' | 'JetBomber' | 'Fighter' | 'JetFighter' | 'StealthBomber' | 'StealthFighter' | 'drone';
export function airPlanImage(name: AirPlanName): HTMLImageElement | null {
  const slug = name === 'drone' ? 'drone' : unitArtSlug(name);
  return load(`plan|${slug}`, airPlanUrls[`./assets/units/air/${slug}-plan.png`]);
}

/** Start loading the plan sprites a turn's playback will fly, so the first strike of a session shows its aircraft from its first frame. */
export function warmAirArt(names: AirPlanName[]) {
  for (const n of new Set(names)) airPlanImage(n);
}

/** Every unit's 64 px card and thumb, for the background fetch (`artWarm.ts`). */
export function smallUnitArtUrls(): string[] {
  return [...cards.values(), ...thumbs.values()];
}

/** Every unit's 128 px miniature, warmed on dense screens (`artWarm.ts`): the tech tree's 2x files. */
export function midUnitArtUrls(): string[] {
  return [...mids.values()];
}
