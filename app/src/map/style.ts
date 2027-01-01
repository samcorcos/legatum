// The Atlas map palette: seat colours, borders, inks and marks shared by both maps, the minimap and the replay.
import type { Faction, SiteBand, Terrain } from '../types';
import type { LookId } from '../brand/look';
import { factionColor, seatColorFaction } from '../theme';

/**
 * One bold border look. From the boundary inward the layers are: an ink edge (`ink`), a lighter
 * outer line (`outer`, a tint of the seat colour), the seat-colour line (`line`), then a band that
 * fades out over `band`. Each empire draws only on its own side of a shared boundary, so two
 * neighbours sit side by side instead of overpainting each other. `shared` widens the ink edge on a
 * boundary with another empire.
 */
export interface BorderSpec {
  tint: number;
  band: number; bandMin: number; bandAlpha: number;
  line: number; lineMin: number;
  ink: number; inkMin: number; inkAlpha: number;
  outer: number; outerMin: number; outerMix: number;
  shared: number;
}

export interface MapStyle {
  id: LookId;
  pal: Record<Terrain, string>;
  grid: string;
  /** The grid line over woods, hills and ranges on the 3D table (a pale casing under an ink core, widths in CSS px), where it lies over the crowns of a wood: it must not cage them, nor drown a move range. */
  tableGridArt: { light: string; dark: string; casing: number; core: number };
  gridWater: string;
  unexplored: string;
  /** Remembered land on the 3D table: its wash, and how strongly the painted pieces on it show. */
  fog: { tint: string; alpha: number; glyph: number };
  border: { width: number; band: number; bandAlpha: number; tint: number };
  /** The bolder border looks (see `borderVariant.ts`): every width is a world px, with a floor in CSS px so the line never thins out zoomed out. */
  borders: Record<'a' | 'b' | 'c', BorderSpec>;
  /** Empire colours on the map are tints: the faction's UI colour mixed with umber so the hue stays and the chroma settles into the atlas palette. */
  seat: { umber: string; mix: number; paper: string; plate: string; plateMilitary: string; border: Record<Faction, string> };
  /** The pen-and-parchment inks every sprite and overlay shares (counters, banners, tags, halos, cues). */
  tone: { ink: string; ink2: string; paper: string; vellum: string; rule: string; red: string; light: string; shadow: string; good: string; bad: string; gold: string; goldNotable: string; growth: string; production: string; chevron: string; chevronEdge: string; iron: string; track: string; wash: string; attackWash: string; /** A target out of sight on the 3D table's dark crowns. */ woodWash: string; woodDash: string };
  /** Barbarians: an aged plate hatched dark, ink rims and the one accent red. */
  barb: { plate: string; ink: string; blood: string };
  /** Screen-space pen weights (CSS px), the one set every map sprite and overlay draws with. */
  pen: { hair: number; thin: number; line: number; heavy: number };
  /** The Yam Relay Station's landmark (`yamRelayStation.ts`): rhumb lines across the holder's land and the compass-rose plaque. */
  hall: { plaque: number; plaqueRim: number; rhumbStart: number; rhumbEnd: number; rhumbStartFar: number; rhumbEndFar: number; remembered: number; reach: number };
  /** Lens washes: translucent over the terrain, with only a thin accent line stronger. */
  lens: { wash: number; faded: number; rim: number; ink: string; paper: string; badge: string; badgeText: string; settle: Record<SiteBand, string>; /** How much of each band's colour covers the ground: Poor is a faint tint, Exceptional nearly opaque. */ settleAlpha: Record<SiteBand, number> };
  /** Resource categories for far-zoom marks. */
  resources: { bonus: string; strategic: string };
  /** Overlay inks: route, selection, reach, labels. */
  ink: {
    route: string;
    routeShadow: string | null;
    routeDash: number[] | null;
    attack: string;
    select: string;
    reachFill: string;
    reachEdge: string;
    reachDash: number[] | null;
    hover: string;
    marker: string;
    markerFill: string;
    sea: string;
    /** Sea names on the 3D table. */
    deepSea: string;
    deepSeaEdge: string;
    land: string;
    ruin: string;
  };
}

