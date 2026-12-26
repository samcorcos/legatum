import { Cinematic } from './Cinematic';
import './eraTakeover.css';
import type { Moment } from './moments';

// The raid film as a held moment (the rules and wait/finish machine are `raidFilmModel.ts`, shared with the phone).
import { markRaidFilmSeen, useRaidFilm } from './raidFilmModel';

export { markRaidFilmSeen, raidFilmWanted, type RaidFilmPhase } from './raidFilmModel';

/** The raid film as a held moment: Skip, Esc, a click, its end or a load error all move on to the city's card. */
export function RaidFilm({ moment, campaign, dismiss, onFilmDone }: { moment: Moment; campaign: string; dismiss(): void; onFilmDone?(): void }) {
  const { src, phase, finish } = useRaidFilm(dismiss, onFilmDone);

  if (!src || phase === 'done') return null;
  if (phase === 'waiting-combat') {
    return <span className="sr-only" data-testid="raid-film-waiting" data-raid-phase="waiting-combat" />;
  }
  return <div className="era-takeover raid-film filming" role="dialog" aria-modal="true" aria-label={moment.title} data-game-overlay data-raid-phase="playing">
    <Cinematic src={src} title={moment.title} kicker={moment.kicker} testId="raid-film" started={() => markRaidFilmSeen(campaign, moment.owner)} done={finish} />
  </div>;
}
