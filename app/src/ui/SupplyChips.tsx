// Every revealed strategic supply has its own top-bar chip and breakdown.
// Hover gives one line (what is at work and spare); a click opens the whole sum (pillar 5): what uses it, unit by
// unit and building by building (each with Show on map, which steps through a group), what builds in progress hold,
// what is idle, what is spare and what the spare can still pay for, and which deposits supply it. A shortage shows
// an alert mark and the idle count, never colour alone. The numbers and every line come from the core's `SupplyView`.
import { coarsePointer } from './useCoarsePointer';
import { useRef } from 'react';
import { RESOURCE_INFO, STRATEGIC_RESOURCES, UNSUPPLIED_STRENGTH_PERCENT, aWorks, depositHolders, empireHolds, eraResource, fixClause, heldEntries, idleCountText, idleEntries, levyClause, levyUntil, resourceUsersThisEra, resourceUsers, revealHint, suppliesAny, supplyAtWork, supplyRuleText, unitNeedsFor, usedEntries, type IdleEntry, type UsedEntry } from '../resources';
import type { Breakdown, Hex, Order, OrderError, PlayerView, Resource, SupplyView } from '../types';
import { placeName } from '../empires';
import { BreakdownTable, Tip } from './index';
import { Icon, MaskIcon } from './bits';
import { iconUrl, resourceArtUrl } from '../icons';
import { Amounts } from './Amounts';
import { useGame } from '../store';
import { sameItem, UNIT_STATS } from '../data';
import { liveResourceBlocker, pendingSupply } from './productionPurchases';

/** True when the buildings and units that need it outnumber the supply: the newest are idle. */
const isShort = (s: SupplyView): boolean => (s.idle?.length ?? 0) > 0;

/**
 * The supply is revealed and none of it is inside your borders, while something here waits on it: a building or unit
 * already short (idle), a build in progress holding it, or a unit whose upgrade needs it.
 */
function blockedUpgrade(
  view: Pick<PlayerView, 'units' | 'me' | 'research'>,
  resource: Resource,
  orders: readonly Order[] = [],
  delta = 0,
  effectiveSpare?: number,
): boolean {
  const busy = delta === 0 ? null : new Set<number>(
    orders.flatMap((o) => (o.type === 'UpgradeUnit' || o.type === 'DisbandUnit') ? [o.unit] : []),
  );
  return view.units.some((u) => {
    if (u.owner !== view.me || u.upgrade_need !== resource) return false;
    if (busy?.has(u.id)) return false;
    const blocked = delta === 0 ? !!u.upgrade_supply_blocker : (effectiveSpare ?? 0) <= 0;
    if (!blocked) return false;
    const to = u.upgrade_to ?? UNIT_STATS[u.kind].upgradesTo;
    const tech = to && UNIT_STATS[to].requires;
    return !!to && (!tech || view.research.known.includes(tech));
  });
}

export function isMissing(view: Pick<PlayerView, 'units' | 'me' | 'research'>, s: SupplyView): boolean {
  if (!s.revealed || s.supplied.total > 0) return false;
  return s.used.total > 0 || (s.held?.length ?? 0) > 0 || blockedUpgrade(view, s.resource);
}

/** "Missing Niter: your gunpowder units and Banks need it." */
export const missingText = (r: Resource, faction?: string): string => `Missing ${RESOURCE_INFO[r].name}: ${resourceUsers(r, faction) ?? 'your buildings and units'} need it.`;

/** Lead with the unclaimed deposits, then name the empires that hold others. */
export function holdersText(view: Pick<PlayerView, 'tiles' | 'players' | 'me' | 'width' | 'cities' | 'units'>, r: Resource): string {
  const name = RESOURCE_INFO[r].name;
  const { empires, held, unclaimed, nearestUnclaimed } = depositHolders(view, r);
  const deposits = (n: number) => `${n} ${name} deposit${n === 1 ? '' : 's'}`;
  const place = nearestUnclaimed && placeName(view, nearestUnclaimed);
  const parts: string[] = [];
  if (unclaimed) {
    parts.push(unclaimed === 1
      ? `One ${name} deposit is unclaimed${place ? `, ${place}` : ''}.`
      : `${unclaimed} ${name} deposits are unclaimed${place ? `, the nearest one ${place}` : ''}.`);
  }
  if (held) parts.push(unclaimed
    ? `${empireHolds(empires)} ${held === 1 ? `another ${name} deposit` : `${held} other ${name} deposits`}.`
    : `${empireHolds(empires)} ${deposits(held)} you have seen.`);
  return parts.length ? parts.join(' ') : `You have seen no ${name} deposit yet. Explore for one.`;
}

