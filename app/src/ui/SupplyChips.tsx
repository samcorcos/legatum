// Every revealed strategic supply has its own top-bar chip and breakdown.
// Hover gives one line (what is at work and spare); a click opens the whole sum (pillar 5): what uses it, unit by
// unit and building by building (each with Show on map, which steps through a group), what builds in progress hold,
// what is idle, what is spare and what the spare can still pay for, and which deposits supply it. A shortage shows
// an alert mark and the idle count, never colour alone. The numbers and every line come from the core's `SupplyView`.
import { AskNudge } from './ask/AskLink';
import { coarsePointer } from './useCoarsePointer';
import { useRef } from 'react';
import { MICROCHIPS_RULE, MACHINES_RULE, MUNITIONS_RULE, RESOURCE_INFO, STRATEGIC_RESOURCES, UNSUPPLIED_STRENGTH_PERCENT, aWorks, depositHolders, empireHolds, eraResource, fixClause, heldEntries, idleCountText, idleEntries, resourceUsersThisEra, resourceUsers, revealHint, suppliesAny, supplyAtWork, supplyRuleText, usedEntries, type IdleEntry, type UsedEntry } from '../resources';
import type { Breakdown, Faction, Hex, Order, OrderError, PlayerView, Resource, SupplyView } from '../types';

import { placeName } from '../empires';
import { BreakdownTable, Tip } from './index';
import { closeTips } from './Tip';
import { dealsOn } from '../deals';
import { Icon, MaskIcon } from './bits';
import { iconUrl, resourceArtUrl } from '../icons';
import { Amounts } from './Amounts';
import { useGame } from '../store';
import { UNIT_STATS, industryUse, itemName, pluralUnit, sameItem, unitRequires } from '../data';
import { MICROCHIPS_PER_FAB, chipBatches, chipCommitments, industryBuildingRecipe, itemMicrochipsNeed, projectMicrochips, showMicrochipsChip, unitMicrochipsNeed, MUNITIONS_PER_WORKS, ammoniaPlant, corridorCityName, isIndustryMode, itemMachinesNeed, itemMunitionsNeed, itemSteelNeed, showIndustryChips, showMachinesChip, showMunitionsChip, showSteelChip, unitMachinesNeed, unitMunitionsNeed, unitSteelNeed } from '../industry';
import { blockerChip } from '../whereToBuild';
import { liveResourceBlocker, pendingSupply } from './productionPurchases';
import { undeliveredLines } from '../undelivered';

/** True when the buildings and units that need it outnumber the supply: the newest are idle. */
const isShort = (s: SupplyView): boolean => (s.idle?.length ?? 0) > 0;

/**
 * The supply is revealed and none of it is inside your borders, while something here waits on it: a building or unit
 * already short (idle), a build in progress holding it, or a unit whose upgrade needs it.
 */
function blockedUpgrade(
  view: Pick<PlayerView, 'units' | 'me' | 'research' | 'industry' | 'rule_experiments'>,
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
    const tech = to && unitRequires(to, isIndustryMode(view));
    return !!to && (!tech || view.research.known.includes(tech));
  });
}

export function isMissing(view: Pick<PlayerView, 'units' | 'me' | 'research' | 'industry' | 'rule_experiments'>, s: SupplyView): boolean {
  if (!s.revealed || s.supplied.total > 0) return false;
  return s.used.total > 0 || (s.held?.length ?? 0) > 0 || blockedUpgrade(view, s.resource);
}

/** "Missing Niter: your gunpowder units and Banks need it." */
export const missingText = (r: Resource, faction?: string, industry = false): string => `Missing ${RESOURCE_INFO[r].name}: ${resourceUsers(r, faction, industry) ?? 'your buildings and units'} need it.`;

