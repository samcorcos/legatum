// What the missions screens have open: its own small store, shared by the desktop page and the phone's. The page itself
// opens with the victory race (`vpExpanded`); this says which tab, whose tree, which mission, and whether you are
// choosing its city on the map.
import { create } from 'zustand';
import { useGame } from '../store';
import type { CityId, PlayerId } from '../types';
import type { Slot } from './model';

interface MissionsUi {
  tab: 'missions' | 'ledger';
  /** Whose tree; null is your own. */
  player: PlayerId | null;
  slot: Slot | null;
  /** The phone's race page should open on its Missions tab (cleared once it has). */
  wanted: boolean;
  /** Choosing a city for this mission, over the map. */
  picking: Slot | null;
  /** The city you last pointed at there that could not take it. */
  city: CityId | null;
  /** A city just tapped on the map while choosing: the one selection that is a choice. The picker takes it and clears it. */
  tapped: CityId | null;
  /** The list is on screen: only then does the map hand it your clicks. */
  live: boolean;
  /** The list was opened from the keyboard, so it takes the focus. After a mouse click Return must stay the turn button's. */
  keys: boolean;
  set(next: Partial<Omit<MissionsUi, 'set'>>): void;
}
const CLOSED = { tab: 'missions', player: null, slot: null, wanted: false, picking: null, city: null, tapped: null, keys: false } as const;
export const useMissionsUi = create<MissionsUi>((set) => ({ ...CLOSED, live: false, set }));
// Nothing chosen or half chosen carries into another game, or to the next player on a shared screen.
useGame.subscribe((s, before) => { if (s.sessionResets !== before.sessionResets || s.seat !== before.seat) useMissionsUi.setState(CLOSED); });

/** Open the page on your own tree, or on `player`'s, with a mission selected when one is named. */
export function openMissions({ player = null, slot = null }: { player?: PlayerId | null; slot?: Slot | null } = {}): void {
  useMissionsUi.setState({ tab: 'missions', player, slot, wanted: true, picking: null, city: null });
  useGame.getState().set({ vpExpanded: true, diplomacyOpen: false, diplomacyTeam: null });
}
/** Leave the page for the map, to choose the mission's city there. `keys`: a key pressed the button. */
export function pickCity(slot: Slot, keys = false): void {
  useGame.getState().select(null);
  useMissionsUi.setState({ player: null, slot, picking: slot, city: null, tapped: null, keys });
  useGame.getState().set({ vpExpanded: false, diplomacyOpen: false, diplomacyTeam: null, reportOpen: false });
}
/** The score ledger itself: links that say "Score ledger" open that tab, not the tree. */
export function openLedger(): void {
  useMissionsUi.setState({ tab: 'ledger' });
  useGame.getState().set({ vpExpanded: true });
}
export const stopPicking = (): void => useMissionsUi.setState({ picking: null, city: null });
