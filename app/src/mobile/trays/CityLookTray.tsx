// The tray for a city that is not yours to run (docs/design/phone-native/02-spec.md, section 8, Rival cities): a rival's,
// a teammate's, or any city while you only watch. Its owner's portrait ringed in their ink, the name and whose it is
// with where you stand, its numbers as icons (population, strength, Walls, health), one line for what matters most, then
// what you can do about it: attack it with the unit you had selected, buy it (Byzantium), declare War, or Diplomacy.
// Only an attack at hand, or else a purchase, is filled, and neither once an online connection is over (the banner's
// Rejoin leads). The rules are shared with the desktop's city card
// (foreignCity.ts, buyCity.ts).
import { cityMissionLines, MISSION_ICON } from '../../missions/model';
import { cityExposedLine } from '../../bombard';
import { buyChoice, capitalFallLine, renameSeats, withBuy, withoutBuy } from '../../buyCity';
import { capitalLine, capitalMark, replacementKickerLine, unseated, type CapitalMark } from '../../capitalMark';
import { moveSelected, promptWar, rangedSelected } from '../../commands';
import { itemName, wallLevelLabel } from '../../data';
import { empireOfPlayer, empireTitle, hideUnmetLandmarks, unmetPlayer, withDeclaredWars } from '../../empires';
import { upperFirst, verbFor } from '../../plural';
import { withThe } from '../../resources';
import { captureBounty, celticCapture, foreignCityChoice, freedLine } from '../../foreignCity';
import { feel } from '../../feel';
import { GOAL_CITY_ICON, goalCitiesAt, goalCityLine } from '../../goalCities';
import { cityFireStatus } from '../../format';
import { isReadOnlyObserver, useGame } from '../../store';
import { playerInk } from '../../theme';
import type { CityView, Order, OrderError, PlayerView } from '../../types';
import { Icon, Tip, YieldIcon } from '../../ui/index';
import { LineIcon } from '../kit/lineIcons';
import { useConnectionOver } from '../shared';
import { Portrait, RelationTag } from '../pages/race/parts';
import './city.css';

/** An original capital's scoring rule in a few words; the full sentence (capitalLine) is a tap away. */
function capitalShort(mark: CapitalMark, watching: boolean): string {
  if (mark.occupied) return 'Original capital: occupied until Peace';
  if (watching) return 'Original capital: 1 VP to a rival who holds it';
  if (mark.own) return 'Your original capital: a rival scores 1 VP holding it';
  if (mark.teammate) return "Your teammate's original capital";
  if (mark.scored === 'you') return 'Original capital: you score 1 VP holding it';
  if (mark.scored === 'teammate') return 'Original capital: your teammate scores 1 VP';
  return 'Original capital: hold it for 1 VP';
}

const NO_ORDERS: Order[] = [];
const NO_ERRORS: OrderError[] = [];

