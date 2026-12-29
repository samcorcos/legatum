import type { ReactNode } from 'react';
import { atWar, barbariansSpareMe } from '../../diplomacy';
import { isBarbarian } from '../../barbarians';
import { builtInSiege, landMilitary } from '../../data';
import { distance } from '../../hex';
import { isReadOnlyObserver, useGame } from '../../store';
import type { CityView, Hex, PlayerView, UnitView } from '../../types';
import { useAdvisor } from '../advisorModel';
import { openAsk } from './askState';
import { QUESTIONS } from './questions';

export const AskIcon = () => <svg className="ask-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" aria-hidden="true">
  <path d="M4 5h16v11H11l-5 4v-4H4z" /><path d="M10 9a2 2 0 1 1 2.6 1.9c-.5.2-.6.5-.6 1M12 13.5v.3" strokeLinecap="round" />
</svg>;

/** One of the bar's written questions, in full. A click opens the bar on its answer. */
export const AskLink = ({ id, city }: { id: string; city?: CityView }) =>
  <button type="button" className="ask-link" onClick={() => openAsk(id)}><AskIcon /><span>{QUESTIONS.find((q) => q.id === id)!.ask({ city })}</span></button>;

/** A question offered because of what is happening. It goes with the advisor's tips. */
export function AskNudge({ id, when }: { id: string; when: boolean }): ReactNode {
  const tips = useAdvisor((s) => s.enabled), playing = useGame((s) => !isReadOnlyObserver(s) && !s.views?.[s.seat]?.finished);
  return tips && playing && when ? <AskLink id={id} /> : null;
}

const NEAR = 3;
const enemy = (v: PlayerView, owner: number) => owner !== v.me && (isBarbarian(owner) ? !barbariansSpareMe(v) : atWar(v, owner));

/** An enemy soldier in sight is close to a city that has no Walls. */
export const cityInDanger = (v: PlayerView, city: { pos: Hex; walls?: unknown }) =>
  !city.walls && v.units.some((u) => u.military && enemy(v, u.owner) && distance(u.pos, city.pos) <= NEAR);

/** A soldier without Siege is close to an enemy city with Walls. */
export const facesWalls = (v: PlayerView, u: UnitView) => u.owner === v.me && landMilitary(u.kind) && !u.siege && !builtInSiege(u.kind)
  && v.cities.some((c) => !!c.walls && enemy(v, c.owner) && distance(c.pos, u.pos) <= NEAR);
