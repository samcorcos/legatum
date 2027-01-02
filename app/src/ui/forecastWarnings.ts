import type { AssaultShare, BattleForecast, BombardForecast, CityAssaultForecast, CityDetail, CityView, Faction, Hex, Order, PlayerId, PlayerView, ProductionItem, UnitKind, UnitView } from '../types';
import { verbFor } from '../plural';
import { isAircraft } from '../airText';
import { damage } from '../combat';
import { attacksInMelee, costYield, itemName, pluralUnit, sameItem, wallLevelLabel } from '../data';
import { Game } from '../wasm-pkg/legatum.js';
import { effectiveProduction } from '../orders';
import { allyCityAt, atWar, barbariansSpareMe, isThreat } from '../diplomacy';
import { capitalFallOf, townsTurn, townsTurnBrief } from '../buyCity';
import { distance, hexEq, hexToPixel } from '../hex';
import { formatBreakdown } from '../format';
import { ownerName } from '../barbarians';
import { itemCosts, withThe } from '../resources';
import { empireIfMet, factionIfMet, UNKNOWN_EMPIRE, unmetPlayer } from '../empires';
import { returnsHome } from '../foreignCity';
import { productionStallText } from '../cityProgress';
import { isOccupied } from '../limitedWars';
import { cityAfterTakeover, movesThisTurn, runsItself } from '../provinces';
import { tombOnAfterOrders } from '../goalCities';
import { isRazingFinalTurn } from '../razeLosses';
import { materialShortage, shortKind } from '../stockpile';
import { setHandOrder, type HandOrder } from '../market';
import { cityAtTurnEnd, pendingSpend, SELL_LESS, type PendingSpend } from './productionPurchases';

export { productionStallText };

/** A visible rival can take a civilian before a more distant capture order arrives. */
export function civilianCaptureRace(view: PlayerView, mover: UnitView, target: Hex, steps: number): string | null {
  if (steps < 2 || !mover.military) return null;
  const civilian = view.units.find((u) => !u.military && hexEq(u.pos, target) && atWar(view, u.owner));
  if (!civilian) return null;
  const canCapture = (owner: number) => {
    if (owner === civilian.owner) return false;
    if (owner === 255 || civilian.owner === 255) return true;
    const a = view.players.find((p) => p.id === owner)?.team;
    const b = view.players.find((p) => p.id === civilian.owner)?.team;
    return a !== undefined && b !== undefined && a !== b && view.diplomacy.relations.some((r) =>
      ((r.a === a && r.b === b) || (r.a === b && r.b === a)) && r.state === 'War');
  };
  const rivals = view.units.filter((u) => u.military && u.id !== mover.id && canCapture(u.owner) && distance(u.pos, target) === 1);
  if (!rivals.length) return null;
  const labels = rivals.map((u) => `${u.owner === 255 ? 'barbarian ' : ''}${itemName({ kind: 'Unit', unit: u.kind }, factionIfMet(view, u.owner))}`);
  return `Reaches the ${civilian.kind} in ${steps} steps: ${labels.join(' and ')} ${rivals.length === 1 ? 'is' : 'are'} already next to it and may capture it first.`;
}

const isMeleeShare = (x: AssaultShare) => !x.ranged && !x.air;

/**
 * Occupation lock: warns before a military unit enters a captured city (`entering`, the tile card), or captures one, that it will
 * stay as its garrison. Only the consequence for the unit you are ordering (UI review of #2114): the city's freeze has its own status
 * line, and who the Peace is with is in the Guide.
 */
export function occupationLockWarning(view: PlayerView, mover: UnitView | undefined, city: CityView | undefined, entering = false, shares?: AssaultShare[]): string | null {
  if (!mover?.military || !city || city.occupation_lock == null || hexEq(mover.pos, city.pos)) return null;
  const melee = shares?.filter(isMeleeShare);
  if (melee && (melee.length !== 1 || melee[0]?.unit !== mover.id)) return `One unit stays as ${city.name}'s garrison until Peace.`;
  const name = itemName({ kind: 'Unit', unit: mover.kind }, view.players.find((p) => p.id === mover.owner)?.faction);
  return `${entering ? 'Ending here: your' : 'Your'} ${name} stays as ${city.name}'s garrison until Peace.`;
}

/** A captured city is still its owner's until Peace, so only a Celtic sack eliminates an empire, and only if it owns no other city, occupied or not (core `CityView::last_city`). Its army then turns barbarian rebel (rules 134). */
export function lastCityWarning(view: PlayerView, city: CityView | undefined, pooled = false): string | null {
  if (!city || city.owner === view.me) return null;
  // `pooled`: under a list of attacks the card needs the room, so it is said shorter and the Guide has the rule about rich camps.
  // Byzantium's capital ends the empire whatever else it holds (core `buy_city::collapse`).
  const fall = capitalFallOf(view, city.id);
  if (fall) {
    const empire = withThe(ownerName(view, city.owner));
    const held = view.cities.filter((c) => c.occupied_from === city.owner && c.owner !== city.owner);
    const mine = held.filter((c) => c.owner === view.me).length;
    // The city goes back if its new garrison falls this turn, and then nothing else happens.
    const falls = `Hold ${city.name} ${pooled ? 'this turn' : 'to the end of this turn'} and ${empire} ${verbFor(empire, 'fall')}.`;
    const sack = celticSack(view, city, view.me), spared = barbariansSpareMe(view);
    const others = held.length > mine ? 'Other armies keep the cities they hold.' : '';
    if (pooled) {
      const kept = mine && !sack ? 'Each army keeps its cities.' : others, lost = townsTurnBrief(fall, spared, !!kept);
      return [falls, kept, lost && `${lost}.`].filter(Boolean).join(' ');
    }
    const rest = townsTurn(fall, spared);
    const keep = sack ? '' : `You keep it${mine ? ` and the ${mine === 1 ? 'city' : `${mine} cities`} you occupy` : ''}`;
    const rich = rest && fall.camps && !spared ? 'Bigger cities become richer camps that hire more raiders.' : '';
    return [falls, keep || rest ? `${[keep, rest].filter(Boolean).join(', but ')}.` : '', rich, others].filter(Boolean).join(' ');
  }
  if (!city.last_city || !celticSack(view, city, view.me)) return null;
  const fallen = city.occupied_from ?? city.owner;
  const fate = barbariansSpareMe(view) ? 'turns barbarian, but leaves the Celts alone' : 'turns barbarian and raids the cities taken from them';
  return `Taking ${city.name} eliminates ${unmetPlayer(view, fallen) ? UNKNOWN_EMPIRE : withThe(ownerName(view, fallen))}. Their army ${fate}.`;
}