export const ATLAS: MapStyle = {
  id: 'atlas',
  pal: {
    Ocean: '#93b6bf',
    Coast: '#b4cfd1',
    Grassland: '#b3bf85',
    Plains: '#d8cb93',
    Forest: '#8ea473',
    Hills: '#cdb283',
    Desert: '#e8d4a0',
    Tundra: '#d9dcd2',
    Mountains: '#c2b194',
  },
  grid: 'rgba(70,52,28,.14)',
  tableGridArt: { light: 'rgba(246,238,218,.16)', dark: 'rgba(44,32,16,.3)', casing: 2.6, core: 1 },
  gridWater: 'rgba(40,80,90,.1)',
  unexplored: '#ebe2cb',
  fog: { tint: '#f5eedb', alpha: 0.34, glyph: 0.75 },
  border: { width: 1.3, band: 8, bandAlpha: 0.32, tint: 0.07 },
  borders: {
    // A: a bold seat-colour line with a thin ink edge and a narrow inner band, about a third of a hex deep.
    a: { tint: 0.08, band: 12, bandMin: 5, bandAlpha: 0.55, line: 3.4, lineMin: 2.6, ink: 1.1, inkMin: 1, inkAlpha: 0.85, outer: 0, outerMin: 0, outerMix: 0, shared: 1 },
    // B: Civ-style two-tone: the seat colour inside, a lighter line of it outside, and a soft tint over the whole territory.
    b: { tint: 0.2, band: 10, bandMin: 4, bandAlpha: 0.3, line: 2.8, lineMin: 2.2, ink: 0, inkMin: 0, inkAlpha: 0, outer: 1.7, outerMin: 1.3, outerMix: 0.62, shared: 1 },
    // C: A with a clear tint over the whole territory and a heavier ink rule where two empires meet.
    c: { tint: 0.18, band: 14, bandMin: 6, bandAlpha: 0.5, line: 3.4, lineMin: 2.6, ink: 1.1, inkMin: 1, inkAlpha: 0.9, outer: 0, outerMin: 0, outerMix: 0, shared: 1.9 },
  },
  seat: {
    umber: '#3b2a1a', mix: 0.3, paper: '#f2ead8', plate: '#f7f1e3', plateMilitary: '#e9dfc6',
    // Border lines and washes: each faction's hue family (theme.ts FACTION_PALETTE), with the lightness staggered so that no
    // two factions collapse together for protan, deutan or tritan sight (seatColors.test.ts checks it).
    border: {
      Athens: '#4f93ff', Celts: '#37c095', Sparta: '#b7000f', Mongols: '#bd8625', Byzantium: '#7e3298', Egypt: '#498d54', Rome: '#814a46',
      India: '#f255a7', Aztecs: '#c1c21c', Germany: '#727272', Switzerland: '#065a66', Russia: '#0c2050', Inca: '#520a2c',
    },
  },
  tone: {
    ink: '#2b2419', ink2: '#5b503f', paper: '#f2ead8', vellum: '#f7f1e3', rule: '#9d8c6c', red: '#9a3322', light: '#fbf6ea',
    shadow: 'rgba(50,38,20,.28)', good: '#2f7a2b', bad: '#d6362b', gold: '#80620d', goldNotable: '#276b78',
    growth: '#4e762e', production: '#965020', chevron: '#f2cf62', chevronEdge: '#e9c35a', iron: '#d6d0c3', track: '#dfd2b5',
    wash: 'rgba(80, 82, 82, 0.20)', attackWash: 'rgba(80, 82, 82, 0.65)', woodWash: 'rgba(66, 70, 72, 0.62)', woodDash: 'rgba(226, 226, 216, 0.9)',
  },
  barb: { plate: '#d8cdb3', ink: '#2b2419', blood: '#9a3322' },
  pen: { hair: 0.6, thin: 1, line: 1.5, heavy: 2.2 },
  hall: { plaque: 0.5, plaqueRim: 0.85, rhumbStart: 0.62, rhumbEnd: 0.18, rhumbStartFar: 0.5, rhumbEndFar: 0.14, remembered: 0.6, reach: 6.2 },
  lens: { wash: 0.6, faded: 0.38, rim: 1, ink: '#2b2419', paper: '#f5eedb', badge: '#704509', badgeText: '#fff8df', settle: { Poor: '#17a05e', Fair: '#0e8a4c', Good: '#097238', Great: '#06552c', Exceptional: '#033820' }, settleAlpha: { Poor: 0.26, Fair: 0.5, Good: 0.66, Great: 0.77, Exceptional: 0.84 } },
  resources: { bonus: '#3f8a5c', strategic: '#b3392b' },
  ink: {
    route: '#9a3322',
    routeShadow: null,
    routeDash: [6, 4],
    attack: '#a3392a',
    select: '#9a3322',
    reachFill: 'rgba(255,250,235,.28)',
    reachEdge: '#2b2419',
    reachDash: [1.5, 3],
    hover: 'rgba(43,36,25,.7)',
    marker: '#9a3322',
    markerFill: '#f4ecd9',
    sea: 'rgba(40,70,78,.75)',
    deepSea: '#f4ecd9',
    deepSeaEdge: 'rgba(14,40,52,.85)',
    land: 'rgba(70,52,28,.55)',
    ruin: '#6b4a2a',
  },
};

