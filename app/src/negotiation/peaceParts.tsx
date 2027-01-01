// The parts of the peace table, from top to bottom: one list of cities with a switch each, what is paid, and the coalition risk.
import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { DEAL_GOLD_STEP } from '../deals';
import { ours, riskDetails, uniteText, type Risk } from '../limitedWars';
import { empireOfPlayer } from '../empires';
import { possessiveName } from '../plural';
import { weightReason } from '../position';
import { STRATEGIC_RESOURCES, withThe } from '../resources';
import { thousands } from '../score';
import type { SettlementDraft } from '../settlementDraft';
import { capOf, choose, chooseGold, goldCap, PAYMENT_TURNS, samePair, TRUCE_TURNS, type Payment, type PayPair } from '../settlementPayment';
import type { ClaimView, Concession, PlayerView, Resource } from '../types';
import { resourceArtUrl } from '../icons';
import { Icon } from '../ui/bits';
import { Tip } from '../ui/Tip';
import { TradeIcon } from '../ui/TradeIcon';
import { CityFacts, cityColors, CityMarks } from './parts';
import type { QuickTreaty } from './settlementFixes';
import { Face } from './Table';
import { AmountBox } from './terms';

type Invalid = (key: string, error: string | null) => void;

/* ---- Cities ---- */

/** What can happen to a city: you hold it, they hold yours, a free one of theirs, or a free one of yours that they ask for. */
type Kind = 'held' | 'lost' | 'free' | 'asked';
const kindOf = (view: PlayerView, c: ClaimView): Kind => (c.holder !== c.legal ? (ours(view, c.holder) ? 'held' : 'lost') : ours(view, c.legal) ? 'asked' : 'free');
/** The two sides of the switch: the city changes hands, or it stays its owner's. */
function choices(kind: Kind, mixed: boolean, theirs: string): [string, string] {
  if (kind === 'held') return ['Keep', 'Give back'];
  if (kind === 'free') return ['Ask for it', 'Leave it'];
  return kind === 'lost' && mixed ? ['Leave it', 'Take back'] : [theirs, 'Yours'];
}
/** What their terms do with a city, while they can only be read. */
const FATE: Record<Kind, [string, string]> = { held: ['You keep it', 'You give it back'], lost: ['They keep it', 'Returns to'], free: ['You get it', 'They keep it'], asked: ['They get it', 'You keep it'] };
const WHERE: Record<Kind, string> = { held: 'You hold it', lost: 'Your city', free: 'Not occupied', asked: 'Your city, not occupied' };
/** "you", or the teammate whose city it is. */
const ownerOf = (view: PlayerView, c: ClaimView) => (c.legal === view.me ? 'you' : withThe(empireOfPlayer(view, c.legal)));
const fateOf = (view: PlayerView, c: ClaimView, kind: Kind, on: boolean) => `${FATE[kind][on ? 0 : 1]}${kind === 'lost' && !on ? ` ${ownerOf(view, c)}` : ''}`;
const whereOf = (view: PlayerView, c: ClaimView, kind: Kind) => (ours(view, c.legal) && c.legal !== view.me ? WHERE[kind].replace('Your', possessiveName(empireOfPlayer(view, c.legal))) : WHERE[kind]);

function countText(kinds: readonly { kind: Kind; on: boolean; open: boolean }[], mixed: boolean, /** Who gets the returned cities. */ to: string): string {
  const n = (kind: Kind, on: boolean) => kinds.filter((k) => k.kind === kind && k.on === on && !k.open).length;
  const open = kinds.filter((k) => k.open).length;
  const lost = n('lost', true) + n('asked', true), home = n('lost', false) + (mixed ? 0 : n('asked', false));
  const parts: [number, string][] = kinds.every((k) => k.kind === 'held') ? [[n('held', true), 'kept'], [n('held', false), n('held', false) === 1 ? 'goes back' : 'go back']]
    : !mixed ? ([[home, home === 1 ? `returns to ${to}` : `return to ${to}`], [lost, 'lost']] as [number, string][]).filter(([k]) => k > 0)
      : [[n('held', true), 'kept'], [n('held', false), n('held', false) === 1 ? 'goes back' : 'go back'], [home, home === 1 ? `returns to ${to}` : `return to ${to}`], [lost, 'lost'], [n('free', true), 'asked for']];
  if (open) parts.unshift([open, 'to choose']);
  return parts.filter(([k]) => k > 0 || (!mixed && !open)).map(([k, text]) => `${k} ${text}`).join(', ');
}

