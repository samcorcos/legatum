// What the Declare War plate says (Civ 6's war moment): the facts between you, what happens if you declare, each
// side's army points, the Alliances offered with it and the coalition it launches or joins. Shared by the desktop plate
// (negotiation/WarTables.tsx::WarPlate, through ui/DeclareWarPrompt.tsx) and the phone's war plate
// (mobile/pages/race/WarPeacePlate.tsx). Pure: no JSX.
import { aircraftAsUnit } from './airWing';
import type { GameClient } from './client';
import { cityTileDefender, outriderBlocks } from './combat';
import { itemName } from './data';
import { queuedWarTeams, relationWith, warDeclaration, withQueuedWars } from './diplomacy';
import { warLines } from './diplomacyTerms';
import { empireMembers, empireTitle, headNameIfMet, titleIfMet, unmetTeam } from './empires';
import { forecastModel, forecastStrip } from './forecastModel';
import { distance, hexEq } from './hex';
import { pluralPeople } from './plural';
import { allianceCost, allyWarLabel, pactLaunchLine, pactLaunchTeams, pledgesWithWar, waiverNote } from './rivalWin';
import { ownedCityCount } from './limitedWars';
import { withThe } from './resources';
import type { useGame } from './store';
import { allianceTerms } from './treaties';
import type { DiplomaticAction, Order, PlayerView, TeamId } from './types';

/** Everything on the plate comes from the current seat's public view. */
export function warFacts(view: PlayerView, team: TeamId): string[] {
  const relation = relationWith(view, team);
  const owns = (id: number, t: number) => view.players.find((p) => p.id === id)?.team === t;
  // Limited wars: an occupied city is still its owner's, and the peace table lists it.
  const cities = view.cities.filter((c) => c.occupied_from == null);
  const held = cities.filter((c) => c.visible && c.founder !== undefined && owns(c.owner, view.team) && owns(c.founder, team));
  const lost = cities.filter((c) => c.visible && c.founder !== undefined && owns(c.owner, team) && owns(c.founder, view.team));
  const unmet = unmetTeam(view, team);
  const them = unmet ? 'An unknown empire' : empireTitle(view, team);
  const plural = !unmet && (empireMembers(view, team).length > 1 || pluralPeople(them));
  return [
    ...(relation?.state === 'War' ? [`At War since turn ${relation.effective_turn}`] : []),
    ...held.map((c) => `You hold ${c.name}, once theirs`),
    ...lost.map((c) => `${them} ${plural ? 'hold' : 'holds'} ${c.name}, once yours`),
  ];
}

/** Each side's army points, you first. */
export function armyRows(view: PlayerView, team: TeamId, extras: TeamId[] = []): { team: TeamId; name: string; points: number; you: boolean }[] | null {
  const army = (t: TeamId) => {
    const members = view.players.filter((p) => p.team === t && p.alive);
    return members.length && members.every((p) => p.army !== undefined)
      ? members.reduce((n, p) => n + p.army!, 0) : null;
  };
  if (!view.standings.some((s) => s.team === view.team) || !view.standings.some((s) => s.team === team)) return null;
  const ours = army(view.team), theirs = army(team);
  if (ours === null || theirs === null) return null;
  const more = [...new Set(extras)].filter((t) => t !== view.team && t !== team).flatMap((t) => {
    const points = army(t);
    return points !== null && view.standings.some((s) => s.team === t) ? [{ team: t, name: titleIfMet(view, t), points, you: false }] : [];
  });
  return [{ team: view.team, name: 'You', points: ours, you: true }, { team, name: titleIfMet(view, team), points: theirs, you: false }, ...more];
}

/**
 * "You also offer the Indians an Alliance: 60 Gold now and 1 Gold a turn." One line per ally offered with the declaration.
 * When one War waives the upkeep of every offer, `waiver` says so once, with the later price, and the lines leave the upkeep out.
 */
export function allianceOfferLines(view: PlayerView, allies: TeamId[]): { offers: { text: string; cost: string }[]; waiver: string | null } {
  const found = allies.flatMap((t) => {
    const action = view.diplomacy.actions.find((x) => x.order.type === 'ProposeTreaty' && x.order.kind === 'Alliance' && x.order.to === t && !x.blocked_reason);
    return action ? [{ team: t, action }] : [];
  });
  const waiver = waiverNote(view, found);
  return { waiver, offers: found.map(({ team, action }) => ({ text: `You also offer ${headNameIfMet(view, team)} an Alliance`, cost: allianceCost(action, view, !waiver) })) };
}

