// A unit's orders as the tray's orbs (docs/design/phone-native/02-spec.md, section 7), ranked so the five that fit a
// 320 px tray are the ones that matter now. The unit page (pages/UnitPage.tsx) asks the same list for what did not fit.
import { cancelSelected, disbandSelected, foundCitySelected, healSelected, pillageSelected, removeSiegeSelected, siegeSelected, skipSelected, sleepSelected,
  toggleAutoExploreSelected, toggleAutoFireSelected, toggleMoveSelected, toggleRangedMode, upgradeSelected } from '../../commands';
import { setCampaign } from '../../campaigns';
import { attacksInMelee, canAutoExplore, SIEGE_USES_IRON } from '../../data';
import { clearRetire } from '../../goalActions';
import { hexEq } from '../../hex';
import { useGame } from '../../store';
import { canRemoveSiege } from '../shared';
import type { PlayerView, UnitKind, UnitView } from '../../types';
import type { useUnitCard } from '../../ui/unitCardModel';

export interface Orb {
  key: string; label: string; icon: string; onClick: () => void;
  primary?: boolean; on?: boolean; danger?: boolean; disabled?: boolean;
  /** Under the label: the short reason a dashed orb is blocked (muted), or what it pays (`sub`, quiet). */
  why?: string | null; sub?: string;
  /** The advisor's name for it, when it differs from `key` (ui/Advisor.tsx::targetElement). */
  target?: string;
}

type Card = ReturnType<typeof useUnitCard>;

/** At most five orbs fit a 320 px tray: four orders and More. */
export const MAX_ORBS = 5;