/** A list too long for its room ends in the middle of a row, so it is plain that it goes on. */
function useHalfRow(key: number) {
  const list = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = list.current, box = el?.parentElement;
    if (!el || !box || typeof ResizeObserver === 'undefined') return;
    const fit = () => {
      el.style.maxHeight = '';
      const row = el.firstElementChild?.getBoundingClientRect().height ?? 0, rows = el.clientHeight / row, part = rows % 1;
      if (row > 0 && el.scrollHeight > el.clientHeight + 1 && (part < 0.3 || part > 0.7)) el.style.maxHeight = `${Math.max(1.5, Math.floor(rows - 0.5) + 0.5) * row}px`;
    };
    const seen = new ResizeObserver(fit);
    seen.observe(box);
    return () => seen.disconnect();
  }, [key]);
  return list;
}

export function CityList({ view, d, cities, name, fixed, quick, onSwitch, onQuick }: { view: PlayerView; d: SettlementDraft; /** In the order they are listed. */ cities: readonly ClaimView[]; name: string;
  /** These terms can only be read. */ fixed: boolean; quick: readonly QuickTreaty[]; onSwitch(c: ClaimView, on: boolean): void; onQuick(t: QuickTreaty): void }) {
  const list = useHalfRow(cities.length);
  if (!cities.length) return null;
  const rows = cities.map((c) => ({ c, kind: kindOf(view, c), on: d.cities.includes(c.city) && !(d.impose && !ours(view, c.holder)), open: d.undecided.includes(c.city) }));
  const own = rows.every((r) => r.kind === 'lost' || r.kind === 'asked'), mixed = !own && rows.some((r) => r.kind !== 'held');
  const owners = [...new Set(rows.filter((r) => !r.on && (r.kind === 'lost' || (r.kind === 'asked' && !mixed))).map((r) => ownerOf(view, r.c)))];
  const count = countText(rows, mixed, owners.length > 1 ? 'your team' : owners[0] ?? 'you');
  return <>
    <h2>{mixed ? 'Cities' : own ? 'Your cities' : 'Cities you hold'}<small data-testid="settle-count" title={count}>{count}</small>
      {!fixed && quick.length > 0 && <span className="pt-all">{quick.map((t) => <button key={t.label} type="button" aria-disabled={t.on || undefined} onClick={() => { if (!t.on) onQuick(t); }}>{t.label}</button>)}</span>}</h2>
    <div ref={list} className={`pt-cities${cities.length > 8 ? ' more' : ''}`}>{rows.map(({ c, kind, on, open }) => {
      const [yes, no] = choices(kind, mixed, possessiveName(name)), home = d.impose && kind === 'lost';
      // You can't offer them a free city yourself: once the terms are yours it stays with you.
      const gone = kind === 'asked' && !on ? 'Only they can ask for a city nobody has occupied.' : undefined;
      const side = (value: boolean, text: string, why?: string) => <button type="button" aria-pressed={!open && on === value} disabled={!!why} title={why} data-testid={`settle-${c.city}-${value ? 'yes' : 'no'}`} onClick={() => { if (open || on !== value) onSwitch(c, value); }}>{text}</button>;
      return <div key={c.city} className={`nt-row pt-city${on ? ' kept' : ''}${open ? ' open' : ''}`} style={cityColors(c)} data-testid={`settle-${c.city}`} data-on={on || undefined}>
        <Tip as="div" className="pt-place" content={<CityFacts view={view} c={c} />}><span className={`nt-pic nt-land${c.holder !== c.legal ? ' occupied' : ''}`}><CityMarks view={view} c={c} /></span>
          <span className="nt-what"><b>{c.name}</b>{mixed && <small>{whereOf(view, c, kind)}</small>}</span></Tip>
        {home || fixed ? <span className="pt-home">{fateOf(view, c, kind, on)}</span> : <span className="pt-seg pt-keep" role="group" aria-label={c.name}>{side(true, yes, gone)}{side(false, no)}</span>}
      </div>;
    })}</div>
  </>;
}

