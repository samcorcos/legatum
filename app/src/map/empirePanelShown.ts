import { create } from 'zustand';

/** Whether any of the Empire view's side panel is on the screen. This Turn is drawn there then, and beside the turn button otherwise. */
export const useEmpirePanel = create<{ shown: boolean }>(() => ({ shown: false }));