/** Lead with the unclaimed deposits, then name the empires that hold others. */
export function holdersText(view: Pick<PlayerView, 'tiles' | 'players' | 'me' | 'width' | 'cities' | 'units' | 'team' | 'diplomacy'>, r: Resource): string {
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

/**
 * Advice naming an owned deposit currently supplying 0 (ungarrisoned outpost, enemy-occupied, or both),
 * preferring 1-step recoveries (unblocked outpost, then enemy-only) over 2-step contested outposts,
 * and always pairing a contested deposit with its own city and hex so Show on map matches the instruction.
 */
function inactiveDepositAdvice(s: SupplyView, view?: Pick<PlayerView, 'cities'>): { text: string; target: Hex } | null {
  const deposits = s.deposits ?? [];
  const name = RESOURCE_INFO[s.resource].name;
  const cityNameOf = (cityId: number | null) =>
    cityId != null ? view?.cities.find((c) => c.id === cityId)?.name : undefined;

  const unblockedOutposts = deposits.filter((d) => !d.blocked && d.unguarded_outpost);
  const firstOutpost = unblockedOutposts[0];
  if (firstOutpost) {
    const cityNames = [...new Set(
      unblockedOutposts.map((d) => cityNameOf(d.city)).filter((n): n is string => !!n),
    )];
    const target = (firstOutpost.city != null ? view?.cities.find((c) => c.id === firstOutpost.city)?.pos : undefined) ?? firstOutpost.hex;
    const text = cityNames.length === 1
      ? `Garrison ${cityNames[0]} with one of your military units to use its ${name}.`
      : cityNames.length > 1
        ? `Garrison ${cityNames.join(' or ')} with one of your military units to use their ${name}.`
        : `Garrison your occupied outpost with one of your military units to use its ${name}.`;
    return { text, target };
  }

  const hasOutpost = deposits.some((d) => d.unguarded_outpost);
  const blockedOnly = s.supplied.total === 0 || hasOutpost
    ? deposits.filter((d) => d.blocked && !d.unguarded_outpost)
    : [];
  const firstBlocked = blockedOnly[0];
  if (firstBlocked) {
    const cityName = cityNameOf(firstBlocked.city);
    const where = cityName ? ` near ${cityName}` : '';
    return {
      text: `Clear the enemy from the ${name} deposit${where} to use its ${name}.`,
      target: firstBlocked.hex,
    };
  }

  const contestedOutposts = deposits.filter((d) => d.blocked && d.unguarded_outpost);
  const firstContested = contestedOutposts[0];
  if (firstContested) {
    const cityName = cityNameOf(firstContested.city);
    const text = cityName
      ? `Clear the enemy from the ${name} deposit near ${cityName} and garrison ${cityName} with one of your military units.`
      : `Clear the enemy from the ${name} deposit and garrison your occupied outpost with one of your military units.`;
    return { text, target: firstContested.hex };
  }

  return null;
}

/** The one-line hover text: the sum, and what is idle when short. */
export function supplySummary(s: SupplyView, view?: Pick<PlayerView, 'cities'>, queued = 0, freed = 0): string {
  const name = RESOURCE_INFO[s.resource].name;
  if (!s.revealed) return revealHint(s.resource, s.revealed_by);
  const idle = s.idle?.length ?? 0;
  if (idle > 0) return `${name}: needs ${s.used.total}, supplies ${s.supplied.total}, so ${idleCountText(idle)}`;
  if (s.supplied.total === 0) {
    if (suppliesAny(s)) return `${name}: all of it is leased out`;
    const inactive = inactiveDepositAdvice(s, view);
    if (inactive) return `${name}: ${inactive.text.charAt(0).toLowerCase()}${inactive.text.slice(1).replace(/\.$/, '')}`;
    return `${name}: no deposit inside your borders yet`;
  }
  const spare = Math.max(0, s.spare);
  const pending: string[] = [];
  if (queued > 0) pending.push(`${queued} queued this turn`);
  if (freed > 0) pending.push(`${freed} freed this turn`);
  return `${name}: ${supplyAtWork(s)} of ${s.supplied.total} at work, ${pending.length ? `${pending.join(', ')}, ` : ''}${spare} to spare`;
}

/**
 * Each deposit by its tile, so two near one city read apart: "Coal with a Mine, 3 tiles N of Aarau" ("Oil with an Oil Well"). Germany's deposits supply double: the usual number, then the doubling as its own signed row.
 * The core's rows after the deposits (imports and exports) stay, so the rows add up to the total.
 */
export function depositRows(s: SupplyView, view?: Pick<PlayerView, 'cities'>, faction?: string): Breakdown {
  const name = RESOURCE_INFO[s.resource].name;
  if (!view || !s.deposits?.length) return s.supplied;
  const parts: [string, number][] = [];
  for (const d of s.deposits) {
    const cause = [
      d.pillaged && 'pillaged',
      d.blocked && 'occupied by the enemy',
      d.unguarded_outpost && 'outpost needs a garrison',
    ].filter(Boolean).join(d.blocked && d.unguarded_outpost ? '; ' : ' and ');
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
export function spareText(
  s: SupplyView,
  era: number | undefined,
  faction?: string,
  industryOrView: boolean | Pick<PlayerView, 'cities' | 'industry' | 'rule_experiments'> = false,
  viewArg?: Pick<PlayerView, 'cities'>,
): string {
  const industry = typeof industryOrView === 'boolean' ? industryOrView : isIndustryMode(industryOrView);
  const view = typeof industryOrView === 'boolean' ? viewArg : industryOrView;
  if (industry && s.spare > 0) {
    if (s.resource === 'Coal') return 'Each spare Coal can supply 1 Munitions with 1 Niter at a Munitions Works.';
    if (s.resource === 'Niter') return 'Each spare Niter can supply a Fertilizer Works or make 1 Munitions with 1 Coal at a Munitions Works.';
  }
  const users = era === undefined ? resourceUsers(s.resource, faction, industry) ?? 'buildings and units' : resourceUsersThisEra(s.resource, era, faction, industry);
  const list = asChoice(users.replace(/^your /, ''));
  if (s.spare > 0) return s.spare === 1 ? `Enough for one more of these: ${list}.` : `Enough for ${s.spare} more ${list}, in any mix.`;
  const inactive = inactiveDepositAdvice(s, view);
  if (inactive) return inactive.text;
  return fixClause(s.resource, suppliesAny(s), faction);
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

export function SupplyTip({ cut = [], s, idleEntries: entries, used, view, missing, era }: { /** Goods a deal promises that don't arrive, a sentence each. */ cut?: string[]; s: SupplyView; idleEntries?: IdleEntry[]; used?: { users: UsedEntry[]; held: UsedEntry[]; queued?: UsedEntry[] }; view?: Pick<PlayerView, 'cities' | 'players' | 'me' | 'industry' | 'rule_experiments'>; missing?: MissingNote; era?: number }) {
  const faction = view?.players.find((p) => p.id === view.me)?.faction;
  const industry = isIndustryMode(view);
  const name = RESOURCE_INFO[s.resource].name;
  if (!s.revealed) return <div className="bd supply-tip supply-reveal-tip"><div className="bd-title">{revealHint(s.resource, s.revealed_by)}</div><div className="bd-note supply-users">Used for this era: {resourceUsersThisEra(s.resource, era ?? 0, faction, industry)}.</div></div>;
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
    {cut.map((line) => <div key={line} className="bd-note neg supply-cut-note"><Icon name="ui-alert" size={12} className="ui-mark" /> {line}</div>)}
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
    {!missing && idle.length === 0 && !noDeposit && <div className="bd-note supply-users supply-spare-note"><Amounts text={spareText(s, era, faction, industry, view)} /></div>}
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

const viewerFaction = (view: Pick<PlayerView, 'players' | 'me'>): Faction | undefined => view.players.find((p) => p.id === view.me)?.faction;

/** Why a supply is 0 although a source gives some: a lease takes it all. Null when nothing gives any. */
export const takenText = (s: SupplyView): string | null => suppliesAny(s) ? `All your ${RESOURCE_INFO[s.resource].name} is leased out.` : null;

/** The missing-resource alert for one resource, as the tooltip and the hover line say it. */
export function missingNote(view: PlayerView, s: SupplyView): MissingNote {
  const r = s.resource;
  const taken = takenText(s);
  const inactive = taken === null ? inactiveDepositAdvice(s, view) : null;
  return {
    users: `${(resourceUsers(r, viewerFaction(view), isIndustryMode(view)) ?? 'your buildings and units').replace(/^./, (c) => c.toUpperCase())} need it.`,
    holders: taken ?? inactive?.text ?? holdersText(view, r),
    target: taken !== null ? null : (inactive?.target ?? depositHolders(view, r).nearest),
  };
}

/** The same in one line: "Missing Niter: your gunpowder units and Banks need it. Switzerland holds 1 Niter deposit you have seen." */
const missingLine = (view: PlayerView, s: SupplyView): string =>
  `${missingText(s.resource, viewerFaction(view), isIndustryMode(view))} ${takenText(s) ?? inactiveDepositAdvice(s, view)?.text ?? holdersText(view, s.resource)}`;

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
    if (pending && sameItem(o.item, pending.effectiveProducing.get(c.id) ?? null)) return false;
    const blocker = pending ? liveResourceBlocker(view, c, o, pending) : o.resource_blocker;
    if (!blocker) return false;
    const chip = blockerChip(blocker, o.supply_need);
    return chip === s.resource || (chip === 'Machines' && s.resource === 'Oil' && blocker.includes('Oil'));
  }));
  const upgradeShort = blockedUpgrade(view, s.resource, orders, delta, effective.spare);
  const cut = (s.undelivered ?? []).reduce((n, u) => n + u.amount, 0);
  const short = cut > 0 || effective.used.total > effective.supplied.total || isShort(effective) || (effective.spare <= 0 && (blockedBuild || upgradeShort));
  const missing = isMissing(view, effective);
  const rawHeld = heldEntries(view, effective);
  const held = pending?.replacedCities.size
    ? rawHeld.filter((e) => !e.targets.some((t) => t.kind === 'city' && pending.replacedCities.has(t.id)))
    : rawHeld;
  const queued: UsedEntry[] = pending
    ? pending.entries.filter((e) => e.resource === s.resource).map((e) => ({ label: e.label, count: e.delta, targets: e.targets }))
    : [];
  const tip = <SupplyTip cut={undeliveredLines(view, s)} s={effective} idleEntries={idleEntries(view, effective)} used={{ users: usedEntries(view, effective), held, queued }} view={view} era={view.research.era} missing={missing ? missingNote(view, effective) : undefined} />;
  const summary = `${undeliveredLines(view, s).map((l) => `${l} `).join('')}${missing ? missingLine(view, effective) : `${supplySummary(effective, view, queuedCount, freedCount)}.`} ${coarsePointer() ? 'Tap to see what uses it.' : CLICK_HINT}`;
  return { cut, name, short, missing, tip, summary, idle: isShort(effective) ? effective.idle!.length : 0, spare: Math.max(0, effective.spare), supplied: effective.supplied.total, fraction: supplyFraction(effective) };
}

/** Chips for revealed supplies, plus Steel & Machines in Industry (Beta) once relevant. */
export function SupplyChips({ view, orders, errors }: { view: PlayerView; orders?: readonly Order[]; errors?: readonly OrderError[] }) {
  const chips = chipSupplies(view);
  const showInd = showIndustryChips(view);
  if (!chips.length && !showInd) return null;
  const mine = eraResourceOf(view);
  const ind = showInd ? industryChips(view, orders, errors) : null;
  return <div className="supplies">
    {chips.map((s) => {
      const { cut, name, short, missing, tip, summary, idle, spare, fraction } = supplyChip(view, s, orders, errors);
      return <Tip key={s.resource} rich content={<>{tip}<AskNudge id="iron" when={s.resource === 'Iron' && spare <= 0} /></>} summary={summary}
        className={`stat supply-stat supply-${s.resource.toLowerCase()}${s.resource === mine ? ' supply-era' : ''}${short || missing ? ' supply-short' : ''}${missing ? ' supply-missing' : ''}`}>
        <SupplyIcon resource={s.resource} size={24} />
        <span className="supply-name">{name}</span>
        {(short || missing) && <Icon name="ui-alert" size={13} className="ui-mark supply-alert" label={cut > 0 ? `${cut} ${name} not arriving` : missing ? `Missing ${name}` : `No ${name} to spare`} />}
        <b data-testid={`supply-${s.resource}`} data-spare={spare} aria-label={`${name}: ${fraction} spare and total`}>{fraction}</b>
        {idle > 0 && <span className="supply-idle neg">{idle} idle</span>}
      </Tip>;
    })}
    {ind && ([
      ['Steel', showSteelChip(view), ind.steel],
      ['Munitions', showMunitionsChip(view), ind.munitions],
      ['Machines', showMachinesChip(view), ind.machines],
      ['Microchips', showMicrochipsChip(view), ind.microchips],
    ] as const).map(([name, show, good]) => show && <Tip key={name} rich content={good.tip} summary={good.summary}
      className={`stat supply-stat supply-${name.toLowerCase()}${good.short ? ' supply-short' : ''}`}>
      <SupplyIcon resource={name} size={24} />
      <span className="supply-name">{name}</span>
      {good.short && <Icon name="ui-alert" size={13} className="ui-mark supply-alert" label={`Short of ${name}`} />}
      <b data-testid={`supply-${name}`} data-spare={good.spare} aria-label={`${name}: ${good.spare} spare of ${good.supply} supplied`}>{good.spare}/{good.supply}</b>
      {good.idle > 0 && <span className="supply-idle neg">{good.idle} idle</span>}
    </Tip>)}
  </div>;
}

/** Active direct Steel users (Steel units + pre-Industrial Siege) grouped by kind. */
function steelDirectUsedEntries(view: PlayerView): { users: UsedEntry[]; held: UsedEntry[] } {
  const faction = viewerFaction(view);
  const byKind = new Map<string, { label: string; count: number; idle: number; targets: UsedEntry['targets'] }>();
  const add = (label: string, id: number, hex: Hex, idle: boolean) => {
    const cur = byKind.get(label) ?? { label, count: 0, idle: 0, targets: [] };
    cur.count += 1;
    if (idle) { cur.idle += 1; cur.targets.unshift({ kind: 'unit', id, hex }); }
    else cur.targets.push({ kind: 'unit', id, hex });
    byKind.set(label, cur);
  };
  for (const u of view.units) {
    if (u.owner !== view.me) continue;
    const bodyIdle = u.unsupplied_manufactured === 'Steel' || (!u.unsupplied_manufactured && !u.unsupplied_siege_steel && Boolean(u.unsupplied_steel) && unitSteelNeed(u.kind));
    const siegeIdle = Boolean(u.unsupplied_siege_steel);
    if (unitSteelNeed(u.kind)) add(itemName({ kind: 'Unit', unit: u.kind }, faction), u.id, u.pos, bodyIdle);
    if (u.siege) add(`${itemName({ kind: 'Unit', unit: u.kind }, faction)} with Siege`, u.id, u.pos, siegeIdle);
  }
  const users: UsedEntry[] = [...byKind.values()].map((g) => ({
    label: g.count === 1 || g.label.endsWith(' with Siege') ? g.label : pluralUnit(g.label),
    count: g.count,
    idle: g.idle,
    targets: g.targets,
  }));
  const held: UsedEntry[] = view.cities
    .filter((c) => c.owner === view.me && c.detail?.producing && itemSteelNeed(c.detail.producing))
    .map((c) => ({
      label: `Saved for the ${itemName(c.detail!.producing!, faction)} in ${c.name}`,
      count: 1,
      targets: [{ kind: 'city' as const, id: c.id, hex: c.pos }],
    }));
  return { users, held };
}

/** A bomber appears under both supplies. Only the missing allocation is marked idle. */
function materialUsedEntries(view: PlayerView, material: 'Munitions' | 'Machines' | 'Microchips', maxIdle?: number): { users: UsedEntry[]; held: UsedEntry[] } {
  const unitNeeds = material === 'Microchips' ? unitMicrochipsNeed : material === 'Machines' ? unitMachinesNeed : unitMunitionsNeed;
  const itemNeeds = material === 'Microchips' ? itemMicrochipsNeed : material === 'Machines' ? itemMachinesNeed : itemMunitionsNeed;
  const faction = viewerFaction(view);
  const byKind = new Map<string, { label: string; count: number; idle: number; targets: UsedEntry['targets'] }>();
  const add = (kind: Parameters<typeof itemName>[0] & { kind: 'Unit' }, id: number, targetKind: 'unit' | 'air', hex: Hex, idle: boolean) => {
    const single = itemName(kind, faction);
    const cur = byKind.get(single) ?? { label: single, count: 0, idle: 0, targets: [] };
    cur.count += 1;
    if (idle) cur.idle += 1;
    if (idle) cur.targets.unshift({ kind: targetKind, id, hex });
    else cur.targets.push({ kind: targetKind, id, hex });
    byKind.set(single, cur);
  };
  for (const u of view.units) {
    if (u.owner !== view.me || !unitNeeds(u.kind)) continue;
    const idle = u.unsupplied_manufactured === material || u.also_unsupplied === material || (material === 'Machines' && !u.unsupplied_manufactured && !u.unsupplied_siege_steel && Boolean(u.unsupplied_steel));
    add({ kind: 'Unit', unit: u.kind }, u.id, 'unit', u.pos, idle);
  }
  for (const a of view.aircraft ?? []) {
    if (a.owner !== view.me || !unitNeeds(a.kind)) continue;
    const hangar = view.cities.find((c) => c.id === a.city);
    if (!hangar) continue;
    add({ kind: 'Unit', unit: a.kind }, a.id, 'air', hangar.pos, a.unsupplied_manufactured === material || a.also_unsupplied === material || (material === 'Machines' && !a.unsupplied_manufactured && Boolean(a.unsupplied_steel)));
  }
  let remainingIdle = maxIdle;
  const users: UsedEntry[] = [...byKind.values()].map((g) => {
    let idle = g.idle;
    if (remainingIdle !== undefined) {
      idle = Math.min(idle, remainingIdle);
      remainingIdle = Math.max(0, remainingIdle - idle);
    }
    return {
      label: g.count === 1 ? g.label : pluralUnit(g.label),
      count: g.count,
      idle,
      targets: g.targets,
    };
  });
  const held: UsedEntry[] = view.cities
    .filter((c) => c.owner === view.me && c.detail?.producing && itemNeeds(c.detail.producing))
    .map((c) => ({
      label: `Saved for the ${itemName(c.detail!.producing!, faction)} in ${c.name}`,
      count: 1,
      targets: [{ kind: 'city' as const, id: c.id, hex: c.pos }],
    }));
  return { users, held };
}

/** Shared live Industry supply projection used by tips and chips. */
function projectedIndustry(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]) {
  const iv = view.industry!;
  const pending = orders.length ? pendingSupply(view, orders, errors) : null;
  const oilView = (view.supply ?? []).find((s) => s.resource === 'Oil');
  const oilRevealed = Boolean(oilView?.revealed || view.research.known.includes('Combustion'));
  const oilAdded = pending?.supplyAdded.get('Oil') ?? 0;
  const chips = projectMicrochips(iv, {
    chips: pending?.microchipsDelta, machines: pending?.machinesDelta,
    steel: (pending?.steelDemandDelta ?? 0) - (pending?.steelSupplyDelta ?? 0),
    factories: pending?.boughtFactoryCities.size, fabs: pending?.boughtChipFabCities.size,
    oil: oilAdded, silicon: pending?.supplyAdded.get('Silicon'),
  });
  const chipFreed = pending?.microchipsEntries.filter(e => e.count < 0).length ?? 0;
  const chipIdle = Math.max(0, (iv.microchips_idle ?? 0) - (pending?.microchipsIdleFreed ?? 0));
  const activeBatches = chipBatches((iv.microchips_used ?? 0) - chipFreed - chipIdle);
  const coveredCapacity = Math.min(iv.microchips_supply ?? 0, activeBatches * MICROCHIPS_PER_FAB);
  const chipSupply = pending ? Math.max(chips.supply, coveredCapacity) : (iv.microchips_supply ?? chips.supply);
  // An older batch can remain covered even when a younger, idle tank prevents new orders.
  const chipSpare = Math.max(0, Math.min(chipSupply, chips.supply) - chips.committed);
  const chipShort = chips.committed > chipSupply || chipIdle > 0;
  const batchDelta = chipBatches(chips.committed) - chipBatches(chipCommitments(iv));
  // A zero net supply is omitted on the wire, even if a deposit powers a Fab.
  const oilBefore = iv.oil_available ?? ((oilView?.supplied.total ?? 0) - (iv.nuclear_fission ? 0 : chipBatches(chipCommitments(iv))));
  const oilSupply = Math.max(0, oilBefore + oilAdded - (iv.nuclear_fission ? 0 : batchDelta));
  const niterView = (view.supply ?? []).find((s) => s.resource === 'Niter');
  const coalView = (view.supply ?? []).find((s) => s.resource === 'Coal');
  const niterRevealed = Boolean(niterView?.revealed || view.research.known.includes('Gunpowder'));
  const coalRevealed = Boolean(coalView?.revealed || view.research.known.includes('Machinery'));
  const steelSupply = Math.max(0, iv.steel_supply + (pending?.steelSupplyDelta ?? 0));
  const freedMachines = pending?.machinesFreed ?? 0;
  const freedCoveredMachines = pending?.machinesCoveredFreed ?? 0;
  const freedSteel = pending?.steelFreed ?? 0;
  const freedMunitions = pending?.munitionsFreed ?? 0;
  const freedCoveredMunitions = pending?.munitionsCoveredFreed ?? 0;
  const steelDirectUsed = Math.max(0, (iv.steel_direct_used ?? 0) - freedSteel);
  const steelReserved = iv.steel_reserved ?? 0;
  const steelDemandDelta = pending?.steelDemandDelta ?? 0;
  const steelUsed = Math.max(0, iv.steel_used - freedMachines - freedSteel);
  const machinesUsed = Math.max(0, iv.machines_used - freedMachines);
  const reserved = iv.machines_reserved ?? 0;
  const machinesDelta = pending?.machinesDelta ?? 0;
  const steelCommitted = Math.max(0, (iv.steel_direct_used ?? 0) + steelReserved + steelDemandDelta + iv.machines_used + reserved + machinesDelta);
  const steelSpare = Math.max(0, steelSupply - steelCommitted);
  const factoryCount = (iv.factory_cities?.length ?? 0) + (pending?.boughtFactoryCities.size ?? 0);
  const steelDirectDemand = Math.max(0, (iv.steel_direct_used ?? 0) + steelReserved + steelDemandDelta);
  const steelForNewMachines = Math.max(0, steelSupply - steelDirectDemand);
  const machinesCommitted = Math.max(0, iv.machines_used + reserved + machinesDelta);
  const machinesIdle = iv.machines_idle ?? 0;
  const machinesChanged = Boolean(
    pending && (
      pending.steelSupplyDelta !== 0
      || pending.steelDemandDelta !== 0
      || oilAdded !== 0
      || pending.boughtFactoryCities.size > 0
      || batchDelta !== 0
      || machinesDelta !== 0
    ),
  );
  const machinesNewCap = Math.min(factoryCount, steelForNewMachines, oilRevealed ? oilSupply : 0);
  const machinesSpareForNew = Math.max(0, machinesNewCap - machinesCommitted);
  // Existing Machines keep seniority over idle Microchips and builds. Only covered
  // batches compete with them for power. All committed batches limit new orders.
  const oilForActive = oilBefore + oilAdded
    + (iv.nuclear_fission ? 0 : chipBatches(chipCommitments(iv)) - activeBatches);
  const machinesCovered = Math.min(
    Math.max(0, iv.machines_used - machinesIdle - freedCoveredMachines),
    factoryCount,
    steelSupply,
    oilRevealed ? Math.max(0, oilForActive) : 0,
  );
  const machinesSupply = machinesChanged
    ? Math.max(machinesNewCap, machinesCovered + machinesSpareForNew)
    : iv.machines_supply;
  const steelForMachines = machinesChanged
    ? Math.max(steelForNewMachines, machinesCovered)
    : (iv.steel_for_machines ?? steelForNewMachines);
  const machinesSpare = Math.max(0, machinesSupply - machinesCommitted);
  const munitionsCapacity = ((iv.munitions_cities?.length ?? 0) + (pending?.boughtMunitionsWorksCities.size ?? 0)) * MUNITIONS_PER_WORKS;
  const niterAdded = pending?.supplyAdded.get('Niter') ?? 0;
  const coalAdded = pending?.supplyAdded.get('Coal') ?? 0;
  const niterNet = pending?.net.get('Niter') ?? 0;
  const coalNet = pending?.net.get('Coal') ?? 0;
  const munitionsDelta = pending?.munitionsDelta ?? 0;
  const directNiterDelta = niterNet - munitionsDelta;
  const munitionsUsed = Math.max(0, (iv.munitions_used ?? 0) - freedMunitions);
  const munitionsReserved = iv.munitions_reserved ?? 0;
  const munitionsCommitted = Math.max(0, (iv.munitions_used ?? 0) + munitionsReserved + munitionsDelta);
  const munitionsIdle = iv.munitions_idle ?? 0;
  const munitionsChanged = Boolean(
    pending && (
      pending.boughtMunitionsWorksCities.size > 0
      || niterAdded !== 0
      || coalAdded !== 0
      || directNiterDelta !== 0
      || munitionsDelta !== 0
    ),
  );
  const baseNiterForMunitions = iv.niter_for_munitions !== undefined
    ? iv.niter_for_munitions
    : (niterRevealed ? Math.max(0, niterView?.supplied.total ?? 0) : 0);
  const niterForNewMunitions = munitionsChanged
    ? (niterView
      ? Math.max(0, niterView.spare + niterAdded - niterNet + munitionsCommitted)
      : Math.max(0, baseNiterForMunitions + niterAdded - directNiterDelta))
    : Math.max(0, baseNiterForMunitions);
  const baseCoalAvailable = iv.coal_available !== undefined
    ? iv.coal_available
    : (coalRevealed ? Math.max(0, coalView?.supplied.total ?? 0) : 0);
  const coalAvailable = Math.max(0, baseCoalAvailable + coalAdded - Math.max(0, coalNet - munitionsDelta));
  const niterTotalSupply = (niterView?.supplied.total ?? baseNiterForMunitions) + niterAdded;
  const munitionsNewCap = Math.min(munitionsCapacity, niterForNewMunitions, coalAvailable);
  const munitionsSpareForNew = Math.max(0, munitionsNewCap - munitionsCommitted);
  const munitionsCovered = Math.min(
    Math.max(0, (iv.munitions_used ?? 0) - munitionsIdle - freedCoveredMunitions),
    munitionsCapacity,
    niterTotalSupply,
    coalAvailable,
  );
  const munitionsSupply = munitionsChanged
    ? Math.max(munitionsNewCap, munitionsCovered + munitionsSpareForNew)
    : (iv.munitions_supply ?? 0);
  const niterForMunitions = munitionsChanged
    ? Math.max(niterForNewMunitions, munitionsCovered)
    : Math.max(0, baseNiterForMunitions);
  const munitionsSpare = Math.max(0, munitionsSupply - munitionsCommitted);
  const steelIdle = iv.steel_idle ?? 0;
  const anyMachinesUnsupplied = machinesIdle > 0
    || view.units.some((u) => u.owner === view.me && (u.unsupplied_manufactured === 'Machines' || (!u.unsupplied_manufactured && !u.unsupplied_siege_steel && u.unsupplied_steel && unitMachinesNeed(u.kind))))
    || (view.aircraft ?? []).some((a) => a.owner === view.me && Boolean(a.unsupplied_manufactured === 'Machines' || (!a.unsupplied_manufactured && a.unsupplied_steel)));
  const steelReconciled = Boolean(pending && (pending.steelSupplyDelta !== 0 || freedSteel > 0 || freedMachines > 0));
  const munitionsReconciled = Boolean(pending && (pending.boughtMunitionsWorksCities.size > 0 || niterAdded !== 0 || coalAdded !== 0 || directNiterDelta !== 0 || freedMunitions > 0));
  const machinesReconciled = Boolean(pending && (pending.steelSupplyDelta !== 0 || oilAdded !== 0 || freedMachines > 0 || pending.boughtFactoryCities.size > 0));
  const steelShort = steelCommitted > steelSupply || (!steelReconciled && steelIdle > 0);
  const munitionsShort = munitionsCommitted > munitionsSupply || (!munitionsReconciled && munitionsIdle > 0);
  const existingMachinesShort = machinesUsed > machinesSupply || (!machinesReconciled && anyMachinesUnsupplied);
  const machinesDeficit = Math.max(0, machinesUsed - machinesSupply);
  return {
    iv,
    pending,
    chips, chipSupply, chipSpare, chipIdle, chipShort,
    oilRevealed,
    oilSupply,
    niterRevealed,
    coalRevealed,
    niterForMunitions,
    coalAvailable,
    steelSupply,
    steelUsed,
    steelDirectUsed,
    steelReserved,
    steelCommitted,
    steelSpare,
    steelIdle,
    steelShort,
    munitionsCapacity,
    munitionsSupply,
    munitionsUsed,
    munitionsReserved,
    munitionsCommitted,
    munitionsSpare,
    munitionsIdle,
    munitionsShort,
    factoryCount,
    steelForMachines,
    machinesSupply,
    machinesUsed,
    machinesSpare,
    machinesCommitted,
    machinesIdle,
    existingMachinesShort,
    machinesReconciled,
    machinesDeficit,
  };
}

