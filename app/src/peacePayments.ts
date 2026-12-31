// What a beaten empire pays for cities handed back (#4506), once the Peace is signed: the turn report's lines, the card in
// This Turn on the first short payment, and the row on the other empire's Diplomacy page. The empire that is paid is never
// told why a payment was short.
import { empireOfPlayer } from './empires';
import { pluralPeople, upperFirst, verbFor } from './plural';
import { RESOURCE_INFO, withThe } from './resources';
import type { ConcessionRecord, Event, PlayerId, PlayerView, Resource, TeamId } from './types';

/** How many turns a payment each turn lasts (core `concessions::TURNS`). */
const TURNS = 30;

type Delivered = Extract<Event, { type: 'ConcessionDelivered' }>;
type Cancelled = Extract<Event, { type: 'ConcessionCancelled' }>;
export type PaidGood = Resource | 'Gold';
/** The reader, and an empire as a sentence names it ("You", "the Celts"). */
interface Names { me: PlayerId; who(id: PlayerId): string }

const goodName = (r: Resource | null | undefined) => (r ? RESOURCE_INFO[r].name : '');
const amount = (paid: number, due: number, unit: string) => (paid < due ? `${paid} of ${due} ${unit}` : `${paid} ${unit}`);

/** Whether less arrived than was asked for. The last payment says what came in all instead. */
export const isShort = ({ gold = 0, gold_due = 0, paid = 0, due = 0, total }: Delivered): boolean => total == null && (gold < gold_due || paid < due);

export const paidGoods = ({ gold = 0, gold_due = 0, resource }: Delivered): PaidGood[] => [...(gold || gold_due ? ['Gold' as const] : []), ...(resource ? [resource] : [])];

/** "Germany paid 180 Gold and the first 4 Coal". The Rust report says the same (`report/event.rs::payment_text`). */
export function paymentText(e: Delivered, { me, who }: Names): string {
  const { gold = 0, gold_due = 0, paid = 0, due = 0 } = e, name = goodName(e.resource);
  const giver = upperFirst(who(e.from)), taker = e.to === me ? '' : ` ${who(e.to)}`;
  if (e.total != null) return `${giver} made the last ${name} payment${taker && ` to${taker}`}`;
  const goods = e.at_once ? amount(paid, due, name)
    : e.first ? (paid < due ? `${paid} of the first ${due} ${name}` : `the first ${due} ${name}`)
    : paid < due ? amount(paid, due, name) : `the full ${due} ${name} again`;
  const parts = [...(gold || gold_due ? [amount(gold, gold_due, 'Gold')] : []), ...(e.resource ? [goods] : [])];
  return `${giver} paid${taker} ${parts.join(' and ')}${e.at_once ? ' for Peace' : ''}`;
}

/** The line under it: what is not owed, how long the payments go on, or what they came to. */
export function paymentNote(e: Delivered, { me, who }: Names): string | undefined {
  const { gold = 0, gold_due = 0, paid = 0, due = 0 } = e, name = goodName(e.resource);
  if (e.total != null) return `${e.to === me ? 'You received' : e.from === me ? 'You paid' : `${upperFirst(who(e.to))} received`} ${e.total} ${name} in all.`;
  const missing = [...(gold < gold_due ? [`${gold_due - gold} Gold`] : []), ...(paid < due ? [`${due - paid} ${name}`] : [])].join(' and ');
  const owed = !missing ? '' : e.to === me ? `They don’t owe you the missing ${missing}.`
    : e.from === me ? `${paid < due && !e.at_once ? `You ran short of ${name}. ` : ''}You don’t owe the missing ${missing}.`
    : `The missing ${missing} isn’t owed.`;
  const until = e.through != null && (e.first || !missing) ? `${due} ${name} a turn through turn ${e.through}.` : '';
  return [owed, until].filter(Boolean).join(' ') || undefined;
}

