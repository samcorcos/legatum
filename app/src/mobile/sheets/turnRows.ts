// What the phone's This turn sheet lists, as plain data: one row per pending decision and one per report line, each
// with its picture, a few words and where it is (docs/design/phone-native/02-spec.md, section 9). No JSX here, so the
// rows are tested without a browser.
import { offerAct } from '../../limitedWars';
import { AUTOMATION_NO_CHOICE } from '../../automation';
import { itemName } from '../../data';
import { teamName } from '../../diplomacy';
import { placeName } from '../../empires';
import { upperFirst, verbFor } from '../../plural';
import { withThe } from '../../resources';
import type { EventCategory, ReportLine, Tone } from '../../format';
import { CATEGORY_ICON } from '../../reportIcons';
import type { CityAlarm } from '../../siege';
import { WONDER_CHOICE, type PendingDecision } from '../../turnFlow';
import type { Hex, PlayerView, UnitKind } from '../../types';

export interface Row {
  key: string;
  /** The alarm leads in the accent colour; a decision is plain. */
  alarm?: boolean;
  /** A unit's painting (unitCardUrl takes the kind and faction). */
  unit?: { kind: UnitKind; faction?: string };
  /** Otherwise an emblem: an icon in a ring. */
  icon?: string;
  /** The words in bold, then the rest of the line ("Field Cannon" + "can be promoted"). */
  subject: string;
  rest?: string;
  /** The second line: where, or the one fact that matters. */
  sub?: string;
  /** Which pending decision a tap opens (rows for one unit are merged). */
  decision: number;
}

/** "In Bern", "2 tiles NE of Bern", or null far from any known city. */
export function where(view: Pick<PlayerView, 'cities'>, at: Hex | null | undefined): string | null {
  if (!at) return null;
  const name = placeName(view, at);
  if (!name) return null;
  return view.cities.some((c) => c.name === name && c.pos.q === at.q && c.pos.r === at.r) ? `In ${name}` : name;
}

const faction = (view: PlayerView) => view.players.find((p) => p.id === view.me)?.faction;
const TREATY: Record<string, string> = { Peace: 'Peace', Alliance: 'an Alliance', OpenBorders: 'Open Borders', Trade: 'a trade deal' };

/** One row per pending decision, in the turn's own order (a city under attack first). */
export function decisionRows(view: PlayerView, decisions: readonly PendingDecision[], alarms: readonly CityAlarm[]): Row[] {
  const rows: Row[] = [];
  // A unit that can be promoted and still needs orders is one row, counted once.
  const plain = (d: PendingDecision) => d.kind === 'unit' && !d.issue && !d.released && !d.healed;
  const promotable = new Set(decisions.flatMap((d) => (d.kind === 'promotion' ? [d.id] : [])));
  const idle = new Set(decisions.flatMap((d) => (plain(d) && 'id' in d ? [d.id] : [])));
  decisions.forEach((d, i) => {
    if (plain(d) && 'id' in d && promotable.has(d.id)) return;
    const row = { ...decisionRow(view, d, i, alarms), decision: i };
    if (d.kind === 'promotion' && idle.has(d.id)) row.sub = row.sub ? `Needs orders · ${row.sub}` : 'Needs orders';
    rows.push(row);
  });
  return rows;
}