export function SteelTip({ view, orders = [], errors = [] }: { view: PlayerView; orders?: readonly Order[]; errors?: readonly OrderError[] }) {
  const faction = viewerFaction(view);
  const forgeName = faction === 'Germany' ? 'Ruhr Foundry' : 'Forge';
  const { iv, pending, steelSupply, steelUsed, steelSpare, steelIdle, steelShort: short, machinesUsed } = projectedIndustry(view, orders, errors);
  const workingIds = [...(iv.forge_cities ?? iv.factory_cities ?? [])];
  if (pending?.boughtForgeCities.size) {
    for (const id of pending.boughtForgeCities) {
      if (!workingIds.includes(id)) workingIds.push(id);
    }
  }
  const working = workingIds
    .map((id) => view.cities.find((c) => c.id === id))
    .filter((c): c is NonNullable<typeof c> => Boolean(c));
  const plantStatus = (c: (typeof working)[number]): 'working' | 'building' | null => {
    if (c.detail?.buildings?.includes('HaberBoschPlant') || pending?.boughtPlantCities.has(c.id)) return 'working';
    if (pending) {
      const cur = pending.effectiveProducing.get(c.id);
      return cur?.kind === 'Building' && cur.building === 'HaberBoschPlant' ? 'building' : null;
    }
    return ammoniaPlant(c);
  };
  const producers = working.filter((c) => !plantStatus(c));
  const plants = working.filter((c) => Boolean(plantStatus(c)));
  const { users, held: rawHeld } = steelDirectUsedEntries(view);
  const held = pending?.replacedSteelCities.size
    ? rawHeld.filter((e) => !e.targets.some((t) => t.kind === 'city' && pending.replacedSteelCities.has(t.id)))
    : rawHeld;
  const queued: UsedEntry[] = pending ? pending.steelEntries : [];
  const corridors = iv.active_corridors ?? [];
  return <div className="bd supply-tip" data-testid="steel-tip">
    <div className={`bd-title${short ? ' supply-missing-title' : ''}`}>
      {short && <Icon name="ui-alert" size={12} className="ui-mark" />}
      {short ? `Short of Steel: needs ${steelUsed}, supplies ${steelSupply}` : steelSupply === 0 ? 'No Steel yet' : `Steel · ${steelSpare} spare of ${steelSupply}`}
    </div>
    <div className="bd-note">{industryUse('Steel', view.research.known)}</div>
    {short && <div className="bd-note supply-short-note">
      <Icon name="ui-alert" size={12} className="ui-mark" /> Units without Steel fight {UNSUPPLIED_STRENGTH_PERCENT}% weaker until another working {forgeName} comes online.
    </div>}
    <div className="bd supply-used">
      <div className="bd-title">Working {forgeName === 'Ruhr Foundry' ? 'Ruhr Foundries' : 'Forges'} supplying Steel</div>
      {producers.length > 0 ? producers.map((c) => (
        <div key={c.id} className="bd-row supply-user">
          <span>{forgeName} in {c.name}</span>
          <span className="supply-count">1</span>
          <span className="supply-show-cell">
            <button type="button" className="link supply-show-map" onClick={() => useGame.getState().jumpTo(c.pos, true)}>Show on map</button>
          </span>
        </div>
      )) : <div className="bd-row muted"><Amounts text={`Build a working ${forgeName} (1 Iron → 1 Steel) to supply Steel.`} /></div>}
    </div>
    {plants.map((c) => <div className="bd-row" key={c.id}><span>{c.name} · {plantStatus(c) === 'working' ? 'synthetic ammonia' : 'building Haber–Bosch Plant'}</span><span>0 Steel</span></div>)}
    {(users.length > 0 || held.length > 0 || queued.length > 0 || machinesUsed > 0) && <div className="bd supply-used">
      <div className="bd-title">Where your Steel goes</div>
      {users.map((e, i) => <UsedRow key={`${e.label}-${i}`} e={e} />)}
      {held.map((e, i) => <UsedRow key={`held-${e.label}-${i}`} e={e} className="supply-held" />)}
      {queued.map((e, i) => <UsedRow key={`queued-${e.label}-${i}`} e={e} className={e.count < 0 ? 'supply-freed' : 'supply-queued'} />)}
      {machinesUsed > 0 && <div className="bd-row"><span>Assembled into Machines</span><span>{machinesUsed}</span></div>}
    </div>}
    <div className="bd-row bd-total"><span>Spare{steelIdle > 0 ? ` (${steelIdle} idle)` : ''}</span><span>{steelSpare}</span></div>
    {corridors.length > 0 && <div className="bd supply-used">
      <div className="bd-title">Road corridors</div>
      {corridors.map((c) => {
        const fromName = corridorCityName(view, c.from);
        const toName = corridorCityName(view, c.to);
        const jumpHex = c.blocked_at ?? view.cities.find((x) => x.id === c.to)?.pos ?? null;
        return <div key={`${c.from}-${c.to}`} className="bd-row supply-user">
          <span><span>{fromName} → {toName}{c.blocked_at ? <span className="neg supply-row-idle">, interrupted</span> : null}</span></span>
          <span className="supply-count">{c.blocked_at ? '0' : `+${c.production}`}</span>
          <span className="supply-show-cell">
            {jumpHex && <button type="button" className="link supply-show-map" onClick={() => useGame.getState().jumpTo(jumpHex, true)}>{c.blocked_at ? 'Show pass' : 'Show on map'}</button>}
          </span>
        </div>;
      })}
    </div>}
    <div className="bd-note"><Amounts text={`Each working ${forgeName} turns 1 Iron → 1 Steel. A Factory keeps this.`} /></div>
  </div>;
}

