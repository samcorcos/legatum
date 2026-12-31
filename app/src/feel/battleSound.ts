// Which sounds a battle makes, and when: read off the same plan the map animates (map/combatFx.ts),
// so a volley is heard as it leaves the bow and a clash as the lines meet. Only weapons we have a
// recording for make a sound (docs/design/sound-sources.md). A shot from out of sight is heard only as it lands: its
// launch would tell what stands in the fog. Pure, so it is tested without audio.
import { INTERCEPT_BURSTS, INTERCEPT_FALL_MS, FIGHTER_CLIMB_MS, type CombatPlan } from '../map/combatFx';
import { launchSeen, planeSeen } from '../map/airFlights';
import type { PlayerView, UnitKind } from '../types';
import type { BattleCue, BattleSound } from './sound';

/** A turn with twenty fights is a wall of noise: a few sounds of each kind carry it. */
export const MAX_BATTLE_CUES = 10;
/**
 * What is kept when a turn has more to say than that, most consequential first (a razed city over a
 * fallen unit over a clash over a volley), with how many of each. Never the first ten by time: the
 * volleys open every turn and would leave the clash, the deaths and the collapse silent.
 */
export const CUE_QUOTA: [BattleSound, number][] = [
  ['collapse', MAX_BATTLE_CUES], ['death', 2], ['fall', 2], ['explosion', 2], ['airGuns', 3], ['clash', 2], ['gunshot', 2], ['cannon', 2], ['musket', 2], ['shellFire', 2], ['rocketLaunch', 2], ['aircraft', 2], ['jet', 2], ['drone', 1],
  ['siegeHit', 2], ['arrowHit', 2], ['bow', 2], ['siegeLaunch', 1], ['hooves', 1],
];
/** The same sound twice inside this window reads as one. */
export const CUE_MERGE_MS = 160;
const HOOVES_LEAD_MS = 450;
const AIRCRAFT_LEAD_MS = 1500;

/** The jets; every other craft is a propeller aircraft, as is a strike with no craft named (combatFx falls back to the Bomber). */
const JETS = new Set(['JetBomber', 'JetFighter', 'StealthBomber', 'StealthFighter']);

/** Units from before gunpowder fall with one set of cries; soldiers of the gunpowder age and later with another. */
/** Machines and their crews: they are destroyed with a blast, not a cry. */
const MACHINES = new Set<UnitKind>(['Tank', 'EarlyTank', 'MainBattleTank', 'AutonomousArmour', 'HunterKiller', 'MechanisedInfantry', 'Artillery', 'Howitzer', 'RocketArtillery',
  'CombatDrone', 'Biplane', 'Fighter', 'Bomber', 'JetFighter', 'JetBomber', 'StealthFighter', 'StealthBomber']);
const OLD_WORLD = new Set<UnitKind>(['Scout', 'Spearman', 'Archer', 'Pikeman', 'Crossbowman', 'Horseman', 'Knight', 'Phalangite', 'CompositeArcher', 'Cataphract']);

/** The sounds of a plan for the seat whose `view` (after the turn) it was built from. */
export function battleSoundCues(plan: CombatPlan | null | undefined, view: PlayerView | null | undefined): BattleCue[] {
  if (!plan || !view) return [];
  const all: BattleCue[] = [];
  const add = (t: number, sound: BattleSound, seed: number) => all.push({ t: Math.max(0, Math.round(t)), sound, seed });
  for (const s of plan.shots) {
    const loosed = (t: number, sound: BattleSound) => { if (launchSeen(plan, view, s)) add(t, sound, s.seed); };
    if (s.kind === 'arrows' || s.kind === 'bolts') {
      loosed(s.launch, 'bow');
      if (s.hit) add(s.launch + s.flight, 'arrowHit', s.seed);
    } else if (s.kind === 'stone') {
      loosed(s.launch, 'siegeLaunch');
      add(s.launch + s.flight, 'siegeHit', s.seed);
    } else if (s.kind === 'shot') loosed(s.launch, 'musket');
    else if (s.kind === 'drone') {
      loosed(s.launch, 'drone');
      add(s.launch + s.flight, 'explosion', s.seed);
    } else if (s.kind === 'ball') {
      loosed(s.launch, 'cannon');
      if (s.fieldCannon && s.hit) add(s.launch + s.flight, 'siegeHit', s.seed);
    } else if (s.kind === 'shell') {
      loosed(s.launch, 'shellFire');
      add(s.launch + s.flight, 'explosion', s.seed);
    } else if (s.kind === 'rocket') {
      loosed(s.launch, 'rocketLaunch');
      add(s.launch + s.flight, 'explosion', s.seed);
    } else if (s.kind === 'bombs') {
      // An aircraft is heard on its way in, a propeller one and a jet each by its own recording; the bombs when they land.
      loosed(s.launch - AIRCRAFT_LEAD_MS, s.craft && JETS.has(s.craft) ? 'jet' : 'aircraft');
      add(s.launch + s.flight, 'explosion', s.seed);
    }
  }
  // An interception is heard as aircraft, never as a melee: the striker's engine on its way in, the Fighter's as it
  // climbs to meet it (or the Air Defence's guns), bursts of machine-gun fire, and a blast where a shot-down one lands.
  for (const x of plan.intercepts ?? []) {
    const engine = (craft: string) => (JETS.has(craft) ? 'jet' : 'aircraft');
    if (planeSeen(plan, view, x, 'striker', x.tMeet)) add(x.t0, engine(x.striker), x.seed);
    if (x.fighter) { if (planeSeen(plan, view, x, 'fighter', x.tMeet)) add(x.tMeet - FIGHTER_CLIMB_MS, engine(x.fighter), x.seed + 1); }
    else add(x.tMeet - 120, 'shellFire', x.seed + 1);
    // A Fighter's guns are heard while it is in sight, as its tracers are seen; the Air Defence's are those of a city the report names.
    INTERCEPT_BURSTS.forEach((b, i) => { if (!x.fighter || planeSeen(plan, view, x, 'fighter', x.tMeet + b)) add(x.tMeet + b, 'airGuns', x.seed + i); });
    if (x.strikerDown || x.fighterDown) add(x.tOut + INTERCEPT_FALL_MS, 'explosion', x.seed);
  }
  for (const c of plan.clashes) {
    if (c.armour) { add(c.t, 'shellFire', c.seed); continue; }
    if (c.mounted) add(c.t - HOOVES_LEAD_MS, 'hooves', c.seed);
    if (c.guns) { add(c.t, c.rifles ? 'gunshot' : 'musket', c.seed); continue; }
    add(c.t, 'clash', c.seed);
  }
  for (const d of plan.deaths) {
    if (d.unit.kind === 'Settler') continue;
    add(d.t, OLD_WORLD.has(d.unit.kind) ? 'death' : MACHINES.has(d.unit.kind) ? 'explosion' : 'fall', d.seed);
  }
  for (const c of plan.captures) if (c.razed) add(c.t, 'collapse', c.city);
  all.sort((a, b) => a.t - b.t);
  const last = new Map<BattleSound, number>();
  const distinct = all.filter((cue) => {
    const prev = last.get(cue.sound);
    if (prev != null && cue.t - prev < CUE_MERGE_MS) return false;
    last.set(cue.sound, cue.t);
    return true;
  });
  const kept = CUE_QUOTA.flatMap(([sound, most]) => distinct.filter((c) => c.sound === sound).slice(0, most)).slice(0, MAX_BATTLE_CUES);
  return kept.sort((a, b) => a.t - b.t);
}