/** Occupation lock: an own city frozen until Peace, after its name, in the words core refuses its purchases with (`occupation::city_refusal`). Null when the city builds and buys. */
export function cityOccupiedLine(view: PlayerView, city: CityView): string | null {
  if (city.owner !== view.me || city.occupation_lock == null) return null;
  return `builds and buys nothing until Peace with ${withThe(ownerName(view, city.occupation_lock))}`;
}

/** Occupation lock: the name of the city a locked unit holds. */
export function occupiedCityName(view: PlayerView, unit: UnitView): string {
  return view.cities.find((c) => hexEq(c.pos, unit.pos))?.name ?? 'this city';
}

/** Until when a held unit stays, as core `occupation::held_until` words it: razing the city frees it too. */
function heldUntil(view: PlayerView, unit: UnitView, people: string): string {
  const city = view.cities.find((c) => hexEq(c.pos, unit.pos));
  return `until Peace with ${people}${city?.razing ? `, or until ${city.name} is destroyed` : ''}`;
}

/** Occupation lock: why a locked unit cannot leave, as core words its refusal (`occupation::refusal`); the refused click says this. Null when the unit is free. */
export function occupationRefusal(view: PlayerView, unit: UnitView): string | null {
  if (unit.occupation_lock == null) return null;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === unit.owner)?.faction);
  return `${name} is garrisoning ${occupiedCityName(view, unit)} and cannot leave ${heldUntil(view, unit, withThe(ownerName(view, unit.occupation_lock)))}`;
}

/** Occupation lock: why a locked unit cannot shoot or auto-fire, matching core `occupation::ranged_refusal`. Null when the unit is free. */
export function occupationRangedRefusal(view: PlayerView, unit: UnitView): string | null {
  if (unit.occupation_lock == null) return null;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === unit.owner)?.faction);
  return `${name} is garrisoning ${occupiedCityName(view, unit)}: no shooting ${heldUntil(view, unit, withThe(ownerName(view, unit.occupation_lock)))}`;
}

/** Occupation lock: toast notice shown when clicking a non-selectable occupation-locked unit on the map or in the Army section. */
export function occupationSelectionNotice(view: PlayerView, unit: UnitView): string | null {
  if (unit.occupation_lock == null) return null;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === unit.owner)?.faction);
  return `${name} is garrisoning ${occupiedCityName(view, unit)}: it cannot leave or shoot ${heldUntil(view, unit, withThe(ownerName(view, unit.occupation_lock)))}.`;
}

/** Occupation lock: the unit card's lead line, the map's lock mark and the tile card say the same thing: the unit is the city's garrison. Null when the unit is free. */
export function occupationLead(view: PlayerView, unit: UnitView): string | null {
  if (unit.occupation_lock == null) return null;
  return `Garrisoning ${occupiedCityName(view, unit)} ${heldUntil(view, unit, withThe(ownerName(view, unit.occupation_lock)))}.`;
}

/** Your soldier standing guard in an ally's city it freed. Null for any other unit, a teammate's city included: teammates come and go freely. */
export function guardLine(view: PlayerView, unit: UnitView): string | null {
  if (!unit.military || unit.owner !== view.me) return null;
  const city = allyCityAt(view, unit.pos);
  return city && `Guards ${city.name} until it leaves or ${withThe(ownerName(view, city.owner))} ${verbFor(ownerName(view, city.owner), 'replace')} it. Once out, it can't come back.`;
}

/** The muted line under the lead: the reason, and what the lock costs. */
export function occupationNote(view: PlayerView, unit: UnitView): string | null {
  if (unit.occupation_lock == null) return null;
  const by = ownerName(view, unit.occupation_lock);
  return `${occupiedCityName(view, unit)}'s people will not accept your rule while ${withThe(by)} still ${verbFor(by, 'fight')}. This unit cannot leave, shoot, or disband. If it falls, replace it by the end of movement or lose the city.`;
}

/** The tile card's line for a held unit, yours or a rival's (the lock follows from public facts, #2104). */
export function occupationTileLine(view: PlayerView, unit: UnitView): string | null {
  if (unit.occupation_lock == null) return null;
  // The city may be taken from an empire you haven't met.
  const by = unit.occupation_lock;
  const people = by === view.me ? 'you' : withThe(empireIfMet(view, by));
  return `Garrison of ${occupiedCityName(view, unit)} · held here ${heldUntil(view, unit, people)}`;
}

/**
 * The forecast card's warning when the attacker could be destroyed (G18): any chance of losing
 * it, including a nonzero chance that rounds down to 0%.
 */
