import { useState } from 'react';
import { useGame } from '../store';
import type { TeamId } from '../types';

/** Limited wars: whether this deal is on the peace table instead, to ask for a city; it opens there on one already queued. */
export function useAsking(team: TeamId) {
  return useState(() => { const s = useGame.getState(); return (s.orders[s.seat] ?? []).some((o) => o.type === 'ProposeSettlement' && o.to === team && o.cities.length > 0); });
}
