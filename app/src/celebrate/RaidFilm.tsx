import { useEffect, useState } from 'react';
import { useGame } from '../store';
import { Cinematic } from './Cinematic';
import './eraTakeover.css';
import { filmUrl } from './filmManifest';
import type { Moment } from './moments';

// The raid film as a held moment (the rules of when it plays are `raidFilmModel.ts`, shared with the phone).
import { markRaidFilmSeen, RAID_FILM, raidFilmWaitMs } from './raidFilmModel';

export { markRaidFilmSeen, raidFilmWanted } from './raidFilmModel';

/** The raid film as a held moment: Skip, Esc, a click, its end or a load error all move on to the city's card. */
export function RaidFilm({ moment, campaign, dismiss }: { moment: Moment; campaign: string; dismiss(): void }) {
  const src = filmUrl(RAID_FILM);
  // The film waits for the turn's combat playback on the map (the loot itself) to finish first.
  // Measured on the playback clock, so a playback held for its sprite sheets (or sped up) is waited for exactly.
  const anim = useGame((s) => s.anim);
  const waitMs = () => raidFilmWaitMs(anim, performance.now());
  const [ready, setReady] = useState(() => waitMs() <= 0);
  useEffect(() => {
    const wait = waitMs();
    if (wait === Infinity) { setReady(false); return; }
    if (wait <= 0) { setReady(true); return; }
    setReady(false);
    const timer = setTimeout(() => setReady(true), wait);
    return () => clearTimeout(timer);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- waitMs reads only `anim`
  }, [anim]);
  if (!src || !ready) return null;
  return <div className="era-takeover raid-film filming" role="dialog" aria-modal="true" aria-label={moment.title} data-game-overlay>
    <Cinematic src={src} title={moment.title} kicker={moment.kicker} testId="raid-film" started={() => markRaidFilmSeen(campaign, moment.owner)} done={dismiss} />
  </div>;
}
