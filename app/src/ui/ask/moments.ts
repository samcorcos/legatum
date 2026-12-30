// The few moments the advisor steps forward for: War declared on you, a city about to fall, a rival or you close to winning.
import { relationWith } from '../../diplomacy';
import { atWarLine, NEAR_VP, nearestRival, rivalLine } from '../../rivalWin';
import { citiesUnderAttack } from '../../siege';
import type { Event, PlayerView } from '../../types';
import { HOLD_TURNS } from '../../victoryHold';
import type { Suggestion } from '../advisorModel';
import { effectiveTipLog, warDeclared, type TipLog } from '../advisorTips';

/** The same moment waits this long before he steps forward for it again. */
const AGAIN = 30;
/** A city this many turns from falling is about to fall. */
const FALLS_IN = 2;

const moment = (key: string, title: string, why: string, detail: string | undefined, target: Suggestion['steps'][number]['target'], next: string[]): Suggestion =>
  ({ id: `moment:${key}`, title, why, detail, current: 0, steps: target ? [{ instruction: '', target }] : [], next });

/** What he steps forward for now, most urgent first, or null. `events`: the turn that just ended. */
export function bigMoment(v: PlayerView, saved: TipLog, events: readonly Event[]): Suggestion | null {
  if (v.finished || v.continued_after_victory) return null;
  const log = effectiveTipLog(saved, v.turn);
  // One a turn: the next one waits.
  if (Object.entries(log).some(([key, turn]) => key.startsWith('moment:') && turn === v.turn)) return null;
  const war = warDeclared(v, false, null, events, null);
  const falls = citiesUnderAttack(v, null).find((a) => a.kind === 'attack' && a.attackedLastTurn && Math.min(a.forecast.turns ?? Infinity, a.forecast.joinTurns ?? Infinity) <= FALLS_IN
    && v.cities.some((c) => c.id === a.cityId && c.owner === v.me));
  const city = falls && v.cities.find((c) => c.id === falls.cityId), attacked = war && v.cities.find((c) => c.id === war.city);
  const rival = nearestRival(v), mine = v.standings.find((s) => s.team === v.team);
  const needed = (team: number) => v.standings.find((s) => s.team === team)?.victory_hold?.turns_needed ?? HOLD_TURNS;
  const left = mine ? mine.target - mine.vp : Infinity, shared = v.players.filter((p) => p.team === v.team).length > 1;
  const all = [
    war && attacked && { ...moment(war.key.replace('war:declared', 'war'), war.title, war.why, war.detail, { kind: 'tile', hex: attacked.pos }, ['defend', 'next', 'heal']), keepClear: war.keepClear },
    falls && city && moment(`falls:${city.id}`, falls.forecast.turns != null && falls.forecast.turns <= FALLS_IN ? `${city.name} is about to fall` : `${city.name} could fall soon`,
      `${falls.forecast.text}.`, `Move military units to ${city.name}.`, { kind: 'tile', hex: city.pos }, ['defend', 'heal', 'next']),
    rival && relationWith(v, rival.team)?.state !== 'Alliance' && moment(`rival:${rival.team}`, rivalLine(v, rival).replace(/\.$/, ''),
      `An empire wins by holding ${rival.target} VP for ${needed(rival.team)} turns.`,
      `${atWarLine(v, rival) ?? 'Nobody is at War with them.'} Taking a capital they captured lowers their VP.`, { kind: 'control', name: 'race' }, ['win', 'war', 'siege']),
    mine && (mine.victory_hold?.turns_held || left <= NEAR_VP) && moment('win', left > 0 ? `${shared ? 'Your team is' : 'You are'} ${left} VP from winning` : `${shared ? 'Your team has' : 'You have'} ${mine.vp} VP`,
      `Hold ${mine.target} VP for ${needed(mine.team)} turns to win.`, 'Rivals may attack you, so keep a unit in every city.', { kind: 'control', name: 'race' }, ['win', 'defend', 'next']),
  ];
  return all.find((m): m is Suggestion => !!m && v.turn - (log[m.id] ?? -Infinity) >= AGAIN) ?? null;
}
