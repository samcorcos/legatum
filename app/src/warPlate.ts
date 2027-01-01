// What the Declare War plate says (Civ 6's war moment): the facts between you, what happens if you declare, each
// side's army points, the Alliances offered with it and the coalition it launches or joins. Drawn by
// negotiation/WarTables.tsx::WarPlate, through ui/DeclareWarPrompt.tsx. Pure: no JSX.
import { declarationFire } from './cityFire';
import { cityTileDefender, outriderBlocks } from './combat';
import { itemName } from './data';
import { fundedExit } from './deals';
import { relationWith, warDeclaration } from './diplomacy';
import { surpriseWarText, thirdPartyBetrayalLine, warLines } from './diplomacyTerms';
import { empireMembers, empireTitle, headNameIfMet, isTeamAlive, titleIfMet, unmetTeam } from './empires';
import { laterAttackText } from './forecastModel';
import { declarationArrival } from './movePreview';
import { distance, hexEq } from './hex';
import { pluralPeople } from './plural';
import { allianceCost, allyWarLabel, pactLaunchLine, pactLaunchTeams, pledgesWithWar, waiverNote } from './rivalWin';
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

/** What the War plate says in place of army points when you have not met the empire you are declaring War on. */
export const UNKNOWN_ARMY = "You haven't met this empire. Its army strength is unknown.";

/** Each side's army points, you first. An empire you have not met has none to show (`points: null`): never a number or a guess (#4553). */
export function armyRows(view: PlayerView, team: TeamId, extras: TeamId[] = []): { team: TeamId; name: string; points: number | null; you: boolean }[] | null {
  const army = (t: TeamId) => {
    const members = view.players.filter((p) => p.team === t && p.alive);
    return members.length && members.every((p) => p.army !== undefined)
      ? members.reduce((n, p) => n + p.army!, 0) : null;
  };
  if (!view.standings.some((s) => s.team === view.team) || !view.standings.some((s) => s.team === team)) return null;
  const unmet = (t: TeamId) => unmetTeam(view, t) && isTeamAlive(view, t);
  const shown = (t: TeamId) => (unmet(t) ? null : army(t));
  const ours = army(view.team), theirs = shown(team);
  if (ours === null || (theirs === null && !unmet(team))) return null;
  const more = [...new Set(extras)].filter((t) => t !== view.team && t !== team).flatMap((t) => {
    const points = shown(t);
    return (points !== null || unmet(t)) && view.standings.some((s) => s.team === t) ? [{ team: t, name: titleIfMet(view, t), points, you: false }] : [];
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
  const declare = warAction(view, team), action = declare && fundedExit(view, orders, declare);
  const ok = !!action && !action.blocked_reason;
  const thirdPartyBetrayal = ok ? thirdPartyBetrayalLine(action, view) : null;
  const lines = ok ? [
    attackText ?? (action.effective_turn === view.turn ? surpriseWarText : `War starts turn ${action.effective_turn}.`),
    ...warLines(action, view).map((line) => line.text),
    ...(action.cost > 0 ? [`Breaking the Alliance costs ${action.cost} Gold.`] : []),
    ...(action.cost === 0 ? [allies.length ? 'The war costs no Gold.' : 'Costs no Gold.'] : []),
    ...(action.betrayal ? [`Betrayal: ${withThe(empireTitle(view, team))} will refuse an Alliance for ${allianceTerms().betrayalTurns} turns.`] : []),
    ...(thirdPartyBetrayal ? [thirdPartyBetrayal] : []),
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

/** An attack-triggered declaration keeps its planned attack when War can start this turn: what it says and its button. */
export function warPromptTerms(prompt: WarPrompt, orders: Order[] = []): { attackText?: string; confirmLabel: string; allies: TeamId[] } {
  const view = prompt.view;
  const unit = view.units.find((u) => u.id === prompt.unit);
  const plane = prompt.air ? (view.aircraft ?? []).find((a) => a.id === prompt.unit) : undefined;
  const faction = (owner: number) => view.players.find((p) => p.id === owner)?.faction;
  const unitName = plane ? itemName({ kind: 'Unit', unit: plane.kind }, faction(plane.owner))
    : unit ? itemName({ kind: 'Unit', unit: unit.kind }, faction(unit.owner)) : 'unit';
  const city = prompt.target ? view.cities.find((c) => hexEq(c.pos, prompt.target!)) : undefined;
  // Another empire's guard in the city isn't "their" unit: the sentence names the city (#4590).
  const defenders = prompt.target && !(city && cityTileDefender(city.hp, true) === 'City')
    ? view.units.filter((u) => hexEq(u.pos, prompt.target!) && u.owner !== view.me
      && (!city || view.players.find((p) => p.id === u.owner)?.team === prompt.team)) : [];
  // A field attack targets the escort first. A move onto a city targets the city, even if its garrison fights.
  const targetUnit = defenders.find((u) => u.military) ?? (!city && !prompt.ranged ? defenders[0] : undefined);
  const targetName = targetUnit ? itemName({ kind: 'Unit', unit: targetUnit.kind }, unmetTeam(view, prompt.team) ? undefined : faction(targetUnit.owner)) : city?.name ?? 'target';
  const pursuit = unit && targetUnit && !city && !prompt.ranged
    ? outriderBlocks(unit.kind, targetUnit.kind, distance(unit.pos, targetUnit.pos))
      ? ` If the ${targetName} moves, it gets away.` : ` If the ${targetName} moves, your ${unitName} pursues it.`
    : '';
  const war = warDeclaration(view, prompt.team);
  const now = 'action' in war && war.action.effective_turn === view.turn;
  const fire = prompt.target && unit && !plane && 'action' in war ? declarationFire(view, unit, war.action, orders) : null;
  let attackText: string | undefined;
  if (prompt.target && (unit || plane) && 'action' in war) {
    const turns = unit && !prompt.ranged && !plane && !fire ? declarationArrival(view, unit, prompt.target, war.action, orders) : 1;
    if (!now) {
      attackText = prompt.ranged ? `War starts next turn. Order your ${unitName} to ${plane ? 'strike' : 'fire'} then.`
        : turns === 1 ? `War starts next turn; your ${unitName} attacks then.${pursuit}`
        : `War starts next turn. Your ${unitName} waits until then.`;
    } else if (fire && !prompt.ranged) {
      attackText = `War starts now. ${fire.city} destroys your ${unitName} before anyone moves.${fire.caveat}`;
    } else if (turns === 1) {
      const ending = fire ? `, but ${fire.city} destroys it.${fire.caveat}` : `.${pursuit}`;
      attackText = `War starts now. Your ${unitName} ${plane ? 'strikes' : prompt.ranged ? 'fires on' : 'attacks'} ${targetUnit || !city ? 'their ' : ''}${targetName} this turn${ending}`;
    } else if (turns !== null) {
      attackText = `War starts now. ${laterAttackText(unitName, city ? { city: city.name, turns } : { unit: `their ${targetName}` })}`;
    }
  }
  const plain = (!fire || prompt.ranged) && prompt.target && (unit || plane) && (!prompt.ranged || now)
    ? plane ? 'Declare War and strike' : 'Declare War and attack' : 'Declare War';
  const allies = prompt.allies ?? [];
  return { attackText, confirmLabel: allies.length ? allyWarLabel(allies.length) : plain, allies };
}
