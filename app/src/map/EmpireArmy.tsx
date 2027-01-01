// The Army section of the Empire view's side panel (issue 4798): what waits for orders, then your units by type, with one button that
// upgrades every unit of a type. A type opens to its units, and a unit opens on the close map, where it gets its orders.
import { useMemo, useState, type MouseEvent } from 'react';
import { armyDecisions, armyTypes, compareArmies, DEFAULT_ARMY_SORT, HURT_BELOW, nextArmySort, sortTypes, undoUpgrades, upgradeType, type ArmySort, type ArmySortKey, type ArmyType, type ArmyUnit, type TypeUpgrade } from '../empireArmy';
import { withUpgrade, type ArmyOffer } from '../armyUpgrades';
import { eraName, isNoGoldPlayer, unitIconName } from '../data';
import { feel } from '../feel';
import { counted } from '../plural';
import { thousands } from '../score';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import type { Cost, Order, OrderError, PlayerView } from '../types';
import { Amounts } from '../ui/Amounts';
import { Icon } from '../ui/bits';
import { chipDetails, stockpileChips } from '../ui/SupplyChips';
import { Tip } from '../ui/Tip';
import { buildVpModel } from '../vpModel';
import { Needs } from './EmpireNeeds';
import { useEmpirePanel, wideFits } from './empirePanelShown';
import { useDecisions } from './useDecisions';

const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];
const COLUMNS: { key: ArmySortKey; label: string; hint: string; wide?: true }[] = [
  { key: 'name', label: 'Unit', hint: 'Sort by name' },
  { key: 'count', label: 'Count', hint: 'Sort by count' },
  { key: 'waiting', label: 'Waiting', hint: 'How many wait for orders or a promotion' },
  { key: 'worst', label: 'Health', hint: `Hurt: under ${HURT_BELOW} of 100` },
  { key: 'class', label: 'Class', hint: 'Sort by class', wide: true },
  { key: 'era', label: 'Era', hint: 'Sort by era', wide: true },
];
type Chips = ReturnType<typeof stockpileChips>;
/** A second click of a double click lands on the button that took the first one's place. */
const once = (act: () => void) => (e: MouseEvent) => { e.stopPropagation(); if (e.detail < 2) act(); };

