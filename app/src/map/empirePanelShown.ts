// The one side panel of sections: part of the Empire view, or beside the close 3D map or the 2D map, where the player opens and closes it.
import { useSyncExternalStore } from 'react';
import { create } from 'zustand';
import { empireOpenIn, empireSwitchOn } from '../empireUnlock';
import { usingTab } from '../lastInput';
import { useMissionsUi } from '../missions/state';
import { isGodView, useGame } from '../store';
import type { PendingDecision } from '../turnFlow';
import { closeTips } from '../ui/Tip';
import { goTo, useEmpire } from './empire';
import { hexEq } from '../hex';

/** Every section, in the order the panel draws them. */
export const SECTION_NAMES = ['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy'] as const;
export type SectionName = (typeof SECTION_NAMES)[number];
/** `shown`: any of it is on the screen; This Turn is drawn there then, and beside the turn button otherwise. `section`: the one that is open.
 *  `beside`: the player opened it beside the close or the 2D map. The Empire view has it without that.
 *  `wide`: the player asked for every column of the Cities or the Army table.
 *  `ask`: what it needs from someone in God view first, said for a moment.
 *  `side`: a material opens on this side from the list. `relations`: the table of wars and Alliances is asked for. `news`: Trade shows who traded what. */
export const useEmpirePanel = create<{ shown: boolean; beside: boolean; section: SectionName; wide: boolean; side?: 'buy' | 'sell'; relations?: boolean; news?: boolean; ask?: string }>(() => ({ shown: false, beside: false, section: 'Overview', wide: false }));
/** How far it is out beside a map, 0 to 1. The Empire view's own way in follows its zoom (`EmpireView.tsx`). */
export const slide = { k: 0 };

/** Changes the section of the panel that is on the screen. */
export const openSection = (section: SectionName) => useEmpirePanel.setState({ section, side: undefined, relations: undefined, news: undefined });

const PAIRS: readonly (readonly SectionName[])[] = [['Cities', 'Army'], ['Diplomacy', 'Trade']];
/** The sections beside a map before the Empire view opens: the one asked for and the one that goes with it. */
const pairOf = (section: SectionName): readonly SectionName[] => PAIRS.find((p) => p.includes(section)) ?? [];

/** In God view: what is true of every empire. Cities and units are one empire's, and the Spectating menu leads to each of them. */
const EVERYONE: readonly SectionName[] = ['Overview', 'Trade', 'Diplomacy'];

/** The sections it has now, for the panel itself and for what points at it: all five once the Empire view is open in this game, and the pair before that. */
export const sectionsNow = (section: SectionName, open: boolean, god = false): readonly SectionName[] => (god ? EVERYONE : open ? SECTION_NAMES : pairOf(section));

/** What the keyboard opened it from, for the way back. */
let opener: HTMLElement | null = null, wantsKeys = false;
/** The keyboard goes into the panel it opened, once its sections are there (`EmpireView.tsx`). A mouse leaves it with the map, where Return goes on with the turn. */
export function takeKeys() {
  if (!wantsKeys) return;
  wantsKeys = false;
  document.querySelector<HTMLElement>('.ep-nav [aria-current]')?.focus({ preventScroll: true });
}
/** Closes what would lie over the panel: the pinned breakdown the link stood in, and any window. */
const CLEAR = { diplomacyOpen: false, citiesOpen: false, vpExpanded: false, reportOpen: false, techOpen: false };
/**
 * Opens a section, asked for by the player's click or key. On the 3D map the Empire view has it once that is open: the map zooms out to
 * it. Everywhere else it stands beside the map. False where there is no such panel: the old windows open then.
 * In God view nothing opens for Cities and Army, neither a section nor a window: a line says to pick an empire.
 */
export function openPanel(section: SectionName): boolean {
  const s = useGame.getState(), { beside } = useEmpirePanel.getState(), { ready, empire } = useEmpire.getState();
  if (!empireSwitchOn() || !s.views?.[s.seat]) return false;
  if (isGodView(s) && !EVERYONE.includes(section)) {
    useEmpirePanel.setState({ ask: section === 'Army' ? 'Pick an empire to see its army.' : 'Pick an empire to see its cities.' });
    return true;
  }
  closeTips();
  s.set(CLEAR);
  if (ready && empireOpenIn(s) && !beside) {
    openSection(section);
    if (!empire) goTo(true);
    return true;
  }
  if (!beside) {
    const from = document.activeElement;
    opener = usingTab() && from instanceof HTMLElement && from !== document.body && !from.matches('[data-game-map]') ? from : null;
    wantsKeys = !!opener;
  }
  useEmpirePanel.setState({ beside: true });
  openSection(section);
  return true;
}
/** Closes the panel beside the map. The keyboard goes back to what opened it, or to the map. */
export function closePanel() {
  if (!useEmpirePanel.getState().beside) return;
  const at = document.activeElement, inside = !at || at === document.body || !!at.closest('.empire-panel');
  wantsKeys = false;
  useEmpirePanel.setState({ beside: false });
  if (inside) (opener?.isConnected ? opener : document.querySelector<HTMLElement>('[data-game-map]'))?.focus({ preventScroll: true });
  opener = null;
}
let quiet = false;
/** Runs a camera move the game makes by itself, which leaves the panel open. */
export function quietly(move: () => void) { quiet = true; move(); quiet = false; }
/** What the player does on the map beside it closes the panel: choosing a unit, Show on map, and picking a tile or a mission's city.
 *  A narrow window has no map left between it and a city's own panel, so there choosing a city closes it too. */
