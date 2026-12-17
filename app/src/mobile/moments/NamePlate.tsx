// A new game on a phone (docs/design/phone-native/02-spec.md, section 6): there is no people introduction wall. `Play
// as …` drops straight to the map, and a name plate says who you lead for two seconds: the leader's portrait, the
// people and its motto, over the map, never blocking it. A tap puts it away sooner. It shows when the desktop's
// introduction would (`store.introSeats`: a game that has just begun, once per seat) and clears that seat when it goes,
// so anything waiting on the introduction (a promotion) follows. The people's rules are a tap away in How to Play.
import { useEffect } from 'react';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { FACTION_INFO, factionName } from '../../data';
import { useGame } from '../../store';
import type { PlayerView } from '../../types';
import './moments.css';

/** How long the name plate stays: long enough to read a name and a motto. */
const NAME_PLATE_MS = 2000;

export function NamePlate({ view }: { view: PlayerView }) {
  const seat = useGame((s) => s.seat);
  const up = useGame((s) => s.introSeats.includes(s.seat)) && view.turn === 1 && !view.finished;
  const done = () => useGame.setState((s) => ({ introSeats: s.introSeats.filter((x) => x !== seat) }));
  useEffect(() => {
    if (!up) return;
    const timer = setTimeout(done, NAME_PLATE_MS);
    return () => clearTimeout(timer);
  }, [up, seat]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!up) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  if (!faction) return null;
  const portrait = leaderPortraitUrl(faction, true);
  return <button type="button" className="m-fl m-name-plate" data-testid="name-plate" data-people={faction} onClick={done}
    aria-label={`You lead ${factionName(faction)}. ${FACTION_INFO[faction].motto}`}>
    {portrait && <img src={portrait} alt="" width={48} height={48} draggable={false} />}
    <span><small>You lead</small><b>{factionName(faction)}</b><i>{FACTION_INFO[faction].motto}</i></span>
  </button>;
}
