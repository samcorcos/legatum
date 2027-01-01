// The Cities section of the Empire view's side panel (issue 4798): every city of yours in one table. A row opens the city's own panel
// beside the flat map, where its build, its province and everything else is chosen, so there is one way to each order.
import { useMemo, useState } from 'react';
import { cityRows, DEFAULT_CITY_SORT, nextSort, replacementRows, type CitySortKey } from '../citiesOverview';
import { isNoGoldPlayer } from '../data';
import { sectionColumns, sectionGroups, shortBuild, type NeedyRow, type SectionGroup } from '../empireCities';
import { feel } from '../feel';
import { tombOnAfterOrders } from '../goalCities';
import { effectiveFocus, movesThisTurn } from '../provinces';
import { thousands } from '../score';
import { isReadOnlyObserver, useGame } from '../store';
import type { Faction, Order, PlayerView } from '../types';
import { Icon, signed, YieldIcon } from '../ui/bits';
import { BuildCell, COLUMNS, loadSort, saveSort } from '../ui/CitiesOverview';
import { CityMeter } from '../ui/CityMeter';
import { CityStrengthTip } from '../ui/CityStrengthTip';
import { FocusPicker, ReplacementChoice } from '../ui/ProvinceControls';
import { Tip } from '../ui/Tip';
import { useCityAlarms } from '../ui/useCityAlarms';
import { useEmpirePanel, wideFits } from './empirePanelShown';
import { useDecisions } from './useDecisions';

const NO_ORDERS: Order[] = [];
const cities = (n: number) => `${n} ${n === 1 ? 'city' : 'cities'}`;

