import { useEffect, useState } from 'react';
import { useGame } from '../store';
import { observerAnimElapsedMs } from '../observer';
import { Cinematic } from './Cinematic';
import './eraTakeover.css';
import { filmUrl } from './filmManifest';
import type { Moment } from './moments';

// The first barbarian raid on one of your cities (a loot or a burn) plays a short film once per game, then the city's
// own card says what was lost. "Seen" is kept per game and seat in browser storage, so a reload, a reopened report or
// a later raid never plays it again; a game loaded from a file starts a new record.
const FILM = 'barbarian-raid';
const key = (campaign: string, seat: number) => `legatum.raidFilm.${campaign}.${seat}`;
const storage = () => { try { return globalThis.localStorage ?? null; } catch { return null; } };

/** Whether this game's seat has yet to see the raid film (and there is a film to see). */
export function raidFilmWanted(campaign: string, seat: number): boolean {
  if (!filmUrl(FILM)) return false;
  try { return storage()?.getItem(key(campaign, seat)) !== '1'; } catch { return true; }
}

export function markRaidFilmSeen(campaign: string, seat: number): void {
  try { storage()?.setItem(key(campaign, seat), '1'); } catch { /* storage blocked: it may play again next raid */ }
}

/** The raid film as a held moment: Skip, Esc, a click, its end or a load error all move on to the city's card. */
export function RaidFilm({ moment, campaign, dismiss }: { moment: Moment; campaign: string; dismiss(): void }) {
  const src = filmUrl(FILM);
  // The film waits for the turn's combat playback on the map (the loot itself) to finish first.
  // Measured on the playback clock, so a playback held for its sprite sheets (or sped up) is waited for exactly.
  const anim = useGame((s) => s.anim);
  const waitMs = () => {
    if (!anim?.plan) return 0;
    if (anim.hold) return Infinity;
    const left = Math.max(anim.duration, anim.plan.total) - observerAnimElapsedMs(anim, performance.now());
    return left / Math.max(0.25, anim.rate ?? 1);
  };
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