export function EmpireArmy({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const watching = useGame(isReadOnlyObserver), locked = useGame((s) => !!s.busy || !!s.ready[s.seat]) || watching || !!view.finished;
  const cityOpen = useGame((s) => s.selection?.kind === 'city'), fits = wideFits(cityOpen), wide = useEmpirePanel((s) => s.wide) && fits;
  const decisions = useDecisions(view), [sort, setSort] = useState<ArmySort>(DEFAULT_ARMY_SORT), [open, setOpen] = useState<string | null>(null);
  const types = useMemo(() => armyTypes(view, orders, errors, watching ? [] : decisions), [view, orders, errors, watching, decisions]);
  const chips = useMemo(() => stockpileChips(view, orders, errors), [view, orders, errors]);
  const total = types.reduce((n, t) => n + t.units.length, 0), columns = COLUMNS.filter((c) => wide || !c.wide);
  if (!total) return <><Rivals view={view} wide={wide} /><p className="ec-none">{watching ? 'No units.' : 'You have no units. Cities build them.'}</p></>;
  const order = columns.some((c) => c.key === sort.key) ? '' : sort.key === 'need' ? (types.some((t) => t.waiting) ? ', waiting first' : types.some((t) => t.queued || t.upgrades.some((u) => u.offers.length)) ? ', upgrades first' : ', oldest first') : sort.key === 'class' ? ', by class' : sort.dir === 1 ? ', oldest first' : ', newest first';
  const noGold = isNoGoldPlayer(view);
  return <>
    {!watching && <Needs view={view} only={(d) => armyDecisions([d]).length > 0} />}
    <Rivals view={view} wide={wide} />
    <p className="ec-count"><span>{counted(total, 'unit')}{order}</span>{fits && <button type="button" className="link" onClick={() => useEmpirePanel.setState({ wide: !wide })}>{wide ? 'Fewer columns' : 'All columns'}</button>}</p>
    <table className={`ec-table ea-table${wide ? ' all' : ''}`} aria-label={watching ? 'Units' : 'Your units'}>
      <thead><tr>{columns.map((c) => <th key={c.key} scope="col" className={`ea-${c.key}`} aria-sort={sort.key === c.key ? (sort.dir === 1 ? 'ascending' : 'descending') : 'none'}>
        <button type="button" title={c.hint} onClick={() => setSort(nextArmySort(sort, c.key))}>{c.label}{sort.key === c.key && <Icon name={sort.dir === 1 ? 'ui-chevron-up' : 'ui-chevron-down'} size={9} />}</button>
      </th>)}</tr></thead>
      {sortTypes(types, sort).map((t) => <TypeRows key={t.key} t={t} view={view} chips={chips} noGold={noGold} locked={locked} wide={wide} span={columns.length} open={open === t.key} onToggle={() => setOpen(open === t.key ? null : t.key)} />)}
    </table>
  </>;
}

interface RowsProps { t: ArmyType; view: PlayerView; chips: Chips; noGold: boolean; locked: boolean; wide: boolean; span: number; open: boolean; onToggle: () => void }
function TypeRows({ t, view, chips, noGold, locked, wide, span, open, onToggle }: RowsProps) {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const undo = (units: ArmyUnit[]) => useGame.getState().editOrders((list) => undoUpgrades(list, units));
  const all = (to: string) => { useGame.getState().editOrders((list, current) => (current.me === view.me ? upgradeType(current, list, seatErrors(), t.key, to) : list)); feel.select(); };
  // What only a technology is missing for is said once the type is open, or where there is room.
  const shown = t.upgrades.filter((u) => !u.locked || open || wide);
  return <tbody className={open ? 'open' : undefined}>
    <tr data-testid="empire-type" data-type={t.key} className={t.waiting ? 'needs' : undefined} onClick={onToggle}>
      <th scope="row" className="ec-name ea-name"><button type="button" aria-expanded={open} onClick={(e) => { e.stopPropagation(); onToggle(); }}>
        <Icon name={unitIconName(t.kind, faction)} size={16} /><span>{t.name}</span><Icon name={open ? 'ui-chevron-up' : 'ui-chevron-down'} size={9} /></button></th>
      <td>{t.units.length}</td>
      <td className="ea-waiting">{t.waiting > 0 && <b>{t.waiting}</b>}</td>
      <td>{wide ? <Health hp={t.worst} best={Math.max(...t.units.map((u) => u.hp))} danger={t.danger} /> : <Hurt n={t.units.filter((u) => u.hp < HURT_BELOW).length} danger={t.danger} />}</td>
      {wide && <><td className="ea-class">{t.class}</td><td className="ea-era">{eraName(t.era)}</td></>}
    </tr>
    {t.queued && <tr className="ea-up done"><td colSpan={span}><div>
      <p><Icon name="ui-check" size={13} className="ui-mark" /> {counted(t.queued.count, 'upgrade')}{t.queued.to.length > 0 && ` to ${t.queued.to.join(', ')}`} <Price gold={t.queued.gold} needs={t.queued.needs} noGold={noGold} /></p>
      {!locked && <button type="button" className="btn" onClick={once(() => undo(t.units))}>Undo</button>}
    </div></td></tr>}
    {shown.map((u) => <tr key={u.to} className="ea-up"><td colSpan={span}><UpgradeLine u={u} chips={chips} noGold={noGold} locked={locked} onUpgrade={() => all(u.to)} /></td></tr>)}
    {(open || wide) && t.heldBack.map((text) => <tr key={text} className="ea-up"><td colSpan={span}><small><Amounts text={text} /></small></td></tr>)}
    {open && t.units.map((u) => <UnitRow key={u.id} u={u} type={t} locked={locked} noGold={noGold} wide={wide} onUndo={() => undo([u])} />)}
  </tbody>;
}

/** A name too long for its column is whole under the pointer; one that fits says nothing twice. */
const titleIfCut = ({ currentTarget: b }: { currentTarget: HTMLElement }) => { b.title = b.scrollWidth > b.clientWidth ? b.textContent! : ''; };
const seatErrors = (): OrderError[] => { const s = useGame.getState(); return s.errors[s.seat] ?? []; };

function UpgradeLine({ u, chips, noGold, locked, onUpgrade }: { u: TypeUpgrade; chips: Chips; noGold: boolean; locked: boolean; onUpgrade: () => void }) {
  const n = u.offers.length, priceOf = (o: ArmyOffer) => priceText(o.cost ?? 0, o.needs, noGold);
  // On the button's hover; a touch screen has none, so it is written out there.
  const more = [n < u.of && 'Highest level first.', n > 1 && u.offers.every((o) => priceOf(o) === priceOf(u.offers[0]!)) && `Each ${priceOf(u.offers[0]!)}.`].filter(Boolean).join(' ');
  const notes = <>{u.gaps.map((g) => { const chip = g.kind && chips.find((c) => c.kind === g.kind); return <small key={g.text}>{g.kind ? <>{g.text}{chip ? <Tip rich placement="left" className="ea-material" summary={chip.summary} content={chipDetails(chip)}>{g.kind}</Tip> : g.kind}</> : <Amounts text={g.text} />}</small>; })}
    {more && <small className="touch-only"><Amounts text={more} /></small>}</>;
  return <>
    <div><div>To {u.to}{n > 0 ? <> <Price gold={u.gold} needs={u.needs} noGold={noGold} /></> : notes}</div>
      {n > 0 && !locked && <button type="button" className="btn" title={more || undefined} onClick={once(onUpgrade)}>{u.of === 1 ? 'Upgrade' : n < u.of ? `Upgrade ${n} of ${u.of}` : `Upgrade all ${n}`}</button>}</div>
    {n > 0 && <section className="ea-notes">{notes}</section>}
  </>;
}

const priceText = (gold: number, needs: readonly Cost[], noGold: boolean) => [...(noGold || (!gold && needs.length) ? [] : [`${thousands(gold)} Gold`]), ...needs.map((c) => `${c.amount} ${c.kind}`)].join(' · ') || 'No cost';
const Price = (p: { gold: number; needs: readonly Cost[]; noGold: boolean }) => <span className="ea-price"><Amounts text={priceText(p.gold, p.needs, p.noGold)} /></span>;

const Danger = () => <Icon name="ui-alert" size={12} className="neg" label="Badly hurt, an enemy is near" />;
/** Red is only for a figure under the limit. */
function Health({ hp, best = hp, danger }: { hp: number; best?: number; danger: boolean }) {
  const figure = (n: number) => <span className={n < HURT_BELOW ? 'neg' : n === 100 && best === hp ? 'ea-full' : undefined}>{n}</span>;
  return <>{danger && <Danger />}{figure(hp)}{best > hp && <>–{figure(best)}</>}</>;
}
const Hurt = ({ n, danger }: { n: number; danger: boolean }) => <>{danger && <Danger />}{n > 0 && `${n} hurt`}</>;

function UnitRow({ u, type, locked, noGold, wide, onUndo }: { u: ArmyUnit; type: ArmyType; locked: boolean; noGold: boolean; wide: boolean; onUndo: () => void }) {
  const show = () => {
    const s = useGame.getState();
    // The same way in as Return and This Turn; a unit with nothing to decide is only selected. Both go to the close map.
    if (u.waits && !locked) s.openDecision(u.waits); else s.select({ kind: u.air ? 'air' : 'unit', id: u.id }, true);
    requestAnimationFrame(() => document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true }));
  };
  const upgrade = (offer: ArmyOffer) => useGame.getState().editOrders((list, current) => withUpgrade(list, current, current.me, offer));
  const ordered = u.status === 'Upgrade queued', place = [u.own, u.place].filter(Boolean).join(', ') || type.name, open = u.offers.filter((o) => !o.blocker);
  const status = u.waits ? (u.waits.kind === 'promotion' ? 'Promotion' : 'issue' in u.waits && u.waits.issue ? 'Order failed' : 'Needs orders') : u.status;
  return <tr className={`ea-unit${u.waits ? ' needs' : ''}`} data-testid="empire-unit" data-unit={u.id} onClick={show}>
    <th scope="row" className="ec-name"><div><button type="button" onPointerEnter={titleIfCut} aria-label={`Show ${type.name} ${place} on the map`} onClick={(e) => { e.stopPropagation(); show(); }}><span>{place.charAt(0).toUpperCase() + place.slice(1)}</span></button>
      {!locked && (ordered ? <button type="button" className="link" onClick={once(onUndo)}>Undo</button>
        : open.map((o) => <button key={o.name} type="button" className="link" title={`Upgrade to ${o.name}: ${priceText(o.cost ?? 0, o.needs, noGold)}`} onClick={once(() => upgrade(o))}>{u.offers.length > 1 ? o.name : 'Upgrade'}</button>))}</div></th>
    <td colSpan={2} className="ea-status">{u.waits ? <b>{status}</b> : status}</td>
    <td><Health hp={u.hp} danger={u.danger} /></td>
    {wide && <td colSpan={2} className="ea-why">{u.offers.find((o) => o.blocker)?.blocker ?? (u.level > 0 ? `Level ${u.level}` : '')}</td>}
  </tr>;
}