/** "1/6": free supply over total supply. Negative spare is shown as zero; the idle count explains the shortage. */
export const supplyFraction = (s: SupplyView): string => `${Math.max(0, s.spare)}/${s.supplied.total}`;

/** The one-line hover text: the sum, and what is idle when short. */
export function supplySummary(s: SupplyView, levy: number | null = null, queued = 0, freed = 0): string {
  const name = RESOURCE_INFO[s.resource].name;
  if (!s.revealed) return revealHint(s.resource);
  const idle = s.idle?.length ?? 0;
  if (idle > 0) return `${name}: needs ${s.used.total}, supplies ${s.supplied.total}, so ${idleCountText(idle)}`;
  if (s.supplied.total === 0) return levy !== null ? `${name}: the Levy takes all your ${name} until turn ${levy}`
    : suppliesAny(s) ? `${name}: all of it is leased out` : `${name}: no deposit inside your borders yet`;
  const spare = Math.max(0, s.spare);
  const pending: string[] = [];
  if (queued > 0) pending.push(`${queued} queued this turn`);
  if (freed > 0) pending.push(`${freed} freed this turn`);
  return `${name}: ${supplyAtWork(s)} of ${s.supplied.total} at work, ${pending.length ? `${pending.join(', ')}, ` : ''}${spare} to spare`;
}

/**
 * Each deposit by its tile, so two near one city read apart: "Coal with a Mine, 3 tiles N of Aarau" ("Oil with an Oil Well"). Germany's deposits supply double: the usual number, then the doubling as its own signed row.
 * The core's rows after the deposits (imports, exports, "Given up for the Levy until turn N") stay, so the rows add up to the total.
 */
export function depositRows(s: SupplyView, view?: Pick<PlayerView, 'cities'>, faction?: string): Breakdown {
  const name = RESOURCE_INFO[s.resource].name;
  if (!view || !s.deposits?.length) return s.supplied;
  const parts: [string, number][] = [];
  for (const d of s.deposits) {
    const cause = [d.pillaged && 'pillaged', d.blocked && 'occupied by the enemy'].filter(Boolean).join(' and ');
    const label = `${name}${d.mined ? ` with ${aWorks(s.resource)}` : ''}, ${placeName(view, d.hex) ?? 'in your land'}${cause ? ` (${cause})` : ''}`;
    if (faction === 'Germany' && d.supply % 2 === 0) parts.push([label, d.supply / 2], [GERMANY_DOUBLE_ROW, d.supply / 2]);
    else parts.push([label, d.supply]);
  }
  return { total: s.supplied.total, parts: [...parts, ...s.supplied.parts.slice(s.deposits.length)] };
}

/** Rows that change the deposits' sum read signed: "+2" for an import, like Germany's doubling. */
const signedRows = (s: SupplyView): string[] => [GERMANY_DOUBLE_ROW, ...s.supplied.parts.slice(s.deposits?.length ?? 0).map(([label]) => label)];
const GERMANY_DOUBLE_ROW = 'Germany: deposits supply double';

/** The missing-resource alert: what needs it, who holds the deposits you have seen, and the nearest one to look at. */
export interface MissingNote { users: string; holders: string; target: Hex | null }

/** "Musketmen, Arquebusiers, Cuirassiers or Banks": a list of users read as a choice. */
const asChoice = (list: string): string => list.replace(/ and (?=[^,]*$)/, ' or ');

/** What the spare supply can still pay for, under the Spare row: "Enough for 3 more of these, in any mix: Musketmen, Arquebusiers or Banks." */
export function spareText(s: SupplyView, era: number | undefined, faction?: string, levy: number | null = null): string {
  const users = era === undefined ? resourceUsers(s.resource, faction) ?? 'buildings and units' : resourceUsersThisEra(s.resource, era, faction);
  const list = asChoice(users.replace(/^your /, ''));
  if (s.spare > 0) return s.spare === 1 ? `Enough for one more of these: ${list}.` : `Enough for ${s.spare} more ${list}, in any mix.`;
  return levy !== null ? levyClause(s.resource, levy) : fixClause(s.resource, suppliesAny(s), faction);
}

/** With no deposit supplying it: the one step that helps (a Mine adds supply only on a deposit you hold). Null when
 * missing: the title says you have none, and who holds the deposits is the step. */
