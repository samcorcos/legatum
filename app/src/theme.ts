import type { Faction, PlayerPublic } from './types';

/**
 * Each faction keeps one colour in every game (the way Civ gives each leader a preferred colour):
 * Sparta is always crimson, Athens azure. `color` is the bright UI colour for the map and dark
 * panels; `ink` is its shade for ink on parchment: outlines, bars, bands and glyphs. The bright
 * colours are faint against the paper (steel 1.1:1, lime 1.4:1, jade 1.5:1, amber 1.7:1), so each
 * ink keeps its hue recognisable at 3:1 or better on --panel, and none sits within 20 degrees of
 * the gilt (#8f6f1c), which is reserved for "yours". Fills and tints keep the bright colour itself.
 * A unit on the 3D map has only its colour to say whose it is, so every pair keeps apart as the map draws it, for
 * colour-blind players too (the `seatColors` test). Run that test after changing any of them.
 */
export const FACTION_PALETTE: Record<Faction, { color: string; ink: string }> = {
  Sparta: { color: '#e5534b', ink: '#cf3d35' }, // crimson
  Athens: { color: '#4aa8ff', ink: '#1b6fb8' }, // azure
  Byzantium: { color: '#8a3aac', ink: '#7c4fd0' }, // violet, the imperial purple
  Celts: { color: '#3fd6a4', ink: '#168a63' }, // jade
  Mongols: { color: '#dc9610', ink: '#c4571a' }, // amber, its ink shifted toward orange so it never reads as the gilt that means "yours"
  India: { color: '#fb7ecc', ink: '#c23f92' }, // rose
  Aztecs: { color: '#b9d24a', ink: '#6b8a1f' }, // lime
  Germany: { color: '#d8dde3', ink: '#5f6b7a' }, // steel
  Switzerland: { color: '#1fa3a8', ink: '#12858c' }, // deep teal
  Egypt: { color: '#048d32', ink: '#1e6549' }, // Nile green, darker than the Celts' jade and well clear of Switzerland's teal
  Rome: { color: '#b68d75', ink: '#84462d' }, // terracotta
  Russia: { color: '#5c70e6', ink: '#3043b2' }, // imperial cobalt
  Inca: { color: '#c43b78', ink: '#8f1f52' }, // Andean cochineal plum
  Mali: { color: '#14245e', ink: '#14245e' }, // Sahelian indigo
};

/**
 * The faction whose colour each empire wears, by player id. Normally its own faction; when two
 * empires share a faction (the lobby allows it), the later one takes the colour of a faction that
 * is not in the game, so no two empires ever share a colour.
 */
export function colorFactions(factions: readonly Faction[]): Faction[] {
  const free = (Object.keys(FACTION_PALETTE) as Faction[]).filter((f) => !factions.includes(f));
  const seen = new Set<Faction>();
  return factions.map((f) => {
    if (!seen.has(f)) { seen.add(f); return f; }
    return free.shift() ?? f;
  });
}

/** `colorFactions` for a view's players. An online guest is told the colours: it does not know every people that plays. */
export function colorsOf(players: readonly Pick<PlayerPublic, 'faction' | 'wears'>[]): Faction[] {
  const own = colorFactions(players.map((p) => p.faction));
  return players.map((p, i) => p.wears ?? own[i]!);
}

let seatFactions: Faction[] = [];
let hiddenSeats: ReadonlySet<number> = new Set();

/**
 * The game on screen: which faction's colour each player id wears (see colorFactions). Set by the store whenever a game's players are known.
 * `hidden`: the empires this seat has not met (`unmetSeats`). They wear no colour, so every surface paints them grey. `worn`: the colours, when the host sent them (`colorsOf`).
 */
export function setSeatFactions(factions: readonly Faction[], hidden: ReadonlySet<number> = new Set(), worn: Faction[] = colorFactions(factions)) {
  seatFactions = worn;
  hiddenSeats = hidden;
}

