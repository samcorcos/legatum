import { eventFeedback, feedbackForTurn, loudest, playCardFeedback, playTurnFeedback } from '../feel';
import type { FeelName } from '../feel/haptics';
import type { CelebrationSound } from '../feel/sound';
import type { Event, PlayerView } from '../types';
import type { TurnReport } from '../store';
import type { Alarm } from './alarms';
import { planStory, TIER_ORDER, type Moment, type Tier } from './moments';

const TIER_SOUND: Record<Tier, CelebrationSound> = {
  minor: 'sting.minor', notable: 'sting.notable', major: 'sting.major', legendary: 'fanfare.legendary',
};
/** Decorate existing semantic calls, never schedule another haptic alongside them. */
export function soundHooksForMoments(moments: readonly Moment[], events: readonly Event[]): Partial<Record<FeelName, CelebrationSound>> {
  const tiers = new Map<FeelName, Tier>();
  for (const m of moments) {
    if (m.partner || m.loss) continue; // Losses retain their consequential semantic sound and cancellation scope.
    const e = events[m.eventIndex];
    const name: FeelName | null = e?.type === 'RuinExplored' || e?.type === 'WonderDiscovered' ? 'discovery' : e?.type === 'TechResearched' || e?.type === 'EraEntered' ? 'techComplete'
      : e?.type === 'CityFounded' ? 'cityFounded' : e?.type === 'CityCaptured' ? 'cityCaptured'
      : e?.type === 'ProductionCompleted' ? m.tier === 'legendary' ? 'greatWork' : 'buildingComplete'
      : e?.type === 'MissionCompleted' ? 'greatWork'
      // Your unit earning its name: the great-work lift, voiced by the major sting.
      : e?.type === 'UnitNamed' ? 'greatWork'
      // A treaty taking effect for your team: the small lift, voiced by its card's tier sting.
      : e?.type === 'ProposalAccepted' && m.treaty ? 'vpGained' : null;
    // Your own era-up is the biggest tech moment of the game: it takes the organic india sting, not the tech pluck.
    const tier: Tier = m.eraUp ? 'legendary' : m.tier;
    if (name && (!tiers.has(name) || TIER_ORDER[tier] > TIER_ORDER[tiers.get(name)!])) tiers.set(name, tier);
  }
  return Object.fromEntries([...tiers].map(([name, tier]) => [name, TIER_SOUND[tier]]));
}

/** What names an alarm's sound; a story card's is its moment's id. */
export const alarmCard = (a: Alarm): string => `alarm:${a.kind}:${a.team}:${a.events[0]}`;

/** The events a card tells: its own, and the captures whose cards it replaces (a capital, Constantinople, a rival's last city). */
function eventsTold(m: Moment, events: readonly Event[]): number[] {
  const e = events[m.eventIndex];
  const tells = (x: Event) => (x.type === 'CityCaptured' || x.type === 'CityLiberated')
    && (e?.type === 'CapitalTaken' ? x.city === e.capital
      : e?.type === 'CapitalFell' ? x.city === e.capital || e.cities.includes(x.city)
      : e?.type === 'PlayerEliminated' && x.from === e.player);
  return [m.eventIndex, ...events.flatMap((x, i) => (tells(x) ? [i] : []))];
}

interface CardCall { name: FeelName; hook?: CelebrationSound }
/** The latest turn's calls that belong to a card or an alarm, by card, and those not heard yet. */
let waiting: { report: TurnReport; calls: Map<string, CardCall>; unheard: Set<FeelName> } | null = null;

/**
 * A resolved turn's sounds. One that belongs to an alarm or a card waits for it (`playCardSound`, #4451), as they wait for
 * your fights; the rest play now. Each call still plays once a turn, with the first of its cards to come up.
 */
export function playTurnSounds(report: TurnReport, seat: number, view: PlayerView, before: PlayerView | undefined, stillCurrent: () => boolean): void {
  const events = report.events[seat] ?? [];
  const alarms = report.alarms?.[seat] ?? [];
  const moments = report.moments?.[seat] ?? [];
  // A finished game shows its end, not the turn's story. A minor moment has no card.
  const cards = view.finished ? [] : planStory(moments, alarms).shown.filter((m) => m.tier !== 'minor');
  const calls = new Map<string, CardCall>();
  const wait = (card: string, indexes: readonly number[], hooks: ReturnType<typeof soundHooksForMoments> = {}) => {
    const name = loudest(eventFeedback(indexes.flatMap((i) => events[i] ?? []), events, view));
    // The warning also speaks for a starving city or an enemy beside one, which have no card.
    if (name && name !== 'warning') calls.set(card, { name, hook: hooks[name] });
  };
  for (const a of alarms) wait(alarmCard(a), a.events);
  for (const m of cards) wait(m.id, eventsTold(m, events), soundHooksForMoments([m], events));
  const unheard = new Set([...calls.values()].map((c) => c.name));
  waiting = { report, calls, unheard };
  playTurnFeedback(feedbackForTurn(events, view, before, unheard), stillCurrent, soundHooksForMoments(moments, events));
}

/** A card or an alarm has come up: play its sound, the first time only. */
export function playCardSound(report: TurnReport | null, card: string): void {
  if (!waiting || waiting.report !== report) return;
  const call = waiting.calls.get(card);
  if (call && waiting.unheard.delete(call.name)) playCardFeedback(call.name, call.hook);
}
