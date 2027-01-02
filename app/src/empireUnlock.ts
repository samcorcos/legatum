// When the Empire view opens (#4798): one rule, asked by everything that leads to it. Before that the map plays as it does without the view.
import { ageName, eraName } from './data';
import { isReadOnlyObserver, useGame, type State } from './store';
import type { PlayerView } from './types';

/** The World Age that opens the Empire view for every empire at once: the Medieval Age. */
export const EMPIRE_AGE = 3;

let asked: boolean | undefined;
/** Whether this page has the Empire view at all: yes, unless it was opened with `?empirezoom=0`. Read once. That way back goes when the
 *  old Cities, Army and Diplomacy windows are deleted (#5068, part 3). */
export function empireSwitchOn(): boolean {
  return asked ??= typeof window === 'undefined' || new URLSearchParams(window.location.search).get('empirezoom') !== '0';
}

type Seen = Pick<State, 'observer' | 'spectator' | 'views' | 'seat'>;
/** Whether the view is open in this game now. Someone who only watches, an eliminated player included, never waits for it. */
export function empireOpenIn(s: Seen): boolean {
  return isReadOnlyObserver(s) || (s.views?.[s.seat]?.world_age ?? 1) >= EMPIRE_AGE;
}
export const empireOpen = (): boolean => empireSwitchOn() && empireOpenIn(useGame.getState());
export const useEmpireOpen = (): boolean => useGame(empireOpenIn) && empireSwitchOn();

/** Why the Empire button is locked. */
export const empireLockText = (view: Pick<PlayerView, 'world_age'>): string =>
  `Opens for everyone when the ${ageName(eraName(EMPIRE_AGE - 1))} begins. The world is now in the ${ageName(eraName((view.world_age ?? 1) - 1))}.`;
