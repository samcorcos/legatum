// The Cities section of the Empire view's side panel (issue 4798): every city of yours in one table. A row opens the city's own panel
// beside the flat map, where its build, its province and everything else is chosen, so there is one way to each order.
import { useMemo, useState } from 'react';
import { cityRows, DEFAULT_CITY_SORT, nextSort, replacementRows, type CitySort, type CitySortKey } from '../citiesOverview';
import { isNoGoldPlayer } from '../data';
import { sectionColumns, sectionGroups, shortBuild, type NeedyRow, type SectionGroup } from '../empireCities';
import { feel } from '../feel';
import { tombCities, tombOnAfterOrders } from '../goalCities';
import { missionsLaid } from '../missions/model';
import { acceptedOrders } from '../orders';
import { effectiveFocus, movesThisTurn } from '../provinces';
import { thousands } from '../score';
import { isReadOnlyObserver, useGame } from '../store';
import type { Faction, Order, OrderError, PlayerView } from '../types';
import { Icon, signed, YieldIcon } from '../ui/bits';
import { BuildCell } from '../ui/CityBuildCell';
import { CityMeter } from '../ui/CityMeter';
import { CityStrengthTip } from '../ui/CityStrengthTip';
import { FocusPicker, ReplacementChoice } from '../ui/ProvinceControls';
import { Tip } from '../ui/Tip';
import { useCityAlarms } from '../ui/useCityAlarms';
import { useEmpirePanel, useWideFits } from './empirePanelShown';
import { useDecisions } from './useDecisions';

const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];
const SORT_KEY = 'legatum.cities-sort.v1';

function loadSort(): CitySort {
  try {
    const raw = JSON.parse(localStorage.getItem(SORT_KEY) ?? 'null') as CitySort | null;
    if (raw && COLUMNS.some((c) => c.key === raw.key) && (raw.dir === 'asc' || raw.dir === 'desc')) return raw;
  } catch { /* storage blocked: the default stands */ }
  return DEFAULT_CITY_SORT;
}
function saveSort(sort: CitySort) {
  try { localStorage.setItem(SORT_KEY, JSON.stringify(sort)); } catch { /* storage blocked */ }
}

const COLUMNS: { key: CitySortKey; label: string; yield?: 'food' | 'production' | 'gold' | 'science'; hint: string }[] = [
  { key: 'name', label: 'City', hint: 'Sort by name' },
  { key: 'population', label: 'Population', hint: 'Sort by population, with the turns to the next growth' },
  { key: 'food', label: 'Food', yield: 'food', hint: 'Sort by Food' },
  { key: 'production', label: 'Production', yield: 'production', hint: 'Sort by Production' },
  { key: 'gold', label: 'Gold', yield: 'gold', hint: 'Sort by Gold' },
  { key: 'science', label: 'Science', yield: 'science', hint: 'Sort by Science' },
  { key: 'defence', label: 'Strength', hint: "Sort by city strength. Its Walls are named under it" },
  { key: 'build', label: 'Building', hint: 'Sort by what needs you most: cities that need a build first, then the nearest to finishing' },
];

/** Without what the table shows only on hover. */
const hint = (key: CitySortKey, all: boolean) => (key === 'defence' ? 'Sort by city strength' : key === 'population' && !all ? 'Sort by population' : COLUMNS.find((c) => c.key === key)!.hint);
const cities = (n: number) => `${n} ${n === 1 ? 'city' : 'cities'}`;