/** "War with Germany ended the Coal payments". The Rust report says the same. */
export function endedText(e: Cancelled, { me, who }: Names): string {
  const name = goodName(e.resource);
  if (e.fallen == null) {
    if (e.from === me || e.to === me) return `War with ${who(e.from === me ? e.to : e.from)} ended the ${name} payments`;
    const sides = [who(e.to), who(e.from)];
    return `War between ${sides.join(sides.some((s) => s.includes(' and ')) ? ', and ' : ' and ')} ended the ${name} payments`;
  }
  const fell = who(e.fallen), other = e.fallen === e.from ? e.to : e.from;
  const whose = other === me ? '' : ` ${e.fallen === e.from ? 'to' : 'from'} ${who(other)}`;
  return `${upperFirst(fell)} ${e.fallen === me || pluralPeople(fell) ? 'were' : 'was'} eliminated, so the ${name} payments${whose} ended`;
}

export function endedNote({ left }: Cancelled): string {
  if (left >= TURNS) return `All ${TURNS} payments are cancelled.`;
  return `Payments lasted ${TURNS - left} of ${TURNS} turns. ${left === 1 ? 'The last one is cancelled.' : `The other ${left} are cancelled.`}`;
}

/** The first short payment of an agreement of yours, on the turn after it happened. */
export interface ShortPayment { id: number; resource: Resource; title: string; text: string; /** You pay. */ paying: boolean; team: TeamId | undefined }

export function shortPayments(view: PlayerView): ShortPayment[] {
  return (view.diplomacy?.concessions ?? []).flatMap((c) => {
    const { payer, recipient, resource: term, paid = [], at_once } = c, now = paid.length - 1;
    const paying = payer === view.me;
    if (!term || at_once || (!paying && recipient !== view.me) || c.signed_turn + paid.length !== view.turn) return [];
    if (paid.findIndex((n) => n < term.amount) !== now || now < 0) return [];
    const name = goodName(term.resource), missing = term.amount - paid[now]!, other = paying ? recipient : payer, them = withThe(empireOfPlayer(view, other));
    return [{
      id: c.proposal, resource: term.resource, paying, team: view.players.find((p) => p.id === other)?.team,
      title: `${paying ? `You paid ${them}` : `${upperFirst(them)} paid`} ${paid[now]} of ${term.amount} ${name}`,
      text: paying ? `You ran short of ${name}. You don’t owe the missing ${missing}.` : `They don’t owe you the missing ${missing} ${name}.`,
    }];
  });
}

/** A payment each turn between your team and `team`, still running. */
export interface RunningPayment { id: number; resource: Resource; title: string; progress: string; /** Turns paid, of `turns`. */ done: number; turns: number; truce: number | null }

export function runningPayments(view: PlayerView, team: TeamId): RunningPayment[] {
  const teamOf = (id: PlayerId) => view.players.find((p) => p.id === id)?.team;
  const relation = view.diplomacy?.relations.find((r) => (r.a === team && r.b === view.team) || (r.b === team && r.a === view.team));
  const running = (c: ConcessionRecord) => c.ended == null && !c.at_once && [teamOf(c.payer), teamOf(c.recipient)].includes(team);
  return (view.diplomacy?.concessions ?? []).filter(running).flatMap((c) => {
    const term = c.resource;
    if (!term) return [];
    const name = goodName(term.resource), done = c.paid?.length ?? 0, got = (c.paid ?? []).reduce((a, b) => a + b, 0);
    const payer = empireOfPlayer(view, c.payer), them = c.payer === view.me ? 'You pay' : `${upperFirst(withThe(payer))} ${verbFor(payer, 'pay')}`;
    return [{
      id: c.proposal, resource: term.resource, done, turns: TURNS,
      title: `${them} ${c.recipient === view.me ? 'you' : withThe(empireOfPlayer(view, c.recipient))} ${term.amount} ${name} a turn`,
      progress: `${done} of ${TURNS} turns · ${got} of the ${term.amount * done} ${name} due so far · ends on turn ${c.signed_turn + TURNS - 1}`,
      truce: relation && relation.state !== 'War' && relation.guarantee_until > view.turn ? relation.guarantee_until : null,
    }];
  });
}