/** One line: your army beside those you know, an enemy's first. */
function Rivals({ view, wide }: { view: PlayerView; wide: boolean }) {
  const watching = useGame(isReadOnlyObserver), god = useGame(isGodView);
  const c = useMemo(() => compareArmies(view, buildVpModel(view, { neutral: watching })), [view, watching]);
  if (god) return null;
  // An enemy with no room here is counted, never dropped.
  const shown = c.rivals.slice(0, wide ? 2 : 1), more = c.rivals.slice(shown.length).filter((r) => r.war).length;
  const line = (r: (typeof c.rivals)[number]) => <>{r.name} <b className={r.strong ? 'neg' : undefined}>{thousands(r.army)}</b>{r.war && ' (War)'}</>;
  return <div className="ea-rivals"><Tip rich placement="left" summary="Army points of the empires you have met" content={<div className="ea-armies">
    <b>Army points</b><p>The fighting strength of all units. Red: one and a half times yours or more.</p>
    <ul>{c.rivals.map((r) => <li key={r.name}>{line(r)}</li>)}</ul>{c.unmet > 0 && <p>{counted(c.unmet, 'empire')} not met yet.</p>}</div>}>Army points</Tip>
    <span>{watching ? c.name : c.team ? 'Your team' : 'You'} <b>{thousands(c.mine)}</b></span>{shown.map((r) => <span key={r.name}>{line(r)}</span>)}{more > 0 && <span>+{more} at War</span>}</div>;
}
