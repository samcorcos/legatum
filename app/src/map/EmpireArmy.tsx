// The Army section of the Empire view's side panel (issue 4798): what waits for orders, then your units by type, with one button that
// upgrades every unit of a type and one that gives those that wait their resting order. A type opens to its units, and a unit opens on the close map, where it gets its orders.
import { Fragment, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from 'react';
import { armyTypes, compareArmies, DEFAULT_ARMY_SORT, HURT_BELOW, nextArmySort, restUnits, sortTypes, undoRest, undoUpgrades, upgradeType, type ArmySort, type ArmySortKey, type ArmyType, type ArmyUnit, type RestOrder, type TypeRest, type TypeRested, type TypeUpgrade, type UpgradeGap } from '../empireArmy';
import { withUpgrade, type ArmyOffer } from '../armyUpgrades';
import { eraName, isNoGoldPlayer, unitIconName } from '../data';
import { feel } from '../feel';
import { counted } from '../plural';
import { shortKind } from '../stockpile';
import { thousands } from '../score';
import { isReadOnlyObserver, useGame } from '../store';
import { pendingDecisions } from '../turnFlow';
import type { Cost, Order, OrderError, PlayerView } from '../types';
import { Amounts } from '../ui/Amounts';
import { Icon } from '../ui/bits';
import { chipDetails, stockpileChips, useIdle } from '../ui/SupplyChips';
import { RelationBadge } from '../ui/ringMedallion';
import { Tip } from '../ui/Tip';
import { useCoarsePointer } from '../ui/useCoarsePointer';
import { buildVpModel } from '../vpModel';
import { Needs } from './EmpireNeeds';
import { useEmpirePanel, useWideFits } from './empirePanelShown';
import { useDecisions } from './useDecisions';

const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];
const COLUMNS: { key: ArmySortKey; label: string; hint: string; wide?: true }[] = [
  { key: 'name', label: 'Unit', hint: 'Sort by name' },
  { key: 'count', label: 'Count', hint: 'Sort by count' },
  { key: 'worst', label: 'Health', hint: `Sort by health. Hurt means under ${HURT_BELOW} of 100.` },
  { key: 'class', label: 'Class', hint: 'Sort by class', wide: true },
  { key: 'era', label: 'Era', hint: 'Sort by era', wide: true },
  { key: 'waiting', label: 'Waiting', hint: 'How many wait for orders or a promotion' },
];
type Chips = ReturnType<typeof stockpileChips>;
/** A second click of a double click lands on the button that took the first one's place. */
const once = (act: () => void) => (e: MouseEvent) => { e.stopPropagation(); if (e.detail < 2) act(); };

