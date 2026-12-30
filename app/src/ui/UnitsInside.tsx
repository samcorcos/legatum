// The units that hold up a War or an Alliance (core `diplomacy::units_inside`): whose they are, where, and a way to them.
// The reason above the list is the engine's own.
import { itemName } from '../data';
import { sameDiplomaticAction } from '../diplomacy';
import { empireOfPlayer, placeName } from '../empires';
import { possessiveName, upperFirst } from '../plural';
import { withThe } from '../resources';
import { useGame } from '../store';
import type { DiplomaticAction, PlayerView, UnitView } from '../types';

/** The units that hold up `action`, or none when something else blocks it. */
export function unitsInside(view: PlayerView, action: DiplomaticAction | undefined): UnitView[] {
  if (!action?.blocked_reason) return [];
  const ids = view.diplomacy.units_inside?.find((u) => sameDiplomaticAction(u.order, action.order))?.units ?? [];
  return ids.flatMap((id) => view.units.find((u) => u.id === id) ?? []);
}

export function UnitsInside({ view, action }: { view: PlayerView; action: DiplomaticAction | undefined }) {
  const units = unitsInside(view, action);
  if (!units.length) return null;
  const show = (u: UnitView) => {
    useGame.getState().set({ diplomacyTakeover: null, warPrompt: null, diplomacyOpen: false, vpExpanded: false });
    // Your own unit comes up selected, ready for its way out.
    if (u.owner === view.me) useGame.getState().select({ kind: 'unit', id: u.id });
    useGame.getState().jumpTo(u.pos, true);
  };
  const mine = units.filter((u) => u.owner === view.me).length;
  return <div className="units-inside" data-testid="units-inside">
    <p>{mine === units.length ? 'Move them out first, or disband them.'
      : mine ? 'Each player must move their own units out or disband them.'
        : 'Your teammate must move their units out or disband them.'}</p>
    <ul>{units.map((u) => {
      const owner = view.players.find((p) => p.id === u.owner);
      const whose = u.owner === view.me ? 'Your' : upperFirst(possessiveName(withThe(empireOfPlayer(view, u.owner))));
      const near = placeName(view, u.pos);
      const name = `${whose} ${itemName({ kind: 'Unit', unit: u.kind }, owner?.faction)}${near ? `, ${near}` : ''}`;
      return <li key={u.id}><span>{name}</span><button type="button" className="link" aria-label={`Show on map: ${name}`} onClick={() => show(u)}>Show on map</button></li>;
    })}</ul>
  </div>;
}