export const MAP_STYLES: Record<LookId, MapStyle> = { atlas: ATLAS };

/** An empire's colour as the map draws it (counter rims, borders, roots, rings): its faction's hue kept, chroma toned down. Hex, so `rgba()` works on it. */
export function mapPlayerColor(owner: number | null | undefined): string {
  const faction = seatColorFaction(owner);
  return faction ? mapFactionColor(faction) : '#888888';
}

/** A faction's colour as the map draws it. */
export function mapFactionColor(faction: Faction): string {
  const { umber, mix } = ATLAS.seat;
  const base = factionColor(faction);
  const to = (hex: string, i: number) => parseInt(hex.slice(i, i + 2), 16);
  const part = (i: number) => Math.round(to(base, i) * (1 - mix) + to(umber, i) * mix).toString(16).padStart(2, '0');
  return `#${part(1)}${part(3)}${part(5)}`;
}

/** An empire's colour for the bolder border looks: hue family kept, lightness spread so neighbours stay apart for colour-blind players. */
export function mapBorderColor(owner: number | null | undefined): string {
  const faction = seatColorFaction(owner);
  return faction ? ATLAS.seat.border[faction] : '#888888';
}

/** Light on dark, 1 to 21 (WCAG contrast ratio) between two hex colours. */
export function contrast(a: string, b: string): number {
  const lum = (hex: string) => {
    const [r, g, bl] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** The edge that sets a mark in `color` off from any ground: pale round a dark colour, ink round a light one. */
export function markEdge(color: string): string {
  const { light, ink } = ATLAS.tone;
  return contrast(color, light) >= contrast(color, ink) ? light : ink;
}

/** The same colour thinned toward parchment, for small plates that hold a numeral. */
export function mapPlayerTint(owner: number | null | undefined, paperMix = 0.4): string {
  const { paper } = ATLAS.seat;
  const c = mapPlayerColor(owner);
  const to = (hex: string, i: number) => parseInt(hex.slice(i, i + 2), 16);
  const part = (i: number) => Math.round(to(c, i) * (1 - paperMix) + to(paper, i) * paperMix).toString(16).padStart(2, '0');
  return `#${part(1)}${part(3)}${part(5)}`;
}
