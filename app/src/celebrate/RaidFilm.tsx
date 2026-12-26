import { useCallback, useEffect, useRef, useState } from 'react';
import { useGame } from '../store';
import { Cinematic } from './Cinematic';
import './eraTakeover.css';
import { filmUrl } from './filmManifest';
import type { Moment } from './moments';

// The raid film as a held moment (the rules of when it plays are `raidFilmModel.ts`, shared with the phone).
import { markRaidFilmSeen, RAID_FILM, raidFilmWaitMs } from './raidFilmModel';

export { markRaidFilmSeen, raidFilmWanted } from './raidFilmModel';

export type RaidFilmPhase = 'waiting-combat' | 'playing' | 'done';

/** The raid film as a held moment: Skip, Esc, a click, its end or a load error all move on to the city's card. */
export function RaidFilm({ moment, campaign, dismiss, onFilmDone }: { moment: Moment; campaign: string; dismiss(): void; onFilmDone?(): void }) {
  const src = filmUrl(RAID_FILM);
  // The film waits for the turn's combat playback on the map (the loot itself) to finish first.
  // Measured on the playback clock, so a playback held for its sprite sheets (or sped up) is waited for exactly.
  const anim = useGame((s) => s.anim);
  const [phase, setPhase] = useState<RaidFilmPhase>(() => {
    if (!src) return 'done';
    return raidFilmWaitMs(anim, performance.now()) <= 0 ? 'playing' : 'waiting-combat';
  });
  const callbacks = useRef({ dismiss, onFilmDone });
  callbacks.current = { dismiss, onFilmDone };
  const dismissed = useRef(false);

  // Missing film asset must advance the queue immediately instead of stalling on a held moment.
  useEffect(() => {
    if (src || dismissed.current) return;
    dismissed.current = true;
    setPhase('done');
    callbacks.current.dismiss();
  }, [src]);

  useEffect(() => {
    if (!src || phase !== 'waiting-combat') return;
    const wait = raidFilmWaitMs(anim, performance.now());
    if (wait === Infinity) return;
    if (wait <= 0) { setPhase('playing'); return; }
    const timer = setTimeout(() => setPhase('playing'), wait);
    return () => clearTimeout(timer);
  }, [anim, phase, src]);

  const finish = useCallback(() => {
    if (dismissed.current) return;
    dismissed.current = true;
    setPhase('done');
    callbacks.current.onFilmDone?.();
    callbacks.current.dismiss();
  }, []);

  if (!src || phase === 'done') return null;
  if (phase === 'waiting-combat') {
    return <span className="sr-only" data-testid="raid-film-waiting" data-raid-phase="waiting-combat" />;
  }
  return <div className="era-takeover raid-film filming" role="dialog" aria-modal="true" aria-label={moment.title} data-game-overlay data-raid-phase="playing">
    <Cinematic src={src} title={moment.title} kicker={moment.kicker} testId="raid-film" started={() => markRaidFilmSeen(campaign, moment.owner)} done={finish} />
  </div>;
}
