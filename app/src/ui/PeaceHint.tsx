import { withThe } from '../resources';
import { usePlacedCard, type CardAnchor } from './usePlacedCard';

/** Hover hint over a unit or city of a team at Peace (or allied) with a military unit selected (G2). `later`: War on them is
 * already declared but starts next turn (a War on an ally), so there is no attack and no battle preview this turn (#2099). */
export function PeaceHint({ anchor, team, mouse, allied = false, later = false }: { anchor: CardAnchor; team: string; mouse: boolean; allied?: boolean; later?: boolean }) {
  const placed = usePlacedCard<HTMLDivElement>(anchor);
  return <div className="forecast peace-hint" role="status" ref={placed.ref} style={placed.style}>
    {peaceHintText(team, allied, later)}
    {!later && <div className="forecast-foot">{mouse ? 'Right-click to decide.' : 'Tap again to decide.'}</div>}
  </div>;
}

/** The hint's words, shared with the touch card. */
export function peaceHintText(team: string, allied: boolean, later: boolean) {
  const them = withThe(team);
  if (later) return <><b>War with {them} starts next turn.</b> You can attack then.</>;
  return allied ? <><b>Allied with {them}.</b> Declaring War on an ally is a betrayal.</> : <><b>At Peace with {them}.</b> Declare War to attack.</>;
}
