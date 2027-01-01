import { create } from 'zustand';
import { useGame } from '../store';
import { useEmpire } from './empire';

export type SectionName = 'Overview' | 'Cities' | 'Army' | 'Trade' | 'Diplomacy';
/** The Empire view's side panel. `shown`: any of it is on the screen; This Turn is drawn there then, and beside the turn button otherwise. `section`: the one that is open.
 *  `wide`: the player asked for every column of the Cities or the Army table. */
export const useEmpirePanel = create<{ shown: boolean; section: SectionName; wide: boolean }>(() => ({ shown: false, section: 'Overview', wide: false }));

/** Opens a section of the panel, from anywhere. */
export const openSection = (section: SectionName) => useEmpirePanel.setState({ section });

/** Whether a window this wide has room for the wide panel beside the map, and beside a city's own panel when one is open. */
export const wideFits = (cityOpen: boolean): boolean => window.innerWidth >= (cityOpen ? 1280 : 960);

/** Whether the player is in the Empire view's list of cities. */
export const inCities = (): boolean => useEmpire.getState().empire && useEmpirePanel.getState().section === 'Cities';
/** The list of your cities: the Cities section in the Empire view, the Cities window on the close map. */
export function showCities() {
  if (useEmpire.getState().empire) openSection('Cities');
  else useGame.getState().set({ citiesOpen: true });
}
/** Opens that list, or closes it. */
export function toggleCities() {
  const s = useGame.getState();
  if (useEmpire.getState().empire) openSection(inCities() ? 'Overview' : 'Cities');
  else s.set({ citiesOpen: !s.citiesOpen });
}