/** The declaration the plate confirms: on an ally, the explicit betrayal. */
export function warAction(view: PlayerView, team: TeamId): DiplomaticAction | undefined {
  return view.diplomacy.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === team && !!a.order.breach === (relationWith(view, team)?.state === 'Alliance'));
}

export interface WarPlateTerms {
  action: DiplomaticAction | undefined;
  /** What happens, in order: when the war starts, who else joins, its Gold, a betrayal, the Alliance ending. */
  lines: string[];
  /** The coalition this declaration launches. */
  launch: string | null;
  offers: { text: string; cost: string }[];
  /** Why none of those Alliances costs upkeep now, when one reason covers them all. */
  offersWaiver: string | null;
  /** Joining the coalition with it. */
  pledge: string | null;
  /** The teams whose army points the plate compares. */
  armyTeams: TeamId[];
}

export function warPlateTerms(view: PlayerView, team: TeamId, { attackText, allies = [], orders = [] }: { attackText?: string; allies?: TeamId[]; orders?: readonly Order[] } = {}): WarPlateTerms {
  const action = warAction(view, team);
  const ok = !!action && !action.blocked_reason;
  const lines = ok ? [
    attackText ?? (action.effective_turn === view.turn ? 'War starts now: attacks you order this turn happen this turn.' : `War starts turn ${action.effective_turn}.`),
    ...warLines(action, view).map((line) => line.text),
    ...(action.cost > 0 ? [`Breaking the Alliance costs ${action.cost} Gold.`] : []),
    ...(action.cost === 0 ? [allies.length ? 'The war costs no Gold.' : 'Costs no Gold.'] : []),
    ...(action.betrayal ? [`Betrayal: ${withThe(empireTitle(view, team))} will refuse an Alliance for ${allianceTerms(ownedCityCount(view)).betrayalTurns} turns.`] : []),
    ...(relationWith(view, team)?.state === 'Alliance' ? ['The Alliance ends: no more shared sight or open borders.'] : []),
  ] : [];
  const { offers, waiver } = ok ? allianceOfferLines(view, allies) : { offers: [], waiver: null };
  return {
    action, lines, offers, offersWaiver: waiver,
    launch: ok ? pactLaunchLine(view, team) : null,
    pledge: ok && pledgesWithWar(view, team, allies, [...orders]) ? `You also join the coalition against ${headNameIfMet(view, team)}. It is free.` : null,
    armyTeams: [...(action?.new_wars ?? []).flatMap((w) => [w.team, w.enemy]), ...(action?.calls ?? []).flatMap((w) => [w.team, w.enemy]), ...pactLaunchTeams(view, team)],
  };
}

type WarPrompt = NonNullable<ReturnType<typeof useGame.getState>['warPrompt']>;

/**
 * What the attack does if War starts now, as the forecast strip would say it once at War: "Scout destroyed, you lose
 * 12 health" (a target at Peace still gets its forecast, pillar 5). The forecast counts this declaration and the wars
 * already queued (#2099). Null when War starts later, or there is nothing to forecast.
 */
