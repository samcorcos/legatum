import { create } from 'zustand';

export type SectionName = 'Overview' | 'Cities' | 'Trade' | 'Diplomacy';
/** The Empire view's side panel. `shown`: any of it is on the screen; This Turn is drawn there then, and beside the turn button otherwise. `section`: the one that is open. */
export const useEmpirePanel = create<{ shown: boolean; section: SectionName }>(() => ({ shown: false, section: 'Overview' }));

/** Opens a section of the panel, from anywhere. */
export const openSection = (section: SectionName) => useEmpirePanel.setState({ section });