/* ---- Payment ---- */

const LOCK_HINT = { on: 'Asking won’t change this', off: 'Asking can change this' };
function Lock({ on, name, empty, testId, onClick }: { on: boolean; name: string; /** What locking an empty row means. */ empty?: string; testId: string; onClick(): void }) {
  return <button type="button" className={`pt-lock${on ? ' on' : ''}`} aria-pressed={on} aria-label={`Lock ${name}`} title={on ? LOCK_HINT.on : empty ?? LOCK_HINT.off} data-testid={testId} onClick={onClick}>
    <Icon name={on ? 'mark-lock' : 'mark-unlock'} size={12} />{on ? 'Locked' : 'Lock'}</button>;
}
const Added = () => <em className="pt-added">Added for you</em>;

/** "4 Coal a turn for 30 turns, up to 120 Coal.", "5 Gold and 4 Coal a turn for 30 turns." Both totals would take a second line from the cities. */
function termsText(p: Payment, imposed: boolean, /** An offer to read: nothing about payments it doesn't ask for (#5029). */ read: boolean): ReactNode {
  const rest = <> The truce lasts {TRUCE_TURNS} turns.</>;
  const parts: [number, string, boolean][] = [[p.gold, 'Gold', p.goldEach], [p.resource ? p.amount : 0, p.resource ?? '', !p.atOnce]];
  const sum = (each: boolean, times = 1) => parts.filter(([n, , a]) => n > 0 && a === each).map(([n, good]) => `${thousands(n * times)} ${good}`).join(' and ');
  const stream = sum(true), once = imposed ? sum(false) : '';
  // Beside a payment a turn the Gold row says "up to" by itself.
  const bold = [once && !stream && `Up to ${once} at once.`, stream && `${stream} a turn for ${PAYMENT_TURNS} turns${stream.includes(' and ') ? '' : `, up to ${sum(true, PAYMENT_TURNS)}`}.`].filter(Boolean).join(' ');
  return <>{bold && <b>{bold}</b>} {stream ? 'It stops if War returns.' : !read && `Payments per turn last ${PAYMENT_TURNS} turns and stop if War returns.`}{rest}</>;
}

/** Who pays whom, once a team of two is at the table: named, or chosen where more than one could. */
function Between({ view, d, fixed }: { view: PlayerView; d: SettlementDraft; fixed: boolean }) {
  const { pair, pairs, side } = d, name = (id: number) => empireOfPlayer(view, id), team = view.players.find((p) => p.id === view.me)?.team;
  const shared = pair && [pair.payer, pair.recipient].some((id) => { const its = view.players.find((p) => p.id === id)?.team; return id !== view.me && (its === team || view.players.filter((p) => p.alive && p.team === its).length > 1); });
  if (!pair || !shared) return null;
  const text = (p: PayPair, plain = false) => (side === 'pay' ? plain ? name(p.recipient) : `To ${withThe(name(p.recipient))}` : plain ? name(p.payer) : `From ${withThe(name(p.payer))}`)
    + (side === 'get' && p.recipient !== view.me ? ` to ${withThe(name(p.recipient))}` : '');
  if (fixed || pairs.length < 2 || d.unchanged) return <small data-testid="pay-between">{text(pair)}</small>;
  return <><small>{side === 'pay' ? 'To' : 'From'}</small><span className="pt-seg pt-form" role="group" aria-label={side === 'pay' ? 'Who you pay' : 'Who pays'} data-testid="pay-between">
    {pairs.map((p) => <button key={`${p.payer}-${p.recipient}`} type="button" aria-pressed={samePair(p, pair)} title={samePair(p, pair) ? undefined : 'Starts a new payment'} data-testid={`pay-between-${p.payer}-${p.recipient}`}
      onClick={() => { if (!samePair(p, pair)) d.choosePair(p); }}>{text(p, true)}</button>)}</span></>;
}