export function noDepositText(s: SupplyView, missing: boolean): string | null {
  if (s.supplied.parts.length > 0 || missing) return null;
  const name = RESOURCE_INFO[s.resource].name;
  return `No ${name} deposit inside your borders yet. Bring one inside to get ${name}.`;
}

/** One user line with a Show button that steps through its units (or goes to its city) on the map. */
function UsedRow({ e, className }: { e: UsedEntry; className?: string }) {
  const next = useRef(0);
  const show = () => {
    const t = e.targets[next.current % e.targets.length];
    if (!t) return;
    next.current += 1;
    if (t.kind === 'city') useGame.getState().jumpTo(t.hex, true);
    else useGame.getState().select({ kind: t.kind, id: t.id }, true);
  };
  const many = e.targets.length > 1;
  return <div className={`bd-row supply-user${className ? ` ${className}` : ''}`}>
    <span><span>{e.label}{e.idle ? <span className="neg supply-row-idle">, {e.idle} idle</span> : null}</span></span>
    <span className={`supply-count${e.count < 0 ? ' pos' : ''}`}>{e.count < 0 ? `\u2212${Math.abs(e.count)}` : e.count}</span>
    <span className="supply-show-cell">{e.targets.length > 0 && <button type="button" className="link supply-show-map" onClick={show} aria-label={`Show ${many ? 'the next of your ' : ''}${e.label} on the map`} title={many ? `Each click shows the next one (${e.targets.length} in all)` : undefined}>{many ? 'Show next on map' : 'Show on map'}</button>}</span>
  </div>;
}

export function SupplyTip({ s, idleEntries: entries, used, view, missing, era }: { s: SupplyView; idleEntries?: IdleEntry[]; used?: { users: UsedEntry[]; held: UsedEntry[]; queued?: UsedEntry[] }; view?: Pick<PlayerView, 'cities' | 'players' | 'me'>; missing?: MissingNote; era?: number }) {
  const faction = view?.players.find((p) => p.id === view.me)?.faction;
  const levy = view ? levyUntil(view, s) : null;
  const name = RESOURCE_INFO[s.resource].name;
  if (!s.revealed) return <div className="bd supply-tip supply-reveal-tip"><div className="bd-title">{revealHint(s.resource)}</div><div className="bd-note supply-users">Used for this era: {resourceUsersThisEra(s.resource, era ?? 0, faction)}.</div></div>;
  const idle = s.idle ?? [];
  const list = entries ?? idle.map((label) => ({ label, hex: null }));
  const users = used?.users ?? s.used.parts.map(([label, count]) => ({ label, count, targets: [] }));
  const held = used?.held ?? (s.held ?? []).map((label) => ({ label, count: 1, targets: [] }));
  const queued = used?.queued ?? [];
  const idleRule = `Idle buildings yield nothing, and idle units fight ${UNSUPPLIED_STRENGTH_PERCENT}% weaker until supply returns.`;
  const noDeposit = s.supplied.parts.length === 0;
  const noDepositLine = noDepositText(s, !!missing);
  // Nothing supplies it and nothing uses it: the title and the no-deposit line say it all.
  const none = noDeposit && !missing && users.length === 0 && held.length === 0 && queued.length === 0 && idle.length === 0;
  return <div className="bd supply-tip">
    {missing
      ? <>
        <div className="bd-title supply-missing-title"><Icon name="ui-alert" size={12} className="ui-mark" /> Missing {name}{idle.length > 0 && `, ${idle.length} idle`}</div>
        <div className="bd-note supply-short-note">{missing.users}</div>
        <div className="bd-note supply-missing-note">{missing.holders}
          {missing.target && <> <button type="button" className="link supply-show-map" onClick={() => useGame.getState().jumpTo(missing.target!, true)}>Show on map</button></>}
        </div>
      </>
      : none ? <div className="bd-title">No {name} yet</div>
      : <div className="bd-title"><Amounts text={`${supplyAtWork(s)} of ${s.supplied.total} ${name}`} /> at work{idle.length > 0 && `, ${idle.length} idle`}</div>}
    {idle.length > 0 && !missing && <div className="bd-note supply-short-note">
      <Icon name="ui-alert" size={12} className="ui-mark" /> {idleRule}
    </div>}
    {!none && !(missing && users.length === 0 && held.length === 0 && queued.length === 0) && <div className="bd supply-used">
      <div className="bd-title">{missing ? `What needs ${name}` : `Where your ${name} goes`}</div>
      {users.map((e, i) => <UsedRow key={`${e.label}-${i}`} e={e} />)}
      {held.map((e, i) => <UsedRow key={`held-${e.label}-${i}`} e={{ ...e, label: `Saved for the ${e.label}` }} className="supply-held" />)}
      {queued.map((e, i) => <UsedRow key={`queued-${e.label}-${i}`} e={e} className={`supply-held${e.count < 0 ? ' supply-freed' : ' supply-queued'}`} />)}
      {users.length === 0 && held.length === 0 && queued.length === 0 && <div className="bd-row muted">Nothing uses your {name} yet.</div>}
    </div>}
    {!used && list.length > 0 && <div className="bd-note neg supply-idle-list">
      <div>Idle, newest first:</div>
      <ul>{list.map((e, i) => <li key={`${e.label}-${i}`}>
        <span>{e.label}</span>
        {e.hex && <button type="button" className="link supply-show-map" onClick={() => useGame.getState().jumpTo(e.hex!, true)}>Show on map</button>}
      </li>)}</ul>
    </div>}
    {idle.length > 0
      ? <div className="bd-row neg supply-totals"><span>Needs {s.used.total}, supplies {s.supplied.total}</span><b>Short by {idle.length}</b></div>
      : !none && !missing && <div className="bd-row bd-total"><span>Spare</span><span>{Math.max(0, s.spare)}</span></div>}
    {missing && idle.length > 0 && <div className="bd-note">{idleRule}</div>}
    {/* With no deposit, the line below already says the fix. */}
    {!missing && idle.length === 0 && !noDeposit && <div className="bd-note supply-users supply-spare-note"><Amounts text={spareText(s, era, faction, levy)} /></div>}
    {!noDeposit
      ? <BreakdownTable b={depositRows(s, view, faction)} title={`${name} supplied`} unit="supplied" plain signedLabels={signedRows(s)} />
      : noDepositLine && <div className="bd-note">{noDepositLine}</div>}
    <div className="bd-note"><Amounts text={supplyRuleText(s.resource, faction)} /></div>
  </div>;
}