export function MunitionsTip({ view, orders = [], errors = [] }: { view: PlayerView; orders?: readonly Order[]; errors?: readonly OrderError[] }) {
  const {
    iv,
    pending,
    niterRevealed,
    coalRevealed,
    niterForMunitions,
    coalAvailable,
    munitionsCapacity,
    munitionsSupply,
    munitionsUsed,
    munitionsSpare,
    munitionsShort: short,
  } = projectedIndustry(view, orders, errors);
  const { users, held: rawHeld } = materialUsedEntries(view, 'Munitions');
  const held = pending?.replacedMunitionsCities.size
    ? rawHeld.filter((e) => !e.targets.some((t) => t.kind === 'city' && pending.replacedMunitionsCities.has(t.id)))
    : rawHeld;
  const queued: UsedEntry[] = pending ? pending.munitionsEntries : [];
  const worksIds = [...(iv.munitions_cities ?? [])];
  if (pending?.boughtMunitionsWorksCities.size) {
    for (const id of pending.boughtMunitionsWorksCities) {
      if (!worksIds.includes(id)) worksIds.push(id);
    }
  }
  const worksCities = worksIds
    .map((id) => view.cities.find((c) => c.id === id))
    .filter((c): c is NonNullable<typeof c> => Boolean(c));
  const bottleneck = (() => {
    if (!coalRevealed) return 'Machinery reveals Coal on the map.';
    if (!niterRevealed) return 'Gunpowder reveals Niter and unlocks Munitions Works.';
    if (munitionsCapacity === 0) return 'Build a Munitions Works (1 Niter + 1 Coal → 1 Munitions).';
    const min = Math.min(munitionsCapacity, niterForMunitions, coalAvailable);
    const wMin = munitionsCapacity === min;
    const nMin = niterForMunitions === min;
    const cMin = coalAvailable === min;
    if (wMin && nMin && cMin) return 'Munitions Works, Niter and Coal are matched.';
    if (wMin && !nMin && !cMin) return 'Limited by Munitions Works: build another Munitions Works.';
    if (!wMin && nMin && !cMin) return 'Limited by Niter: secure another Niter deposit or Haber–Bosch Plant.';
    if (!wMin && !nMin && cMin) return 'Limited by Coal: bring another Coal deposit inside your borders or build a Mine.';
    if (wMin && nMin && !cMin) return 'Limited by Munitions Works and Niter: add another Munitions Works and Niter supply.';
    if (wMin && !nMin && cMin) return 'Limited by Munitions Works and Coal: add another Munitions Works and Coal supply.';
    return 'Limited by Niter and Coal: secure another Niter and Coal deposit.';
  })();
  return <div className="bd supply-tip" data-testid="munitions-tip">
    <div className={`bd-title${short ? ' supply-missing-title' : ''}`}>
      {short && <Icon name="ui-alert" size={12} className="ui-mark" />}
      {short ? `Short of Munitions: needs ${munitionsUsed}, supplies ${munitionsSupply}` : munitionsSupply === 0 && munitionsUsed === 0 ? 'No Munitions yet' : `Munitions · ${munitionsSpare} spare of ${munitionsSupply}`}
    </div>
    <div className="bd-note">{industryUse('Munitions', view.research.known)}</div>
    <div className="bd">
      <div className="bd-title">Munitions supply</div>
      <div className="bd-row"><span>Works capacity</span><span>{munitionsCapacity}</span></div>
      <div className="bd-row"><span>Niter available</span><span>{niterRevealed ? niterForMunitions : 'Not revealed'}</span></div>
      <div className="bd-row"><span>Coal supplied</span><span>{coalRevealed ? coalAvailable : 'Not revealed'}</span></div>
      <div className="bd-row bd-total"><span>Munitions available</span><span>{munitionsSupply}</span></div>
    </div>
    <div className="bd-note" data-testid="munitions-bottleneck"><Amounts text={bottleneck} /></div>
    {worksCities.length > 0 && <div className="bd supply-used">
      <div className="bd-title">Working Munitions Works</div>
      {worksCities.map((c) => (
        <div key={c.id} className="bd-row supply-user">
          <span>Munitions Works in {c.name}</span>
          <span className="supply-count">{MUNITIONS_PER_WORKS}</span>
          <span className="supply-show-cell">
            <button type="button" className="link supply-show-map" onClick={() => useGame.getState().jumpTo(c.pos, true)}>Show on map</button>
          </span>
        </div>
      ))}
    </div>}
    <div className="bd supply-used">
      <div className="bd-title">Units using Munitions</div>
      {users.map((e, i) => <UsedRow key={`${e.label}-${i}`} e={e} />)}
      {held.map((e, i) => <UsedRow key={`held-${e.label}-${i}`} e={e} className="supply-held" />)}
      {queued.map((e, i) => <UsedRow key={`queued-${e.label}-${i}`} e={e} className={e.count < 0 ? 'supply-freed' : 'supply-queued'} />)}
      {users.length === 0 && held.length === 0 && queued.length === 0 && <div className="bd-row muted">No units use Munitions yet.</div>}
    </div>
    {short
      ? <div className="bd-row neg supply-totals"><span>Needs {munitionsUsed}, supplies {munitionsSupply}</span><b>Short by {Math.max(1, munitionsUsed - munitionsSupply)}</b></div>
      : <div className="bd-row bd-total"><span>Spare</span><span>{Math.max(0, munitionsSpare)}</span></div>}
    <div className="bd-note"><Amounts text={MUNITIONS_RULE} /></div>
  </div>;
}

