// City pins: tiles a player has marked for future cities. A pin is a private note. It is never an order and never part
// of the game state or a save: this browser keeps them for each game and player, so they survive a reload.
import { create } from 'zustand';
import { minCityGap } from './data';
import { distance, hexEq } from './hex';
import { siteBlocker } from './settlement';
import type { Hex, PlayerView } from './types';

const MEMORY = 'legatum.city-pins.v1';
/** The games remembered, newest last, and the pins kept in each. */
const MAX_GAMES = 32;
const MAX_PINS = 64;
const NO_PINS: Hex[] = [];

type PinsByGame = Record<string, Hex[]>;

const isHex = (h: unknown): h is Hex => !!h && typeof h === 'object' && Number.isInteger((h as Hex).q) && Number.isInteger((h as Hex).r);

type Edit = { key: string; edit: (pins: Hex[]) => Hex[] };
/** Changes the browser refused to save. They are made again on top of whatever is saved next. */
let unsaved: Edit[] = [];

/** The browser's copy, with this page's unsaved changes made to it. */
function current(): PinsByGame {
  let games: PinsByGame = {};
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(MEMORY) ?? '{}');
    if (raw && typeof raw === 'object' && !Array.isArray(raw))
      games = Object.fromEntries(Object.entries(raw).flatMap(([key, list]) => Array.isArray(list) ? [[key, list.filter(isHex).slice(-MAX_PINS)]] : []));
  } catch { /* Storage is off or damaged: start from no pins. */ }
  for (const { key, edit } of unsaved) {
    const { [key]: old = NO_PINS, ...others } = games;
    const pins = edit(old).slice(-MAX_PINS);
    games = Object.fromEntries([...Object.entries(others).slice(1 - MAX_GAMES), ...(pins.length ? [[key, pins] as const] : [])]);
  }
  return games;
}

export const usePins = create<{ games: PinsByGame }>(() => ({ games: current() }));

// The same game open in another tab: its pins show here too.
if (typeof window !== 'undefined') window.addEventListener('storage', (e) => {
  if (e.key === MEMORY || e.key === null) usePins.setState({ games: current() });
});

/** Changes one game's pins. The change is made to the browser's copy, which another tab may have changed. */
export function editPins(key: string, edit: (pins: Hex[]) => Hex[]): void {
  unsaved.push({ key, edit });
  const games = current();
  usePins.setState({ games });
  try { localStorage.setItem(MEMORY, JSON.stringify(games)); unsaved = []; } catch { /* Storage is off or full: tried again with the next change. */ }
}

export const pinsOf = (games: PinsByGame, key: string | null): Hex[] => (key && games[key]) || NO_PINS;

/** The pins still worth showing: a tile where a city now stands has done its job. */
export const openPins = (view: PlayerView, pins: readonly Hex[]): Hex[] =>
  pins.filter((p) => !view.cities.some((c) => hexEq(c.pos, p)));

/** A pin whose tile can no longer take a city, by the engine's founding rule. */
export const pinBlocked = (view: PlayerView, pin: Hex): boolean => siteBlocker(view, pin) !== null;

/** The pin that would stand too close to a city on `hex`, if any. The pin's own tile does not count. */
export function pinTooClose(view: PlayerView, pins: readonly Hex[], hex: Hex): Hex | undefined {
  const gap = minCityGap(view.players.find((p) => p.id === view.me)?.faction ?? 'Athens');
  return pins.find((p) => !hexEq(p, hex) && distance(p, hex) <= gap);
}

/** Pins a tile, unless a pin another tab has just added stands too close. */
export const addPin = (view: PlayerView, key: string, hex: Hex): void =>
  editPins(key, (pins) => pins.some((p) => hexEq(p, hex)) || pinTooClose(view, openPins(view, pins), hex) ? pins : [...pins, hex]);

export const removePin = (key: string, hex: Hex): void => editPins(key, (pins) => pins.filter((p) => !hexEq(p, hex)));