export function attackerRisk(f: BattleForecast, unitName: string): string | null {
  if (f.ranged) return null;
  if (f.loss_chance <= 0) return null;
  return `Your ${unitName} will be destroyed.`;
}

/**
 * Walled cities fire back: the attacked city's shot at the attacker this turn, at a 100% roll, with
 * both strengths broken down. Null when the city can't fire at it (no Walls, out of range, 0 HP,
 * rule off).
 */
export function cityStrikeWarning(f: BattleForecast, cityName: string, unitName: string, fire?: number): { text: string; details: string; deadly: boolean } | null {
  const cs = f.city_strike;
  if (!cs) return null;
  const deadly = damage(cs.city_strength.total, cs.attacker_defense.total, 100) >= f.attacker_hp;
  return {
    text: `${cityName} will fire back: −${fire ?? Math.min(cs.damage, f.attacker_hp)} health to your ${unitName}${deadly ? ', which destroys it' : ''}. It fires at the unit with the least health in range.`,
    details: `The city fires with ${formatBreakdown(cs.city_strength)} against your ${formatBreakdown(cs.attacker_defense)}. It fires before anyone moves.`,
    deadly,
  };
}

/** What the attack really costs once a walled city's shot is counted (playtest-6 H1, pillar 5). */
export interface FireOutcome {
  /** Health the city's shot takes (combat has no roll since rules 103). */
  fire: number;
  /** Health lost in the attack itself, after the shot (0 for a ranged strike). */
  attack: number;
  /** Health the attacker ends the turn with. */
  hpAfter: number;
  win: number;
  loss: number;
  /** Damage to the defender's health (a city's, after its Walls bar took its share). */
  dealt: number;
  /** Damage to the city's Walls bar (0 without Walls). */
  walls: number;
  /** The attacker is destroyed. */
  canDie: boolean;
}

/** Sparta line infantry ignore wounds (core `combat::unit_attack_strength_for`). */

/**
 * The forecast with the attacked city's shot folded in. The city fires in the ranged phase, before
 * movement: a melee attacker then fights at its reduced HP (and wounded strength), so the odds are
 * recomputed over every city roll x attack roll x defence roll (41^3 outcomes, the core's integer
 * math). A ranged strike is planned from the same snapshot as the shot, so only its HP changes.
 * Null when the city does not fire.
 */
export function cityFireOutcome(f: BattleForecast, faction: Faction | undefined, kind: UnitKind): FireOutcome | null {
  if (!f.city_strike) return null;
  return JSON.parse(Game.combat_projection(JSON.stringify({ op: 'cityFireOutcome', forecast: f, faction, kind }))) as FireOutcome;
}

/**
 * Whom the city's shot goes to: the visible hostile military unit within two tiles with the lowest
 * (HP, id), as resolution picks it (core `forecast::city_strike_target`). Only your team's units are
 * counted: other empires' wars are not public, so a weaker third-party unit may still draw the shot.
 */
export function cityShotTarget(view: PlayerView, city: CityView): UnitView | null {
  if (!atWar(view, city.owner)) return null;
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  return view.units
    .filter((u) => u.military && u.hp > 0 && team.has(u.owner) && distance(u.pos, city.pos) >= 1 && distance(u.pos, city.pos) <= 2)
    .sort((a, b) => a.hp - b.hp || a.id - b.id)[0] ?? null;
}

/** A capture by this empire burns the city (core `battle.rs::capture_city`): the Celts sack every city they take, except one
 * they founded (it comes home) and an original capital (it cannot burn). The words then say "sack", never "capture". */
export function celticSack(view: PlayerView, city: Pick<CityView, 'founder' | 'original_capital' | 'occupied_from'>, captor: PlayerId): boolean {
  return !returnsHome(view, city, captor) && view.players.find((p) => p.id === captor)?.faction === 'Celts' && !view.rule_experiments?.faction_rules_off?.includes('celts_no_keep') && city.founder !== captor && !city.original_capital;
}

/**
 * The forecast headline for attacking a garrisoned city (core `combat::city_tile_defender`): who
 * takes the damage, and what a win does. Null when the target city has no visible garrison.
 */
export function garrisonHeadline(f: BattleForecast, view: PlayerView, cityName: string, ranged: boolean, air = false, sacks = false): string | null {
  const g = f.garrison;
  if (!g) return null;
  const name = itemName({ kind: 'Unit', unit: g.kind }, factionIfMet(view, g.owner));
  if (g.shielded) {
    // The short rule only: how a hit carries over is in the Guide, and the longer form pushed the card's foot off a 1000x600 window (#2539).
    return `${cityName} takes damage first, then its ${name} garrison.`
      // A ranged attacker's card says it can't capture once, in its foot (`cityEntryWarning`); twice also cut the card at 1000x600 (#2539).
      + (ranged ? '' : sacks ? ' A melee attacker sacks the city if the garrison falls.' : ' A melee attacker captures if the garrison falls.');
  }
  if (ranged) {
    const noun = air ? 'strike' : 'shot';
    return `${cityName} has fallen: this ${noun} hits its ${name} garrison (${g.hp} health).`;
  }
  return `${cityName} has fallen: you fight its ${name} garrison (${g.hp} health), and destroying it ${sacks ? 'sacks' : 'captures'} the city.`;
}

/** Whom the city goes back to. `freed`: your unit takes it for them; otherwise its garrison falls to a shot. */
export function liberationLine(view: PlayerView, city: string, to: PlayerId, freed = false): string {
  const who = to === view.me ? 'you' : withThe(empireIfMet(view, to));
  if (freed) return `You free ${city}. It returns to ${who}.`;
  return `${city} returns to ${who} unless a replacement arrives.`;
}