export function MachinesTip({ view, orders = [], errors = [] }: { view: PlayerView; orders?: readonly Order[]; errors?: readonly OrderError[] }) {
  const faction = viewerFaction(view);
  const forgeName = faction === 'Germany' ? 'Ruhr Foundry' : 'Forge';
  const {
    pending,
    oilRevealed,
    oilSupply,
    factoryCount,
    steelForMachines,
    machinesSupply,
    machinesUsed,
    machinesSpare: spare,
    existingMachinesShort: short,
    machinesReconciled,
    machinesDeficit,
  } = projectedIndustry(view, orders, errors);
  const batches = chipBatches(chipCommitments(view.industry!));
  const { users, held: rawHeld } = materialUsedEntries(view, 'Machines', machinesReconciled ? machinesDeficit : undefined);
  const held = pending?.replacedMachinesCities.size
    ? rawHeld.filter((e) => !e.targets.some((t) => t.kind === 'city' && pending.replacedMachinesCities.has(t.id)))
    : rawHeld;
  const queued: UsedEntry[] = pending ? pending.machinesEntries : [];
  const bottleneck = (() => {
    if (!oilRevealed) return 'Combustion reveals Oil on the map so Steel and Oil can make Machines.';
    if (factoryCount === 0 && oilSupply === 0) return 'Build a Factory or restore an idle one, then secure Oil.';
    if (factoryCount === 0) return 'Build a Factory or restore an idle one.';
    const min = Math.min(factoryCount, steelForMachines, oilSupply);
    const fMin = factoryCount === min;
    const sMin = steelForMachines === min;
    const oMin = oilSupply === min;
    if (fMin && sMin && oMin) return 'Factories, Steel and Oil are matched.';
    if (fMin && !sMin && !oMin) return 'Limited by Factories: build another working Factory.';
    if (!fMin && sMin && !oMin) return `Limited by Steel: build another working ${forgeName} to supply more Steel.`;
    if (!fMin && !sMin && oMin) return 'Limited by Oil: bring another Oil deposit inside your borders or build an Oil Well.';
    if (fMin && sMin && !oMin) return `Limited by Factories and Steel: build another working Factory (with a ${forgeName}).`;
    if (fMin && !sMin && oMin) return 'Limited by Factories and Oil: add another working Factory and Oil supply.';
    return `Limited by Steel and Oil: add another working ${forgeName} and Oil supply.`;
  })();
  return <div className="bd supply-tip" data-testid="machines-tip">
    <div className={`bd-title${short ? ' supply-missing-title' : ''}`}>
      {short && <Icon name="ui-alert" size={12} className="ui-mark" />}
      {short ? `Short of Machines: needs ${machinesUsed}, supplies ${machinesSupply}` : machinesSupply === 0 && machinesUsed === 0 ? 'No Machines yet' : `Machines · ${spare} spare of ${machinesSupply}`}
    </div>
    <div className="bd-note"><Amounts text="After Combustion, each working Factory turns 1 Steel + 1 Oil into 1 Machines on demand." /></div>
    <div className="bd-note">{industryUse('Machines', view.research.known)}</div>
    <div className="bd">
      <div className="bd-title">Machines supply</div>
      <div className="bd-row"><span>Working Factories</span><span>{factoryCount}</span></div>
      <div className="bd-row"><span>Steel available</span><span>{steelForMachines}</span></div>
      <div className="bd-row"><span>Oil supplied</span><span>{oilRevealed ? oilSupply : 'Not revealed'}</span></div>
      <div className="bd-row bd-total"><span>Machines available</span><span>{machinesSupply}</span></div>
    </div>
    <div className="bd-note" data-testid="machines-bottleneck">{bottleneck}</div>
    {dealsOn(view) && oilRevealed && (short || oilSupply < factoryCount || oilSupply === 0) && (
      <div className="bd-row">
        <button
          type="button"
          className="btn"
          data-testid="machines-find-oil"
          onClick={() => {
            closeTips();
            useGame.getState().set({ diplomacyOpen: true, diplomacyTab: 'trade', dealsTab: 'buy', dealsResource: 'Oil', reportOpen: false, techOpen: false });
          }}
        >
          Find Oil
        </button>
      </div>
    )}
    <div className="bd supply-used">
      <div className="bd-title">Units and aircraft using Machines</div>
      {batches > 0 && <div className="bd-row"><span>Chip Fab batches</span><span>{batches}</span></div>}
      {users.map((e, i) => <UsedRow key={`${e.label}-${i}`} e={e} />)}
      {held.map((e, i) => <UsedRow key={`held-${e.label}-${i}`} e={e} className="supply-held" />)}
      {queued.map((e, i) => <UsedRow key={`queued-${e.label}-${i}`} e={e} className={e.count < 0 ? 'supply-freed' : 'supply-queued'} />)}
      {users.length === 0 && held.length === 0 && queued.length === 0 && batches === 0 && <div className="bd-row muted">No tanks, mechanised infantry or aircraft use Machines yet.</div>}
    </div>
    {short
      ? <div className="bd-row neg supply-totals"><span>Needs {machinesUsed}, supplies {machinesSupply}</span><b>Short by {Math.max(1, machinesUsed - machinesSupply)}</b></div>
      : <div className="bd-row bd-total"><span>Spare</span><span>{Math.max(0, spare)}</span></div>}
  </div>;
}

