import { useId } from 'react';
import type { ReactNode } from 'react';
import type { Breakdown, Faction, PlayerView, Resource, UnitKind, UnitView } from '../types';
import { builtInSiege, isNoGoldPlayer, itemName, siegeExplained, SIEGE_USES_IRON, TECH_NAME, UNIT_STATS, unitClass, unitStatsFor } from '../data';
import { siegeTier } from '../combat';
import { aWorks, fixClause, supplyPerMine, unitNeedsFor, withArticle } from '../resources';
import { isIndustryMode, unitMachinesNeed } from '../industry';
import { strengthBonus } from '../promotion';
import { siegeSelected, upgradeSelected } from '../commands';
import { tileIndex } from '../hex';
import { Amounts } from './Amounts';
import { thousands } from '../score';
import { goldOnHand } from './productionPurchases';
import { BreakdownTable, Icon, Kbd, Tip } from './index';
import { NotMetMark } from './bits';
import { ResourceReason } from './ResourceReason';
import { RingMedallion } from './ringMedallion';
import { Star } from '../brand/ornaments';

/** Short display copy from supply fields, only when the engine's refusal is a supply refusal.
 * Unknown refusals stay verbatim; reservation and deficit states never masquerade as "in use". */
export function improvementReason(reason: string | null, resource: Resource | null | undefined, view: PlayerView): string | null {
  if (!reason || !resource) return reason;
  const s = view.supply?.find((s) => s.resource === resource);
  if (!s || !s.revealed || s.spare > 0) return reason;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const noSupply = `Needs 1 ${resource}: you have none yet. ${fixClause(resource, false, faction)}`;
  const occupied = `No ${resource} to spare: all ${s.supplied.total} of your ${resource} are in use.`;
  const siegePrefix = (text: string) => `Siege: ${text.charAt(0).toLowerCase()}${text.slice(1)}`;
  if (reason !== noSupply && reason !== siegePrefix(noSupply) && !reason.startsWith(occupied) && !reason.startsWith(siegePrefix(occupied))) return reason;
  const subject = reason.startsWith('Siege: ') ? 'Siege' : 'Upgrade';
  // A Mine adds supply only on a deposit: with no supply, the deposit is the only step.
  const fix = s.supplied.total
    ? `bring another ${resource} deposit inside your borders, or build ${aWorks(resource)} on one (+${supplyPerMine(faction)} ${resource})`
    : `bring ${withArticle(resource)} deposit inside your borders`;
  const state = !s.supplied.total ? `You have no ${resource}`
    : (s.idle?.length ?? 0) ? `You are already ${Math.max(s.used.total - s.supplied.total, s.idle?.length ?? 0)} ${resource} short`
    : (s.held?.length ?? 0) ? `You have ${s.supplied.total} ${resource}, none spare (${s.held?.length ?? 0} reserved for construction)`
    : `Your ${s.supplied.total} ${resource} are all in use`;
  return `${subject} needs 1 ${resource}. ${state}: ${fix}.`;
}

/** Why an upgrade is blocked outside the owner's territory: the rule, in the checklist's own noun. */
export const UPGRADE_TERRITORY = 'Units upgrade only in your territory';
/** The core's words for Siege outside the owner's territory. */
export const SIEGE_TERRITORY = 'Siege is equipped only in your own territory';
/** Why an Inca Mit'a upgrade is blocked outside the owner's cities (core `rules::units::check_upgrade`). */
export const UPGRADE_INCA_CITY = 'Units upgrade only in your own cities';

export function upgradeGain(unit: UnitView, faction: Faction, to: UpgradeCheck['to']): string {
  const next = unitStatsFor(faction, to), level = unit.level ?? 0;
  const total = (n: number) => n + strengthBonus(n, level);
  const changes = [`${total(next.strength) - total(unit.strength) >= 0 ? '+' : ''}${total(next.strength) - total(unit.strength)} Strength`];
  if (next.ranged || unit.ranged) {
    const delta = total(next.ranged) - total(unit.ranged);
    changes.push(next.ranged ? `${delta >= 0 ? '+' : ''}${delta} ranged` : 'Loses its bow');
  }
  return changes.join(' · ');
}