/** A city or its garrison before and after the whole fight (core `CityAssaultForecast`). */
export interface AssaultHealth { hp: number; after: number }

/**
 * The whole fight at an enemy city, in words (user, 2026-10-19, T187 Lugano): whether the city is captured this turn, from
 * core's pooled forecast. The health of the city and of the garrison inside it stand in the card's right-hand column, a bar
 * each (#5029). `cityShown`: that column has the city's health with these figures, so the block doesn't repeat it (#2539).
 */
export function assaultSummary(a: CityAssaultForecast, cityName: string, garrisonName: string | null, homecoming = false, sacked = false): { title: string; capture: string; captureTone: 'good' | 'bad' | 'plain' } {
  const g = a.garrison;
  const garrison = garrisonName ? `${garrisonName} garrison` : null;
  // A Celtic capture burns the city: the block says "sacked", as the headline above it does (#2180).
  const taken = sacked ? 'sacked' : 'captured';
  // Nothing about a garrison that takes no damage: its bar says so, and "survives" read as if something had hit it (#2696).
  const untouched = !!g && g.hp_after > 0 && g.hp_after === g.hp;
  const left = untouched ? '' : g && g.hp_after > 0
    ? `its ${garrison ?? 'garrison'} survives with ${g.hp_after} health`
    : a.city_hp_after > 0 ? `${cityName} keeps ${a.city_hp_after} health` : '';
  let capture: string;
  let captureTone: 'good' | 'bad' | 'plain';
  if (!a.can_capture) {
    capture = `A shot cannot ${sacked ? 'sack' : 'capture'} a city.${left ? ` After this turn ${left}.` : ''}`;
    captureTone = 'plain';
  } else if (a.capture_chance >= 100) {
    capture = homecoming ? `${cityName} is captured this turn, with its full population.` : `${cityName} is ${taken} this turn.`;
    captureTone = 'good';
  } else {
    capture = `${cityName} is not ${taken} this turn${left ? `: ${left}` : ''}.`;
    captureTone = 'bad';
  }
  const title = a.attacks > 1 ? `The whole fight at ${cityName}: ${a.attacks} attacks this turn` : `The whole fight at ${cityName}`;
  return { title, capture, captureTone };
}

/**
 * Each attack's share of a pooled assault (#2106), from core `CityAssaultForecast::shares`: what it takes off the Walls,
 * the city's health and the garrison, in resolution order (air and ranged before melee), so the attack that does the work
 * comes before the one that walks in. `label` names each attack ("This Spearman", "Bomber from Kyoto"); `name` is a unit's
 * plain name. Only a sole melee attacker is known to take the city. Even a unit that deals no damage can walk in. Empty for a lone attack.
 * `mayPass`: a teammate's strike could meet the Air Defence before this one.
 */
export function assaultShareLines(a: CityAssaultForecast, cityName: string, label: (share: AssaultShare) => string, name: (kind: UnitKind) => string, selected?: number, walls = 'Walls', mayPass: (share: AssaultShare) => boolean = () => false): string[] {
  const shares = a.shares ?? [];
  if (shares.length < 2) return [];
  const behind = a.garrison ? 'the garrison' : 'the defenders';
  const captured = a.can_capture && a.capture_chance >= 100;
  const melee = shares.filter(isMeleeShare);
  const dealt = (x: AssaultShare) => x.walls + x.city_hp + (x.defenders ?? 0) + (x.population ?? 0) > 0;
  const taker = captured && melee.length === 1 ? melee[0] : undefined;
  const ordered = [...shares.filter((x) => !isMeleeShare(x)), ...melee];
  const lines: string[] = [];
  const idle: AssaultShare[] = [];
  for (const x of ordered) {
    if (x.intercepted) { lines.push(`${label(x)}: ${mayPass(x) ? 'Air Defence may stop it' : 'stopped by Air Defence'}`); continue; }
    if (!dealt(x) && x !== taker) {
      if (!captured || !isMeleeShare(x)) idle.push(x);
      continue;
    }
    const parts = [
      x.walls > 0 ? `−${x.walls} ${walls}` : null,
      x.city_hp > 0 ? `−${x.city_hp} city health` : null,
      (x.defenders ?? 0) > 0 ? `−${x.defenders} health to ${behind}` : null,
      x.population ? `−${x.population} population` : null,
      x === taker ? 'takes the city' : null,
    ].filter((p): p is string => p !== null);
    lines.push(`${label(x)}: ${parts.join(', ')}`);
  }
  if (captured && melee.length > 1 && melee.some((x) => !dealt(x))) {
    lines.push(`One of your ${melee.length} melee units takes the city`);
  }
  if (idle.length) {
    const mine = idle.find((x) => x.unit === selected);
    const counts = new Map<UnitKind, number>();
    for (const x of idle) if (x !== mine) counts.set(x.kind, (counts.get(x.kind) ?? 0) + 1);
    const names = [...(mine ? [`this ${name(mine.kind)}`] : []), ...[...counts].map(([k, n]) => (n > 1 ? `${n} ${pluralUnit(name(k))}` : name(k)))];
    lines.push(`Not needed${captured ? `, ${cityName} falls first` : ''}: ${names.join(', ')}`);
  }
  return lines;
}