export function MicrochipsTip({ view, orders = [], errors = [] }: { view: PlayerView; orders?: readonly Order[]; errors?: readonly OrderError[] }) {
  const { iv, pending, chips, chipSupply, chipSpare, chipShort } = projectedIndustry(view, orders, errors);
  const { users, held: rawHeld } = materialUsedEntries(view, 'Microchips');
  const held = rawHeld.filter((e) => !e.targets.some((t) => t.kind === 'city' && pending?.replacedMicrochipsCities.has(t.id)));
  const queued = pending?.microchipsEntries ?? [];
  const fabs = new Set([...(iv.chip_fab_cities ?? []), ...(pending?.boughtChipFabCities ?? [])]);
  return <div className="bd supply-tip" data-testid="microchips-tip">
    <div className={`bd-title${chipShort ? ' supply-missing-title' : ''}`}>
      {chipShort ? `Short of Microchips: needs ${chips.committed}, supplies ${chipSupply}` : `Microchips · ${chipSpare} spare of ${chipSupply}`}
    </div>
    <div className="bd-note">{industryUse('Microchips', view.research.known)}</div>
    <div className="bd-note"><Amounts text={`Each Chip Fab makes a batch on demand. ${industryBuildingRecipe('ChipFab', undefined, true, iv.nuclear_fission)}`} /></div>
    <div className="bd-note">{iv.nuclear_fission ? 'Nuclear Fission supplies the fab’s power. Machines still need Oil.' : 'Nuclear Fission removes the extra Oil cost. Machines still need Oil.'}</div>
    {view.cities.filter((c) => fabs.has(c.id)).map((c) =>
      <UsedRow key={c.id} e={{ label: `Chip Fab in ${c.name}`, count: MICROCHIPS_PER_FAB, targets: [{ kind: 'city', id: c.id, hex: c.pos }] }} />)}
    {chips.blocker && <div className="bd-note" data-testid="microchips-bottleneck"><Amounts text={chips.blocker} /></div>}
    <div className="bd supply-used">
      <div className="bd-title">Units using Microchips</div>
      {users.map((e, i) => <UsedRow key={i} e={e} />)}
      {held.map((e, i) => <UsedRow key={`held-${i}`} e={e} className="supply-held" />)}
      {queued.map((e, i) => <UsedRow key={`queued-${i}`} e={e} className={e.count < 0 ? 'supply-freed' : 'supply-queued'} />)}
      {!chips.committed && <div className="bd-row muted">No Microchips in use.</div>}
    </div>
    <div className="bd-row bd-total"><span>Spare</span><span>{chipSpare}</span></div>
  </div>;
}