export function UnitImprovements({ unit, view, check, primary, pending, gold, siegeGold, siegeBlocker, noSiege = false }: {
  unit: UnitView; view: PlayerView; check: UpgradeCheck | null;
  primary: 'upgrade' | 'siege' | null; pending?: string; gold: number; siegeGold: number; siegeBlocker?: string | null;
  /** Leave Siege out (a unit city fire destroys this turn: Siege can't save it). */
  noSiege?: boolean;
}) {
  const id = useId();
  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  if (!faction) return null;
  const castrumHeal = faction === 'Rome' && unit.hp < 100
    && view.cities.some((c) => c.owner === unit.owner && c.pos.q === unit.pos.q && c.pos.r === unit.pos.r && c.detail?.buildings.includes('Walls'))
    && unitClass(unit.kind) === 'Melee' ? Math.min(50, 100 - unit.hp) : 0;
  const offer = noSiege ? undefined : unit.siege_offer;
  // The newer unit its supply holds back: one quiet line under the upgrade, as in the build list.
  const held = unit.upgrade_held_back;
  let upgradeWhy = improvementReason(check?.blocker ?? null, check?.need, view);
  let siegeWhy = improvementReason(siegeBlocker ?? null, SIEGE_USES_IRON ? 'Iron' : null, view);
  // With more than one need unmet the upgrade shows its own checklist, so Siege keeps its own line.
  const upgradeChecklist = !!check && check.needs.filter((n) => !n.met).length > 1;
  // The same shortage blocks both: one line for both, not two.
  if (!upgradeChecklist && upgradeWhy?.startsWith('Upgrade needs ') && siegeWhy?.startsWith('Siege needs ') && upgradeWhy.slice('Upgrade'.length) === siegeWhy.slice('Siege'.length)) {
    upgradeWhy = siegeWhy = `Upgrade and Siege need ${upgradeWhy.slice('Upgrade needs '.length)}`;
  }
  // The same territory rule blocks both: one line for both.
  if (!upgradeChecklist && upgradeWhy === UPGRADE_TERRITORY && siegeWhy === SIEGE_TERRITORY) upgradeWhy = siegeWhy = 'Upgrade and Siege: only in your territory';
  const reasons = [...new Set([upgradeChecklist ? null : upgradeWhy, siegeWhy].filter((r): r is string => !!r))];
  const upgradeReasonId = upgradeChecklist ? `${id}-upgrade-needs` : upgradeWhy ? `${id}-${reasons.indexOf(upgradeWhy)}` : undefined;
  const siegeReasonId = siegeWhy ? `${id}-${reasons.indexOf(siegeWhy)}` : undefined;
  if (!check && !offer) return null;
  return <section className="unit-improve" aria-label="Improve unit">
    <h3><Star size={10} /> Improve <span /></h3>
    {check && <ImproveRow label={`Upgrade to ${itemName({ kind: 'Unit', unit: check.to }, faction)}`}
      effect={`${upgradeGain(unit, faction, check.to)}${castrumHeal ? ` · +${castrumHeal} health from Castrum` : ''}`} icon="ui-trend-up" hotkey="U" cost={check.cost} resource={check.need}
      primary={primary === 'upgrade'} active={pending === 'UpgradeUnit'} blocked={!!check.blocker} reasonId={upgradeReasonId} onClick={upgradeSelected}
      tip={<>
        <p>{unitStatsFor(faction, check.to).moves} moves · {unitStatsFor(faction, check.to).strength} strength before promotions{unitStatsFor(faction, check.to).ranged > 0 && ` · ${unitStatsFor(faction, check.to).ranged} ranged · range ${unitStatsFor(faction, check.to).range}`}.</p>
        <p>{castrumHeal ? `Castrum restores ${castrumHeal} health, to ${unit.hp + castrumHeal}/100, once for this upgrade order.` : 'Keeps its health and promotions.'} Can act again next turn.</p>
        {unit.siege && builtInSiege(check.to) && <p>Its Siege is built in from then on, so the Iron the bought Siege used is freed.</p>}
        {!isNoGoldPlayer(view, unit.owner) && <p>Treasury: <Amounts text={`${thousands(gold)} Gold → ${thousands(gold - (check.cost ?? 0))} Gold`} />.</p>}
        {unit.upgrade_breakdown && <BreakdownTable b={upgradeStepBreakdown(unit.upgrade_breakdown, unit.kind as UnitKind, unit.upgrade_steps?.length ? unit.upgrade_steps : [check.to], faction)} title="Upgrade cost" unit="Gold" plain />}
      </>} />}
    {check && held && <div className="upgrade-line unit-better upgrade-held-back" data-better={held.to}>
      <Tip as="span" className="upgrade-detail" placement="right" summary={held.reason} content={<p><Amounts text={held.reason} /></p>}>
        <ResourceReason text={`${itemName({ kind: 'Unit', unit: held.to }, faction)} needs ${held.need}`} resource={held.need} />
      </Tip>
    </div>}
    {offer && <ImproveRow label="Siege" effect={`Full damage to Walls up to level ${['', 'I', 'II', 'III'][siegeTier(view.research.known)]}`}
      icon="ui-siege" cost={offer.price.total > 0 ? offer.price.total : null} resource={SIEGE_USES_IRON ? 'Iron' : null}
      primary={primary === 'siege'} active={pending === 'UpgradeSiege'} blocked={!!siegeBlocker} reasonId={siegeReasonId} onClick={siegeSelected}
      tip={<><p>{siegeExplained(siegeTier(view.research.known))}</p><p>Equipping it uses the unit's turn, and the unit keeps Siege for good.</p>{SIEGE_USES_IRON && <p>Uses 1 Iron supply while it exists.</p>}
        {offer.price.total > 0 && <><p>Treasury: <Amounts text={`${thousands(siegeGold)} Gold → ${thousands(siegeGold - offer.price.total)} Gold`} />.</p>
          <BreakdownTable b={offer.price} title="Siege cost" unit="Gold" /></>}</>} />}
    {upgradeChecklist && check && <p className="act-reason improve-reason" id={upgradeReasonId}>
      <span className="act-needs"><b>Upgrade needs</b>{check.needs.map((n) =>
        <span key={n.label} className={n.met ? 'met' : 'unmet'}>
          {check.need && n.label.includes(check.need)
            ? <ResourceReason text={n.label} resource={check.need} />
            : <Amounts text={n.label} />}{' '}
          {n.met ? <Icon name="ui-check" size={11} className="ui-mark" label="done" /> : <NotMetMark />}
        </span>)}</span>
    </p>}
    {reasons.map((reason, i) => <p className="act-reason improve-reason" id={`${id}-${i}`} key={reason}>
      <ImproveReason text={namedReason(reason, reason !== upgradeWhy || upgradeChecklist ? 'Siege' : reason === siegeWhy ? 'Upgrade and Siege' : 'Upgrade')}
        resource={reason === upgradeWhy && check?.need ? check.need : reason === siegeWhy && SIEGE_USES_IRON ? 'Iron' : null} />
    </p>)}
  </section>;
}