export function PaymentRows({ view, d, theirs, They, fixed: locked, sync, onInvalidChange }: { view: PlayerView; d: SettlementDraft; /** What their offer asks, while yours differs from it. */ theirs?: Concession | null; They: string; fixed: boolean; sync: number; onInvalidChange: Invalid }) {
  // What a teammate is asked to pay is theirs to answer.
  const { payment: p, limits: l, side, impose } = d, pays = side === 'pay', fixed = locked || (pays && !!d.pair && d.pair.payer !== view.me), none = l.returned < 1 && !d.unchanged, off = fixed || none, locks = d.canFill && !fixed;
  const set = (over: Partial<Payment>) => d.pay({ ...p, ...over });
  const theirGold = theirs?.gold_per_turn || theirs?.gold || 0, theirEach = !!theirs?.gold_per_turn;
  const goldChanged = !!theirs && (theirGold !== p.gold || (p.gold > 0 && theirEach !== p.goldEach));
  const goodsChanged = !!theirs && (theirs.resource?.resource !== (p.resource ?? undefined) || (theirs.resource?.amount ?? 0) !== p.amount || !!theirs.at_once !== (p.atOnce && !!p.resource));
  const most = goldCap(l, p.goldEach), goldUp = p.goldEach ? `up to ${most} a turn` : `up to ${thousands(most)}`;
  const youHave = p.goldEach ? `You have ${thousands(l.goldFree)} a turn free` : `You have ${thousands(l.gold)}`;
  const theyAsked = theirGold ? `${They} asked for ${thousands(theirGold)}${theirEach ? ' a turn' : ''}` : `${They} asked for no Gold`;
  const goldNote = l.noGold ? `${l.noGold === 'you' ? 'You use' : `${They} ${/^The /.test(They) ? 'use' : 'uses'}`} no Gold`
    : locked ? `${p.goldEach ? `a turn for ${PAYMENT_TURNS} turns` : 'at once'}${pays ? `. ${youHave}` : ''}` : none ? 'at once or each turn' : pays ? `${goldChanged ? `${theyAsked}. ` : ''}${p.goldEach && l.goldFree > most ? `Up to ${most} a turn` : youHave}`
      : p.goldLock && !p.gold ? 'You won’t ask for Gold' : goldUp;
  const cap = capOf(l, p.resource, p.atOnce), makes = p.resource ? l.goods[p.resource] : undefined;
  const have = makes && (p.atOnce ? `You have ${thousands(makes.once)}` : `You make ${thousands(makes.makes)} a turn`);
  const asked = goodsChanged && theirs.resource && theirs.resource.resource === p.resource && !!theirs.at_once === p.atOnce ? `${They} asked for ${thousands(theirs.resource.amount)}. ` : '';
  const goodsNote = locked ? `${p.atOnce ? 'at once' : `a turn for ${PAYMENT_TURNS} turns`}${pays && have ? `. ${have}` : ''}` : !p.resource ? (p.resourceLock ? 'You won’t ask for one' : 'Choose one below') : pays ? `${asked}${have}` : `up to ${thousands(cap)}${p.atOnce ? '' : ' a turn'}`;
  const form = (atOnce: boolean, text: string) => {
    const empty = !off && !capOf(l, p.resource, atOnce);
    return <button type="button" aria-pressed={p.atOnce === atOnce} disabled={off || empty} title={empty ? (atOnce ? `No spare ${p.resource} in stock` : `No ${p.resource} deposit you both know`) : undefined} data-testid={atOnce ? 'pay-once' : 'pay-turn'}
      onClick={() => { if (p.atOnce !== atOnce) d.pay(choose(p, l, p.resource!, atOnce)); }}>{text}</button>;
  };
  const goldForm = (each: boolean, text: string) => {
    const empty = !off && !goldCap(l, each);
    return <button type="button" aria-pressed={p.goldEach === each} disabled={off || (empty && p.goldEach !== each)} title={empty ? (each ? 'You have no Gold a turn free' : `${pays ? 'You have' : 'They have'} no Gold`) : undefined} data-testid={each ? 'gold-turn' : 'gold-once'}
      onClick={() => { if (p.goldEach !== each) d.pay(chooseGold(p, l, each)); }}>{text}</button>;
  };
  const pick = (r: Resource) => {
    const g = l.goods[r], on = p.resource === r, some = !!g && (g.rate > 0 || g.once > 0), art = resourceArtUrl(r, 64);
    const whole = p.atOnce ? g?.once ? 'once' : 'rate' : g?.rate ? 'rate' : 'once';
    const have = g && [g.rate > 0 && `${thousands(g.rate)} a turn`, g.once > 0 && `${thousands(g.once)} at once`].filter(Boolean).join(', or ');
    const why = on ? `Remove ${r}` : some ? `Choose ${r}: up to ${have}` : none ? undefined : g && !g.known ? `You must both have revealed ${r}` : `${pays ? 'You have' : 'They have'} no ${r}`;
    return <button key={r} type="button" role="radio" aria-checked={on} disabled={off || (!some && !on)} title={why} data-testid={`pay-${r.toLowerCase()}`}
      onClick={() => d.pay(on ? { ...p, resource: null, amount: 0, resourceLock: false, resourceAdded: false } : choose(p, l, r))}>
      {art && <img src={art} alt="" />}<span>{r}<small>{!some ? (g && !g.known ? 'Unknown' : 'None') : `${thousands(g[whole])} ${whole === 'once' ? 'at once' : 'a turn'}`}</small></span></button>;
  };
  return <>
    <h2>{pays ? d.pair && d.pair.payer !== view.me ? `${empireOfPlayer(view, d.pair.payer)} would pay` : 'You pay' : 'Payment'}<Between view={view} d={d} fixed={fixed} />{!pays && !locked && <small>Gold and one resource.{locks && ' Lock what must not change.'}</small>}</h2>
    {(!locked || p.gold > 0) && <div className={`nt-row nt-term pt-pay${p.goldAdded ? ' added' : ''}${goldChanged ? ' changed' : ''}${!locked && (off || l.noGold) ? ' off' : ''}`} data-testid="pay-gold" data-changed={goldChanged || undefined}>
      <span className="nt-pic"><TradeIcon item="Gold" size={52} /></span>
      <span className="nt-what"><b>Gold {p.goldAdded && <Added />}</b><small>{goldNote}</small></span>
      {!locked && !l.noGold && <span className="pt-seg pt-form" role="group" aria-label="How the Gold is paid">{goldForm(true, 'Per turn')}{goldForm(false, 'At once')}</span>}
      {locked ? <b className="nt-amount">{thousands(p.gold)}</b>
        : <AmountBox termKey="gold" label="Gold" value={p.gold} min={0} max={fixed ? p.gold : most} step={p.goldEach ? 1 : DEAL_GOLD_STEP} disabled={off || !!l.noGold} syncVersion={sync} onInvalidChange={onInvalidChange} onChange={(gold) => { if (gold !== p.gold) set({ gold, goldLock: true, goldAdded: false }); }} />}
      {locks && <Lock on={p.goldLock} name="Gold" testId="lock-gold" empty={p.gold ? undefined : 'Lock to ask for no Gold'} onClick={() => set({ goldLock: !p.goldLock, goldAdded: false })} />}
    </div>}
    {(!locked || p.resource) && <div className={`nt-row nt-term pt-pay pt-res${p.resourceAdded ? ' added' : ''}${goodsChanged ? ' changed' : ''}${off && !locked ? ' off' : ''}`} data-testid="pay-resource" data-changed={goodsChanged || undefined}>
      <span className={`nt-pic${p.resource ? '' : ' pt-empty'}`}>{p.resource && <TradeIcon item={p.resource} size={52} />}</span>
      <span className="nt-what"><b>{p.resource ?? 'No resource'} {p.resourceAdded && <Added />}</b><small>{none ? 'Choose one below' : goodsNote}</small></span>
      {p.resource && !locked && <span className="pt-seg pt-form" role="group" aria-label="How it is paid">{form(false, 'Per turn')}{form(true, 'At once')}</span>}
      {p.resource && (locked ? <b className="nt-amount">{thousands(p.amount)}</b>
        : <AmountBox termKey="resource" label={p.resource} resource={p.resource} value={p.amount} max={fixed ? p.amount : Math.max(1, cap)} step={1} disabled={off} syncVersion={sync} onInvalidChange={onInvalidChange} onChange={(amount) => { if (amount !== p.amount) set({ amount, resourceLock: true, resourceAdded: false }); }} />)}
      {locks && <Lock on={p.resourceLock} name={p.resource ?? 'no resource'} testId="lock-resource" empty={p.resource ? undefined : 'Lock to ask for no resource'} onClick={() => set({ resourceLock: !p.resourceLock, resourceAdded: false })} />}
    </div>}
    {!locked && <div className={`pt-pick${goodsChanged ? ' changed' : ''}`} role="radiogroup" aria-label="Resource">{STRATEGIC_RESOURCES.map(pick)}</div>}
    <p className="pt-note" data-testid="pay-terms">{none ? (pays ? 'You can pay only for a city that returns to you.' : 'Give back at least one city to ask for payment.') : termsText(p, impose, locked)}</p>
  </>;
}

