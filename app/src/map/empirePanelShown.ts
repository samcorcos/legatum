// The Empire Management workspace and the Empire map's Overview column (#4798, #5377): one panel, two layouts.
// On the zoomed-out Empire map it sits as a 352 px Overview column with launch buttons; opening any section widens it
// into the full-screen workspace without moving the camera.
import { create } from 'zustand';
import { feel } from '../feel';
import { usingTab } from '../lastInput';
import { useMissionsUi } from '../missions/state';
import { isGodView, useGame } from '../store';
import type { PendingDecision } from '../turnFlow';
import { closeTips } from '../ui/Tip';
import { hexEq } from '../hex';

/** Every section, in the order the workspace draws them. */
export const SECTION_NAMES = ['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy'] as const;
export type SectionName = (typeof SECTION_NAMES)[number];
/** `shown`: any of it is on the screen (workspace or Empire map Overview column); This Turn is drawn there then, and beside the turn button otherwise.
 *  `beside`: the full-screen workspace is open over whichever map is underneath. False on the Empire map's Overview column.
 *  `section`: the active workspace section.
 *  `ask`: what it needs from someone in God view first, said for a moment.
 *  `side`: a material opens on this side from the list. `relations`: Diplomacy shows its Relations tab. `news`: Trade shows who traded what. */
export const useEmpirePanel = create<{ shown: boolean; beside: boolean; section: SectionName; side?: 'buy' | 'sell'; relations?: boolean; news?: boolean; ask?: string }>(() => ({ shown: false, beside: false, section: 'Overview' }));
/** How far the workspace is faded in, 0 to 1. The Empire map's Overview column follows the map zoom (`EmpireView.tsx`). */
export const slide = { k: 0 };

/** Changes the active section of the workspace. */
export const openSection = (section: SectionName) => useEmpirePanel.setState({ section, side: undefined, relations: undefined, news: undefined });

/** In God view: what is true of every empire. Cities and units are one empire's, and the Spectating menu leads to each of them. */
const EVERYONE: readonly SectionName[] = ['Overview', 'Trade', 'Diplomacy'];

/** The sections available now: all five from turn 1, or the three whole-world sections in God view. */
export const sectionsNow = (god = false): readonly SectionName[] => (god ? EVERYONE : SECTION_NAMES);

/** What the keyboard opened it from, for the way back. */
let opener: HTMLElement | null = null, wantsKeys = false;
/** The keyboard goes into the workspace once its navigation is mounted (`EmpireView.tsx`). A mouse leaves focus with the map, where Return goes on with the turn. */
export function takeKeys() {
  if (!wantsKeys) return;
  wantsKeys = false;
  document.querySelector<HTMLElement>('.ep-nav [aria-current]')?.focus({ preventScroll: true });
}
/** Closes what would lie over the workspace: the pinned breakdown the link stood in, and any window. */
const CLEAR = { vpExpanded: false, reportOpen: false, techOpen: false };
/**
 * Opens a section in the full-screen workspace without moving the camera, on both 3D (Tactical or Empire) and 2D maps,
 * from turn 1. In God view nothing opens for Cities and Army: a toast says to pick an empire.
 */