/** The reason with what it is about in it ("Upgrade needs 60 Gold"), so it still reads when its row is folded away
 * (unitPanel.css, a promotion waiting). */
function namedReason(reason: string, subject: 'Upgrade' | 'Siege' | 'Upgrade and Siege'): string {
  const needs = /^(?:Siege: )?needs /i.exec(reason);
  if (needs) return `${subject} ${subject === 'Upgrade and Siege' ? 'need' : 'needs'} ${reason.slice(needs[0].length)}`;
  return /\b(upgrade|siege)\b/i.test(reason) ? reason : `${subject}: ${reason}`;
}

/** A named reason: its subject in bold, then the rest, with the resource it names as a link to its supply. */
function ImproveReason({ text, resource }: { text: string; resource: Resource | null }) {
  const subject = /^(?:Upgrade and Siege|Upgrade|Siege)\b:?/.exec(text)?.[0] ?? '';
  const rest = text.slice(subject.length);
  return <>{subject && <b>{subject}</b>}{resource && rest.includes(resource) ? <ResourceReason text={rest} resource={resource} /> : <Amounts text={rest} />}</>;
}

export function ImproveRow({ label, effect, icon, cost, resource, closed, primary, active, blocked, reasonId, onClick, tip, hotkey }: {
  label: string; effect: string; icon: string; cost: number | null; resource?: Resource | null; closed?: string | null;
  primary: boolean; active: boolean; blocked: boolean; reasonId?: string; onClick(): void; tip: ReactNode; hotkey?: string;
}) {
  const costAria = cost !== null && cost > 0
    ? `Costs ${thousands(cost)} Gold${resource ? `; uses 1 ${resource}` : ''}`
    : resource ? `Uses 1 ${resource}` : 'Price unavailable';
  return <div className={`improve-row${blocked ? ' blocked' : ''}${primary ? ' chosen-primary' : ''}`}>
    <Tip rich content={tip} summary={effect} placement="top">
      <button className={`act${primary ? ' primary' : ''}${active ? ' active' : ''}`} disabled={blocked}
        aria-describedby={reasonId} aria-pressed={active} onClick={onClick}>
        <RingMedallion icon={icon} tone="neutral" size={26} />
        <span className="improve-copy"><span>{label}</span><small>{effect}</small></span>
        {hotkey && <Kbd>{hotkey}</Kbd>}
      </button>
    </Tip>
    {closed ? <div className="improve-cost improve-closed" id={reasonId}>{closed}</div>
      : <div className="improve-cost" aria-label={costAria}>
        {cost !== null && cost > 0 && <span><Amounts text={`−${thousands(cost)} Gold`} /></span>}
        {resource && <span className="improve-supply"><Amounts text={`Uses 1 ${resource}`} /></span>}
      </div>}
  </div>;
}