export function EmpireCities({ view }: { view: PlayerView }) {
  const all = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS, watching = useGame(isReadOnlyObserver), readOnly = watching || !!view.finished;
  const openCity = useGame((s) => (s.selection?.kind === 'city' ? s.selection.id : null));
  // A refused order changes no row.
  const orders = useMemo(() => acceptedOrders(all, errors), [all, errors]);
  const decisions = useDecisions(view), alarms = useCityAlarms(), wide = useEmpirePanel((s) => s.wide), fits = useWideFits();
  const [sort, setSort] = useState(loadSort);
  const noGold = isNoGoldPlayer(view), by = noGold && sort.key === 'gold' ? DEFAULT_CITY_SORT : sort, tomb = tombOnAfterOrders(view, orders), work = missionsLaid(view, orders).actions?.tomb;
  const groups = useMemo(() => sectionGroups(view, orders, decisions, alarms, by, watching), [view, orders, decisions, alarms, by, watching]);
  const rows = groups.flatMap((g) => g.rows), keys = sectionColumns(wide && fits, by.key, noGold);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  if (!rows.length) return <p className="ec-none">{readOnly ? 'No cities.' : 'You have no cities yet. Found one with a Settler.'}</p>;
  const sortBy = (key: CitySortKey) => { const next = nextSort(by, key); setSort(next); saveSort(next); };
  // Beside a close map that city may be off the screen: the map goes there. The Empire view shows all of them.
  const open = (id: number) => { useGame.getState().select({ kind: 'city', id }, useEmpirePanel.getState().beside); feel.select(); };
  const sum = (key: CitySortKey) => {
    const total = (of: (r: NeedyRow) => number) => rows.reduce((n, r) => n + of(r), 0);
    return key === 'population' ? total((r) => r.population) : key === 'food' ? signed(total((r) => r.foodNet)) : key === 'production' ? thousands(total((r) => r.production))
      : key === 'gold' ? thousands(total((r) => r.gold)) : key === 'science' ? thousands(total((r) => r.science)) : null;
  };
  return <>
    {!view.provinces?.free_choice && !readOnly && <Replacements view={view} orders={all} />}
    <p className="ec-count"><span>{cities(rows.length)}{tomb && work && <> · <span data-testid="empire-tomb">{tombCities(work, rows.some((r) => r.growth?.state === 'growing'))}</span></>}</span>{fits && <button type="button" className="link" onClick={() => useEmpirePanel.setState({ wide: !wide })}>{wide ? 'Fewer columns' : 'All columns'}</button>}</p>
    <table className={`ec-table${wide && fits ? ' all' : ''}`} aria-label={watching ? 'Cities' : 'Your cities'}>
      <thead><tr>{keys.map((key) => {
        const c = COLUMNS.find((x) => x.key === key)!, people = key === 'population', active = by.key === key;
        return <th key={key} scope="col" className={`ec-${key}`} aria-sort={active ? (by.dir === 'asc' ? 'ascending' : 'descending') : 'none'}>
          <button type="button" title={hint(key, wide && fits)} aria-label={c.label} data-sort={key} onClick={() => sortBy(key)}>
            {c.yield ? <YieldIcon k={c.yield} size={15} /> : people ? <Icon name="title-most-populous" size={14} /> : c.label}
            {active && <Icon name={by.dir === 'asc' ? 'ui-chevron-up' : 'ui-chevron-down'} size={9} />}
          </button>
        </th>;
      })}</tr></thead>
      {groups.map((g) => <tbody key={g.key}>
        {g.title && <tr className="ec-group"><th scope="rowgroup" colSpan={keys.length}><GroupHead g={g} faction={faction} orders={all} watching={watching} readOnly={readOnly} wide={wide && fits} /></th></tr>}
        {g.rows.map((row) => <tr key={row.id} data-testid="empire-city" data-city={row.id} className={`${row.need ? 'needs' : ''}${row.id === openCity ? ' open' : ''}`} onClick={() => open(row.id)}>
          {keys.map((key) => <Cell key={key} k={key} row={row} all={wide && fits} faction={faction} tomb={tomb} moving={movesThisTurn(orders, 'JoinProvince', row.id) ? 'Joins a province' : movesThisTurn(orders, 'RunByHand', row.id) ? 'Yours next turn' : undefined}
            open={row.id === openCity} onOpen={() => open(row.id)} />)}
        </tr>)}
      </tbody>)}
      <tfoot><tr>{keys.map((key) => (key === 'name' ? <th key={key} scope="row">Total</th> : <td key={key} className={`ec-${key}`}>{sum(key)}</td>))}</tr></tfoot>
    </table>
  </>;
}