/** The shared painted resource art at both chip sizes; 32 px sources avoid needless downscaling on small chips. */
export function SupplyIcon({ resource, size }: { resource: string; size: number }) {
  const name = `resource-${resource.toLowerCase()}`;
  const art = resourceArtUrl(resource, size < 20 ? 32 : 64);
  if (art) return <img className="supply-resource-icon supply-art" src={art} width={size} height={size} alt={resource} draggable={false} />;
  const url = iconUrl(name);
  return url
    ? <MaskIcon url={url} size={size} className="supply-resource-icon" color="var(--supply-ink, #b4533f)" label={resource} />
    : <Icon name={name} size={size} fallback={<span className="supply-glyph" aria-hidden>{resource[0]}</span>} />;
}

const viewerFaction = (view: Pick<PlayerView, 'players' | 'me'>): string | undefined => view.players.find((p) => p.id === view.me)?.faction;

/** Why a supply is 0 although a source gives some: a Levy or a lease takes it all. Null when nothing gives any. */
export const takenText = (view: Pick<PlayerView, 'players' | 'me'>, s: SupplyView): string | null => {
  const levy = levyUntil(view, s);
  return levy !== null ? levyClause(s.resource, levy) : suppliesAny(s) ? `All your ${RESOURCE_INFO[s.resource].name} is leased out.` : null;
};

/** The missing-resource alert for one resource, as the tooltip and the hover line say it. */
function missingNote(view: PlayerView, s: SupplyView): MissingNote {
  const r = s.resource;
  const taken = takenText(view, s);
  return { users: `${(resourceUsers(r, viewerFaction(view)) ?? 'your buildings and units').replace(/^./, (c) => c.toUpperCase())} need it.`, holders: taken ?? holdersText(view, r), target: taken !== null ? null : depositHolders(view, r).nearest };
}

/** The same in one line: "Missing Niter: your gunpowder units and Banks need it. Switzerland holds 1 Niter deposit you have seen." */
const missingLine = (view: PlayerView, s: SupplyView): string =>
  `${missingText(s.resource, viewerFaction(view))} ${takenText(view, s) ?? holdersText(view, s.resource)}`;

/** The viewer's era resource: from the research view's 0-based era, the same era the era chip shows. */
const eraResourceOf = (view: Pick<PlayerView, 'research'>): Resource | null => eraResource(view.research.era);