function decisionRow(view: PlayerView, d: PendingDecision, i: number, alarms: readonly CityAlarm[]): Omit<Row, 'decision'> {
  const f = faction(view);
  {
    const key = `${d.kind}-${'id' in d ? d.id : 'action' in d ? d.action : i}`;
    switch (d.kind) {
      case 'siege': {
        const city = view.cities.find((c) => c.id === d.id);
        const alarm = alarms.find((a) => a.cityId === d.id);
        return { key, alarm: true, icon: 'ui-alert', subject: city?.name ?? 'Your city', rest: 'is under attack', sub: alarm ? cap(alarm.forecast.short) : undefined };
      }
      case 'treasury': {
        const kind = view.economy.bankruptcy?.disband?.kind;
        return { key, alarm: true, icon: 'ui-alert', subject: 'Out of Gold', rest: 'next turn', sub: `You lose one ${kind ? itemName({ kind: 'Unit', unit: kind }, f) : 'unit'}` };
      }
      case 'unit': case 'air': case 'promotion': {
        const unit = view.units.find((u) => u.id === d.id) ?? view.aircraft?.find((a) => a.id === d.id);
        const name = unit ? itemName({ kind: 'Unit', unit: unit.kind }, f) : 'Unit';
        const based = d.kind === 'air' || (unit && !('pos' in unit)) ? view.cities.find((c) => c.id === (unit && 'city' in unit ? unit.city : undefined)) : undefined;
        const place = based ? `Based in ${based.name}` : unit && 'pos' in unit ? where(view, unit.pos) : null;
        const art = unit ? { kind: unit.kind as UnitKind, faction: f } : undefined;
        if (d.kind === 'promotion') return { key, unit: art, icon: 'mark-move', subject: name, rest: 'can be promoted', sub: place ?? undefined };
        if (d.kind === 'unit' && d.issue) return { key, alarm: true, unit: art, icon: 'ui-alert', subject: name, rest: 'order failed', sub: d.fix ?? d.issue };
        if (d.kind === 'unit' && d.released) return { key, unit: art, icon: 'mark-move', subject: name, rest: 'needs orders', sub: `${d.released} is secure` };
        if (d.kind === 'unit' && d.healed) return { key, unit: art, icon: 'mark-move', subject: name, rest: 'is healed', sub: place ?? 'Back to full health' };
        return { key, unit: art, icon: 'mark-move', subject: name, rest: 'needs orders', sub: place ?? undefined };
      }
      case 'city': {
        const city = view.cities.find((c) => c.id === d.id);
        const name = city?.name ?? 'A city';
        if (d.disposition) return { key, icon: 'city', subject: name, rest: 'conquered', sub: 'Choose Annex, Occupy, or Raze' };
        if (d.label.includes(AUTOMATION_NO_CHOICE)) return { key, icon: 'city', subject: name, rest: 'needs a choice', sub: AUTOMATION_NO_CHOICE };
        if (d.refused) return { key, icon: 'city', subject: name, rest: 'cannot build that', sub: d.refused };
        // A queued build that cannot start says why ("Bern can't start its Castle: choose another build").
        if (city && d.label.startsWith(`${name} `) && d.label !== `Choose what ${name} builds`) {
          const [why, then] = d.label.slice(name.length + 1).split(': ');
          return { key, icon: 'city', subject: name, rest: why, sub: then ? cap(then) : 'Choose another build' };
        }
        const waste = city?.detail?.idle_production_waste;
        if (d.label.startsWith(WONDER_CHOICE)) return { key, icon: 'city', subject: name, rest: 'has nothing to build', sub: WONDER_CHOICE };
        return { key, icon: 'city', subject: name, rest: 'has nothing to build', sub: waste ? `${waste} Production wasted next turn` : 'Choose what it builds' };
      }
      case 'research': return { key, icon: 'yield-science', subject: 'Research', rest: 'needs a choice', sub: 'Choose what to research' };
      case 'freeTechs': return { key, icon: 'yield-science', subject: d.label, sub: 'A rival shared a technology' };
      case 'diplomacy': {
        const call = view.diplomacy?.calls?.find((c) => c.id === d.id);
        if (call) return { key, icon: 'treaty-offer', subject: upperFirst(withThe(teamName(view, call.ally))), rest: `${verbFor(teamName(view, call.ally), 'call')} you to war`, sub: `Against ${withThe(teamName(view, call.target))} · answer by turn ${call.respond_by}` };
        const offer = view.diplomacy?.proposals.find((p) => p.id === d.id);
        const act = offer && offerAct(view, offer), demands = act === 'surrender' ? 'your surrender' : act === 'demand' ? 'cities' : null;
        return { key, icon: 'treaty-offer', subject: upperFirst(withThe(teamName(view, d.team))), rest: demands ? `${verbFor(teamName(view, d.team), 'demand')} ${demands}` : `${verbFor(teamName(view, d.team), 'offer')} ${TREATY[offer?.kind ?? 'Peace'] ?? 'a deal'}`, sub: offer ? `Answer by turn ${offer.respond_by}` : undefined };
      }
    }
  }
}

const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export type Section = 'War' | 'Empire' | 'World';
const SECTION: Record<EventCategory, Section | null> = {
  losses: 'War', attack: 'War', combat: 'War', cities: 'Empire', economy: 'Empire', science: 'Empire', orders: 'Empire',
  diplomacy: 'World', victory: 'World', discoveries: 'World', movement: null,
};

/** A long line keeps its first sentence on the row; the rest opens under it (the board-game rule: the row says the short
 * version). Lines carrying coloured health changes or a player's own name keep their text whole. */
export function short(line: ReportLine): ReportLine {
  if (line.hp?.length || line.literalPrefix || line.text.length <= 72) return line;
  const cut = line.text.indexOf('. ');
  if (cut < 0 || cut > 90) return line;
  const rest = line.text.slice(cut + 2);
  // "Needs orders." alone is not worth a tap to open: the row then goes straight to the unit.
  return { ...line, text: line.text.slice(0, cut + 1), details: rest === 'Needs orders.' ? line.details : [rest, ...line.details] };
}

/** A row's place, unless its sentence already names that place or its city ("Lucerne completed Granary" needs no
 * "In Lucerne" under it). */
export function newPlace(text: string, place: string | null): string | null {
  if (!place) return null;
  const city = place.startsWith('In ') ? place.slice(3) : place.slice(place.lastIndexOf(' of ') + 4);
  return text.includes(place) || (city && text.includes(city)) ? null : place;
}

export interface ReportRow { line: ReportLine; icon: string; tone: Tone; where: string | null }

/** The report's lines in three sections, most important first; movement stays out unless asked for. */
export function reportSections(view: Pick<PlayerView, 'cities'>, lines: readonly ReportLine[], withMovement = false): { section: Section; rows: ReportRow[] }[] {
  const order: Section[] = ['War', 'Empire', 'World'];
  return order.map((section) => ({
    section,
    rows: lines
      .filter((l) => (SECTION[l.category] ?? (withMovement ? 'World' : null)) === section)
      .sort((a, b) => b.weight - a.weight || (a.tone === 'bad' ? -1 : 0) - (b.tone === 'bad' ? -1 : 0))
      .map((line) => { const row = short(line); return { line: row, icon: line.icon ?? CATEGORY_ICON[line.category], tone: line.tone, where: newPlace(row.text, where(view, line.at)) }; }),
  })).filter((s) => s.rows.length);
}