export function CityLookTray({ city, view }: { city: CityView; view: PlayerView }) {
  const attacker = useGame((s) => s.attacker);
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS;
  const errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const watching = useGame(isReadOnlyObserver);
  const quiet = useConnectionOver();
  const contactView = watching ? view : withDeclaredWars(view, orders, errors);
  // Someone who only watches owns nothing: every line names the empire, never "your".
  const reader = watching ? unseated(view) : contactView;
  const owner = view.players.find((p) => p.id === city.owner);
  const choice = watching ? null : foreignCityChoice(view, city, attacker, orders, errors);
  const teammate = !!owner && owner.team === reader.team && city.owner !== reader.me;
  const buy = watching ? null : buyChoice(contactView, city, orders);
  const celts = watching ? null : celticCapture(contactView, city);
  const fire = city.visible ? cityFireStatus(contactView, city) : null;
  // A city on fogged land can belong to an empire you have not met: no name, portrait or relation (`unmetTeam`), until you declare War (#2805).
  const unmet = unmetPlayer(contactView, city.owner);
  const close = () => useGame.getState().select(null);
  const whose = city.owner === reader.me ? `Your ${city.is_capital ? 'capital' : 'city'}`
    : teammate ? `${city.is_capital ? 'Capital' : 'City'} of ${owner?.name ?? 'your teammate'}`
    : unmet ? 'Unknown empire' : owner ? empireOfPlayer(view, owner.id) : 'Unknown';
  const relation = choice && !unmet ? (choice.declared ? { kind: 'war' as const, text: 'War declared' }
    : { kind: choice.state === 'War' ? 'war' as const : choice.state === 'Alliance' ? 'alliance' as const : 'peace' as const, text: choice.state }) : null;
  const unitName = choice?.unit ? itemName({ kind: 'Unit', unit: choice.unit.kind }, view.players.find((p) => p.id === view.me)?.faction) : '';
  const asks = choice && !choice.atWar && !choice.declared;
  const attack = () => {
    if (!choice?.unit) return;
    useGame.getState().select({ kind: 'unit', id: choice.unit.id });
    feel.select();
    // The same pipeline as ordering it on the map: at Peace it asks to declare War first.
    if (choice.ranged) rangedSelected(city.pos); else moveSelected(city.pos);
  };
  const shoot = () => {
    if (!choice?.unit) return;
    useGame.getState().select({ kind: 'unit', id: choice.unit.id });
    feel.select();
    rangedSelected(city.pos);
  };
  const diplomacy = () => { if (choice) { useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: choice.team, reportOpen: false, techOpen: false }); feel.select(); } };
  const editOrders = useGame.getState().editOrders;
  const canBuy = !!buy && !buy.never && !buy.reason && !buy.queued;
  const attackFilled = !!choice?.canAttack && !quiet;
  const buyFilled = canBuy && !choice?.canAttack && !quiet;
  const walls = (city.walls_max_hp ?? 0) > 0;
  /** The owner's name for the bar ("Alpine Redoubt"), as on every surface that labels it (#2183). */
  const wallsName = itemName({ kind: 'Building', building: 'Walls' }, unmet ? undefined : owner?.faction);
  const sightings = (view.air_sightings ?? []).filter((a) => a.city === city.id);
  // War on this city's owner can happen: already at War, declared this turn, or a declaration on offer. A line never
  // suggests an order the relation forbids (an ally, a treaty that blocks War).
  const warOpen = !!choice && (choice.atWar || choice.declared || 'action' in choice.war);
  const mark = capitalMark(reader, city);
  const fall = capitalFallLine(reader, city);
  const shown = hideUnmetLandmarks(view, contactView), goal = goalCitiesAt(shown, city.id)[0], mission = cityMissionLines(shown, city.id)[0]?.text;
  const replaced = replacementKickerLine(view, city);
  const exposed = city.visible ? cityExposedLine(reader, city) : null;
  // Core's reason is a sentence: the line says it short, and the reason is a tap away.
  const noWar = asks && !('action' in choice!.war) ? <p className="m-line" data-testid="look-no-war">{choice!.state === 'Alliance' ? "You can't declare War on an ally." : "You can't declare War yet."}
    {' '}<Tip content={choice!.war.blocked} summary="Why no War"><span className="m-look-why">Why ›</span></Tip></p> : null;
  // One line, the most pressing: a purchase queued with Undo, being razed, out of sight; where War can't be declared
  // (an ally), that first, since every capture fact below would suggest an order the relation forbids (unless Byzantium
  // can buy it, whose lines then lead); an undefended city, then the race facts (the fall of Constantinople, a goal
  // city, an original capital), then what taking it gives or does.
  const line = buy?.queued ? <p className="m-line m-buying" data-testid="look-buying"><span>Buying <b>{city.name}</b> at turn end</span>
      <button type="button" className="m-link" onClick={() => editOrders((os) => withoutBuy(os))}>Undo</button></p>
    : city.visible && city.razing ? <p className="m-line warn" data-testid="foreign-city-razing">Being razed: {Math.max(1, city.population)} turn{city.population === 1 ? '' : 's'} left</p>
    : !city.visible ? <p className="m-line" data-testid="look-fog">{city.walls ? `${wallsName} ${wallLevelLabel(Math.max(1, city.walls_level ?? 1))} · ` : ''}Out of sight: details may be old</p>
    : noWar && !buy ? noWar
    : !watching && freedLine(view, city) ? <p className="m-line" data-testid="look-freed">{freedLine(view, city)}</p>
    : exposed ? <p className="m-line warn" data-testid="look-exposed">{exposed}</p>
    : fall ? <p className="m-line" data-testid="look-fall"><Icon name="capital" size={14} /> {fall}</p>
    : mission ? <p className="m-line" data-testid="look-mission"><Icon name={MISSION_ICON} size={14} /> {mission}</p>
    : goal ? <p className="m-line" data-testid={`look-goal-${goal.kind}`}><Icon name={GOAL_CITY_ICON[goal.kind]} size={14} /> {goalCityLine(reader, goal)}</p>
    : mark ? <p className="m-line" data-testid="look-capital"><Tip content={capitalLine(reader, mark)} summary={capitalShort(mark, watching)}><span className="m-look-why">{capitalShort(mark, watching)}</span></Tip></p>
    : replaced ? <p className="m-line" data-testid="look-replaced"><Tip content={replaced} summary="Capturing it scores no VP"><span className="m-look-why">Not the original capital: no VP for taking it</span></Tip></p>
    : teammate ? <p className="m-line">Managed by {owner?.name}</p>
    : city.greece_captive_tech ? <p className="m-line">{watching ? `${upperFirst(withThe(empireOfPlayer(view, view.me)))} ${verbFor(empireOfPlayer(view, view.me), 'get')} 1 free technology for taking it` : 'Take it: +1 free technology'}</p>
    : city.greece_captive_at_risk ? <p className="m-line warn">If a rival takes it, they get a free technology</p>
    : celts ? <p className="m-line" data-testid="look-celts">{celts.line}</p>
    : buy && buy.never ? <p className="m-line">Not for sale: {renameSeats(view, `${city.name} is a capital`)}</p>
    : buy && buy.reason ? <p className="m-line warn" data-testid="buy-city-why">{buy.reason}</p>
    : noWar ? noWar
    : warOpen && choice?.unit && !choice.inRange ? <p className="m-line" data-testid="look-too-far">{unitName} is {choice.tiles} tiles away: move it closer to {choice.ranged ? 'fire' : 'attack'}</p>
    : sightings.length ? <p className="m-line">Hangar: {sightings.map((a) => itemName({ kind: 'Unit', unit: a.kind }, unmet ? undefined : owner?.faction)).join(', ')}</p>
    : null;
  // What taking it pays (a Swiss city's capture bounty), beside the attack that would take it: only when War can happen.
  const bounty = warOpen && !teammate && !celts?.burns ? captureBounty(contactView, city) : null;
  const acts = choice ? <div className="m-look-acts" data-testid="foreign-city-actions">
    {bounty !== null && <Tip className="m-look-bounty" content="Taking a Swiss city pays you part of the Swiss treasury." summary={`Take it: about ${bounty} Gold`}>
      <span data-testid="look-bounty"><YieldIcon k="gold" size={14} />+{bounty.toLocaleString('en-US')} if taken</span></Tip>}
    {choice.canAttack && <button type="button" className={`m-btn grow${attackFilled ? ' pri' : ''}`} data-primary-action={attackFilled || undefined} data-testid="look-attack" onClick={attack}>{choice.bow ? 'Charge' : 'Attack'}{asks ? '…' : ''}</button>}
    {choice.canShoot && <button type="button" className="m-btn grow" data-testid="look-shoot" onClick={shoot}>Ranged Attack{asks ? '…' : ''}</button>}
    {buy && !buy.never && <button type="button" className={`m-btn grow${buyFilled ? ' pri' : ''}`} data-primary-action={buyFilled || undefined} data-testid="buy-city-offer"
      aria-pressed={buy.queued} disabled={!!buy.reason && !buy.queued} aria-label={buy.queued ? `Cancel buying ${city.name}` : `Buy ${city.name} for ${buy.price} Gold`}
      onClick={() => { editOrders((os) => (buy.queued ? withoutBuy(os) : withBuy(os, city.id))); feel.commit(); }}>
      {buy.queued ? <><Icon name="ui-check" size={13} /> Buying</> : <>Buy <YieldIcon k="gold" size={14} />{buy.price.toLocaleString('en-US')}</>}</button>}
    {!choice.canAttack && asks && 'action' in choice.war && <button type="button" className="m-btn grow" data-testid="look-war" onClick={() => promptWar(choice.team, null, city.pos)}>Declare War…</button>}
    {!unmet && <button type="button" className="m-btn grow" data-testid="look-diplomacy" aria-label={`Diplomacy with ${withThe(empireTitle(view, choice.team))}`} onClick={diplomacy}>Diplomacy</button>}
  </div> : null;
  return (
    <section className="m-fl m-tray m-look" data-testid="city-look" aria-label={city.name} data-advisor-actions="">
      <div className="m-th m-look-head">
        <span className="m-look-crest"><Portrait faction={owner?.faction} unmet={unmet} size={40} ring={playerInk(city.owner)} /></span>
        <span className="m-look-who">
          <h2 data-testid="city-look-title">{city.name}</h2>
          <span className="m-look-owner"><span>{whose}</span>{relation && <RelationTag kind={relation.kind} text={relation.text} />}</span>
        </span>
        <span className="m-grow" />
        <button type="button" className="m-x" aria-label={`Close ${city.name}`} data-testid="city-look-close" onClick={close}><Icon name="ui-cross" size={16} /></button>
      </div>
      {city.visible && <div className="m-stats m-look-stats">
        <Tip className="m-st" content={`${city.population} population.`} summary={`${city.population} population`}><LineIcon name="grow" size={15} /><b data-testid="look-pop">{city.population}</b></Tip>
        <Tip className="m-st" content={`Strength ${city.strength} in defence.${fire ? ` ${fire.text}.` : ''}`} summary={`Strength ${city.strength}`}><Icon name="fortify" size={14} /><b>{city.strength}</b></Tip>
        {walls && <Tip className="m-st" content={`${wallsName} ${city.walls_hp ?? 0} of ${city.walls_max_hp}. An attack wears ${wallsName === 'Walls' ? 'the Walls' : `the ${wallsName}`} down before the city.`} summary={`${wallsName} ${city.walls_hp ?? 0}`}>
          <Icon name="building-walls" size={15} /><span className="m-meter" role="img" aria-label={`${wallsName} ${city.walls_hp ?? 0}`}><i style={{ width: `${Math.round((100 * (city.walls_hp ?? 0)) / Math.max(1, city.walls_max_hp ?? 1))}%`, background: 'var(--ink-2)' }} /></span><b data-testid="look-walls">{city.walls_hp ?? 0}</b></Tip>}
        {!walls && city.constantinople_walls && !unmet && <Tip className="m-st" content="The Walls of Constantinople are breached: no Walls stand before the city." summary="Walls breached">
          <Icon name="building-walls" size={15} /><b data-testid="look-walls">Breached</b></Tip>}
        <Tip className="m-st" content={`City health ${city.hp} of ${city.max_hp}`} summary={`Health ${city.hp}`}>
          <Icon name="mark-heal" size={14} /><span className={`m-meter${city.hp < city.max_hp * 0.35 ? ' low' : city.hp < city.max_hp * 0.7 ? ' mid' : ''}`} role="img" aria-label={`Health ${city.hp}`}><i style={{ width: `${Math.round((100 * city.hp) / Math.max(1, city.max_hp))}%` }} /></span><b data-testid="look-hp">{city.hp}</b></Tip>
      </div>}
      {line}
      {acts}
    </section>
  );
}