/** Every revealed strategic resource. The technology that reveals the next one is on the tech tree, not the top bar. */
export function chipSupplies(view: PlayerView): SupplyView[] {
  return (view.supply ?? []).filter((s) => s.revealed && STRATEGIC_RESOURCES.includes(s.resource) && view.cities.some((c) => c.owner === view.me))
    .sort((a, b) => STRATEGIC_RESOURCES.indexOf(a.resource) - STRATEGIC_RESOURCES.indexOf(b.resource));
}

/** The hover line's last sentence: the chip opens the full list of what uses the supply. */
export const CLICK_HINT = 'Click to see what uses it.';

/** One supply as a chip shows it: whether it is short or missing, and the tip that explains it (the top bar's chips and the phone's supply coins). */
export function supplyChip(view: PlayerView, s: SupplyView, orders: readonly Order[] = [], errors: readonly OrderError[] = []) {
  const pending = orders.length ? pendingSupply(view, orders, errors) : null;
  const effective = pending ? pending.effectiveSupply(s) : s;
  const delta = pending?.net.get(s.resource) ?? 0;
  const queuedCount = pending?.queued.get(s.resource) ?? 0;
  const freedCount = pending?.freed.get(s.resource) ?? 0;
  const name = RESOURCE_INFO[s.resource].name;
  const blockedBuild = view.cities.some((c) => c.owner === view.me && c.detail?.options.some((o) => {
    const uses = o.supply_need === s.resource
      || (!!view.rule_experiments?.industry && s.resource === 'Oil' && o.item.kind === 'Unit' && unitNeedsFor(view, o.item.unit).includes('Oil'));
    if (!uses) return false;
    if (!pending) return !!o.resource_blocker;
    if (sameItem(o.item, pending.effectiveProducing.get(c.id) ?? null)) return false;
    return liveResourceBlocker(view, c, o, pending) !== null;
  }));
  const upgradeShort = blockedUpgrade(view, s.resource, orders, delta, effective.spare);
  const short = effective.used.total > effective.supplied.total || isShort(effective) || (effective.spare <= 0 && (blockedBuild || upgradeShort));
  const missing = isMissing(view, effective);
  const rawHeld = heldEntries(view, effective);
  const held = pending?.replacedCities.size
    ? rawHeld.filter((e) => !e.targets.some((t) => t.kind === 'city' && pending.replacedCities.has(t.id)))
    : rawHeld;
  const queued: UsedEntry[] = pending
    ? pending.entries.filter((e) => e.resource === s.resource).map((e) => ({ label: e.label, count: e.delta, targets: e.targets }))
    : [];
  const tip = <SupplyTip s={effective} idleEntries={idleEntries(view, effective)} used={{ users: usedEntries(view, effective), held, queued }} view={view} era={view.research.era} missing={missing ? missingNote(view, effective) : undefined} />;
  const summary = `${missing ? missingLine(view, effective) : `${supplySummary(effective, levyUntil(view, effective), queuedCount, freedCount)}.`} ${coarsePointer() ? 'Tap to see what uses it.' : CLICK_HINT}`;
  return { name, short, missing, tip, summary, idle: isShort(effective) ? effective.idle!.length : 0, spare: Math.max(0, effective.spare), fraction: supplyFraction(effective) };
}

/** Chips for revealed supplies. */
export function SupplyChips({ view, orders, errors }: { view: PlayerView; orders?: readonly Order[]; errors?: readonly OrderError[] }) {
  const chips = chipSupplies(view);
  if (!chips.length) return null;
  const mine = eraResourceOf(view);
  return <div className="supplies">
    {chips.map((s) => {
      const { name, short, missing, tip, summary, idle, spare, fraction } = supplyChip(view, s, orders, errors);
      return <Tip key={s.resource} rich content={tip} summary={summary}
        className={`stat supply-stat supply-${s.resource.toLowerCase()}${s.resource === mine ? ' supply-era' : ''}${short || missing ? ' supply-short' : ''}${missing ? ' supply-missing' : ''}`}>
        <SupplyIcon resource={s.resource} size={24} />
        <span className="supply-name">{name}</span>
        {(short || missing) && <Icon name="ui-alert" size={13} className="ui-mark supply-alert" label={missing ? `Missing ${name}` : `No ${name} to spare`} />}
        <b data-testid={`supply-${s.resource}`} data-spare={spare} aria-label={`${name}: ${fraction} spare and total`}>{fraction}</b>
        {idle > 0 && <span className="supply-idle neg">{idle} idle</span>}
      </Tip>;
    })}
  </div>;
}