export function watchTheMap(): () => void {
  const picks = (s: ReturnType<typeof useGame.getState>) => !!s.place || !!s.air.what || s.mode !== 'normal';
  const games = useGame.subscribe((s, was) => {
    if (!useEmpirePanel.getState().beside) return;
    const unit = s.selection !== was.selection && (s.selection?.kind === 'unit' || s.selection?.kind === 'air');
    const city = s.selection?.kind === 'city' ? s.views?.[s.seat]?.cities.find((c) => c.id === s.selection!.id)?.pos : undefined;
    const noRoom = s.selection !== was.selection && s.selection?.kind === 'city' && window.innerWidth < 960;
    const shown = s.focus !== was.focus && !!s.focus?.clear && !quiet && !(city && hexEq(city, s.focus.hex));
    if (unit || noRoom || shown || (picks(s) && !picks(was))) closePanel();
  });
  const missions = useMissionsUi.subscribe((s) => { if (s.picking) closePanel(); });
  // However the player leaves the Empire view, the next visit starts afresh.
  const views = useEmpire.subscribe((s, was) => { if (was.empire && !s.empire) cameOut = false; });
  return () => { games(); missions(); views(); };
}
/** The 3D map goes away under the Empire view, for the 2D map: what the player has open there stays, beside that map. */
export function keepPanel() {
  if (!useEmpirePanel.getState().shown || !useEmpire.getState().empire) return;
  slide.k = 1;
  useEmpirePanel.setState({ beside: true });
}
/** The Empire view has come in under the panel beside the map, and takes it over. */
export function handOver() {
  slide.k = 0;
  opener = null;
  useEmpirePanel.setState({ beside: false });
}

/** Whether a window this wide has room for the wide panel beside the map, and beside the open panel of a unit, an aircraft or a city. */
const wideFits = (open: boolean): boolean => window.innerWidth >= (open ? 1280 : 960);
const onResize = (change: () => void) => { window.addEventListener('resize', change); return () => window.removeEventListener('resize', change); };
/** One answer for the tables and the panel around them. The player's choice of every column stays, and comes back when that panel closes. */
export function useWideFits(): boolean {
  const open = useGame((s) => !!s.selection);
  return useSyncExternalStore(onResize, () => wideFits(open));
}
/** The panel as a new game finds it. */
export const resetPanel = () => { slide.k = 0; opener = null; wantsKeys = false; useEmpirePanel.setState({ shown: false, beside: false, section: 'Overview', wide: false, ask: undefined, side: undefined, relations: undefined, news: undefined }); };

/** Whether the player is in the panel's list of cities. */
export const inCities = (): boolean => { const p = useEmpirePanel.getState(); return (p.beside || useEmpire.getState().empire) && p.section === 'Cities'; };
/** A choice made going down that list: the next city of `pending` opens, and nothing else takes the player away. False anywhere else. */
export function nextInCities(pending: readonly PendingDecision[]): boolean {
  if (!inCities()) return false;
  const s = useGame.getState(), next = pending.find((d) => d.kind === 'city');
  if (next) s.openDecision(next); else s.select(null);
  return true;
}
/** The list of your cities: the Cities section, or the Cities window in a page without it. */
export function showCities() {
  if (!openPanel('Cities')) useGame.getState().set({ citiesOpen: true });
}
/** That list was asked for on the close map, which zoomed out for it. */
let cameOut = false;
/** Opens that list, or closes it: back to the close map if it was asked for there. */
export function toggleCities() {
  const s = useGame.getState();
  if (!inCities()) {
    const close = !useEmpire.getState().empire;
    if (openPanel('Cities')) cameOut = close;
    else s.set({ citiesOpen: !s.citiesOpen });
  } else if (useEmpirePanel.getState().beside) closePanel();
  else if (cameOut) goTo(false);
  else openSection('Overview');
}
