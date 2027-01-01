import { showEmpire } from '../map/empireOpen';
import { useGame } from '../store';
import type { CityView, Order, OrderError, PlayerView } from '../types';
import { empireTitle, unmetTeam, UNKNOWN_EMPIRE } from '../empires';
import { itemName } from '../data';
import { withThe } from '../resources';
import { foreignCityChoice, freedLine } from '../foreignCity';
import { moveSelected, promptWar, rangedSelected } from '../commands';
import { feel } from '../feel';
import { cancelWar } from '../cancelWar';
import { RelationBadge } from './ringMedallion';
import { CityBuy } from './CityBuy';
import { useConnectionOver } from './turnLead';

/** Where you stand with a rival city's empire, and the attack at hand (foreignCity.ts). */
export { foreignCityChoice };

/**
 * A foreign city's card actions (playtest 6): where you stand with its empire, and what you can do
 * about it from here: attack it with the unit you had selected, declare War (the same confirmation
 * as an attack), or open diplomacy with that empire. Only an attack at hand is a primary.
 */
const NO_ORDERS: Order[] = [];
const NO_ERRORS: OrderError[] = [];

export function ForeignCityActions({ city, view }: { city: CityView; view: PlayerView }) {
  const attackerId = useGame((s) => s.attacker);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS;
  const errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const quiet = useConnectionOver();
  const choice = foreignCityChoice(view, city, attackerId, orders, errors);
  if (!choice) return null;
  const { team, relation, state, atWar, war, declared, unit, ranged, bow, canShoot, tiles, reach, inRange, canAttack } = choice;
  // A city on fogged land can belong to an empire you have not met: it goes unnamed (`unmetTeam`), even once War on it is queued (#4553).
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
  const diplomacy = () => useGame.getState().set({ ...(showEmpire(team) ? {} : { diplomacyOpen: true, diplomacyTeam: team }), reportOpen: false, techOpen: false });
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
  const badge = (!unmet || declared) && <RelationBadge kind={declared ? 'War' : state} text={declared ? unmet ? 'War queued' : 'War declared' : state} />;
  return <div className="foreign-city" data-testid="foreign-city-actions">
    <p className="foreign-city-relation">{badge} {standing}</p>
    {city.visible && city.razing && <p className="prod-blocked" data-testid="foreign-city-razing">Being razed: loses 1 population each turn ({city.population} {city.population === 1 ? 'turn' : 'turns'} left). Retaking it stops razing.</p>}
    {freedLine(view, city) && <p className="foreign-city-prize" data-testid="foreign-city-freed">{freedLine(view, city)}</p>}
    {city.greece_captive_tech && !unmet && <p className="foreign-city-prize">Capture it: +1 free technology</p>}
    {unit && !inRange && <p className="muted foreign-city-why">Your {unitName} is {tiles} tiles away ({ranged ? `range ${reach}` : `${reach} moves`}): move it closer to attack.</p>}
    {/* Byzantium's Buy a city, and any offer running on this city (core `buy_city`). */}
    <CityBuy view={view} city={city} />
    <div className="foreign-city-buttons">
      {canAttack && <button className={`btn${quiet ? '' : ' primary'}`} onClick={attack}>{attackLabel}</button>}
      {canShoot && <button className="btn" onClick={shoot}>{shootLabel}</button>}
      {/* Pillar 9: the turn's own call to action stays the primary unless an attack is at hand; once an online connection is over, the banner's Rejoin is. */}
      {!unmet && <button className="btn" onClick={diplomacy}>Diplomacy with {them}</button>}
      {!atWar && !declared && 'action' in war && <button className="btn" onClick={() => promptWar(team, null, city.pos)}>Declare War…</button>}
      {declared && <button className="btn" onClick={() => cancelWar(team)}>Cancel War</button>}
    </div>
    {!atWar && !declared && !('action' in war) && <p className="muted">Not now: Declare War. {war.blocked}</p>}
  </div>;
}