/** Eight-way compass word for where `from` lies seen from `to` ("north-west"), for naming an attack by where it comes from. */
export function compassFrom(to: Hex, from: Hex): string {
  const a = hexToPixel(to, 1);
  const b = hexToPixel(from, 1);
  const deg = (Math.atan2(-(b.y - a.y), b.x - a.x) * 180) / Math.PI;
  const words = ['east', 'north-east', 'north', 'north-west', 'west', 'south-west', 'south', 'south-east'];
  return words[((Math.round(deg / 45) % 8) + 8) % 8] ?? 'east';
}

/**
 * What the city's Walls do to this attack (core `WallsForecast`): the Walls bar takes the hit first, at half damage unless the attacking unit
 * has Siege. Industrial+ melee/ranged units and mechanised armour (Early Tank onward) have Siege built in at their own era tier; horse-mounted
 * units never have Siege. `siegeTier` is the viewer's own siege tier (core `data::siege_tier`, or 0 when the unit cannot equip Siege), so the
 * hint to buy Siege is shown only to a player who knows Mathematics and for an eligible unit. Null when the target has no Walls.
 */
/** The tech whose Siege reaches the next Walls level, keyed by the level bought Siege covers now. */
const NEXT_SIEGE_TECH: Record<number, string> = { 1: 'Machinery', 2: 'Metallurgy' };

export function wallsLine(f: BattleForecast, cityName: string, _unitLabel: string, siegeTier: number, dealt = 0, walls = 'Walls'): { text: string; tone: 'good' | 'plain' } | null {
  const w = f.walls;
  if (!w) return null;
  // `walls` is the owner's name for them ("Alpine Redoubt"); Walls are plural, a faction's single fort is not.
  const plural = walls === 'Walls';
  const them = plural ? 'them' : 'it';
  const level = wallLevelLabel(w.tier);
  const damage = w.percent >= 100 ? 'full damage' : `${w.percent}% damage`;
  // Bought Siege still short of these Walls: name the tech that covers the next level.
  const nextTech = !w.built_in && w.covered < w.tier ? NEXT_SIEGE_TECH[w.covered] : undefined;
  // The Walls bar (breakable Walls): what this hit takes off it, and the chance it breaks them.
  // The before → after sits in the defender's Walls row; this line says only whether the hit breaks them.
  // Combat is exact (rules 103), so the hit either breaks them or not.
  const bar = (w.max_hp ?? 0) > 0 && (w.break_chance ?? 0) >= 100 ? ` This hit breaks ${them}.` : '';
  // No tech hint once this hit breaks them: it would be a third sentence about Walls that are gone.
  const next = nextTech && !bar ? ` ${nextTech} reaches level ${wallLevelLabel(w.covered + 1)}.` : '';
  const siege = `${w.built_in ? 'built-in ' : ''}Siege`;
  if (w.covered > 0) return { text: w.percent >= 100
    ? `Level ${level} ${walls}: ${siege} does full damage to ${them}.${bar}`
    : `Level ${level} ${walls}: ${siege} does full damage only up to level ${wallLevelLabel(w.covered)}, so ${damage} to ${them}.${bar}${next}`, tone: w.percent >= 100 ? 'good' : 'plain' };
  // Aircraft carry no Siege, yet Walls never halve a strike (core `combat::wall_damage_percent`). A Biplane's own half damage is separate.
  if (w.percent >= 100) return { text: `${cityName}'s ${walls} ${plural ? "don't" : "doesn't"} halve air strikes.${bar}`, tone: 'plain' };
  const withSiege = w.percent > 0 && w.percent < 100 && dealt > 0 ? Math.round((dealt * 100) / w.percent) : 0;
  return {
    text: `Level ${level} ${walls} ${plural ? 'halve' : 'halves'} this hit${siegeTier > 0 && withSiege > 0 ? `: ${dealt} damage, or ${withSiege} with Siege` : ''}.${bar}`,
    tone: 'plain',
  };
}

/** What the forecast's win chance means for this target. */
export function forecastWinLabel(f: BattleForecast, city: boolean, ranged: boolean, attackerRanged: boolean): string {
  const captures = !ranged && !attackerRanged;
  if (f.garrison && !f.garrison.shielded) return captures ? 'kill the garrison, capture' : 'destroy the garrison';
  if (city) return captures && !f.garrison ? 'capture it' : 'drop it to 0 health';
  return 'destroy it';
}

/** Below this HP a unit next to enemies is flagged in This Turn (G18). */
const WOUNDED_HP = 50;

/**
 * Own military units below half HP that stand next to a visible military threat (barbarians are none to the Celts): flagged in
 * the This Turn dock so the player notices before an attack finishes them (G18).
 */
export function woundedNearEnemies(view: PlayerView): { unit: UnitView; text: string }[] {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  return view.units
    .filter((u) => u.owner === view.me && u.military && u.hp < WOUNDED_HP
      && view.units.some((e) => e.military && distance(e.pos, u.pos) === 1 && isThreat(view, e.owner)))
    .sort((a, b) => a.hp - b.hp || a.id - b.id)
    .map((unit) => ({ unit, text: `${itemName({ kind: 'Unit', unit: unit.kind }, faction)} is wounded next to enemies (${unit.hp} health)` }));
}

export const FORECAST_ASSUMPTIONS = 'Based on current queues, yields and positions. Pending orders, movement, combat and other empires’ production can change this forecast.';

