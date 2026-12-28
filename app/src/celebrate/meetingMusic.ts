// Stack-based ownership for `store.meetingPeople` so overlapping or transitioning
// diplomatic plates (PeaceTalks, MeetingTakeover) never clobber another active owner's music.
import { useEffect } from 'react';
import { useGame } from '../store';
import type { Faction } from '../types';

interface MusicOwner {
  token: symbol;
  faction: Faction;
}

const owners: MusicOwner[] = [];

export function acquireMeetingMusic(faction: Faction): () => void {
  const token = Symbol(faction);
  owners.push({ token, faction });
  useGame.setState({ meetingPeople: faction });
  return () => {
    const idx = owners.findIndex((o) => o.token === token);
    if (idx < 0) return;
    owners.splice(idx, 1);
    const next = owners[owners.length - 1]?.faction ?? null;
    if (next !== null || useGame.getState().meetingPeople === faction) {
      useGame.setState({ meetingPeople: next });
    }
  };
}

export function useMeetingMusic(faction: Faction | undefined): void {
  useEffect(() => {
    if (!faction) return;
    return acquireMeetingMusic(faction);
  }, [faction]);
}
