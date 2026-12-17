// What the Declare War plate says (Civ 6's war moment): the facts between you, what happens if you declare, each
// side's army points, the Alliances offered with it and the coalition it launches or joins. Shared by the desktop plate
// (celebrate/PeaceTalks.tsx::WarPlate, through ui/DeclareWarPrompt.tsx) and the phone's war plate
// (mobile/pages/race/WarPeacePlate.tsx). Pure: no JSX.
import { cityTileDefender, outriderBlocks } from './combat';
import { itemName } from './data';
import { relationWith, warDeclaration } from './diplomacy';
import { warLines } from './diplomacyTerms';
import { empireTitle, headNameIfMet } from './empires';
import { distance, hexEq } from './hex';
import { allianceCost, allyWarLabel, pactLaunchLine, pactLaunchTeams, pledgesWithWar } from './rivalWin';
import type { useGame } from './store';
import { allianceTerms } from './treaties';
import type { DiplomaticAction, Order, PlayerView, TeamId } from './types';

/** Everything on the plate comes from the current seat's public view. */
export function warFacts(view: PlayerView, team: TeamId): string[] {
  const relation = relationWith(view, team);
  const owns = (id: number, t: number) => view.players.find((p) => p.id === id)?.team === t;
  const held = view.cities.filter((c) => c.visible && c.founder !== undefined && owns(c.owner, view.team) && owns(c.founder, team));
  const lost = view.cities.filter((c) => c.visible && c.founder !== undefined && owns(c.owner, team) && owns(c.founder, view.team));
  return [
    ...(relation?.state === 'War' ? [`At War since turn ${relation.effective_turn}`] : []),
    ...held.map((c) => `You hold ${c.name}, once theirs`),
    ...lost.map((c) => `${empireTitle(view, team)} holds ${c.name}, once yours`),
  ];
}

/** Each side's army points, you first. */
export function armyRows(view: PlayerView, team: TeamId, extras: TeamId[] = []): { name: string; points: number; you: boolean }[] | null {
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
    return points !== null && view.standings.some((s) => s.team === t) ? [{ name: empireTitle(view, t), points, you: false }] : [];
  });
  return [{ name: 'You', points: ours, you: true }, { name: empireTitle(view, team), points: theirs, you: false }, ...more];
}

/** "You also offer the Indians an Alliance: 60 Gold now and 1 Gold a turn." One line per ally offered with the declaration. */
export function allianceOfferLines(view: PlayerView, allies: TeamId[]): { text: string; cost: string }[] {
  return allies.flatMap((t) => {
    const a = view.diplomacy.actions.find((x) => x.order.type === 'ProposeTreaty' && x.order.kind === 'Alliance' && x.order.to === t && !x.blocked_reason);
    return a ? [{ text: `You also offer ${headNameIfMet(view, t)} an Alliance`, cost: allianceCost(a) }] : [];
  });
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
  /** Joining the coalition with it. */
  pledge: string | null;
  /** The teams whose army points the plate compares. */
  armyTeams: TeamId[];
}

export function warPlateTerms(view: PlayerView, team: TeamId, { attackText, allies = [], orders = [] }: { attackText?: string; allies?: TeamId[]; orders?: readonly Order[] } = {}): WarPlateTerms {
  const action = warAction(view, team);
  const ok = !!action && !action.blocked_reason;
  const lines = ok ? [
    attackText ?? (action.effective_turn === view.turn ? 'War starts now: attacks you order this turn happen this turn.' : `War begins turn ${action.effective_turn}.`),
    ...warLines(action, view).map((line) => line.text),
    ...(action.cost > 0 ? [`Breaking the Alliance costs ${action.cost} Gold.`] : []),
    ...(action.cost === 0 ? [allies.length ? 'The war costs no Gold.' : 'Costs no Gold.'] : []),
    ...(action.betrayal ? [`Betrayal: ${empireTitle(view, team)} will refuse an Alliance for ${allianceTerms(view.cities.filter((c) => c.owner === view.me).length).betrayalTurns} turns.`] : []),
    ...(relationWith(view, team)?.state === 'Alliance' ? ['The Alliance ends: no more shared sight or open borders.'] : []),
  ] : [];
  return {
    action, lines,
    launch: ok ? pactLaunchLine(view, team) : null,
    offers: ok ? allianceOfferLines(view, allies) : [],
    pledge: ok && pledgesWithWar(view, team, allies, [...orders]) ? `You also join the coalition against ${headNameIfMet(view, team)}. It is free.` : null,
    armyTeams: [...(action?.new_wars ?? []).flatMap((w) => [w.team, w.enemy]), ...(action?.calls ?? []).flatMap((w) => [w.team, w.enemy]), ...pactLaunchTeams(view, team)],
  };
}

type WarPrompt = NonNullable<ReturnType<typeof useGame.getState>['warPrompt']>;

/** An attack-triggered declaration keeps its planned attack when War can start this turn: what it says and its button. */
export function warPromptTerms(prompt: WarPrompt): { attackText?: string; confirmLabel: string; allies: TeamId[] } {
  const view = prompt.view;
  const unit = view.units.find((u) => u.id === prompt.unit);
  const plane = prompt.air ? (view.aircraft ?? []).find((a) => a.id === prompt.unit) : undefined;
  const faction = (owner: number) => view.players.find((p) => p.id === owner)?.faction;
  const unitName = plane ? itemName({ kind: 'Unit', unit: plane.kind }, faction(plane.owner))
    : unit ? itemName({ kind: 'Unit', unit: unit.kind }, faction(unit.owner)) : 'unit';
  const city = prompt.target ? view.cities.find((c) => hexEq(c.pos, prompt.target!)) : undefined;
  const targetUnit = prompt.target && !(city && cityTileDefender(city.hp, true) === 'City')
    ? view.units.find((u) => hexEq(u.pos, prompt.target!) && u.owner !== view.me && (!prompt.ranged || u.military)) : undefined;
  const targetName = targetUnit ? itemName({ kind: 'Unit', unit: targetUnit.kind }, faction(targetUnit.owner)) : city?.name ?? 'target';
  const pursuit = unit && targetUnit && !prompt.ranged
    ? outriderBlocks(unit.kind, targetUnit.kind, distance(unit.pos, targetUnit.pos))
      ? ` If the ${targetName} moves, it gets away.` : ` If the ${targetName} moves, your ${unitName} pursues it.`
    : '';
  const war = warDeclaration(view, prompt.team);
  const now = 'action' in war && war.action.effective_turn === view.turn;
  const attackText = prompt.target && (unit || plane)
    ? now ? `War starts now. Your ${unitName} ${plane ? 'strikes' : prompt.ranged ? 'fires on' : 'attacks'} their ${targetName} this turn.${pursuit}`
      : prompt.ranged ? `War begins next turn. Order your ${unitName} to ${plane ? 'strike' : 'fire'} then.`
        : `War begins next turn; your ${unitName} attacks then.${pursuit}`
    : undefined;
  const plain = prompt.target && (unit || plane) && (!prompt.ranged || now)
    ? plane ? 'Declare War and strike' : 'Declare War and attack' : 'Declare War';
  const allies = prompt.allies ?? [];
  return { attackText, confirmLabel: allies.length ? allyWarLabel(view, prompt.team, allies.length) : plain, allies };
}