export function EmpireArmy({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const watching = useGame(isReadOnlyObserver), locked = useGame((s) => !!s.busy || !!s.ready[s.seat]) || watching || !!view.finished;
  const cityOpen = useGame((s) => s.selection?.kind === 'city'), fits = useWideFits(cityOpen), wide = useEmpirePanel((s) => s.wide) && fits;
  const held = useGame((s) => s.airHeld[view.me]), decisions = useDecisions(view), [sort, setSort] = useState<ArmySort>(DEFAULT_ARMY_SORT), [open, setOpen] = useState<string | null>(null);
  const types = useMemo(() => armyTypes(view, orders, errors, watching ? [] : decisions, held), [view, orders, errors, watching, decisions, held]);
  const idle = useIdle(view), chips = useMemo(() => stockpileChips(view, orders, errors, idle), [view, orders, errors, idle]);
  const total = types.reduce((n, t) => n + t.units.length, 0), columns = COLUMNS.filter((c) => (wide || !c.wide) && !(watching && c.key === 'waiting')), touch = useCoarsePointer();
  if (!total) return <><Rivals view={view} /><p className="ec-none">{watching ? 'No units.' : 'You have no units. Cities build them.'}</p></>;
  const noGold = isNoGoldPlayer(view);
  return <>
    {/* The table is the list of units that need orders. */}
    {!watching && <Needs bare view={view} only={(d) => d.kind === 'promotion'} />}
    <div className="ea-top"><Rivals view={view} />{fits && <button type="button" className="link" onClick={() => useEmpirePanel.setState({ wide: !wide })}>{wide ? 'Fewer columns' : 'All columns'}</button>}</div>
    <table data-tip-avoid className={`ec-table ea-table${wide ? ' all' : ''}${watching ? ' watching' : ''}`} aria-label={watching ? 'Units' : 'Your units'} onKeyDown={noRepeat}>
      <thead><tr>{columns.map((c) => <th key={c.key} scope="col" className={`ea-${c.key}`} aria-sort={sort.key === c.key ? (sort.dir === 1 ? 'ascending' : 'descending') : 'none'}>
        <Tip content={touch ? null : c.hint}><button type="button" onClick={() => setSort(nextArmySort(sort, c.key))}>{c.key === 'name' ? counted(total, 'unit') : c.label}{sort.key === c.key && <Icon name={sort.dir === 1 ? 'ui-chevron-up' : 'ui-chevron-down'} size={9} />}</button></Tip>
      </th>)}</tr></thead>
      {sortTypes(types, sort).map((t) => <TypeRows key={t.key} t={t} view={view} chips={chips} noGold={noGold} locked={locked} watching={watching} touch={touch} wide={wide} span={columns.length} open={open === t.key} onToggle={() => setOpen(open === t.key ? null : t.key)} />)}
    </table>
  </>;
}

interface RowsProps { watching: boolean; touch: boolean; t: ArmyType; view: PlayerView; chips: Chips; noGold: boolean; locked: boolean; wide: boolean; span: number; open: boolean; onToggle: () => void }
function TypeRows({ t, view, chips, noGold, locked, watching, touch, wide, span, open, onToggle }: RowsProps) {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const body = useRef<HTMLTableSectionElement>(null);
  /** The button pressed is gone once its order stands: the keyboard goes to the one in its place, or to the type's name. */
  const then = (selector: string) => requestAnimationFrame(() => {
    if (document.activeElement && document.activeElement !== document.body) return;
    (body.current?.querySelector<HTMLElement>(selector) ?? body.current?.querySelector<HTMLElement>('.ea-name button'))?.focus({ preventScroll: true });
  });
  const undo = (units: ArmyUnit[], next: string) => { useGame.getState().editOrders((list) => undoUpgrades(list, units)); then(next); };
  const all = (to: string) => { useGame.getState().editOrders((list, current) => (current.me === view.me ? upgradeType(current, list, seatErrors(), t.key, to) : list)); feel.select(); then('.ea-up.done .btn'); };
  const rest = () => {
    const s = useGame.getState(), now = s.views?.[s.seat];
    if (!now || now.me !== view.me) return;
    // Worked out again from the plan as it is now, as Return does.
    const list = s.orders[s.seat] ?? NO_ORDERS, fresh = armyTypes(now, list, seatErrors(), pendingDecisions(now, list, seatErrors(), s), s.airHeld[now.me]).find((x) => x.key === t.key)?.rest;
    if (!fresh?.units.length) return;
    const planes = fresh.units.filter((u) => u.air).map((u) => u.id);
    if (planes.length) s.restAir(planes, true, true); else s.editOrders((l) => restUnits(l, fresh.units, fresh.order));
    feel.select(); then('.ea-undo');
  };
  const wake = (units: ArmyUnit[]) => {
    const s = useGame.getState(), planes = units.filter((u) => u.air).map((u) => u.id);
    if (planes.length) s.restAir(planes, false); else s.editOrders((l) => undoRest(l, units));
    then('.ea-do');
  };
  /** Nothing more to rest: the line with Undo says what is left, too. */
  const restable = !!t.rest?.units.length, alone = !!t.rested && !restable;
  /** The names of an aircraft's orders are too long for the type's row, so its button has a line. */
  const inRow = !t.air;
  const undoRested = t.rested && <Tip placement="left" className="ea-tip" content={touch || !inRow || restable ? null : `${restedText(t.rested, null, t.air)}.`}><button type="button" className="btn ea-undo" aria-label={`Undo, ${t.name}`} onClick={once(() => wake(t.rested!.units))}>Undo</button></Tip>;
  // What no click here can change is said once the type is open.
  const shown = t.upgrades.filter((u) => !u.locked || open);
  return <tbody ref={body} className={open ? 'open' : undefined}>
    <tr data-testid="empire-type" data-type={t.key} className={t.waiting ? 'needs' : undefined} onClick={onToggle}>
      <th scope="row" className="ec-name ea-name"><button type="button" aria-expanded={open} onClick={(e) => { e.stopPropagation(); onToggle(); }}>
        <Icon name={unitIconName(t.kind, faction)} size={16} /><span>{t.name}</span><Icon name={open ? 'ui-chevron-up' : 'ui-chevron-down'} size={9} /></button></th>
      <td>{t.units.length}</td>
      <td>{wide ? <Health hp={t.worst} best={Math.max(...t.units.map((u) => u.hp))} danger={t.danger && !watching} touch={touch} /> : <Hurt n={t.units.filter((u) => u.hp < HURT_BELOW).length} danger={t.danger && !watching} touch={touch} />}</td>
      {wide && <><td className="ea-class">{t.class}</td><td className="ea-era">{eraName(t.era)}</td></>}
      {!watching && <td className="ea-waiting"><div>
        {t.waiting > 0 ? <b>{t.waiting}</b> : t.rested && inRow && <span><Icon name="ui-check" size={13} className="ui-mark" label={RESTING[t.rested.order].replace(':', '')} /> {t.rested.units.length}</span>}
        {!locked && inRow && restable && t.rest && <RestButton r={t.rest} name={t.name} waiting={t.waiting} touch={touch} onRest={rest} />}
        {!locked && inRow && t.rested && !restable && undoRested}
      </div></td>}
    </tr>
    {t.rested && (open || !inRow || t.waiting > 0) && <tr className="ea-rest done"><td colSpan={span}><div>
      <p><Icon name="ui-check" size={13} className="ui-mark" /> {restedText(t.rested, alone ? t.rest : null, t.air, alone ? t.promote.all : 0)}</p>
      {!locked && (!inRow || restable) && undoRested}
    </div></td></tr>}
    {!alone && <RestLine r={t.rest} promote={t.promote.only} air={t.air} locked={locked} open={open} touch={touch} span={span}>{!locked && !inRow && restable && t.rest && <RestButton r={t.rest} name={t.name} waiting={t.waiting} touch={touch} onRest={rest} />}</RestLine>}
    {t.queued && <tr className="ea-up done"><td colSpan={span}><div>
      <p><Icon name="ui-check" size={13} className="ui-mark" /> Upgrading {t.queued.count}{t.queued.to.length > 0 && ` to ${t.queued.to.join(', ')}`} <Price gold={t.queued.gold} needs={t.queued.needs} noGold={noGold} /></p>
      {!locked && t.queued.undo.length > 0 && <button type="button" className="btn" aria-label={`Undo ${t.queued.count === 1 ? 'upgrade' : counted(t.queued.undo.length, 'upgrade')}, ${t.name}`} onClick={once(() => undo(t.queued!.undo, '.ea-up:not(.done) .btn'))}>{t.queued.undo.length < t.queued.count ? `Undo ${t.queued.undo.length}` : 'Undo'}</button>}
    </div></td></tr>}
    {t.refused.map((r) => <tr key={r.why} className="ea-up refused"><td colSpan={span}><div>
      <p><Icon name="ui-alert" size={13} className="ui-mark" /> Can’t upgrade {r.units.length}{r.to.length > 0 && ` to ${r.to.join(', ')}`}. <Amounts text={r.why.charAt(0).toUpperCase() + r.why.slice(1) + (/[.!?]$/.test(r.why) ? '' : '.')} /></p>
      {!locked && <button type="button" className="btn" aria-label={`Cancel ${r.units.length === 1 ? 'upgrade' : counted(r.units.length, 'upgrade')}, ${t.name}`} onClick={once(() => undo(r.units, '.ea-up:not(.done) .btn'))}>Cancel</button>}
    </div></td></tr>)}
    {shown.map((u) => <tr key={u.to} className="ea-up"><td colSpan={span}><UpgradeLine u={u} name={t.name} open={open} chips={chips} noGold={noGold} locked={locked} touch={touch} onUpgrade={() => all(u.to)} /></td></tr>)}
    {open && t.heldBack.map((text) => <tr key={text} className="ea-up"><td colSpan={span}><small><Amounts text={text} /></small></td></tr>)}
    {open && t.units.map((u) => <UnitRow key={u.id} u={u} type={t} locked={locked} noGold={noGold} wide={wide} watching={watching} touch={touch} then={then} onUndo={() => undo([u], `[data-unit="${u.id}"] .link`)} />)}
  </tbody>;
}

/** Return held down must not press Upgrade and then the Undo that takes its place. */
const noRepeat = (e: KeyboardEvent) => { if (e.repeat && (e.key === 'Enter' || e.key === ' ')) e.preventDefault(); };
const seatErrors = (): OrderError[] => { const s = useGame.getState(); return s.errors[s.seat] ?? []; };

const RESTING: Record<RestOrder, string> = { Rest: 'Resting', Fortify: 'Fortifying', Sleep: 'Sleeping:', Skip: 'Skipping this turn:', 'Air superiority': 'Air superiority:', 'Wait for target': 'Waiting for a target:' };
const toPromote = (n: number) => n > 0 && `${n} ${n === 1 ? 'has' : 'have'} a promotion to choose`;
/** "Fortifying 2 · 4 left near an enemy". `promote`: how many of the type have a promotion to choose. */
function restedText(d: TypeRested, left: TypeRest | null, air: boolean, promote = 0): string {
  return [d.atSea ? `Fortifying ${d.units.length - d.atSea}, sleeping ${d.atSea} at sea` : `${RESTING[d.order]} ${d.units.length}`,
    left?.near && `${left.near} left ${air ? 'with a target' : 'near an enemy'}`, left?.failed && `${left.failed} left with a failed order`,
    toPromote(promote)].filter(Boolean).join(' · ');
}
/** "2 heal while resting; 1 can’t, in closed foreign land." A Fighter that meets an enemy doesn't heal that turn. */
function healText({ order, units, heal, noHeal }: TypeRest): string {
  if (!heal) return noHeal ? `${units.length === 1 ? 'It' : noHeal} can’t heal in closed foreign land.` : '';
  return `${units.length === 1 ? 'It heals' : `${heal} ${heal === 1 ? 'heals' : 'heal'}`} ${order !== 'Air superiority' ? 'while resting' : heal === 1 ? 'on turns it doesn’t fight' : 'on turns they don’t fight'}${noHeal ? `; ${noHeal} can’t, in closed foreign land` : ''}.`;
}
/** What the order does, in a few words. */
const DOES: Record<RestOrder, string> = { Skip: 'Do nothing this turn, then ask again', 'Air superiority': 'Guard until damaged', 'Wait for target': 'Wait for an enemy in reach', Fortify: 'Stay until an enemy comes near', Rest: 'Stay until an enemy comes near', Sleep: 'Stay until an enemy comes near' };
function rule(order: RestOrder, n: number): string {
  const one = n === 1, they = one ? 'It' : 'They', s = one ? 's' : '';
  return order === 'Skip' ? `${they} do${one ? 'es' : ''} nothing this turn and ask${s} again next turn.` : order === 'Air superiority' ? `${they} guard${s} ${one ? 'its city' : 'their cities'} until damaged.`
    : order === 'Wait for target' ? `${they} ask${s} for orders when an enemy is in reach.` : `${they} stay${s} until you give orders or a new enemy comes near.`;
}
/** One click for every unit that waits. The number beside it is how many wait, so the button has its own only when it covers fewer. */
function RestButton({ r, name, waiting, touch, onRest }: { r: TypeRest; name: string; waiting: number; touch: boolean; onRest: () => void }) {
  const n = r.units.length, some = n < waiting, long = r.order.includes(' ') ? ':' : '';
  const label = some ? `${r.order}${long} ${n}${n < r.of ? ` of ${r.of}` : ''}` : n === 1 ? r.order : `${r.order}${long} all ${n}`;
  return <Tip placement="left" className="ea-tip" content={touch ? null : [rule(r.order, n), healText(r)].filter(Boolean).join(' ')}><button type="button" className="btn ea-do" aria-label={`${label}, ${name}`} onClick={once(onRest)}>{some ? `${r.order}${long} ${n}` : r.order}</button></Tip>;
}
/** Under the type: how many units are left because they need a real decision, and, once it is open, what the order does. */
function RestLine({ r, promote, air, locked, open, touch, span, children }: { r: TypeRest | null; promote: number; air: boolean; locked: boolean; open: boolean; touch: boolean; span: number; children: ReactNode }) {
  const n = r?.units.length ?? 0, act = n > 0 && !locked;
  const left = r && [r.near > 0 && (air ? `${r.near} with a target ${r.near === 1 ? 'needs' : 'need'} your orders.` : `${r.near} near an enemy ${r.near === 1 ? 'needs' : 'need'} your orders.`),
    r.failed > 0 && `${r.failed} ${r.failed === 1 ? 'has an order' : 'have orders'} that failed.`].filter(Boolean).join(' ');
  // A unit at sea can't fortify.
  const split = act && !!r && r.atSea > 0 && `${n - r.atSea} ${n - r.atSea === 1 ? 'fortifies' : 'fortify'}, ${r.atSea} at sea ${r.atSea === 1 ? 'sleeps' : 'sleep'}.`;
  const first = [left, split, promote > 0 && `${toPromote(promote)}.`].filter(Boolean).join(' ');
  // After other words the order is named, or it reads as if it were about the units that are left.
  const does = !act || !r || !(open || (children && !first)) ? '' : first ? `${r.order}: ${DOES[r.order].charAt(0).toLowerCase()}${DOES[r.order].slice(1)}.` : DOES[r.order];
  const text = [first, does, act && r && open && touch && healText(r)].filter(Boolean).join(' ');
  return text || children ? <tr className="ea-rest"><td colSpan={span}><div><p>{text}</p>{children}</div></td></tr> : null;
}

function UpgradeLine({ u, name, open, chips, noGold, locked, touch, onUpgrade }: { touch: boolean; u: TypeUpgrade; name: string; open: boolean; chips: Chips; noGold: boolean; locked: boolean; onUpgrade: () => void }) {
  const n = u.offers.length, label = u.of === 1 ? 'Upgrade' : n < u.of ? `Upgrade ${n} of ${u.of}` : `Upgrade all ${n}`, priceOf = (o: ArmyOffer) => priceText(o.cost ?? 0, o.needs, noGold);
  // On the button's hover; a touch screen has none, so it is written out there.
  const more = [u.of === 1 ? USES_TURN : 'Upgrading uses each unit’s turn.', u.waiting > 0 && n > 1 && `${u.waiting} of them ${u.waiting === 1 ? 'waits' : 'wait'} for you now.`, n < u.of && 'The highest levels go first.', u.danger && n > 1 && 'A badly hurt one near an enemy goes last.', n > 1 && u.offers.every((o) => priceOf(o) === priceOf(u.offers[0]!)) && `Each ${priceOf(u.offers[0]!)}.`].filter(Boolean).join(' ');
  // Beside a button that leaves some out, every reason is said.
  const shown = u.gaps.filter((g) => open || n > 0 || !g.quiet), thing = (g: UpgradeGap) => { const chip = g.kind && chips.find((c) => c.kind === g.kind); return !g.kind ? <Amounts text={g.text} /> : <>{g.text}{chip ? <Tip rich placement="left" className="ea-material" summary={chip.summary} content={chipDetails(chip)}>{g.kind}</Tip> : g.kind}</>; };
  // Nothing to click: what it lacks is all there is to say, until the type is open.
  if (!n && !open) return <div className="ea-lacks">To {u.to}: {shown.map((g, i) => <Fragment key={g.text}>{i > 0 && ', '}{g.lacks && (u.of === 1 ? 'needs ' : `${g.lacks} ${g.lacks === 1 ? 'needs' : 'need'} `)}{thing(g)}</Fragment>)}</div>;
  return <>
    <div><div>To {u.to}{u.gain && <> · {u.gain}</>}{n > 0 ? <Price gold={u.gold} needs={u.needs} noGold={noGold} /> : null}</div>
      {n > 0 && !locked && <Tip placement="left" className="ea-tip" content={touch ? null : more}><button type="button" className="btn" aria-label={`${label} to ${u.to}, ${name}`} onClick={once(onUpgrade)}>{label}</button></Tip>}</div>
    <section className="ea-notes">{shown.map((g) => <small key={g.text}>{thing(g)}{g.after}</small>)}{touch && n > 0 && !locked && <small><Amounts text={more} /></small>}</section>
  </>;
}

const priceText = (gold: number, needs: readonly Cost[], noGold: boolean) => [...(noGold || (!gold && needs.length) ? [] : [`${thousands(gold)} Gold`]), ...needs.map((c) => `${c.amount} ${c.kind}`)].join(' · ') || 'No cost';
const Price = (p: { gold: number; needs: readonly Cost[]; noGold: boolean }) => <span className="ea-price"><Amounts text={priceText(p.gold, p.needs, p.noGold)} /></span>;

const USES_TURN = 'Upgrading uses the unit’s turn.';
const DANGER = 'Badly hurt, and an enemy is near.';
const Danger = () => <Icon name="ui-alert" size={12} className="neg" label={DANGER} />;
/** Words for a mark or a figure. With a mouse the row keeps its click; a finger taps for them. */
const Why = ({ text, touch, children }: { text: string; touch: boolean; children: ReactNode }) => (text ? <Tip placement="left" hoverOnly={!touch} content={text}>{children}</Tip> : <>{children}</>);
/** Red is only for a figure under the limit. */
function Health({ hp, best = hp, danger, touch }: { hp: number; best?: number; danger: boolean; touch: boolean }) {
  const figure = (n: number) => <span className={n < HURT_BELOW ? 'neg' : n === 100 && best === hp ? 'ea-full' : undefined}>{n}</span>;
  return <Why touch={touch} text={danger ? DANGER : ''}>{danger && <Danger />}{figure(hp)}{best > hp && <>–{figure(best)}</>}</Why>;
}
const Hurt = ({ n, danger, touch }: { n: number; danger: boolean; touch: boolean }) => <Why touch={touch} text={danger ? DANGER : n ? `Under ${HURT_BELOW} of 100 health.` : ''}>{danger && <Danger />}{n > 0 && `${n} hurt`}</Why>;

function UnitRow({ u, type, locked, noGold, wide, watching, touch, then, onUndo }: { watching: boolean; touch: boolean; then: (selector: string) => void; u: ArmyUnit; type: ArmyType; locked: boolean; noGold: boolean; wide: boolean; onUndo: () => void }) {
  const show = () => {
    const s = useGame.getState();
    // The same way in as Return and This Turn; a unit with nothing to decide is only selected. Both go to the close map.
    if (u.waits && !locked) s.openDecision(u.waits); else s.select({ kind: u.air ? 'air' : 'unit', id: u.id }, true);
    requestAnimationFrame(() => document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true }));
  };
  const upgrade = (offer: ArmyOffer) => { useGame.getState().editOrders((list, current) => withUpgrade(list, current, current.me, offer)); then(`[data-unit="${u.id}"] .link`); };
  const ordered = u.status === 'Upgrade queued', failed = !!u.refused, place = [u.own, u.place].filter(Boolean).join(', ') || type.name, open = u.offers.filter((o) => !o.blocker);
  const status = u.waits ? (u.waits.kind === 'promotion' ? 'Promotion' : 'issue' in u.waits && u.waits.issue ? 'Order failed' : 'Needs orders') : failed ? 'Order failed' : ordered ? 'Upgrading' : u.status;
  const price = (o: ArmyOffer) => priceText(o.cost ?? 0, o.needs, noGold), cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
  // A veteran's place has its own line, and so has the price where nothing can hover.
  const under = [u.own && u.place && cap(u.place), touch && !locked && !ordered && open.map((o) => (u.offers.length > 1 ? `${o.name} ${price(o)}` : price(o))).join(', ')].filter(Boolean).join(' · ');
  // The type's line already says what is short, and Undo stands in the row of an upgrade.
  const blocker = ordered ? null : u.offers.map((o) => o.blocker).find((b) => b && !shortKind(b) && !/Gold|^Research /.test(b));
  const why = blocker ?? (u.level > 0 ? `Level ${u.level}` : '');
  return <tr className={`ea-unit${u.waits ? ' needs' : ''}`} data-testid="empire-unit" data-unit={u.id} onClick={show}>
    <th scope="row" className="ec-name"><div><button type="button" aria-label={`Show ${type.name} ${place} on the map`} onClick={(e) => { e.stopPropagation(); show(); }}><span>{u.own ?? cap(place)}</span>{under && <small><Amounts text={under} /></small>}</button>
      {!locked && (ordered ? <button type="button" className="link" onClick={once(onUndo)}>{failed ? 'Cancel' : 'Undo'}</button>
        : open.map((o) => <Tip key={o.name} placement="left" className="ea-tip" content={touch ? null : `Upgrade to ${o.name}: ${price(o)}. ${USES_TURN}`}><button type="button" className="link" onClick={once(() => upgrade(o))}>{u.offers.length > 1 ? o.name : 'Upgrade'}</button></Tip>))}</div></th>
    {/* Someone who only watches has no Waiting column. */}
    <td className="ea-status">{watching && status}</td>
    <td><Health hp={u.hp} danger={u.danger && !watching} touch={touch} /></td>
    {wide && <td colSpan={2} className="ea-why">{why}</td>}
    {!watching && <td className="ea-status">{u.waits || failed ? <b>{status}</b> : status}</td>}
  </tr>;
}