export function openPanel(section: SectionName) {
  const s = useGame.getState(), { beside } = useEmpirePanel.getState();
  if (!s.views?.[s.seat]) return;
  if (isGodView(s) && !EVERYONE.includes(section)) {
    useEmpirePanel.setState({ ask: section === 'Army' ? 'Pick an empire to see its army.' : 'Pick an empire to see its cities.' });
    return;
  }
  closeTips();
  s.set(CLEAR);
  if (!beside) {
    const from = document.activeElement;
    opener = usingTab() && from instanceof HTMLElement && from !== document.body && !from.matches('[data-game-map]') ? from : null;
    wantsKeys = !!opener;
  }
  useEmpirePanel.setState({ beside: true });
  openSection(section);
}
/** Closes the full-screen workspace. The keyboard goes back to what opened it, or to the map. */
export function closePanel() {
  if (!useEmpirePanel.getState().beside) return;
  const at = document.activeElement, inside = !at || at === document.body || !!at.closest('.empire-panel');
  wantsKeys = false;
  useEmpirePanel.setState({ beside: false });
  if (inside) (opener?.isConnected ? opener : document.querySelector<HTMLElement>('[data-game-map]'))?.focus({ preventScroll: true });
  opener = null;
}
/** Whether the player has opened the workspace since this was called. The game then doesn't go on to the next unit by itself, which would close it. */
export function panelOpened(): () => boolean {
  const was = useEmpirePanel.getState().beside;
  return () => !was && useEmpirePanel.getState().beside;
}
let quiet = false;
/** Runs a camera move the game makes by itself, which leaves the workspace open. */
export function quietly(move: () => void) { quiet = true; move(); quiet = false; }
/** Actions that need the map close the workspace: ending the turn, choosing a unit, Show on map, and picking a tile or a mission's city.
 *  Below 960 px choosing a city also closes it, because there is no room beside the city panel. */
export function watchTheMap(): () => void {
  const picks = (s: ReturnType<typeof useGame.getState>) => !!s.place || !!s.air.what || s.mode !== 'normal';
  const games = useGame.subscribe((s, was) => {
    if (!useEmpirePanel.getState().beside) return;
    const unit = s.selection !== was.selection && (s.selection?.kind === 'unit' || s.selection?.kind === 'air');
    const city = s.selection?.kind === 'city' ? s.views?.[s.seat]?.cities.find((c) => c.id === s.selection!.id)?.pos : undefined;
    const noRoom = s.selection !== was.selection && s.selection?.kind === 'city' && window.innerWidth < 960;
    const shown = s.focus !== was.focus && !!s.focus?.clear && !quiet && !(city && hexEq(city, s.focus.hex));
    const readied = !!s.ready[s.seat] && !was.ready[was.seat];
    const turnChanged = !s.observer.active && was.views?.[was.seat]?.turn != null && s.views?.[s.seat]?.turn !== was.views[was.seat]!.turn;
    if (unit || noRoom || shown || readied || turnChanged || (picks(s) && !picks(was))) closePanel();
  });
  const missions = useMissionsUi.subscribe((s) => { if (s.picking) closePanel(); });
  return () => { games(); missions(); };
}
/** When the 3D Empire map switches to the 2D map, keep the workspace open if it was open (or open Overview if watching the Empire Overview column). */
export function keepPanel() {
  if (!useEmpirePanel.getState().shown) return;
  if (!useEmpirePanel.getState().beside) openSection('Overview');
  slide.k = 1;
  useEmpirePanel.setState({ beside: true });
}
/** The panel as a new game finds it. */
export const resetPanel = () => { slide.k = 0; opener = null; wantsKeys = false; useEmpirePanel.setState({ shown: false, beside: false, section: 'Overview', ask: undefined, side: undefined, relations: undefined, news: undefined }); };

/** Whether the player is in the Cities workspace. */
export const inCities = (): boolean => { const p = useEmpirePanel.getState(); return p.beside && p.section === 'Cities'; };
/** A choice made going down the Cities list: the next city of `pending` opens beside the list without moving the camera, and nothing else takes the player away. False anywhere else. */
export function nextInCities(pending: readonly PendingDecision[]): boolean {
  if (!inCities()) return false;
  const s = useGame.getState(), next = pending.find((d) => d.kind === 'city');
  if (next && 'id' in next) { s.select({ kind: 'city', id: next.id }, false); feel.select(); } else s.select(null);
  return true;
}
/** Opens Cities in the workspace, or closes the workspace if Cities is already open. */
export function toggleCities() {
  if (!inCities()) openPanel('Cities');
  else closePanel();
}