/* ---- Coalition risk ---- */

const tenth = (n: number) => String(n / 10);
/** The bar runs from 0 to 20 points. */
const width = (tenths: number) => `${Math.min(100, tenths / 2)}%`;

export function RiskBand({ view, r, name, them }: { view: PlayerView; r: Risk; name: string; them: string }) {
  const mine = r.team === view.team, line = tenth(r.line), over = r.over && mine, added = r.cities + r.payment > 0 || r.backlash.cities + r.backlash.payment > 0;
  const parts: [string, string, number][] = [['had', r.fades ? 'By then ' : 'Now ', r.now], ['land', 'Cities +', r.cities], ['pay', 'Payment +', r.payment]];
  return <Tip as="div" className={`pt-risk${over ? ' over' : ''}`} content={<>{riskDetails(view, r).map((t) => <p key={t}>{t}</p>)}</>}>
    <div className="pt-rhead"><b>{mine ? 'Your' : possessiveName(name)} coalition risk</b>
      <span className="pt-sum">{parts.map(([key, text, n]) => <span key={key}><i className={key} />{text}{tenth(n)}</span>)}</span><b className="pt-total" data-testid="risk-total">{tenth(r.total)} of {line}</b></div>
    <div className="pt-bar" aria-hidden="true">{parts.map(([key, , n]) => <i key={key} className={key} style={{ width: width(n) }} />)}<u style={{ left: width(r.line) }}><em>{line}</em></u></div>
    <div className="pt-why">{over && r.backlash.joiners.length > 0 && <span className="nt-faces" aria-hidden="true">{r.backlash.joiners.slice(0, 3).map((t) => <Face key={t} view={view} team={t} size={28} />)}</span>}
      <p data-testid="settle-backlash">{r.over ? <><b>Over the line of {line}.</b> {uniteText(view, r.backlash)}</> : `At ${line}, neighbours may unite against ${mine ? 'you' : them}.`}{mine && added && ` ${weightReason(r.backlash.position, 'this deal’s points count')}`}</p></div>
  </Tip>;
}
