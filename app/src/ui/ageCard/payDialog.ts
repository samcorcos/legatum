// Which Age card's Pay plate is open. Its own small store: the plate is opened from the sidebar card, the score ledger
// and the top bar, and none of them owns it.
import { create } from 'zustand';

interface AgePayState {
  /** The Age whose card is being weighed, or null when the plate is closed. */
  era: number | null;
  open(era: number): void;
  close(): void;
}

export const useAgePay = create<AgePayState>((set) => ({
  era: null,
  open: (era) => set({ era }),
  close: () => set({ era: null }),
}));