export function warAttackOutcome(client: Pick<GameClient, 'forecast'>, prompt: WarPrompt, orders: readonly Order[]): string | null {
  const { view, target } = prompt;
  if (prompt.unit === null || !target) return null;
  const war = warDeclaration(view, prompt.team);
  if (!('action' in war) || war.action.effective_turn !== view.turn) return null;
  const plane = prompt.air ? (view.aircraft ?? []).find((a) => a.id === prompt.unit) : undefined;
  const base = plane ? view.cities.find((c) => c.id === plane.city) : undefined;
  const unit = plane && base ? aircraftAsUnit(plane, base) : view.units.find((u) => u.id === prompt.unit);
  if (!unit) return null;
  const queued = queuedWarTeams(view, orders);
  const wars = [...new Set([...queued, prompt.team])];
  const ranged = !!prompt.ranged || !!plane;
  let f;
  try { f = client.forecast(view.me, unit.id, target, ranged ? 'Ranged' : 'Melee', undefined, wars); } catch { return null; }
  if (!f || f.bombard) return null;
  // The forecast needs this War, and a War names an empire. You have not declared it yet, so a stranger stays one (#2805).
  const known = withQueuedWars(view, queued), projected = withQueuedWars(view, wars);
  const warView = projected.diplomacy ? { ...projected, diplomacy: { ...projected.diplomacy, strangers: wars.filter((t) => unmetTeam(known, t)) } } : projected;
  const m = forecastModel(f, ranged, warView, unit, target, [...orders]);
  const s = forecastStrip(f, m, { ranged, air: !!plane });
  if (!s.you || !s.them) return null;
  const them = s.them, you = s.you;
  const theirs = m.city && m.win >= 100 && /capture/.test(m.winLabel) ? `${m.city.name} captured`
    : them.lost ? `${them.name} destroyed`
      : them.walls && them.walls.after > 0 && them.hp === them.after ? `${them.name}’s Walls lose ${them.walls.hp - them.walls.after} health`
        : them.hp === them.after ? `${them.name} unhurt` : `${them.name} loses ${them.hp - them.after} health`;
  const yours = you.lost ? `your ${you.name} is destroyed` : you.hp === you.after ? `your ${you.name} is unhurt` : `you lose ${you.hp - you.after} health`;
  return `${theirs}, ${yours}`;
}

/** An attack-triggered declaration keeps its planned attack when War can start this turn: what it says and its button.
 * `outcome` (warAttackOutcome) replaces "this turn" with what the attack does. */
export function warPromptTerms(prompt: WarPrompt, outcome?: string | null): { attackText?: string; confirmLabel: string; allies: TeamId[] } {
  const view = prompt.view;
  const unit = view.units.find((u) => u.id === prompt.unit);
  const plane = prompt.air ? (view.aircraft ?? []).find((a) => a.id === prompt.unit) : undefined;
  const faction = (owner: number) => view.players.find((p) => p.id === owner)?.faction;
  const unitName = plane ? itemName({ kind: 'Unit', unit: plane.kind }, faction(plane.owner))
    : unit ? itemName({ kind: 'Unit', unit: unit.kind }, faction(unit.owner)) : 'unit';
  const city = prompt.target ? view.cities.find((c) => hexEq(c.pos, prompt.target!)) : undefined;
  const targetUnit = prompt.target && !(city && cityTileDefender(city.hp, true) === 'City')
    ? view.units.find((u) => hexEq(u.pos, prompt.target!) && u.owner !== view.me && (!prompt.ranged || u.military)) : undefined;
  const targetName = targetUnit ? itemName({ kind: 'Unit', unit: targetUnit.kind }, unmetTeam(view, prompt.team) ? undefined : faction(targetUnit.owner)) : city?.name ?? 'target';
  const pursuit = unit && targetUnit && !prompt.ranged
    ? outriderBlocks(unit.kind, targetUnit.kind, distance(unit.pos, targetUnit.pos))
      ? ` If the ${targetName} moves, it gets away.` : ` If the ${targetName} moves, your ${unitName} pursues it.`
    : '';
  const war = warDeclaration(view, prompt.team);
  const now = 'action' in war && war.action.effective_turn === view.turn;
  const targetEsc = targetName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const tidyOutcome = outcome
    ? outcome
        .replace(new RegExp(`^${targetEsc} loses `), 'it loses ')
        .replace(new RegExp(`^${targetEsc} destroyed\\b`), 'it is destroyed')
        .replace(new RegExp(`^${targetEsc} unhurt\\b`), 'it is unhurt')
        .replace(new RegExp(`^${targetEsc}’s `), 'its ')
    : outcome;
  const attackText = prompt.target && (unit || plane)
    ? now ? `War starts now. Your ${unitName} ${plane ? 'strikes' : prompt.ranged ? 'fires on' : 'attacks'} their ${targetName}${tidyOutcome ? `: ${tidyOutcome}.` : ' this turn.'}${pursuit}`
      : prompt.ranged ? `War starts next turn. Order your ${unitName} to ${plane ? 'strike' : 'fire'} then.`
        : `War starts next turn; your ${unitName} attacks then.${pursuit}`
    : undefined;
  const plain = prompt.target && (unit || plane) && (!prompt.ranged || now)
    ? plane ? 'Declare War and strike' : 'Declare War and attack' : 'Declare War';
  const allies = prompt.allies ?? [];
  return { attackText, confirmLabel: allies.length ? allyWarLabel(view, prompt.team, allies.length) : plain, allies };
}