export function disbandUnitLabel(view: PlayerView): string | null {
  const unit = view.economy.bankruptcy?.disband;
  if (!unit) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, faction);
  if (unit.city !== null) {
    const city = view.cities.find((c) => c.id === unit.city)?.name;
    return city ? `${name} (completing in ${city})` : `${name} (completing in a city)`;
  }
  const pos = (unit.unit !== null ? view.units.find((u) => u.id === unit.unit)?.pos : undefined) ?? unit.pos;
  const near = pos
    ? view.cities.filter((c) => c.owner === view.me)
        .map((c) => ({ c, at: distance(c.pos, pos) }))
        .sort((a, b) => a.at - b.at || a.c.id - b.c.id)[0]
    : undefined;
  if (!near) return name;
  if (near.at === 0) return `${name} in ${near.c.name}`;
  if (near.at <= 3) return `${name} near ${near.c.name}`;
  return `${name} (${near.at} tiles from ${near.c.name})`;
}

export function bankruptcyWarning(view: PlayerView): string | null {
  const forecast = view.economy.bankruptcy;
  if (!forecast || forecast.gold.total >= 0) return null;
  const unit = disbandUnitLabel(view);
  return `Next turn −${Math.abs(forecast.gold.total)} Gold: ${unit ? `${unit} will be disbanded` : 'your treasury resets to 0'}. Switch a city to a Gold project.`;
}

export function idleProductionWarning(detail: CityDetail | null): string | null {
  if (!detail || detail.producing || detail.resistance > 0 || !(detail.idle_production_waste > 0)) return null;
  return `${detail.idle_production_waste} Production will be wasted next turn (${detail.production_stored}/${detail.idle_production_cap} stored).`;
}

/**
 * What keeps a waiting queue's first item from starting, read from the view: the city can no longer
 * build it (core drops it when the turn ends), it is short of a strategic resource, or it is a unit
 * with no free tile (an aircraft: no hangar slot). Null when nothing does: core starts it by itself when the turn ends (#2045, #2051).
 * The view's own answer is from the start of the turn: `waitingBuild` asks after this turn's orders (#5098).
 */
export function queueHeadBlock(detail: CityDetail, head: ProductionItem): QueueBlock | null {
  const option = detail.options.find((o) => sameItem(o.item, head));
  if (!option) return { kind: 'gone' };
  if (option.resource_blocker) return { kind: 'resource', why: option.resource_blocker };
  return option.no_room ? { kind: 'room' } : null;
}
type QueueBlock = { kind: 'gone' | 'room' } | { kind: 'resource'; why: string };
/** The first build of a city with nothing under way, and what keeps it from starting when the turn ends. */
export interface WaitingBuild { item: ProductionItem; block: QueueBlock | null }

/**
 * The build that `city` looks at first when the turn ends, as this turn's orders leave it: a build that is bought has left the queue. Null
 * when it has one under way, or nothing waits. Every place that names a waiting build asks here, so they all name the same one (#5098).
 */
export function waitingBuild(view: PlayerView, city: CityView, spend: PendingSpend): WaitingBuild | null {
  const item = city.detail && city.owner === view.me ? spend.waitingQueue(city)[0] : undefined;
  if (!item) return null;
  const block = queueHeadBlock(cityAtTurnEnd(view, city, spend).detail!, item), start = spend.startAfterBuying(city, item);
  // A building bought this turn stands before the city looks at its queue. The view's answer about what needs one is older.
  if (!start || (block?.kind === 'resource' && (start === 'Never' || shortKind(block.why)))) return { item, block };
  if (start !== 'Ready') return { item, block: { kind: start === 'Never' ? 'gone' : 'room' } };
  const costs = itemCosts(view, item), why = spend.takenAtQueue(city.id, costs) ?? materialShortage(spend.atQueue(city.id), costs);
  return { item, block: why ? { kind: 'resource', why } : null };
}

/**
 * What a sale by hand does to queued builds: "If you sell 10 Iron, Sparta can’t start its Swordsman this turn." Null when each build that
 * starts when the turn ends still does. `orders`: this turn's, without the refused ones. A sale of the same material is the one being
 * changed, so it doesn't count; a purchase does, because it also pauses the rule that sells (#5136). Every sale form asks here.
 */
export function saleStopsBuilds(view: PlayerView, orders: readonly Order[], sale: HandOrder): string | null {
  const before = pendingSpend(view, orders.filter((o) => !(o.type === 'MarketSell' && o.kind === sale.kind))).starts();
  const still = [...pendingSpend(view, setHandOrder(orders, sale)).starts()], faction = view.players.find((p) => p.id === view.me)?.faction;
  const stopped = before.flatMap(({ city, item }) => {
    const at = still.findIndex((s) => s.city === city && sameItem(s.item, item));
    if (at >= 0) still.splice(at, 1);
    return at >= 0 ? [] : [{ city: view.cities.find((c) => c.id === city)!.name, build: itemName(item, faction) }];
  });
  if (!stopped.length) return null;
  const [first] = stopped, sell = `If you sell ${sale.amount} ${sale.kind},`;
  return stopped.length === 1 ? `${sell} ${first!.city} can’t start its ${first!.build} this turn.`
    : `${sell} these builds can’t start this turn: ${stopped.map((s) => `${s.build} in ${s.city}`).join(', ')}.`;
}

const STARTS_ITSELF = 'starts by itself when the turn ends.';
/** A queued build that nothing blocks is not a warning: it is drawn neutral, not red (#2051). */
export const startsItself = (warning: string): boolean => warning.endsWith(STARTS_ITSELF);
/**
 * Whether a waiting queue's first item starts, waits or is dropped, and what happens next.
 * Production meanwhile is held, up to a waiting item's cost, and joins whatever starts next.
 */