/** The faction whose colour this player id wears, or undefined for barbarians, unknown ids, an empire not met yet and no game. */
export const seatColorFaction = (id: number | null | undefined): Faction | undefined =>
  id === null || id === undefined || hiddenSeats.has(id) ? undefined : seatFactions[id];

/** Barbarians (core PlayerId::BARBARIAN = 255): brick red on black, never a seat color. */
export const BARBARIAN_COLOR = '#b3261e';

export const factionColor = (f: Faction) => FACTION_PALETTE[f].color;

/** An empire's colour: its faction's, resolved from the game on screen. Barbarians keep brick red; no owner, an empire not met yet or no game is grey. */
export const playerColor = (id: number | null | undefined) => {
  const f = seatColorFaction(id);
  return id === 255 ? BARBARIAN_COLOR : f ? factionColor(f) : '#888';
};

/** The two inks for a number or glyph on a coloured ground, with what brand/tokens.css makes them. */
export const GROUND_INKS = { 'var(--on-player)': '#08101f', 'var(--panel)': '#f2ead8' } as const;
/** The ink for a number or glyph on this colour: the better of the two, or plain black or white where neither reaches 4.5:1. */
export const inkOn = (ground: string): string => {
  const best = (inks: [string, string][]) => inks.map(([ink, hex]) => [ink, contrast(ground, hex)] as const).sort((a, b) => b[1] - a[1])[0]!;
  const [ink, ratio] = best(Object.entries(GROUND_INKS));
  return ratio >= 4.5 ? ink : best([['#000000', '#000000'], ['#ffffff', '#ffffff']])[0];
};

/** The parchment-safe shade of a faction's colour (see FACTION_PALETTE). */
export const factionInk = (f: Faction) => FACTION_PALETTE[f].ink;

/** The parchment-safe shade of an empire's colour; barbarians and unknowns keep their colour. */
export const playerInk = (id: number | null | undefined) => {
  const f = seatColorFaction(id);
  return id === 255 ? BARBARIAN_COLOR : f ? factionInk(f) : '#888';
};

/** The parchment-safe shade of a faction colour given as a hex (a crest's ring or glyph); any other colour passes through. */
export const inkOfColor = (color: string): string => {
  const entry = Object.values(FACTION_PALETTE).find((p) => p.color === color);
  return entry ? entry.ink : color;
};

/**
 * Health at a glance, the same on every surface (map tokens, city bars, the
 * unit panel): green when healthy, through amber, to red when low. Readable on paper and lapis.
 */
export function healthColor(fraction: number): string {
  const f = Math.max(0, Math.min(1, fraction));
  if (f > 0.6) return '#3f9b3a';
  if (f > 0.3) return '#e0a526';
  return '#d6362b';
}


/** Light on dark, 1 to 21 (WCAG contrast ratio) between two hex colours. */
export function contrast(a: string, b: string): number {
  const lum = (hex: string) => {
    const [r, g, bl] = hexToRgb(hex.length === 4 ? hex.replace(/[0-9a-f]/gi, '$&$&') : hex).map((c) => c / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r! + 0.7152 * g! + 0.0722 * bl!;
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
}

/** Tiny territory edges cannot fit numbers: keep a distinct pattern for each player. */
export const PLAYER_BORDER_DASH = [[], [6, 3], [2, 3], [8, 3, 2, 3], [10, 4], [4, 3, 4, 7], [8, 3, 2, 3, 2, 3], [2, 3, 2, 7]];

/** Yield inks from brand/tokens.css. CSS values: use in styles, not on canvas. */
export const YIELD_COLORS = {
  food: 'var(--y-food)',
  production: 'var(--y-production)',
  gold: 'var(--y-gold)',
  science: 'var(--y-science)',
} as const;

export function hexToRgb(c: string): [number, number, number] {
  const n = parseInt(c.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function rgba(c: string, a: number): string {
  const [r, g, b] = hexToRgb(c);
  return `rgba(${r},${g},${b},${a})`;
}
