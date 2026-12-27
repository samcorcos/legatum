// What a rival did this turn that the banners over the map tell: a victory point gained (who, how, the new count) and an
// era entered. Pure, from the viewer's public events; drawn by the desktop banner (`ui/EraNotice.tsx`) and the phone's
// one-line notice (`mobile/moments/RivalNotice.tsx`). The turn report keeps every line.
import { BUILDING_NAME, FACTION_GOAL, theName } from './data';
import { cardTitle } from './celebrate/ageCardText';
import { empireIfMet, empireOfPlayer, headNameIfMet, UNKNOWN_EMPIRE, unmetTeam } from './empires';
import { goalCityKindOf } from './goalCities';
import { upperFirst } from './plural';
import { withThe } from './resources';
import type { Event, Faction, PlayerId, PlayerView } from './types';
import { eraName } from './ui/eraResearch';
import { missionText } from './missions/catalog';
import { HELD_FROM } from './missions/model';

export interface EraNoticeLine { key: string; /** 1-based, as the event. */ era: number; first: boolean; text: string }

/** A rival's victory point as the banner tells it. */
export interface PointNotice {
  key: string; player: PlayerId; faction: Faction; unmet: boolean;
  /** Who, and where it leaves them on the track: "A point for Rome: 6 of 10". */
  title: string;
  /** How: "Levy: gave up all its Iron for 30 turns. Its units that need Iron fight weaker." */
  text: string;
}

const lowerFirst = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);

/**
 * What an Age card's payment leaves its payer open to, in one short sentence. A rival that paid is weaker somewhere
 * for a while, and every payment is public so the others can act on it.
 */
function exposure(view: PlayerView, player: PlayerId, kind: string | undefined): string {
  const p = view.players.find((x) => x.id === player);
  if (kind === 'Levy') {
    const what = p?.levy?.resources.length === 1 ? p.levy.resources[0] : 'them';
    return ` Its units that need ${what} fight weaker${p?.levy ? ` until turn ${p.levy.until + 1}` : ''}.`;
  }
  if (kind === 'Treatise') return ' Its research waited for it.';
  return '';
}

/**
 * Every VP a rival gained this turn, from the viewer's public events: who, how, and the new count on the track. Points
 * that already have a public card (a goal city, a capital taken) are left to that card, so nothing is told twice.
 */
export function rivalPointNotices(events: readonly Event[], view: PlayerView, turn: number = view.turn, { labels = false }: {
  /** Name the empire by the race's label ("Switzerland · AI 2"), as the phone does everywhere, not its people. */
  labels?: boolean;
} = {}): PointNotice[] {
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  const out: PointNotice[] = [];
  const add = (i: number, player: PlayerId, vp: number, text: string) => {
    const p = view.players.find((x) => x.id === player);
    if (!p || team.has(player) || vp <= 0) return;
    const unmet = unmetTeam(view, p.team);
    // "the Celts", "the Romans": the people, as the alarms name them; in a team of several, the member that scored.
    const alone = view.players.filter((x) => x.team === p.team).length === 1;
    const named = unmet ? UNKNOWN_EMPIRE : alone && !labels ? headNameIfMet(view, p.team) : withThe(empireOfPlayer(view, player));
    // A label wraps as one piece ("Switzerland · AI 2"), never between "AI" and its number.
    const name = labels ? named.replace(/ /g, '\u00a0') : named;
    const s = view.standings?.find((x) => x.team === p.team);
    out.push({ key: `${turn}:${i}`, player, faction: p.faction, unmet,
      title: `${vp === 1 ? 'A point' : `${vp} points`} for ${name}${s ? `: ${s.vp} of ${s.target}` : ''}`, text });
  };
  events.forEach((e, i) => {
    switch (e.type) {
      case 'EraObjectiveScored': {
        const card = view.eras?.find((x) => x.era === e.era)?.objectives.find((o) => o.slot === e.slot);
        const name = card?.name ?? cardTitle(e.objective);
        add(i, e.player, e.vp ?? card?.vp ?? 1, `${name}${e.how ? `: ${lowerFirst(e.how)}` : ' card scored'}.${exposure(view, e.player, card?.objective?.kind)}`);
        break;
      }
      case 'MissionCompleted': {
        const p = view.players.find((x) => x.id === e.player);
        // An empire not met: its city would tell which people it is, as the mission's name would.
        const met = !!p && !unmetTeam(view, p.team), text = met ? missionText(p.faction, e.chapter, e.route) : null;
        const held = e.chapter >= HELD_FROM ? ' Take the city to end these VP.' : '';
        // A city you do not know comes without a name.
        const place = met && e.name ? e.name : '';
        add(i, e.player, e.vp, `${text ? `Mission: ${text.name}${place && `, in ${place}`}.` : `It completed a mission${place && ` in ${place}`}.`}${held}`);
        break;
      }
      case 'GreatWorkCompleted':
        if (e.vp > 0) add(i, e.player, e.vp, `${e.again ? 'Took' : 'Built'} ${theName(BUILDING_NAME[e.building])}. Whoever holds its city has the points.`);
        break;
      case 'FactionGoalCompleted':
        // A goal city founded or built has its own public card; one taken by capture is told by the capture.
        if (goalCityKindOf(e.faction)) break;
        add(i, e.player, e.vp, `Faction goal: ${FACTION_GOAL[e.faction].name}.`);
        break;
    }
  });
  return out;
}

/**
 * Rival empires entering an era, from the turn's public `EraEntered` events: "The Mongols entered the Industrial era". Your own
 * and your teammates' era-ups have their own cards; everyone's stay in the turn report. The first empire into an era
 * opens the Age, and the Age's score check names it (its opener line), so it is skipped here.
 */
export function rivalEraNotices(events: readonly Event[], view: PlayerView, turn: number): EraNoticeLine[] {
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  return events.flatMap((e, i) => e.type === 'EraEntered' && !team.has(e.player) && !e.first
    ? [{ key: `${turn}:${i}`, era: e.era, first: e.first, text: `${upperFirst(withThe(empireIfMet(view, e.player)))} entered the ${eraName(e.era - 1)} era${e.first ? ' first' : ''}` }] : [])
    .sort((a, b) => Number(b.first) - Number(a.first));
}

