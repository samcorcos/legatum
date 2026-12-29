import { useId } from 'react';
import type { ReactNode } from 'react';
import type { Breakdown, CityView, Faction, PlayerView, Resource, SupplyKind, TechId, UnitKind, UnitView } from '../types';
import { builtInSiege, isNoGoldPlayer, itemName, siegeExplained, SIEGE_USES_IRON, techName, unitClass, unitStatsFor, unitRequires } from '../data';
import { formatSupplyNeeds, isIndustryMode, upgradeIndustrySupplyNeeds } from '../industry';
import { siegeTier } from '../combat';
import { aWorks, fixClause, supplyPerMine, withArticle } from '../resources';
import { strengthBonus } from '../promotion';
import { removeSiegeSelected, siegeSelected, upgradeSelected } from '../commands';
import { tileIndex } from '../hex';
import { isOccupied } from '../limitedWars';
import { Amounts } from './Amounts';
import { thousands } from '../score';
import { goldOnHand, resolveUpgradePlan } from './productionPurchases';
import { missingBefore } from './eraResearch';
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
    ? `claim another ${resource} deposit or build ${aWorks(resource)} on one (+${supplyPerMine(faction)} ${resource})`
    : `bring ${withArticle(resource)} deposit inside your borders`;
  const state = !s.supplied.total ? `You have no ${resource}`
    : (s.idle?.length ?? 0) ? `You are already ${Math.max(s.used.total - s.supplied.total, s.idle?.length ?? 0)} ${resource} short`
    : (s.held?.length ?? 0) ? `You have ${s.supplied.total} ${resource}, none spare (${s.held?.length ?? 0} reserved for construction)`
    : `No spare ${resource} (${s.supplied.total} in use)`;
  return `${subject} needs 1 ${resource}. ${state}: ${fix}.`;
}

/** Why an upgrade is blocked outside the owner's territory: the rule, in the checklist's own noun. */
export const UPGRADE_TERRITORY = 'Units upgrade only in your territory';
/** The core's words for Siege outside the owner's territory. */
export const SIEGE_TERRITORY = 'Siege is equipped only in your own territory';
/** Why an Inca Mit'a upgrade is blocked outside the owner's cities (core `rules::units::check_upgrade`). */
export const UPGRADE_INCA_CITY = 'Units upgrade only in your own cities';

/** What to research on the way to a technology that can't be started yet ("On the way: Ballistics, Metallurgy and 2 more."). */
export function techsOnTheWay(view: PlayerView, tech: TechId): string | null {
  const before = missingBefore(view.research, [], tech).map((t) => techName(t, isIndustryMode(view)));
  if (!before.length) return null;
  return `On the way: ${before.slice(0, 3).join(', ')}${before.length > 3 ? ` and ${before.length - 3} more` : ''}.`;
}

/** Why, short enough to lead a tooltip: a shortage's remedy stays in the linked line under the buttons. */
function tipReason(why: string): string {
  const short = /^(Upgrade and Siege|Upgrade|Siege) needs? 1 ([^.:]+)\. /.exec(why);
  if (short) return `${short[1]} ${short[1] === 'Upgrade and Siege' ? 'each need' : 'needs'} 1 spare ${short[2]}.`;
  return `${why.replace(/\.$/, '')}.`;
}