export type UpgradeCheck = {
  to: UnitKind;
  /** Gold the upgrade costs now (after faction and technology modifiers). */
  cost: number | null;
  /** Every requirement, met or not, in the order the engine checks them. */
  needs: { label: string; met: boolean }[];
  /** Strategic supply the upgraded unit uses (1 of this resource), when the old kind lacks it. */
  need?: Resource | null;
  /** What to do first, when something is unmet. */
  blocker: string | null;
};

/**
 * Why an upgrade can or can't happen, checked like the engine does (the technology, the unit
 * standing on its owner's own tile, then the Gold), so the panel can name each requirement.
 * The engine reports upgrade_cost: null for every failure, so the view's own data decides.
 */
export function upgradeCheck(
  unit: UnitView,
  view: PlayerView,
  gold: number,
  reserved = new Map<Resource, number>(),
  reservedMachines = 0,
): UpgradeCheck | null {
  const to = unit.upgrade_to ?? UNIT_STATS[unit.kind].upgradesTo;
  if (!to) return null;
  const tech = UNIT_STATS[to].requires;
  const hasTech = !tech || view.research.known.includes(tech);
  const noGold = isNoGoldPlayer(view, unit.owner);
  const inUnannexedOutpost = view.cities.some(
    (c) => c.owner === unit.owner
      && c.detail?.disposition != null && c.detail.disposition !== 'Annexed'
      && ((c.pos.q === unit.pos.q && c.pos.r === unit.pos.r)
        || c.detail.territory.some((h) => h.q === unit.pos.q && h.r === unit.pos.r)),
  );
  const inOwnCity = view.cities.some((c) => c.owner === unit.owner && c.pos.q === unit.pos.q && c.pos.r === unit.pos.r);
  const inTerritory = view.tiles[tileIndex(unit.pos, view.width, view.height)]?.owner === view.me;
  const inSpot = !inUnannexedOutpost && (noGold ? inOwnCity : inTerritory);
  const cost = noGold
    ? (unit.upgrade_cost ?? unit.upgrade_breakdown?.total ?? null)
    : (unit.upgrade_breakdown?.total ?? unit.upgrade_cost ?? null);
  const affordable = noGold ? true : (cost !== null && gold >= cost);
  // An upgrade into a unit of another era's resource also uses 1 of it while the unit exists: the core refuses them while none is spare, in its own words.
  // In Industry mode an armoured upgrade can also carry an engine `upgrade_supply_blocker` (e.g. missing Machines/Factory) even when raw `upgrade_need` is spare or null.
  const industry = isIndustryMode(view);
  const need = unit.upgrade_need ?? null;
  const reservedNeed = need ? reserved.get(need) ?? 0 : 0;
  const spare = need ? (view.supply?.find((s) => s.resource === need)?.spare ?? 0) - reservedNeed : 0;
  const oldNeeds = unitNeedsFor(view, unit.kind);
  const stepSupplyBlocker = (stepKind: UnitKind): string | null => {
    const needsMachine = industry && unitMachinesNeed(stepKind) && !unitMachinesNeed(unit.kind);
    if (needsMachine && (reservedMachines !== 0 || (reserved.get('Oil') ?? 0) !== 0)) {
      const iv = view.industry;
      const oilView = view.supply?.find((s) => s.resource === 'Oil');
      const oilSpare = (oilView?.spare ?? 0) - (reserved.get('Oil') ?? 0);
      if (iv) {
        const steelSpare = iv.steel_supply - iv.machines_used - (iv.machines_reserved ?? 0) - reservedMachines;
        if (steelSpare < 1) return 'No Machines to spare after your queued orders: build another working Factory.';
        if (oilSpare < 1) return 'No Machines to spare after your queued orders: no Oil to spare.';
      } else if (oilView && oilSpare < 1) {
        return 'No Machines to spare after your queued orders: no Oil to spare.';
      }
    }
    const added = unitNeedsFor(view, stepKind).filter((r) => !oldNeeds.includes(r));
    if (stepKind === to && need && !added.includes(need)) added.push(need);
    for (const r of added) {
      if (needsMachine && r === 'Oil') continue;
      const rReserved = reserved.get(r) ?? 0;
      if (rReserved === 0 && !(stepKind === to && r === need)) continue;
      const rSpare = (view.supply?.find((s) => s.resource === r)?.spare ?? 0) - rReserved;
      if (rSpare < 1) return `No ${r} to spare after your queued orders.`;
    }
    return null;
  };
  const steps = unit.upgrade_steps?.length ? unit.upgrade_steps : [to];
  const targetBlocker = unit.upgrade_supply_blocker ? null : stepSupplyBlocker(to);
  // Preserve core's legal multi-step fallback (e.g. Cavalry -> Main Battle Tank when Silicon runs out
  // after an earlier upgrade while Machines still has room).
  const hasLegalFallback = targetBlocker !== null
    && steps.slice(0, -1).some((earlierStep) => stepSupplyBlocker(earlierStep) === null);
  const liveBlocker = hasLegalFallback ? null : targetBlocker;
  const hasRawSupply = !need || spare >= 1 || hasLegalFallback;
  const supplyBlocker = unit.upgrade_supply_blocker ?? liveBlocker;
  const extraSupplyBlocker = supplyBlocker
    && (!need || hasRawSupply || !supplyBlocker.includes(need))
    ? supplyBlocker
    : null;
  const needs = [
    ...(tech ? [{ label: TECH_NAME[tech], met: hasTech }] : []),
    inUnannexedOutpost
      ? { label: 'outside an occupied outpost', met: false }
      : { label: noGold ? 'in your own city' : 'in your territory', met: inSpot },
    ...(!noGold && cost !== null ? [{ label: `${thousands(cost)} Gold`, met: affordable }] : []),
    ...(need ? [{ label: `${need} supply: needs 1 spare, you have ${spare > 0 ? spare : 'none'}`, met: hasRawSupply }] : []),
    ...(extraSupplyBlocker ? [{ label: extraSupplyBlocker.replace(/^Needs\s+/i, '').replace(/\.$/, ''), met: false }] : []),
  ];
  const blocker = !hasTech ? `Needs ${TECH_NAME[tech!]}`
    : inUnannexedOutpost ? 'Units cannot upgrade in an occupied outpost.'
    : !inSpot ? (noGold ? UPGRADE_INCA_CITY : UPGRADE_TERRITORY)
    : !noGold && cost !== null && !affordable ? `Needs ${thousands(cost)} Gold (${goldOnHand(gold, view)})`
    : supplyBlocker
    ?? (noGold && unit.upgrade_cost === null ? UPGRADE_INCA_CITY : null);
  return { to, cost: noGold ? (unit.upgrade_cost ?? 0) : cost, needs, blocker, need };
}

