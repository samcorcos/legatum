// The phone's Cities and Army list (docs/design/phone-native/02-spec.md, section 13; issue 2111): the sheet the menu's
// Cities row opens. A two-way control at its head, then one 52 px row per city or unit: its picture, its name and what it
// is doing, and its numbers as icons. One quiet control steps through the sorts. A tap on a row selects that city or
// unit on the map and puts the sheet away. A unit that can upgrade now carries the upgrade on its row (its price, one
// tap queues it; armyUpgrades.ts, shared with the desktop's Army overview). The numbers are the Cities overview's (citiesOverview.ts), the words the
// Army overview's (armyStatus.ts).
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Star } from '../../brand/ornaments';
import { cityGroups, replacementRows, type CityRow, type CitySortKey } from '../../citiesOverview';
import { isNoGoldPlayer } from '../../data';
import { feel } from '../../feel';
import { withUpgrade } from '../../armyUpgrades';
import { clearAirOrder, clearUnitOrder } from '../../orders';
import { isReadOnlyObserver, useGame } from '../../store';
import type { Faction, PlayerView } from '../../types';
import { thousands } from '../../score';
import { signed } from '../../ui/bits';
import { Icon, YieldIcon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';
import { FocusPicker, ReplacementChoice } from '../shared';
import { ItemPicture } from '../trays/CityTray';
import { armyList, ARMY_SORTS, cityList, citySorts, DEFAULT_PHONE_CITY_SORT, needYou, nextArmySort, nextCitySort, sortArmy, type ArmyRow, type ArmySortKey, type CityDoing } from './empireLists';
import './empireList.css';

const SORT_KEY = 'legatum.phone-cities-sort.v1';
function loadSort(): CitySortKey {
  try {
    const raw = localStorage.getItem(SORT_KEY);
    if (raw && citySorts(false).some((s) => s.key === raw)) return raw as CitySortKey;
  } catch { /* storage blocked: the default stands */ }
  return DEFAULT_PHONE_CITY_SORT;
}
function saveSort(key: CitySortKey) {
  try { localStorage.setItem(SORT_KEY, key); } catch { /* storage blocked */ }
}

/** A city's numbers as icons: population, Food after eating, Production, Gold, Science and strength; the sorted one in ink. */
function CityFigs({ row, sort, noGold }: { row: CityRow; sort: CitySortKey; noGold: boolean }) {
  const fig = (key: CitySortKey, icon: ReactNode, value: string, word: string, bad = false) =>
    <span className={`m-lfig${sort === key ? ' on' : ''}${bad ? ' m-neg' : ''}`} data-fig={key}>{icon}{value}<span className="m-sr"> {word}</span></span>;
  return <span className="m-lfigs">
    {fig('population', <LineIcon name="grow" size={14} />, String(row.population), 'population')}
    {fig('food', <YieldIcon k="food" size={13} />, signed(row.foodNet), 'Food a turn after eating', row.foodNet < 0)}
    {fig('production', <YieldIcon k="production" size={13} />, thousands(row.production), 'Production')}
    {!noGold && fig('gold', <YieldIcon k="gold" size={13} />, thousands(row.gold), 'Gold')}
    {fig('science', <YieldIcon k="science" size={13} />, thousands(row.science), 'Science')}
    {fig('defence', <Icon name="fortify" size={13} />, String(row.strength), 'strength', row.hp < row.maxHp)}
  </span>;
}

function CityRowView({ row, doing, sort, noGold, faction, onGo }: { row: CityRow; doing: CityDoing; sort: CitySortKey; noGold: boolean; faction?: Faction; onGo: () => void }) {
  return <li><button type="button" className="m-row m-lrow" data-testid="list-city" data-city={row.id} onClick={onGo}>
    {doing.item ? <ItemPicture item={doing.item} faction={faction} size={40} className="m-row-art" />
      : <span className={`m-row-art m-emblem${doing.bad ? ' alarm' : ''}`}><Icon name={doing.bad ? 'ui-alert' : 'city'} size={18} /></span>}
    <span className="m-row-text">
      <span className="m-row-line m-lline">
        <b className="m-lname">{row.name}</b>{row.isCapital && <span className="m-lcap" aria-label="capital"><Star size={14} /></span>}
        <span className={`m-ldoing${doing.bad ? ' m-neg' : ''}`}>{doing.text}{doing.turns !== null && <span className="m-lturns"><LineIcon name="turns" size={12} />{doing.turns}</span>}</span>
      </span>
      <small><CityFigs row={row} sort={sort} noGold={noGold} /></small>
    </span>
  </button></li>;
}

function ArmyRowView({ row, faction, finished, onGo, onUpgrade, onCancel }: { row: ArmyRow; faction?: Faction; finished: boolean; onGo: () => void; onUpgrade: () => void; onCancel: () => void }) {
  const idle = row.status === 'Idle';
  const up = row.upgrade;
  return <li className={up ? 'm-lup-row' : undefined}><button type="button" className="m-row m-lrow" data-testid="list-unit" data-unit={row.id} data-air={row.air || undefined} data-can-upgrade={up && !up.queued ? '' : undefined} onClick={onGo}>
    <ItemPicture item={{ kind: 'Unit', unit: row.kind }} faction={faction} size={40} className="m-row-art" />
    <span className="m-row-text">
      <span className="m-row-line m-lline">
        <b className="m-lname">{row.name}</b>{row.named && <span className="m-lnamed">{row.named}</span>}
        <span className="m-lfig on m-lhp"><span className={`m-meter${row.hp < 35 ? ' low' : row.hp < 70 ? ' mid' : ''}`} role="img" aria-label={`Health ${row.hp}`}><i style={{ width: `${row.hp}%` }} /></span>{row.hp}</span>
      </span>
      {/* An upgradable unit names what it becomes in place of where it stands, so the price on its button reads as a buy. */}
      <small><span className={idle ? 'm-lidle' : undefined}>{row.status}</span>{up ? <> · To <b data-testid="list-upgrade-to">{up.to}</b></> : row.where ? ` · ${row.where}` : ''}</small>
    </span>
  </button>
  {/* The mark that it can upgrade is the action itself: one tap queues it. Queued, it reads as a ready line with its own
      Cancel beside it (the queued-order rule: never a second tap on the same button). */}
  {up && !up.queued && <button type="button" className="m-lup" data-testid="list-upgrade" disabled={finished}
    aria-label={`Upgrade to ${up.to}${up.cost ? ` for ${thousands(up.cost)} Gold` : ''}`} onClick={onUpgrade}>
    <Icon name="ui-trend-up" size={15} />{up.cost ? <><YieldIcon k="gold" size={12} />{thousands(up.cost)}</> : 'Upgrade'}
  </button>}
  {/* The row's status already reads "Upgrade queued": the mark is the tick alone. */}
  {up?.queued && <span className="m-lup-ready" data-testid="list-upgrade-queued" role="img" aria-label={`Upgrade to ${up.to} queued`}><Icon name="ui-check" size={16} /></span>}
  {up?.queued && <button type="button" className="m-x m-lup-x" data-testid="list-upgrade-cancel" disabled={finished} aria-label={`Cancel the upgrade to ${up.to}`} onClick={onCancel}><Icon name="ui-cross" size={12} /></button>}
  </li>;
}

export function EmpireListPage({ view, onClose }: { view: PlayerView; onClose: () => void }) {
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const readOnly = useGame(isReadOnlyObserver);
  const [tab, setTab] = useState<'cities' | 'army'>('cities');
  const noGold = isNoGoldPlayer(view);
  const [cityKey, setCityKey] = useState<CitySortKey>(loadSort);
  const [armyKey, setArmyKey] = useState<ArmySortKey>('idle');
  const sortKey = noGold && cityKey === 'gold' ? DEFAULT_PHONE_CITY_SORT : cityKey;
  const cities = useMemo(() => cityList(view, orders ?? [], sortKey), [view, orders, sortKey]);
  const rows = cities.map((c) => c.row), doings = new Map(cities.map((c) => [c.row.id, c.doing]));
  const groups = cityGroups(view, rows), replacements = replacementRows(view, rows);
  const army = useMemo(() => sortArmy(armyList(view, orders ?? [], errors ?? []), armyKey), [view, orders, errors, armyKey]);
  const canUpgrade = army.filter((r) => r.upgrade && !r.upgrade.queued).length;
  const upgrade = (row: ArmyRow) => {
    if (!row.upgrade || readOnly) return;
    const offer = row.upgrade.offer;
    useGame.getState().editOrders((list, current) => withUpgrade(list, current, view.me, offer));
    feel.commit();
  };
  const cancelUpgrade = (row: ArmyRow) => {
    if (!row.upgrade?.queued || readOnly) return;
    useGame.getState().editOrders((list) => (row.air ? clearAirOrder(list, row.id) : clearUnitOrder(list, row.id)));
    feel.select();
  };
  useEffect(() => {
    const close = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    window.addEventListener('keydown', close);
    return () => window.removeEventListener('keydown', close);
  }, [onClose]);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const needCities = needYou(cities);
  const idleUnits = army.filter((r) => r.status === 'Idle').length;
  const go = (sel: { kind: 'city' | 'unit' | 'air'; id: number }) => {
    onClose();
    useGame.getState().select(sel, true);
    feel.select();
  };
  const sortLabel = tab === 'cities' ? citySorts(noGold).find((s) => s.key === sortKey)!.label : ARMY_SORTS.find((s) => s.key === armyKey)!.label;
  const stepSort = () => {
    if (tab === 'cities') { const next = nextCitySort(sortKey, noGold); setCityKey(next); saveSort(next); }
    else setArmyKey(nextArmySort(armyKey));
    feel.select();
  };
  // The switch already counts the rows; the bar says only how many need you (the rows drawn red), or idle units.
  const count = tab === 'cities'
    ? needCities > 0 && <b className="m-neg">{needCities} need{needCities === 1 ? 's' : ''} you</b>
    : (idleUnits > 0 || canUpgrade > 0) && <>{idleUnits > 0 && <b>{idleUnits} idle</b>}{idleUnits > 0 && canUpgrade > 0 && ' · '}{canUpgrade > 0 && <span data-testid="list-can-upgrade">{canUpgrade} can upgrade</span>}</>;

  return <>
    <div className="m-dim" aria-hidden="true" onClick={onClose} />
    <section className="m-fl m-sheet m-list-page" role="dialog" aria-label={tab === 'cities' ? 'Your cities' : 'Your army'} data-testid="empire-list" data-tab={tab} data-game-overlay="">
      <header className="m-lhead">
        <div className="m-seg" role="tablist" aria-label="Cities or army">
          <button type="button" role="tab" aria-selected={tab === 'cities'} className={tab === 'cities' ? 'on' : ''} data-testid="list-tab-cities" onClick={() => { setTab('cities'); feel.select(); }}>
            Cities <span className="m-lcount">{cities.length}</span></button>
          <button type="button" role="tab" aria-selected={tab === 'army'} className={tab === 'army' ? 'on' : ''} data-testid="list-tab-army" onClick={() => { setTab('army'); feel.select(); }}>
            Army <span className="m-lcount">{army.length}</span></button>
        </div>
        <button type="button" className="m-x" aria-label="Close" data-testid="list-close" onClick={onClose}><Icon name="ui-cross" size={16} /></button>
      </header>
      <div className="m-lbar">
        <span className="m-mut" data-testid="list-count">{count}</span>
        <span className="m-grow" />
        {(tab === 'cities' ? cities.length : army.length) > 1 && <button type="button" className="m-link m-lsort" data-testid="list-sort" aria-label={`Sorted by ${sortLabel}. Tap to change.`} onClick={stepSort}>
          <LineIcon name="sort" size={14} />{sortLabel}</button>}
      </div>
      <div className="m-sheet-body">
        {tab === 'cities'
          ? cities.length ? <>
            {replacements.length > 0 && <section data-testid="list-replacements">
              <h3 className="m-sec">Run another city yourself</h3>
              <ReplacementChoice view={view} rows={replacements} orders={orders ?? []} disabled={view.finished || readOnly} compact />
            </section>}
            {groups.map((g) => <section key={g.key} data-testid="list-group" data-province={g.province?.id}>
              {g.title && <h3 className="m-sec">{g.title}</h3>}
              {g.province && <FocusPicker province={g.province} orders={orders ?? []} disabled={view.finished || readOnly} className="m-seg pv-seg" />}
              <ul className="m-rows" aria-label={g.title ?? 'Your cities'}>{g.rows.map((row) => <CityRowView key={row.id} row={row} doing={doings.get(row.id)!} sort={sortKey} noGold={noGold} faction={faction} onGo={() => go({ kind: 'city', id: row.id })} />)}</ul>
            </section>)}
          </>
            : <p className="m-empty">No cities yet. A Settler founds one.</p>
          : army.length ? <ul className="m-rows" aria-label="Your army">{army.map((row) => <ArmyRowView key={`${row.air}-${row.id}`} row={row} faction={faction} finished={view.finished || readOnly} onGo={() => go({ kind: row.air ? 'air' : 'unit', id: row.id })} onUpgrade={() => upgrade(row)} onCancel={() => cancelUpgrade(row)} />)}</ul>
            : <p className="m-empty">No units.</p>}
      </div>
    </section>
  </>;
}
