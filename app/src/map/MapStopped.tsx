import { useEffect, useRef, useState } from 'react';
import { heldMoment } from '../celebrate/moments';
import { useCelebration } from '../celebrate/MomentLane';
import { observerAnimElapsedMs } from '../observer';
import { useMapDisplay } from '../platform/mapDisplay';
import { useGame } from '../store';
import { noteSpot, underPanel, type NoteRoom } from './hudObserver';

/** How long the note stays where the player can see it. */
const NOTE_MS = 8000;
const LOOK_MS = 200;
/** The note's size, two lines of text (`.map-stopped` in styles.css). */
const W = 300, H = 52;

const TEXT = {
  start: "The 3D map couldn't start. You can try again in Settings.",
  running: 'The 3D map stopped. You can try again in Settings.',
};

/** Whether a turn is being worked out or still plays on the map. The store keeps a playback that is over until the next one. */
function playing(): boolean {
  const { anim, busy } = useGame.getState();
  if (!anim || busy) return !!busy;
  return !!anim.hold || observerAnimElapsedMs(anim, performance.now()) < Math.max(anim.duration, anim.plan?.total ?? 0, anim.moments?.total ?? 0, anim.board?.total ?? 0);
}

/** Whether something hides the note's place: a dialog, a full screen, a rival's banner, or another tab. */
const covered = () => document.hidden || !!document.querySelector('dialog[open], [data-game-overlay], .era-notice');

/**
 * Says on the map, once for each failure, that the map is 2D again. It waits for the turn to play out and for the map
 * to be in view, and a cover that opens over it stops its clock. It keeps the place it took, clear of the towns' plates,
 * unless a panel opens there. A click goes through it.
 */
export function MapStopped({ room }: { room: () => NoteRoom }) {
  const failed = useMapDisplay((s) => s.failed);
  const untold = useMapDisplay((s) => s.untold);
  const { active, holding } = useCelebration();
  const waits = holding || heldMoment(active);
  const [note, setNote] = useState<'start' | 'running' | null>(null);
  const left = useRef(0);
  const [spot, setSpot] = useState({ x: 0, y: 0, w: W, h: H });
  const asks = useRef(room);
  asks.current = room;
  useEffect(() => {
    if (!untold || waits) return;
    const look = () => {
      if (playing() || covered()) return;
      left.current = NOTE_MS;
      setSpot(noteSpot(asks.current(), W, H));
      setNote(untold);
      useMapDisplay.setState({ untold: undefined });
    };
    look();
    const timer = setInterval(look, LOOK_MS);
    return () => clearInterval(timer);
  }, [untold, waits]);
  useEffect(() => {
    if (!note) return;
    let last = performance.now(), hid = covered();
    const look = () => {
      // A busy page looks later than it asked to, so the time that passed is what counts.
      const now = performance.now(), hides = covered();
      if (!hid && !hides) left.current -= now - last;
      last = now;
      hid = hides;
      if (left.current <= 0) setNote(null);
      setSpot((s) => underPanel(s, asks.current()) ? noteSpot(asks.current(), W, H) : s);
    };
    const timer = setInterval(look, LOOK_MS);
    // A browser may stop a hidden tab's timers, so no look would find it hidden.
    document.addEventListener('visibilitychange', look);
    return () => { clearInterval(timer); document.removeEventListener('visibilitychange', look); };
  }, [note]);
  // A new choice of view answers it.
  useEffect(() => { if (!failed) setNote(null); }, [failed]);
  // The paragraph is always there, so a screen reader hears its words arrive.
  return <p className="map-starting map-stopped" aria-live="polite" style={{ left: spot.x, top: spot.y }}>{note && TEXT[note]}</p>;
}
