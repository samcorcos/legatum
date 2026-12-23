import { useGame } from '../store';
import type { CityView, PlayerView } from '../types';
import { empireTitle, unmetTeam, UNKNOWN_EMPIRE } from '../empires';
import { itemName } from '../data';
import { withThe } from '../resources';
import { foreignCityChoice } from '../foreignCity';
import { moveSelected, promptWar, rangedSelected } from '../commands';
import { feel } from '../feel';
import { RelationBadge } from './ringMedallion';
import { cityFireStatus } from '../format';
import { CityBuy } from './CityBuy';

/** Where you stand with a rival city's empire, and the attack at hand (foreignCity.ts, shared with the phone's city tray). */
export { foreignCityChoice };

/**
 * A foreign city's card actions (playtest 6): where you stand with its empire, and what you can do
 * about it from here: attack it with the unit you had selected, declare War (the same confirmation
 * as an attack), or open diplomacy with that empire. Only an attack at hand is a primary.
 */
export function ForeignCityActions({ city, view, compact = false }: { city: CityView; view: PlayerView; compact?: boolean }) {
  const attackerId = useGame((s) => s.attacker);
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const fire = city.visible ? cityFireStatus(view, city) : null;
  const choice = foreignCityChoice(view, city, attackerId, orders);
  if (!choice) return null;
  const { team, relation, state, atWar, war, declared, unit, ranged, bow, canShoot, tiles, reach, inRange, canAttack } = choice;
  // A city on fogged land can belong to an empire you have not met: it goes unnamed (`unmetTeam`).
  const unmet = unmetTeam(view, team);
  const name = unmet ? UNKNOWN_EMPIRE : empireTitle(view, team);
  const them = withThe(name);
  const starts = 'action' in war && war.action.effective_turn === view.turn ? 'this turn' : 'next turn';
  const unitName = unit ? itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === view.me)?.faction) : '';
  const attack = () => {
    if (!unit) return;
    const s = useGame.getState();
    s.select({ kind: 'unit', id: unit.id });
    feel.select();
    // The same pipeline as ordering it on the map: at Peace it asks to declare War first.
    if (ranged) rangedSelected(city.pos);
    else moveSelected(city.pos);
  };
  const diplomacy = () => useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: team, reportOpen: false, techOpen: false });
  const standing = atWar ? `At War with ${them}${relation && relation.effective_turn ? ` since turn ${relation.effective_turn}` : ''}.`
    : declared ? `War declared on ${them} this turn; it starts ${starts}.`
    : unmet ? "You haven't met this empire yet."
    : state === 'Peace' ? `At Peace with ${them}: no attacks or entering their land.`
    : `Allied with ${them}: declaring War on them is a betrayal.`;
  const attackLabel = `${bow ? 'Charge' : 'Attack'} with ${unitName}${atWar || declared ? '' : '…'}`;
  const shootLabel = `Ranged Attack with ${unitName}${atWar || declared ? '' : '…'}`;
  const shoot = () => {
    if (!unit) return;
    useGame.getState().select({ kind: 'unit', id: unit.id });
    feel.select();
    rangedSelected(city.pos);
  };
  const badge = (!unmet || declared) && <RelationBadge kind={declared ? 'War' : state} text={declared ? 'War declared' : state} />;
  // The phone sheet's peek: one line of facts and one row of buttons; More ↑ shows the full card.
  if (compact) return <div className="foreign-city compact" data-testid="foreign-city-actions">
    <p className="foreign-city-relation">{badge} {unmet ? 'Unknown empire' : name}{city.visible ? <> · Pop {city.population} · Strength {city.strength}{city.razing && <> · <span className="bad" data-testid="foreign-city-razing">Razing ({city.population} {city.population === 1 ? 'turn' : 'turns'} left)</span></>}{fire && <> · <span data-testid="city-fire">{fire.fires ? 'Fires: has Walls' : fire.text.replace('Cannot fire: ', '')}</span></>}</> : ' · out of sight'}</p>
    {city.greece_captive_tech && <p className="foreign-city-prize">Capture it: +1 free technology</p>}
    <div className="foreign-city-buttons">
      {canAttack && <button className="btn primary" onClick={attack}>{attackLabel}</button>}
      {canShoot && <button className="btn" onClick={shoot}>{shootLabel}</button>}
      {!canAttack && !atWar && !declared && 'action' in war && <button className="btn" onClick={() => promptWar(team, null, city.pos)}>Declare War…</button>}
      {!unmet && <button className="btn" aria-label={`Diplomacy with ${them}`} onClick={diplomacy}>Diplomacy</button>}
    </div>
  </div>;
  return <div className="foreign-city" data-testid="foreign-city-actions">
    <p className="foreign-city-relation">{badge} {standing}</p>
    {city.visible && city.razing && <p className="prod-blocked" data-testid="foreign-city-razing">Being razed: loses 1 population each turn ({city.population} {city.population === 1 ? 'turn' : 'turns'} left). Retaking it stops razing.</p>}
    {city.greece_captive_tech && <p className="foreign-city-prize">Capture it: +1 free technology</p>}
    {unit && !inRange && !compact && <p className="muted foreign-city-why">Your {unitName} is {tiles} tiles away ({ranged ? `range ${reach}` : `${reach} moves`}): move it closer to attack.</p>}
    {/* Byzantium's Buy a city, and any offer running on this city (core `buy_city`). */}
    <CityBuy view={view} city={city} />
    <div className="foreign-city-buttons">
      {canAttack && <button className="btn primary" onClick={attack}>{attackLabel}</button>}
      {canShoot && <button className="btn" onClick={shoot}>{shootLabel}</button>}
      {/* Pillar 9: the turn's own call to action stays the primary unless an attack is at hand. */}
      {!unmet && <button className="btn" onClick={diplomacy}>Diplomacy with {name}</button>}
      {!atWar && !declared && 'action' in war && <button className="btn" onClick={() => promptWar(team, null, city.pos)}>Declare War…</button>}
    </div>
    {!atWar && !declared && !('action' in war) && !compact && <p className="muted">Not now: Declare War. {war.blocked}</p>}
  </div>;
}