/** A blocker sentence cut to the 2 to 4 words that fit under an orb (the full sentence is on the unit page). */
export function shortBlocker(why: string): string {
  const cut = /(\w+) from .+ isn't arriving/.exec(why);
  if (cut) return `${cut[1]} not arriving`;
  const needs = /^Needs ([^(.]+?)\s*(\(|\.|$)/.exec(why);
  if (needs) return `Needs ${needs[1]}`;
  const research = /^Research (.+) first\.?$/.exec(why);
  if (research) return `Needs ${research[1]}`;
  const spare = /^No (\w+) to spare/.exec(why);
  if (spare) return `No spare ${spare[1]}`;
  if (/territory/i.test(why)) return 'Not in your territory';
  if (/own cities/i.test(why)) return 'Not in a city';
  return 'Not now';
}

/** Orbs that never leave the tray, most needed first: a queued order's Cancel and a red Disband (about what this unit
 * is already doing), then the idle orders every unit is asked for, Fortify or Sleep and Skip turn. */
const KEEP = (o: Orb) => (o.key === 'cancel' ? 0 : o.danger ? 1 : o.key === 'rest' ? 2 : o.key === 'skip' ? 3 : -1);

/** The orbs the tray shows (the last is More's place) and the ones that did not fit. The kept orbs stay; the rest
 * fill the room in the list's order, so the situational orders at its end (Pillage, Explore, Auto-fire, Campaign,
 * Retire, a dashed Upgrade or Siege) are the first to go to the unit page. */
export function splitOrbs(orbs: Orb[], max = MAX_ORBS): { shown: Orb[]; rest: Orb[] } {
  const room = max - 1;
  const keep = (o: Orb) => KEEP(o) >= 0;
  const kept = orbs.filter(keep).sort((a, b) => KEEP(a) - KEEP(b)).slice(0, room);
  const shown = orbs.filter((o) => !keep(o)).slice(0, room - kept.length);
  const inShown = new Set([...shown, ...kept]);
  return { shown: orbs.filter((o) => inShown.has(o)), rest: orbs.filter((o) => !inShown.has(o)) };
}

/** Every order this unit has now, as orbs, its one lead first. */
export function unitOrbs(m: Card, unit: UnitView, view: PlayerView): Orb[] {
  if (!m.mine || m.over) return [];
  const pending = m.pending;
  const orbs: Orb[] = [];
  if (m.doomed) {
    // City fire destroys it before anyone moves: only what can still matter is offered.
    if (m.upgradeSavesIt && m.upgrade) orbs.push({ key: 'upgrade', label: 'Upgrade', icon: 'ui-trend-up', onClick: upgradeSelected, on: pending?.type === 'UpgradeUnit',
      primary: !m.upgrade.blocker && !pending, disabled: !!m.upgrade.blocker && pending?.type !== 'UpgradeUnit', why: m.upgrade.blocker ? shortBlocker(m.upgrade.blocker) : null });
    if (m.lastShot) orbs.push({ key: 'ranged', label: 'Ranged Attack', icon: 'unit-archer', onClick: toggleRangedMode, on: pending?.type === 'RangedAttack',
      primary: !pending && !(m.upgradeSavesIt && m.upgrade && !m.upgrade.blocker) });
  } else if (m.campaignCity !== null) {
    // A campaign member takes its orders from the campaign; a waiting promotion is a free choice and stays.
    if (m.lead === 'promote') orbs.push({ key: 'promote', label: 'Promote', icon: 'effect-insight', onClick: openPromotion, primary: true });
    // The status line already names the city ("On campaign: Sardis"), so the orb carries no sub-line.
    orbs.push({ key: 'campaign', label: 'Leave campaign', icon: 'mark-campaign', onClick: () => leaveCampaign(unit.id) });
  } else {
    const upgrade = m.upgrade, upgradeQueued = pending?.type === 'UpgradeUnit';
    const siegeQueued = pending?.type === 'UpgradeSiege';
    const inOwnCity = view.cities.some((c) => c.owner === view.me && hexEq(c.pos, unit.pos));
    if (m.lead === 'promote') orbs.push({ key: 'promote', label: 'Promote', icon: 'effect-insight', onClick: openPromotion });
    if (m.canShoot && !pending) orbs.push({ key: 'ranged', label: 'Ranged Attack', icon: 'unit-archer', onClick: toggleRangedMode });
    if (upgrade && (!upgrade.blocker || upgradeQueued)) orbs.push({ key: 'upgrade', label: 'Upgrade', icon: 'ui-trend-up', onClick: upgradeSelected, on: upgradeQueued,
      sub: upgrade.cost ? `${upgrade.cost} Gold` : undefined });
    if (unit.siege_offer && (!m.siegeBlocked || siegeQueued)) orbs.push({ key: 'siege', label: 'Siege', icon: 'ui-siege', onClick: siegeSelected, on: siegeQueued,
      sub: unit.siege_offer.price.total ? `${unit.siege_offer.price.total} Gold` : undefined });
    if (m.healOffered) orbs.push({ key: 'heal', label: 'Heal', icon: 'mark-heal', onClick: healSelected, on: m.standing === 'Heal', disabled: !!m.healBlocked && m.standing !== 'Heal', why: m.healBlocked ? 'Not here' : null });
    const found: Orb | null = m.canFound ? { key: 'found', label: m.foundLabel, icon: 'mark-found', onClick: foundCitySelected, on: pending?.type === 'FoundCity', disabled: !!m.foundBlocked, why: m.foundBlocked?.replace(/\.$/, '') } : null;
    // A soldier that cannot found here shows it last, so it never takes the place of an order it can do now.
    const foundLast = unit.military && !!found?.disabled;
    if (found && !foundLast) orbs.push(found);
    if (unit.pillage && !m.locked) orbs.push({ key: 'pillage', label: 'Pillage', icon: 'ui-trend-down', onClick: pillageSelected, on: pending?.type === 'Pillage', sub: pillageGain(unit) });
    if (canAutoExplore(unit.kind) && !m.locked) orbs.push({ key: 'explore', label: m.exploring ? 'Stop exploring' : 'Explore', icon: 'unit-scout', onClick: toggleAutoExploreSelected, on: m.exploring });
    if (!m.locked && unit.ranged > 0 && inOwnCity) {
      const firing = m.standing === 'AutoFire' || (pending?.type === 'SetAutoFire' && pending.enabled);
      orbs.push({ key: 'autoFire', label: firing ? 'Stop auto-fire' : 'Auto-fire', icon: 'mark-autofire', onClick: toggleAutoFireSelected, on: firing });
    }
    if (m.joinCampaign) { const join = m.joinCampaign; orbs.push({ key: 'campaign', label: 'Join', sub: join.city, icon: 'mark-campaign', onClick: join.run }); }
    if (canRemoveSiege(unit, view)) orbs.push({ key: 'removeSiege', label: 'Remove Siege', icon: 'ui-siege', onClick: removeSiegeSelected, on: pending?.type === 'RemoveSiege', sub: SIEGE_USES_IRON ? 'Frees 1 Iron' : undefined });
    // A Settler founds and never rests; a Roman melee unit can found a city and is still a soldier.
    if (!m.canFound || unit.military) orbs.push({ key: 'rest', label: m.canFortify ? 'Fortify' : 'Sleep', icon: m.canFortify ? 'fortify' : 'mark-sleep', onClick: sleepSelected, on: m.standing === 'Sleep' && !m.released, target: 'fortify' });
    orbs.push({ key: 'skip', label: 'Skip turn', icon: 'mark-skip', onClick: skipSelected, on: pending?.type === 'SkipUnit' });
    if (m.veteran) {
      const retiring = m.retiring, blocker = m.veteran.blocker;
      orbs.push({ key: 'retire', label: retiring ? "Don't retire" : 'Retire', icon: 'building-agoge', on: retiring, disabled: !!blocker && !retiring, why: blocker && !retiring ? 'Needs an Agoge' : null,
        onClick: () => (retiring ? useGame.getState().editOrders((o) => clearRetire(o, unit.id)) : useGame.getState().set({ goalDialog: 'RetireVeteran', goalDialogUnit: unit.id })) });
    }
    // An upgrade or Siege that cannot be bought now is dashed with its reason, last: it is not an order yet.
    if (upgrade?.blocker && !upgradeQueued) orbs.push({ key: 'upgrade', label: 'Upgrade', icon: 'ui-trend-up', onClick: upgradeSelected, disabled: true, why: shortBlocker(upgrade.blocker) });
    if (unit.siege_offer && m.siegeBlocked && !siegeQueued) orbs.push({ key: 'siege', label: 'Siege', icon: 'ui-siege', onClick: siegeSelected, disabled: true, why: shortBlocker(m.siegeBlocked) });
    if (found && foundLast) orbs.push(found);
    for (const o of orbs) if (o.key === m.lead && !o.disabled) o.primary = true;
    const first = orbs.findIndex((o) => o.key === (m.lead ?? m.peekSlot));
    if (first > 0) orbs.unshift(...orbs.splice(first, 1));
  }
  const disbanding = pending?.type === 'DisbandUnit';
  if ((bankruptcyTarget(m, unit, view) || disbanding) && !m.locked) orbs.unshift({ key: 'disband', label: 'Disband', icon: 'ui-cross', onClick: () => disbandSelected(false), on: disbanding, danger: true });
  if (pending) orbs.push({ key: 'cancel', label: 'Cancel order', icon: 'ui-cross', onClick: cancelSelected });
  // Once an online connection is over, the banner's Rejoin or Reclaim is the one filled button.
  if (m.quiet) for (const o of orbs) o.primary = false;
  return orbs;
}

/**
 * Move, for the unit page only: on the tray the tiles a unit can reach are the control, so it is never an orb there.
 * The page offers it for a player who looks for the word (and for the advisor's step onto a tile that holds your own
 * unit, where a tap would select that unit). It sets the map aiming, and aiming closes the page (MobileShell).
 */
export function moveOrb(m: Card, unit: UnitView): Orb | null {
  if (!m.mine || m.over || m.locked || m.doomed || m.campaignCity !== null) return null;
  return { key: 'move', label: unit.military && attacksInMelee(unit.kind as UnitKind) ? 'Move or attack' : 'Move', icon: 'mark-move', onClick: toggleMoveSelected };
}

/** This is the unit the game disbands when next turn's Gold runs out (02-spec.md, section 7, Bankruptcy). */
export function bankruptcyTarget(m: Card, unit: UnitView, view: PlayerView): boolean {
  const bankruptcy = view.economy.bankruptcy;
  const disbanding = m.pending?.type === 'DisbandUnit';
  const anyDisbandQueued = m.orders.some((o) => o.type === 'DisbandUnit' && view.units.some((u) => u.id === o.unit && u.owner === view.me));
  return !m.over && !m.locked && !!bankruptcy && bankruptcy.gold.total < 0 && bankruptcy.disband?.unit === unit.id && (!anyDisbandQueued || disbanding);
}

/** The tray's Promote orb: the tray becomes the choice (trays/PromotionTray.tsx). */
export function openPromotion() {
  useGame.getState().set({ promotionModalOpen: true, mode: 'normal' });
}

function leaveCampaign(unit: number) {
  useGame.getState().editOrders((orders, v) => setCampaign(orders, v, [unit], null));
}

/** What pillaging pays, in the fewest words: `+30 Gold`, `+8 Food`, `+20 health`. */
export function pillageGain(unit: Pick<UnitView, 'pillage' | 'hp'>): string | undefined {
  const p = unit.pillage;
  if (!p) return undefined;
  if (p.gold) return `+${p.gold} Gold`;
  if (p.food) return `+${p.food.food} Food`;
  const heal = p.heal ? Math.min(p.heal, Math.max(0, 100 - unit.hp)) : 0;
  return heal > 0 ? `+${heal} health` : undefined;
}