export function EmpireCities({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, readOnly = useGame(isReadOnlyObserver) || !!view.finished;
  const openCity = useGame((s) => (s.selection?.kind === 'city' ? s.selection.id : null));
  const decisions = useDecisions(view), alarms = useCityAlarms(), wide = useEmpirePanel((s) => s.wide), fits = wideFits(openCity !== null);
  const [sort, setSort] = useState(loadSort);
  const noGold = isNoGoldPlayer(view), by = noGold && sort.key === 'gold' ? DEFAULT_CITY_SORT : sort, tomb = tombOnAfterOrders(view, orders);
  const groups = useMemo(() => sectionGroups(view, orders, decisions, alarms, by), [view, orders, decisions, alarms, by]);
  const rows = groups.flatMap((g) => g.rows), keys = sectionColumns(wide && fits, by.key, noGold);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  if (!rows.length) return <p className="ec-none">You have no cities yet. Found one with a Settler.</p>;
  const sortBy = (key: CitySortKey) => { const next = nextSort(by, key); setSort(next); saveSort(next); };
  const open = (id: number) => { useGame.getState().select({ kind: 'city', id }); feel.select(); };
  const sum = (key: CitySortKey) => {
    const total = (of: (r: NeedyRow) => number) => rows.reduce((n, r) => n + of(r), 0);
    return key === 'population' ? total((r) => r.population) : key === 'food' ? signed(total((r) => r.foodNet)) : key === 'production' ? thousands(total((r) => r.production))
      : key === 'gold' ? thousands(total((r) => r.gold)) : key === 'science' ? thousands(total((r) => r.science)) : null;
  };
  return <>
    {!view.provinces?.free_choice && !readOnly && <Replacements view={view} orders={orders} />}
    <p className="ec-count"><span>{cities(rows.length)}</span>{fits && <button type="button" className="link" onClick={() => useEmpirePanel.setState({ wide: !wide })}>{wide ? 'Fewer columns' : 'All columns'}</button>}</p>
    <table className={`ec-table${wide && fits ? ' all' : ''}`} aria-label="Your cities">
      <thead><tr>{keys.map((key) => {
        const c = COLUMNS.find((x) => x.key === key)!, people = key === 'population', active = by.key === key;
        return <th key={key} scope="col" className={`ec-${key}`} aria-sort={active ? (by.dir === 'asc' ? 'ascending' : 'descending') : 'none'}>
          <button type="button" title={people ? `People. ${c.hint}` : c.hint} aria-label={people ? 'People' : c.label} data-sort={key} onClick={() => sortBy(key)}>
            {c.yield ? <YieldIcon k={c.yield} size={15} /> : people ? <Icon name="title-most-populous" size={14} /> : c.label}
            {active && <Icon name={by.dir === 'asc' ? 'ui-chevron-up' : 'ui-chevron-down'} size={9} />}
          </button>
        </th>;
      })}</tr></thead>
      {groups.map((g) => <tbody key={g.key}>
        {g.title && <tr className="ec-group"><th scope="rowgroup" colSpan={keys.length}><GroupHead g={g} faction={faction} orders={orders} readOnly={readOnly} wide={wide && fits} /></th></tr>}
        {g.rows.map((row) => <tr key={row.id} data-testid="empire-city" data-city={row.id} className={`${row.need ? 'needs' : ''}${row.id === openCity ? ' open' : ''}`} onClick={() => open(row.id)}>
          {keys.map((key) => <Cell key={key} k={key} row={row} faction={faction} tomb={tomb} moving={movesThisTurn(orders, 'JoinProvince', row.id) ? 'Joins a province' : movesThisTurn(orders, 'RunByHand', row.id) ? 'Yours next turn' : undefined}
            open={row.id === openCity} onOpen={() => open(row.id)} />)}
        </tr>)}
      </tbody>)}
      <tfoot><tr>{keys.map((key) => (key === 'name' ? <th key={key} scope="row">Total</th> : <td key={key} className={`ec-${key}`}>{sum(key)}</td>))}</tr></tfoot>
    </table>
  </>;
}

function Cell({ k, row, faction, tomb, moving, open, onOpen }: { k: CitySortKey; row: NeedyRow; faction?: Faction; tomb: boolean; moving?: string; open: boolean; onOpen: () => void }) {
  if (k === 'name') return <th scope="row" className="ec-name">
    <button type="button" aria-expanded={open} aria-label={`Open ${row.name}`} title={row.of ? `${row.name}, in ${row.of}` : row.name} onClick={(e) => { e.stopPropagation(); onOpen(); }}>{row.isCapital && <Icon name="capital" size={12} label="Capital" />}<span>{row.name}</span></button>
  </th>;
  if (k === 'build') {
    const b = row.build;
    return <td className="ec-build"><Tip placement="left" content={<div className="ec-more">{row.need?.why && <p>{row.need.why}</p>}{row.of && <p>In {row.of}</p>}{(!row.need || b) && <BuildCell row={row} faction={faction} tomb={tomb} />}</div>}>
      {row.need ? <b>{row.need.siege && <Icon name="ui-alert" size={12} />}{row.need.text}</b> : moving ? <i>{moving}</i> : tomb ? 'Royal Tomb' : row.occupied ? 'Occupied' : row.next ? <><span>{row.next}</span><small>next</small></> : !b ? (row.runsItself ? <i>{row.colony ? 'Colony' : 'Governor picks'}</i> : '–')
        : <><span>{shortBuild(b.item, b.name)}</span>{!b.rate && <small>{b.turns ?? 'stalled'}</small>}</>}
    </Tip></td>;
  }
  if (k === 'defence') return <td className="ec-defence"><Tip placement="left" content={<><CityStrengthTip parts={row.strengthParts} /><div className="bd-note">{row.fort ?? 'No Walls'}</div></>}>
    {row.hp < row.maxHp && <CityMeter kind="health" value={row.hp} max={row.maxHp} />}{row.strength}</Tip></td>;
  if (k === 'population') return <td className="ec-population"><Tip placement="left" content={`Next growth: ${row.growthText}`}><span className={row.growthBad ? 'neg' : undefined}>{row.population}</span></Tip></td>;
  if (k === 'food') return <td className={`ec-food${row.foodNet < 0 ? ' neg' : ''}`}>{signed(row.foodNet)}</td>;
  return <td className={`ec-${k}`}>{thousands(k === 'production' ? row.production : k === 'gold' ? row.gold : row.science)}</td>;
}

/** Who runs the cities under it, and for a province what its governor puts first. */
function GroupHead({ g, faction, orders, readOnly, wide }: { g: SectionGroup; faction?: Faction; orders: Order[]; readOnly: boolean; wide: boolean }) {
  const [choosing, setChoosing] = useState(false), p = g.province, focus = p && effectiveFocus(p, orders);
  return <div>
    <b>{g.title}</b><small>{cities(g.size)}{g.rows.length < g.size && `, ${g.size - g.rows.length} above`}</small>
    {p && !wide && <button type="button" className="ec-focus" aria-expanded={choosing} disabled={readOnly} onClick={() => setChoosing(!choosing)}>{focus}{focus !== 'Balanced' && ' first'} <Icon name={choosing ? 'ui-chevron-up' : 'ui-chevron-down'} size={9} /></button>}
    {p && (wide || choosing) && <FocusPicker province={p} faction={faction} orders={orders} disabled={readOnly} />}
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