/** A blocked button's tooltip opens with why, then what the order would give. */
function BlockedTip({ why, more, effect }: { why: string | null; more?: string | null; effect: string }) {
  if (!why) return <Amounts text={effect} />;
  return <><p><b><Amounts text={tipReason(why)} /></b>{more && ` ${more}`}</p><p><Amounts text={effect} /></p></>;
}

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
  const industry = isIndustryMode(view);
  const siegeSupply: SupplyKind | null = SIEGE_USES_IRON ? (industry ? 'Steel' : 'Iron') : null;
  const upgradeNeeds: SupplyKind[] = check
    ? industry
      ? (unit.upgrade_supply_needs?.length && check.to === unit.upgrade_to
        ? unit.upgrade_supply_needs
        : upgradeIndustrySupplyNeeds(unit.kind as UnitKind, check.to))
      : check.need ? [check.need] : []
    : [];
  // The newer unit its supply holds back: one quiet line under the upgrade, as in the build list.
  const held = check ? check.heldBack : unit.upgrade_held_back;
  const heldSupply: SupplyKind | null = held ? (held.supply_need ?? held.need) : null;
  let upgradeWhy = improvementReason(check?.blocker ?? null, check?.need, view);
  let siegeWhy = improvementReason(siegeBlocker ?? null, industry ? null : (SIEGE_USES_IRON ? 'Iron' : null), view);
  // With more than one need unmet the upgrade shows its own checklist, so Siege keeps its own line.
  // A missing technology comes first: until it is known, nothing else on the list matters.
  const techLocked = !!check?.missingTech;
  const upgradeChecklist = !!check && !techLocked && check.needs.filter((n) => !n.met).length > 1;
  // The same shortage blocks both: one line for both, not two.
  if (!upgradeChecklist && upgradeWhy?.startsWith('Upgrade needs ') && siegeWhy?.startsWith('Siege needs ') && upgradeWhy.slice('Upgrade'.length) === siegeWhy.slice('Siege'.length)) {
    upgradeWhy = siegeWhy = `Upgrade and Siege need ${upgradeWhy.slice('Upgrade needs '.length)}`;
  }
  // The same territory rule blocks both: one line for both.
  if (!upgradeChecklist && upgradeWhy === UPGRADE_TERRITORY && siegeWhy === SIEGE_TERRITORY) upgradeWhy = siegeWhy = 'Upgrade and Siege: only in your territory';
  const reasons = [...new Set([upgradeChecklist ? null : upgradeWhy, siegeWhy].filter((r): r is string => !!r))];
  const upgradeReasonId = upgradeChecklist ? `${id}-upgrade-needs` : upgradeWhy ? `${id}-${reasons.indexOf(upgradeWhy)}` : undefined;
  const siegeReasonId = siegeWhy ? `${id}-${reasons.indexOf(siegeWhy)}` : undefined;
  const removable = !noSiege && canRemoveSiege(unit, view);
  if (!check && !offer && !removable) return null;
  const upgradeEffect = check ? `${upgradeGain(unit, faction, check.to)}${castrumHeal ? ` · +${castrumHeal} health from Castrum` : ''}` : '';
  const onTheWay = check?.missingTech ? techsOnTheWay(view, check.missingTech) : null;
  const siegeEffect = `Full damage to Walls up to level ${['', 'I', 'II', 'III'][siegeTier(view.research.known)]}`;
  return <section className="unit-improve" aria-label="Improve unit">
    <h3><Star size={10} /> Improve <span /></h3>
    {check && <ImproveRow label={`Upgrade to ${itemName({ kind: 'Unit', unit: check.to }, faction)}`}
      effect={upgradeEffect} locked={techLocked ? check.blocker : null}
      summary={<BlockedTip why={upgradeWhy} more={onTheWay} effect={upgradeEffect} />} icon="ui-trend-up" hotkey="U" cost={check.cost}
      resource={upgradeNeeds.length === 1 ? upgradeNeeds[0] : undefined}
      resources={upgradeNeeds.length > 1 ? upgradeNeeds : undefined}
      primary={primary === 'upgrade'} active={pending === 'UpgradeUnit'} blocked={!!check.blocker} reasonId={upgradeReasonId} onClick={upgradeSelected}
      tip={<>
        {upgradeWhy && <p><b><Amounts text={tipReason(upgradeWhy)} /></b>{onTheWay && ` ${onTheWay}`}</p>}
        <p>{unitStatsFor(faction, check.to).moves} moves · {unitStatsFor(faction, check.to).strength} strength before promotions{unitStatsFor(faction, check.to).ranged > 0 && ` · ${unitStatsFor(faction, check.to).ranged} ranged · range ${unitStatsFor(faction, check.to).range}`}.</p>
        <p>{castrumHeal ? `Castrum restores ${castrumHeal} health, to ${unit.hp + castrumHeal}/100, once for this upgrade order.` : 'Keeps its health and promotions.'} Can act again next turn.</p>
        {unit.siege && builtInSiege(check.to) && <p>Its Siege is built in from then on, so the {industry ? 'Steel' : 'Iron'} the bought Siege used is freed.</p>}
        {!isNoGoldPlayer(view, unit.owner) && check.cost !== null && <p>Treasury: <Amounts text={`${thousands(gold)} Gold → ${thousands(gold - check.cost)} Gold`} />.</p>}
        {(check.breakdown ?? unit.upgrade_breakdown) && <BreakdownTable b={upgradeStepBreakdown((check.breakdown ?? unit.upgrade_breakdown)!, unit.kind as UnitKind, check.steps ?? (unit.upgrade_steps?.length ? unit.upgrade_steps : [check.to]), faction)} title="Upgrade cost" unit="Gold" plain />}
      </>} />}
    {check && held && heldSupply && <div className="upgrade-line unit-better upgrade-held-back" data-better={held.to}>
      <Tip as="span" className="upgrade-detail" placement="right" summary={held.reason} content={<p><Amounts text={held.reason} /></p>}>
        <ResourceReason text={`${itemName({ kind: 'Unit', unit: held.to }, faction)} needs ${heldSupply}`} resource={heldSupply} />
      </Tip>
    </div>}
    {offer && <ImproveRow label="Siege" effect={siegeEffect}
      icon="ui-siege" cost={offer.price.total > 0 ? offer.price.total : null} resource={siegeSupply}
      summary={<BlockedTip why={siegeWhy} effect={siegeEffect} />}
      primary={primary === 'siege'} active={pending === 'UpgradeSiege'} blocked={!!siegeBlocker} reasonId={siegeReasonId} onClick={siegeSelected}
      tip={<><p>{siegeExplained(siegeTier(view.research.known))}</p><p>Equipping it uses the unit's turn, and you can remove it later.</p>{siegeSupply && <p>Uses 1 {siegeSupply} supply until it is removed.</p>}
        {offer.price.total > 0 && <><p>Treasury: <Amounts text={`${thousands(siegeGold)} Gold → ${thousands(siegeGold - offer.price.total)} Gold`} />.</p>
          <BreakdownTable b={offer.price} title="Siege cost" unit="Gold" /></>}</>} />}
    {removable && <ImproveRow label="Remove Siege" effect="Half damage to Walls again" icon="ui-siege" cost={null} resource={siegeSupply} frees
      primary={false} active={pending === 'RemoveSiege'} blocked={false} onClick={removeSiegeSelected}
      tip={<><p>Removing Siege uses the unit's turn and frees its {siegeSupply ?? 'Iron'}.</p><p>You can equip it again in your own territory.</p></>} />}
    {upgradeChecklist && check && <p className="act-reason improve-reason" id={upgradeReasonId}>
      <span className="act-needs"><b>Upgrade needs</b>{check.needs.map((n) =>
        <span key={n.label} className={n.met ? 'met' : 'unmet'}>
          {check.need && n.label.includes(check.need)
            ? <ResourceReason text={n.label} resource={check.need} />
            : <Amounts text={n.label} />}{' '}
          {n.met ? <Icon name="ui-check" size={11} className="ui-mark" label="done" /> : <NotMetMark />}
        </span>)}</span>
    </p>}
    {reasons.map((reason, i) => <p className={`act-reason improve-reason${techLocked && reason === upgradeWhy ? ' on-button' : ''}`} id={`${id}-${i}`} key={reason}>
      <ImproveReason text={namedReason(reason, reason !== upgradeWhy || upgradeChecklist ? 'Siege' : reason === siegeWhy ? 'Upgrade and Siege' : 'Upgrade')}
        resource={reason === upgradeWhy ? (upgradeNeeds[0] ?? check?.need ?? null) : reason === siegeWhy ? siegeSupply : null} />
    </p>)}
  </section>;
}

/** The reason with what it is about in it ("Upgrade needs 60 Gold"), so it still reads when its row is folded away
 * (unitPanel.css, a promotion waiting). */
function namedReason(reason: string, subject: 'Upgrade' | 'Siege' | 'Upgrade and Siege'): string {
  const needs = /^(?:Siege: )?needs /i.exec(reason);
  if (needs) return `${subject} ${subject === 'Upgrade and Siege' ? 'need' : 'needs'} ${reason.slice(needs[0].length)}`;
  if (/^Research .+ first$/.test(reason)) return `${subject}: ${reason.charAt(0).toLowerCase()}${reason.slice(1)}`;
  return /\b(upgrade|siege)\b/i.test(reason) ? reason : `${subject}: ${reason}`;
}

/** A named reason: its subject in bold, then the rest, with the resource it names as a link to its supply. */
function ImproveReason({ text, resource }: { text: string; resource: SupplyKind | null }) {
  const subject = /^(?:Upgrade and Siege|Upgrade|Siege)\b:?/.exec(text)?.[0] ?? '';
  const rest = text.slice(subject.length);
  return <>{subject && <b>{subject}</b>}{resource && rest.includes(resource) ? <ResourceReason text={rest} resource={resource} /> : <Amounts text={rest} />}</>;
}

export function ImproveRow({ label, effect, icon, cost, resource, resources, frees, closed, primary, active, blocked, reasonId, onClick, tip, hotkey, locked, summary }: {
  /** `locked`: the technology to research first, on the button in place of the effect. `summary`: the hover text (default: the effect). */
  locked?: string | null; summary?: ReactNode;
  label: string; effect: string; icon: string; cost: number | null; resource?: SupplyKind | null; resources?: readonly SupplyKind[]; /** The row gives its resource back instead of using it. */ frees?: boolean; closed?: string | null;
  primary: boolean; active: boolean; blocked: boolean; reasonId?: string; onClick(): void; tip: ReactNode; hotkey?: string;
}) {
  const list = resources?.length ? resources : resource ? [resource] : [];
  const rawLabel = formatSupplyNeeds(list);
  const supplyLabel = rawLabel ? (frees ? rawLabel.replace(/^Uses /, 'Frees ') : rawLabel) : null;
  const costAria = cost !== null && cost > 0
    ? `Costs ${thousands(cost)} Gold${supplyLabel ? `; ${supplyLabel.replace(/^(?:Uses|Frees) /, (m) => m.toLowerCase())}` : ''}`
    : supplyLabel ?? 'Price unavailable';
  return <div className={`improve-row${blocked ? ' blocked' : ''}${primary ? ' chosen-primary' : ''}`}>
    <Tip rich content={tip} summary={summary ?? effect} placement="top">
      <button className={`act${primary ? ' primary' : ''}${active ? ' active' : ''}`} disabled={blocked} data-command={label === 'Siege' ? 'Equip Siege' : label}
        aria-describedby={reasonId} aria-pressed={active} onClick={onClick}>
        <RingMedallion icon={icon} tone="neutral" size={26} />
        <span className="improve-copy"><span>{label}</span>{locked ? <small className="improve-locked">{locked}</small> : <small>{effect}</small>}</span>
        {hotkey && <Kbd>{hotkey}</Kbd>}
      </button>
    </Tip>
    {closed ? <div className="improve-cost improve-closed" id={reasonId}>{closed}</div>
      : <div className="improve-cost" aria-label={costAria}>
        {cost !== null && cost > 0 && <span><Amounts text={`−${thousands(cost)} Gold`} /></span>}
        {supplyLabel && <span className={`improve-supply${frees ? ' improve-frees' : ''}`}><Amounts text={supplyLabel} /></span>}
      </div>}
  </div>;
}

export type UpgradeCheck = {
  to: UnitKind;
  /** Paid upgrade steps up to `to` (may be shorter than `unit.upgrade_steps` on a queued-supply fallback). */
  steps?: UnitKind[];
  /** Gold the upgrade costs now (after faction and technology modifiers). */
  cost: number | null;
  /** Authoritative breakdown covering `steps` (extended from `upgrade_full_plan` when a disband unlocks a held-back form). */
  breakdown?: Breakdown | null;
  /** Every requirement, met or not, in the order the engine checks them. */
  needs: { label: string; met: boolean }[];
  /** Strategic supply the upgraded unit uses (1 of this resource), when the old kind lacks it. */
  need?: Resource | null;
  /** What to do first, when something is unmet. */
  blocker: string | null;
  /** The upgraded unit's technology, while it is still unknown. */
  missingTech?: TechId | null;
  /** Newer form held back by queued reservations when `to` falls back to an earlier step. */
  heldBack?: { to: UnitKind; need: Resource; supply_need?: SupplyKind | null; reason: string } | null;
};

/** The occupied outpost of its owner's the unit stands in (core `provinces::in_unannexed_outpost_territory`). */
const outpostUnder = (unit: UnitView, view: PlayerView): CityView | undefined => view.cities.find(
  (c) => c.owner === unit.owner
    && c.detail?.disposition != null && c.detail.disposition !== 'Annexed'
    && ((c.pos.q === unit.pos.q && c.pos.r === unit.pos.r)
      || c.detail.territory.some((h) => h.q === unit.pos.q && h.r === unit.pos.r)),
);

/** The unit has equipped Siege that can come off here (core `rules::siege::check_remove`). */
export const canRemoveSiege = (unit: UnitView, view: PlayerView): boolean => !!unit.siege && unit.owner === view.me
  && view.tiles[tileIndex(unit.pos, view.width, view.height)]?.owner === view.me && !outpostUnder(unit, view);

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
  reservedSteel = 0,
  reservedMunitions = 0,
  reservedMicrochips = 0,
): UpgradeCheck | null {
  const plan = resolveUpgradePlan(unit, view, reserved, reservedMachines, reservedSteel, reservedMunitions, reservedMicrochips);
  if (!plan) return null;
  const { to, steps, cost, breakdown, need, blocker: supplyBlocker, heldBack } = plan;
  const industry = isIndustryMode(view);
  const tech = unitRequires(to, industry);
  const hasTech = !tech || view.research.known.includes(tech);
  const noGold = isNoGoldPlayer(view, unit.owner);
  const outpost = outpostUnder(unit, view), inUnannexedOutpost = !!outpost;
  const held = outpost && isOccupied(outpost) ? 'occupied city' : 'occupied outpost';
  const inOwnCity = view.cities.some((c) => c.owner === unit.owner && c.pos.q === unit.pos.q && c.pos.r === unit.pos.r);
  const inTerritory = view.tiles[tileIndex(unit.pos, view.width, view.height)]?.owner === view.me;
  const inSpot = !inUnannexedOutpost && (noGold ? inOwnCity : inTerritory);
  const affordable = noGold ? true : (cost !== null && gold >= cost);
  const reservedNeed = need ? reserved.get(need) ?? 0 : 0;
  const spare = need ? (view.supply?.find((s) => s.resource === need)?.spare ?? 0) - reservedNeed : 0;
  const hasRawSupply = !need || spare >= 1;
  const extraSupplyBlocker = supplyBlocker
    && (!need || hasRawSupply || !supplyBlocker.includes(need))
    ? supplyBlocker
    : null;
  const needs = [
    ...(tech ? [{ label: techName(tech, industry), met: hasTech }] : []),
    inUnannexedOutpost
      ? { label: `outside an ${held}`, met: false }
      : { label: noGold ? 'in your own city' : 'in your territory', met: inSpot },
    ...(!noGold && cost !== null ? [{ label: `${thousands(cost)} Gold`, met: affordable }] : []),
    ...(need ? [{ label: `${need} supply: needs 1 spare, you have ${spare > 0 ? spare : 'none'}`, met: hasRawSupply }] : []),
    ...(extraSupplyBlocker ? [{ label: extraSupplyBlocker.replace(/^Needs\s+/i, '').replace(/\.$/, ''), met: false }] : []),
  ];
  const blocker = !hasTech ? `Research ${techName(tech!, industry)} first`
    : inUnannexedOutpost ? `Units cannot upgrade in an ${held}.`
    : !inSpot ? (noGold ? UPGRADE_INCA_CITY : UPGRADE_TERRITORY)
    : !noGold && cost !== null && !affordable ? `Needs ${thousands(cost)} Gold (${goldOnHand(gold, view)})`
    : supplyBlocker
    ?? (noGold && unit.upgrade_cost === null && !unit.upgrade_supply_blocker ? UPGRADE_INCA_CITY : null);
  return { to, steps, cost: noGold ? (unit.upgrade_cost ?? 0) : cost, breakdown, needs, blocker, missingTech: hasTech ? null : tech, need, heldBack };
}