/** One line: your army beside the strongest enemy's, or the strongest of all in peace. The rest are in the list a click opens. */
function Rivals({ view }: { view: PlayerView }) {
  const watching = useGame(isReadOnlyObserver), act = useCoarsePointer() ? 'Tap' : 'Click';
  const c = useMemo(() => compareArmies(view, buildVpModel(view, { neutral: watching })), [view, watching]);
  const first = c.rivals[0], wars = c.rivals.filter((r) => r.war).length;
  const line = (r: (typeof c.rivals)[number]) => <>{r.name} <b className={r.strong && !watching ? 'neg' : undefined}>{thousands(r.army)}</b>{r.war && <> <RelationBadge kind="War" quiet size={12} /></>}</>;
  return <div className="ea-rivals"><Tip rich placement="left" summary={wars > 0 && !watching ? `${counted(wars, 'empire')} at War with you. ${act} to see all.` : `Army points. ${act} to compare empires.`} content={<div className="ea-armies">
    <b>Army points</b><p>The fighting strength of all units.{!watching && ' Red: one and a half times yours or more.'}</p>
    <ul>{c.rivals.map((r) => <li key={r.name}>{line(r)}</li>)}</ul>{c.unmet > 0 && <p>{counted(c.unmet, 'empire')} not met yet.</p>}</div>}>Army points</Tip>
    <span>{watching ? c.name : c.team && 'Your team'} <b>{thousands(c.mine)}</b></span>{first && <span>{line(first)}</span>}</div>;
}