/** Why Siege can't be equipped now: the core's reason, then the Gold and Iron that queued orders already use. */
export function siegeBlocker(unit: UnitView, view: PlayerView, gold: number, reserved: ReadonlyMap<Resource, number>): string | null {
  const offer = unit.siege_offer;
  if (!offer) return null;
  if (offer.blocker) return offer.blocker;
  if (offer.price.total > 0 && gold < offer.price.total) return `Needs ${thousands(offer.price.total)} Gold (${goldOnHand(gold, view)})`;
  const spare = view.supply?.find((s) => s.resource === 'Iron')?.spare ?? 0;
  return SIEGE_USES_IRON && (reserved.get('Iron') ?? 0) >= spare ? 'No Iron to spare after your queued orders.' : null;
}

/**
 * The engine's upgrade price as one line per step ("Spearman → Phalangite 80"), each step's faction
 * and Military Engineering parts folded into it. Every step opens with its base part (core
 * `rules::units::step_price`); a step whose base is 0 has none, so then the whole path is one line.
 */
export function upgradeStepBreakdown(b: Breakdown, from: UnitKind, steps: UnitKind[], faction?: Faction): Breakdown {
  const name = (kind: UnitKind) => itemName({ kind: 'Unit', unit: kind }, faction);
  const groups: number[] = [];
  b.parts.forEach(([label, value], i) => {
    if (label === 'Base upgrade Gold' || i === 0) groups.push(value);
    else if (groups.length > 0) groups[groups.length - 1] = (groups[groups.length - 1] ?? 0) + value;
  });
  if (!steps.length || groups.length !== steps.length || b.parts[0]?.[0] !== 'Base upgrade Gold') {
    return { total: b.total, parts: [[`${name(from)} → ${name(steps.at(-1) ?? from)}`, b.total]] };
  }
  return { total: b.total, parts: steps.map((to, i) => [`${name(i ? (steps[i - 1] ?? from) : from)} → ${name(to)}`, groups[i] ?? 0] as [string, number]) };
}