/** A click anywhere in a row opens its city, so what a cell explains shows on hover only, and the name says it to a screen reader. */
function Cell({ k, row, all, faction, tomb, moving, open, onOpen }: { k: CitySortKey; row: NeedyRow; all: boolean; faction?: Faction; tomb: boolean; moving?: string; open: boolean; onOpen: () => void }) {
  const g = row.growth, turns = g && (g.state === 'growing' || g.state === 'starving') ? g.turns : null;
  if (k === 'name') return <th scope="row" className="ec-name">
    <button type="button" aria-expanded={open} aria-label={[`Open ${row.name}`, row.need?.siege && row.need.text, row.need && (row.need.why ?? row.need.text)].filter(Boolean).join('. ')} title={row.of ? `${row.name}, in ${row.of}` : row.name} onClick={(e) => { e.stopPropagation(); onOpen(); }}>{row.isCapital && <Icon name="capital" size={12} label="Capital" />}<span>{row.name}</span></button>
  </th>;
  if (k === 'build') {
    const b = row.build;
    return <td className="ec-build"><Tip hoverOnly placement="left" content={<div className="ec-more">{row.need?.why && <p>{row.need.why}</p>}{row.of && <p>In {row.of}</p>}{(!row.need || b) && <BuildCell row={row} faction={faction} tomb={tomb} />}</div>}>
      {row.need ? <b>{row.need.siege && <Icon name="ui-alert" size={12} />}{row.need.text}</b> : moving ? <i>{moving}</i> : tomb ? 'Royal Tomb' : row.occupied ? 'Occupied' : row.next ? <><span>{row.next}</span><small>next</small></> : !b ? (row.runsItself ? <i>{row.colony ? 'Colony' : 'Governor picks'}</i> : '–')
        : <><span>{shortBuild(b.item, b.name)}</span>{!b.rate && <small>{b.turns ?? 'stalled'}</small>}</>}
    </Tip></td>;
  }
  if (k === 'defence') return <td className="ec-defence"><Tip hoverOnly placement="left" content={<><CityStrengthTip parts={row.strengthParts} /><div className="bd-note">{row.fort ?? 'No Walls'}</div></>}>
    {row.hp < row.maxHp && <CityMeter kind="health" value={row.hp} max={row.maxHp} />}{row.strength}</Tip></td>;
  if (k === 'population') return <td className="ec-population"><Tip hoverOnly placement="left" content={`Next growth: ${row.growthText}`}><span className={row.growthBad ? 'neg' : undefined}>{row.population}</span>{all && <small>{turns != null && `${g!.state === 'starving' ? '−1' : '+1'} in ${turns}`}</small>}</Tip></td>;
  if (k === 'food') return <td className={`ec-food${row.foodNet < 0 ? ' neg' : ''}`}>{signed(row.foodNet)}</td>;
  return <td className={`ec-${k}`}>{thousands(k === 'production' ? row.production : k === 'gold' ? row.gold : row.science)}</td>;
}

/** Who runs the cities under it, and for a province what its governor puts first. */
function GroupHead({ g, faction, orders, watching, readOnly, wide }: { g: SectionGroup; faction?: Faction; orders: Order[]; watching: boolean; readOnly: boolean; wide: boolean }) {
  const [choosing, setChoosing] = useState(false), p = g.province, focus = p && effectiveFocus(p, orders);
  return <div>
    <b>{g.key === 'hand' && watching ? 'Run by hand' : g.title}</b><small>{cities(g.size)}{g.rows.length < g.size && `, ${g.size - g.rows.length} above`}</small>
    {p && readOnly && <small>{focus}{focus !== 'Balanced' && ' first'}</small>}
    {p && !readOnly && !wide && <button type="button" className="ec-focus" aria-expanded={choosing} onClick={() => setChoosing(!choosing)}>{focus}{focus !== 'Balanced' && ' first'} <Icon name={choosing ? 'ui-chevron-up' : 'ui-chevron-down'} size={9} /></button>}
    {p && !readOnly && (wide || choosing) && <FocusPicker province={p} faction={faction} orders={orders} disabled={false} />}
  </div>;
}

/** A place among the cities you run is free: which province city takes it. */
function Replacements({ view, orders }: { view: PlayerView; orders: Order[] }) {
  const rows = useMemo(() => replacementRows(view, cityRows(view, orders)), [view, orders]);
  if (!rows.length) return null;
  const chosen = orders.some((o) => o.type === 'RunByHand' && o.city !== null);
  if (chosen) return <div className="ec-replace"><ReplacementChoice view={view} rows={rows} orders={orders} disabled={false} /></div>;
  return <details className="ec-replace"><summary>You can run one more city yourself</summary><ReplacementChoice view={view} rows={rows} orders={orders} disabled={false} /></details>;
}