/** Why Siege can't be equipped now: the core's reason, then the Gold and Iron (or Steel in Industry) that queued orders already use or free. */
export function siegeBlocker(
  unit: UnitView,
  view: PlayerView,
  gold: number,
  reserved: ReadonlyMap<Resource, number>,
  reservedSteel = 0,
  reservedMachines = 0,
): string | null {
  const offer = unit.siege_offer;
  if (!offer) return null;
  if (isIndustryMode(view)) {
    const iv = view.industry;
    const steelSpare = iv
      ? iv.steel_supply
        - (iv.steel_direct_used ?? 0)
        - (iv.steel_reserved ?? 0)
        - iv.machines_used
        - (iv.machines_reserved ?? 0)
        - reservedSteel
        - reservedMachines
      : 0;
    const steelCleared = SIEGE_USES_IRON
      && Boolean(offer.blocker?.includes('Steel'))
      && (reservedSteel < 0 || reservedMachines < 0)
      && steelSpare >= 1;
    if (offer.blocker && !steelCleared) return offer.blocker;
    if (offer.price.total > 0 && gold < offer.price.total) return `Needs ${thousands(offer.price.total)} Gold (${goldOnHand(gold, view)})`;
    return SIEGE_USES_IRON && iv && steelSpare < 1 ? 'No Steel to spare after your queued orders.' : null;
  }
  const ironView = view.supply?.find((s) => s.resource === 'Iron');
  const spare = ironView?.spare ?? 0;
  const reservedIron = reserved.get('Iron') ?? 0;
  const ironCleared = SIEGE_USES_IRON
    && Boolean(offer.blocker?.startsWith('Siege: ') && offer.blocker.includes('Iron'))
    && reservedIron < 0
    && ironView?.revealed !== false
    && spare - reservedIron >= 1;
  if (offer.blocker && !ironCleared) return offer.blocker;
  if (offer.price.total > 0 && gold < offer.price.total) return `Needs ${thousands(offer.price.total)} Gold (${goldOnHand(gold, view)})`;
  return SIEGE_USES_IRON && reservedIron >= spare ? 'No Iron to spare after your queued orders.' : null;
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
  if (!steps.length || groups.length < steps.length || b.parts[0]?.[0] !== 'Base upgrade Gold') {
    return { total: b.total, parts: [[`${name(from)} → ${name(steps.at(-1) ?? from)}`, b.total]] };
  }
  const used = groups.slice(0, steps.length);
  const total = used.reduce((sum, v) => sum + v, 0);
  return { total, parts: steps.map((to, i) => [`${name(i ? (steps[i - 1] ?? from) : from)} → ${name(to)}`, used[i] ?? 0] as [string, number]) };
}