function waitingQueueText({ item: head, block }: WaitingBuild, detail: CityDetail, cityName: string, faction?: Faction): string {
  const name = itemName(head, faction);
  if (!block) return `${name} ${STARTS_ITSELF}`;
  // The view's figures are for the build that waited when the turn began. Once that is bought, nobody has worked them out for the next.
  const first = sameItem(head, detail.production_queue?.[0] ?? null);
  const wasted = first && detail.idle_production_waste > 0 ? `${detail.idle_production_waste} Production is wasted next turn.` : '';
  if (block.kind === 'gone') return `${cityName} can't build ${name}. Choose another build.${wasted && ` Otherwise ${wasted}`}`;
  const held = first ? `${detail.production_stored} ${costYield(faction ?? 'India')} is kept for it. Start something else to use it now.${wasted && ` Otherwise ${wasted}`}` : 'Start something else to build now.';
  if (block.kind === 'resource') return `${name} is waiting: ${block.why.replace(/\.$/, '')}. ${block.why.endsWith(SELL_LESS) ? '' : 'It starts by itself once the resource is there. '}${held}`;
  if (head.kind === 'Unit' && isAircraft(head.unit)) return `${name} is waiting: the hangar in ${cityName} is full. Move or disband an aircraft and it starts once there is room. ${held}`;
  return `${name} is waiting: no free tile in or beside ${cityName} for the new unit. Move a unit off a neighbouring tile and it starts once there is room. ${held}`;
}

/** A short tag for the first build of a waiting queue ("starts when the turn ends", "waiting for Iron", "waiting for room to appear"). */
export function waitingTag({ item: head, block }: WaitingBuild): string {
  if (!block) return 'starts when the turn ends';
  if (block.kind !== 'resource') return block.kind === 'gone' ? "can't be built"
    : head.kind === 'Unit' && isAircraft(head.unit) ? 'waiting for a hangar slot' : 'waiting for room to appear';
  if (/^Needs a working Factory\b/.test(block.why)) return 'waiting for a working Factory';
  const resource = shortKind(block.why);
  return resource ? `waiting for ${resource}` : 'waiting';
}

/** A queued replacement should not inherit the old item's stall or an idle warning. `spend`: what this turn's orders leave, where the caller has it. */
export function cityProductionWarning(standing: CityView, orders: Order[] = [], faction?: Faction, view?: PlayerView, spend?: PendingSpend): string | null {
  const city = view ? cityAfterTakeover(view, standing, orders) : standing;
  const detail = city.detail;
  if (!detail) return null;
  // A frozen or occupied city has nothing to choose: never ask for production it cannot start.
  if (city.occupation_lock != null || isOccupied(city)) return null;
  const producing = effectiveProduction(orders, city.id, detail.producing);
  if (!sameItem(producing, detail.producing) && (producing || detail.producing)) return null;
  if (!producing && detail.production_queue?.length && !orders.some((o) => o.type === 'SetProductionQueue' && o.city === city.id)) {
    const head = detail.production_queue[0]!, waiting = view ? waitingBuild(view, city, spend ?? pendingSpend(view, orders)) : { item: head, block: queueHeadBlock(detail, head) };
    // All that waited is bought: the city needs a build, but the view's waste counts on one still waiting.
    return waiting && waitingQueueText(waiting, detail, city.name, faction);
  }
  const stall = productionStallText(detail.production_stall, producing, faction);
  if (stall) return stall;
  // A governor or a colony picks at the end of the turn, so its empty slot is not waste.
  return (view && runsItself(view, city)) || movesThisTurn(orders, 'JoinProvince', city.id) ? null : idleProductionWarning(detail);
}

/** Bring the city wasting the most production to the front of the Choose production CTA. */
export function idleCitiesNeedingProduction(view: PlayerView, orders: Order[]): CityView[] {
  // While Egypt works on the Royal Tomb no city builds, so none asks for a build.
  if (tombOnAfterOrders(view, orders)) return [];
  // A city on its final raze turn burns at the turn boundary: it has nothing to build (8.9.29, turn 102 loop).
  // Multi-turn razes and cities with a queued Stop still produce, so only skip final-turn razes.
  return view.cities.map((c) => cityAfterTakeover(view, c, orders)).filter((c) => c.owner === view.me && c.detail && c.occupation_lock == null && !isOccupied(c) && !runsItself(view, c) && !movesThisTurn(orders, 'JoinProvince', c.id) && !isRazingFinalTurn(c, orders, tombOnAfterOrders(view, orders), view)
    && !effectiveProduction(orders, c.id, c.detail!.producing))
    .sort((a, b) => (b.detail?.idle_production_waste ?? 0) - (a.detail?.idle_production_waste ?? 0) || a.id - b.id);
}

/** How close a visible enemy soldier must be for the reinforcement note: one step to reach, one to strike. */
const REINFORCE_THREAT_RANGE = 3;

/**
 * Core "reinforcing your own city goes first" (user, 2026-10-04), as a forecast note on a move into
 * your own ungarrisoned city that a visible enemy could attack this turn: your unit arrives before
 * that attack and becomes the garrison it meets. Into your own garrisoned city, it supports it instead.
 * Null when the rule doesn't apply: an ally's city, or no enemy near.
 * `reachTurns`: the turn the drawn route arrives (1 = this turn). A later arrival promises nothing this turn:
 * the note gives the arrival for an empty city and stays silent for a garrisoned one.
 * `turnsShown`: the card already says the route's turn count, so a later arrival doesn't repeat it (#1651).
 */
