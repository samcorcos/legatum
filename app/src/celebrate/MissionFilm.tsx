import { useCallback, useEffect, useRef } from 'react';
import { Cinematic } from './Cinematic';
import { filmUrl } from './filmManifest';
import { markMissionFilmSeen, type MissionFilmCard } from './missionFilmModel';
import './momentFilm.css';

/**
 * One-scene film for a newly begun mission (#5330): plays the film with its historical caption over the lower third,
 * holds on the last clear frame until Continue/Return/Esc, and returns straight to the map when dismissed or if the
 * film fails to load (no fallback still card: the player has just read the mission card).
 */
export function MissionFilm({ card, owner, campaign, dismiss, onFilmDone }: {
  card: MissionFilmCard;
  owner: number;
  campaign: string;
  dismiss(): void;
  onFilmDone?(): void;
}) {
  const src = filmUrl(card.id);
  const closed = useRef(false);
  const callbacks = useRef({ dismiss, onFilmDone });
  callbacks.current = { dismiss, onFilmDone };

  const close = useCallback(() => {
    if (closed.current) return;
    closed.current = true;
    callbacks.current.onFilmDone?.();
    callbacks.current.dismiss();
  }, []);

  // Missing film asset must advance the queue immediately instead of stalling on a held moment.
  useEffect(() => {
    if (src || closed.current) return;
    closed.current = true;
    callbacks.current.dismiss();
  }, [src]);

  if (!src) return null;
  return <div className="moment-film" data-game-overlay="film" role="dialog" aria-modal="true" aria-label={card.title}>
    <Cinematic
      src={src}
      kicker={card.kicker}
      title={card.title}
      scene={{ line: card.line, onContinue: close }}
      started={() => markMissionFilmSeen(campaign, owner, card.key)}
      done={close}
      testId="mission-film"
    />
  </div>;
}