/** Manufactured supply chip models for both desktop TopBar/Strip and mobile SupplyRail. */
export function industryChips(view: PlayerView, orders: readonly Order[] = [], errors: readonly OrderError[] = []) {
  const {
    pending,
    oilSupply,
    niterForMunitions,
    coalAvailable,
    steelSupply,
    steelUsed,
    steelCommitted,
    steelSpare,
    steelIdle,
    steelShort,
    munitionsCapacity,
    munitionsSupply,
    munitionsUsed,
    munitionsCommitted,
    munitionsSpare,
    munitionsIdle,
    munitionsShort: existingMunitionsShort,
    factoryCount,
    steelForMachines,
    machinesSupply,
    machinesUsed,
    machinesSpare,
    machinesCommitted,
    machinesIdle,
    existingMachinesShort,
    chips, chipSupply, chipSpare, chipIdle, chipShort,
  } = projectedIndustry(view, orders, errors);
  const hasBlockedFor = (word: string) => view.cities.some((c) => c.owner === view.me && c.detail?.options.some((o) => {
    if (pending && sameItem(o.item, pending.effectiveProducing.get(c.id) ?? null)) return false;
    const blocker = pending ? liveResourceBlocker(view, c, o, pending) : o.resource_blocker;
    return Boolean(blocker?.includes(word));
  }));
  const steelAnyShort = steelShort || (steelSpare <= 0 && hasBlockedFor('Steel'));
  const munitionsShort = existingMunitionsShort || (munitionsSpare <= 0 && hasBlockedFor('Munitions'));
  const machinesShort = existingMachinesShort || (machinesSpare <= 0 && hasBlockedFor('Machines'));
  const hint = coarsePointer() ? 'Tap to see the breakdown.' : 'Click to see the breakdown.';
  const forge = viewerFaction(view) === 'Germany' ? 'Ruhr Foundry' : 'Forge';
  const steelPendingParts: string[] = [];
  if (pending?.steelQueued) steelPendingParts.push(`${pending.steelQueued} queued this turn`);
  if (pending?.steelFreed) steelPendingParts.push(`${pending.steelFreed} freed this turn`);
  const steelPendingMid = steelPendingParts.length ? `, ${steelPendingParts.join(', ')}` : '';
  const steelSummary = steelShort
    ? `Steel: needs ${Math.max(steelUsed, steelCommitted)}, supplies ${steelSupply}.`
    : steelSupply === 0
      ? `Steel: no ${forge} supplying Steel yet.`
      : `Steel: ${steelSpare} of ${steelSupply} spare (${steelUsed} in use${steelPendingMid}).`;
  const munitionsMin = Math.min(munitionsCapacity, niterForMunitions, coalAvailable);
  const munitionsLimit = munitionsCapacity === 0
    ? 'needs a Munitions Works'
    : munitionsCapacity === munitionsMin && niterForMunitions > munitionsMin && coalAvailable > munitionsMin
      ? 'needs another Munitions Works'
      : niterForMunitions === munitionsMin && coalAvailable > munitionsMin
        ? (niterForMunitions === 0 ? 'needs Niter' : 'needs more Niter')
        : coalAvailable === munitionsMin && niterForMunitions > munitionsMin
          ? (coalAvailable === 0 ? 'needs Coal' : 'needs more Coal')
          : niterForMunitions === munitionsMin && coalAvailable === munitionsMin && munitionsCapacity > munitionsMin
            ? 'needs more Niter and Coal'
            : 'needs another Munitions Works';
  const munitionsPendingParts: string[] = [];
  if (pending?.munitionsQueued) munitionsPendingParts.push(`${pending.munitionsQueued} queued this turn`);
  if (pending?.munitionsFreed) munitionsPendingParts.push(`${pending.munitionsFreed} freed this turn`);
  const munitionsPendingMid = munitionsPendingParts.length ? `, ${munitionsPendingParts.join(', ')}` : '';
  const munitionsSummary = existingMunitionsShort
    ? `Munitions: needs ${Math.max(munitionsUsed, munitionsCommitted)}, supplies ${munitionsSupply} (${munitionsLimit}).`
    : munitionsSupply === 0
      ? `Munitions: ${munitionsLimit}.`
      : `Munitions: ${munitionsSpare} of ${munitionsSupply} spare (${munitionsUsed} in use${munitionsPendingMid}).`;
  const machinesMin = Math.min(factoryCount, steelForMachines, oilSupply);
  const machinesLimit = factoryCount === 0
    ? (oilSupply === 0 ? 'needs a working Factory and Oil' : steelForMachines === 0 ? 'needs a working Factory and Steel' : 'needs a working Factory')
    : factoryCount === machinesMin && steelForMachines > machinesMin && oilSupply > machinesMin
      ? 'needs another working Factory'
      : steelForMachines === machinesMin && oilSupply > machinesMin
        ? (steelForMachines === 0 ? 'needs Steel' : 'needs more Steel')
        : oilSupply === machinesMin && steelForMachines > machinesMin
          ? (oilSupply === 0 ? 'needs Oil' : 'needs more Oil')
          : steelForMachines === machinesMin && oilSupply === machinesMin && factoryCount > machinesMin
            ? 'needs more Steel and Oil'
            : 'needs another working Factory';
  const machinesPendingParts: string[] = [];
  if (pending?.machinesQueued) machinesPendingParts.push(`${pending.machinesQueued} queued this turn`);
  if (pending?.machinesFreed) machinesPendingParts.push(`${pending.machinesFreed} freed this turn`);
  const machinesPendingMid = machinesPendingParts.length ? `, ${machinesPendingParts.join(', ')}` : '';
  const machinesSummary = existingMachinesShort
    ? `Machines: needs ${machinesUsed}, supplies ${machinesSupply} (${machinesLimit}).`
    : machinesSupply === 0
      ? `Machines: ${machinesLimit}.`
      : `Machines: ${machinesSpare} of ${machinesSupply} spare (${machinesUsed} in use${machinesPendingMid}).`;
  return {
    steel: { used: steelCommitted, supply: steelSupply, spare: steelSpare, idle: steelIdle, short: steelAnyShort, summary: `${steelSummary} 1 Iron at a ${forge}. ${industryUse('Steel', view.research.known)} ${hint}`, tip: <SteelTip view={view} orders={orders} errors={errors} /> },
    munitions: { used: munitionsCommitted, supply: munitionsSupply, spare: munitionsSpare, idle: munitionsIdle, short: munitionsShort, summary: `${munitionsSummary} 1 Niter + 1 Coal at a Munitions Works. ${industryUse('Munitions', view.research.known)} ${hint}`, tip: <MunitionsTip view={view} orders={orders} errors={errors} /> },
    microchips: {
      used: chips.committed, supply: chipSupply, spare: chipSpare, idle: chipIdle,
      short: chipShort || (!chipSpare && hasBlockedFor('Microchip')),
      summary: `Microchips: ${chipSpare} of ${chipSupply} spare (${chips.committed} in use). ${MICROCHIPS_RULE} ${industryUse('Microchips', view.research.known)} ${hint}`,
      tip: <MicrochipsTip view={view} orders={orders} errors={errors} />,
    },
    machines: { used: machinesCommitted, supply: machinesSupply, spare: machinesSpare, idle: machinesIdle, short: machinesShort, summary: `${machinesSummary} ${MACHINES_RULE} ${industryUse('Machines', view.research.known)} ${hint}`, tip: <MachinesTip view={view} orders={orders} errors={errors} /> },
  };
}