export function reinforcementNote(view: PlayerView, unit: Pick<UnitView, 'owner' | 'military' | 'ranged' | 'kind' | 'pos'>, target: Hex, reachTurns?: number, turnsShown = false): string | null {
  if (!unit.military || unit.owner !== view.me) return null;
  const city = view.cities.find((c) => hexEq(c.pos, target) && c.owner === unit.owner);
  if (!city || hexEq(unit.pos, target)) return null;
  const threats = view.units.filter((u) => u.military && isThreat(view, u.owner) && distance(u.pos, target) <= REINFORCE_THREAT_RANGE);
  if (!threats.length) return null;
  const faction = view.players.find((p) => p.id === unit.owner)?.faction;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, faction);
  const held = view.units.filter((u) => u.military && hexEq(u.pos, target));
  if (held.length) {
    // Supported defence: a move into your own held city supports it instead (rules, combat "Supported defence").
    if (!held.some((u) => u.owner === unit.owner) || (reachTurns ?? 1) > 1) return null;
    // Even a one-turn march can arrive after an attack in an earlier round.
    if (distance(unit.pos, target) > 1) {
      return reachTurns === 1 ? `Your ${name} can support ${city.name} this turn if it gets beside the city in time for the attack.` : null;
    }
    return `Support ${city.name}: your ${name} stays beside it, shares its damage and fights back. The order ends after two turns without support.`;
  }
  // The garrison promise holds only for an arrival this turn (#1647).
  if ((reachTurns ?? 1) > 1) {
    return turnsShown ? `Your ${name} doesn't reach ${city.name} this turn. Until it does, the city has no garrison.`
      : `Your ${name} reaches ${city.name} in ${reachTurns} turns. Until then the city has no garrison.`;
  }
  // A line in the good style carries no caveat: a longer move folds the risk into one "unless" (#1651).
  return distance(unit.pos, target) > 1
    ? `Your ${name} reaches ${city.name} this turn and becomes its garrison, unless an enemy takes the city first.`
    : `If an enemy attacks ${city.name} this turn, your ${name} gets there first and becomes its garrison.`;
}

/**
 * A city you founded comes home with all its population when you retake it (core `battle.rs::capture_city`): say so,
 * or the player assumes the usual halving (#2105). False for any other city or attack.
 */
export function homecoming(city: { owner: number; founder?: number | null; freed_for?: number | null }, unit: Pick<UnitView, 'kind' | 'owner'>, shot = false): boolean {
  return !shot && attacksInMelee(unit.kind) && city.owner !== unit.owner && city.founder === unit.owner && city.freed_for == null;
}

/**
 * The homecoming as its own line, for when this attack does not take the city this turn. A capture this turn says it
 * inside the capture line instead (`assaultSummary`'s `homecoming`). Null for any other city or attack.
 */
export function homecomingLine(city: { name: string; owner: number; founder?: number | null; freed_for?: number | null }, unit: Pick<UnitView, 'kind' | 'owner'>, shot = false, capturedNow = false): string | null {
  if (capturedNow || !homecoming(city, unit, shot)) return null;
  return `If you take it, ${city.name} keeps its full population (you founded it).`;
}

/** `shot`: the forecast is for a shot, which never takes a city even from a unit that can charge (the Keshig). */
export function cityEntryWarning(unit: Pick<UnitView, 'kind'>, shot = false, sacks = false): string {
  if (sacks) {
    return attacksInMelee(unit.kind) ? 'To sack this city, your unit must survive and clear every enemy unit in it.'
      : "Only a melee unit can sack this city.";
  }
  if (shot && attacksInMelee(unit.kind)) return "A shot can't take a city. Charge it to capture it.";
  return !attacksInMelee(unit.kind) ? "Ranged units can't capture cities; move a melee unit in to take it."
    : 'To capture the city, your unit must survive and clear every enemy unit in it.';
}

/**
 * Rules 147 (core `forecast::BattleForecast::spill`): the strike kills the fallen city's garrison with damage
 * to spare, and the rest reaches the people. Board-game short.
 */
export function spillLine(b: BombardForecast, cityName: string): string {
  return `This strike kills the garrison and ${b.population_lost} population in ${cityName}: ${b.population - b.population_lost} left.`;
}

/**
 * The card for a bombarding hit (rules 141, core `forecast::BombardForecast`): what has no defence left is
 * hit: a city loses one population a hit, but never its last; an empty camp is destroyed at once. Board-game short: the Guide holds the rest.
 * `air`: an air strike lands at once; a ground shot still hits a unit that moves in first (core `HeldShot`).
 * `earlier` (bombard.ts `afterOrderedHits`): what your other attacks on the city already kill.
 */
export function bombardText(f: BattleForecast, cityName: string | null, air: boolean): { title: string; detail: string; note: string | null } | null {
  const b = f.bombard;
  if (!b) return null;
  if (b.camp) return { title: 'Destroys the camp', detail: 'Nobody guards it. No Gold: walk in instead to take the reward.', note: null };
  const name = cityName ?? 'the city';
  // A ground shot waits for movement, so a defender stepping in takes it; a strike lands before anyone moves.
  const note = air ? null : b.population_lost === 0 ? 'The shot does nothing unless an enemy unit moves in.' : 'A unit that moves in first takes the shot.';
  const earlier = b.earlier ?? 0;
  if (b.population_lost === 0 && earlier > 0) return { title: `Adds nothing at ${name}`, detail: 'Your other attacks already take it to 1 population. Move a melee unit in to take it.', note };
  if (b.population_lost === 0) return { title: `Can't hurt ${name}`, detail: "Ranged attacks can't kill its last population. Move a melee unit in to take it.", note };
  const killed = b.population_lost === 1 ? '1 population' : `${b.population_lost} population`;
  const left = b.population - earlier - b.population_lost;
  return { title: `Kills ${killed}`, detail: `${name} has ${b.population} population; it will have ${left}${earlier > 0 ? ' with your other attacks' : ''}.`, note };
}
