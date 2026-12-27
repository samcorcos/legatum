//! What the native screens let the player hear and feel (`docs/design/haptics.md`): which sound and buzz each part of
//! a resolved turn gives (`app/src/feel/turnFeedback.ts`, with the stings of `app/src/celebrate/feedback.ts`), the
//! sounds of its fights against the map's own clock (`battleSound.ts`), what a request did to the plan, and the land
//! or sea under the view (`map/useLandSound.ts`). Swift only plays what this names.
//!
//! Everything is read from the player's own report of the turn, already cut to what their team could see, and from
//! their own view, so nothing out of sight is ever heard.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use legatum_client::combat_fx::{
    CombatPlan, FIGHTER_CLIMB_MS, INTERCEPT_BURSTS, INTERCEPT_FALL_MS, ShotKind,
};
use legatum_core::data::is_great_work;
use legatum_core::diplomacy::{RelationState, TreatyKind};
use legatum_core::events::{Attacker, Defender, RuinReward};
use legatum_core::orders::{Action, Order};
use legatum_core::view::PlayerView;
use legatum_core::{Event, Faction, Hex, PlayerId, ProductionItem, Terrain, UnitKind};
use serde::{Deserialize, Serialize};

use crate::moments::Moment;

/// The audio manifest the web plays from too: which file each sound is.
#[derive(Deserialize)]
struct Entry {
    file: String,
    events: Vec<String>,
    gain: Option<f64>,
}

fn manifest() -> &'static [Entry] {
    static MANIFEST: OnceLock<Vec<Entry>> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        serde_json::from_str(include_str!("../../../app/public/audio/manifest.json"))
            .unwrap_or_default()
    })
}

// ---- A resolved turn ----

/// One beat of a turn's feedback: the haptic pattern `feel` (`docs/design/haptics.md`) with the sound `sound`, an event
/// name in the manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TurnSound {
    pub feel: &'static str,
    pub sound: &'static str,
    /// False when a game moment of this turn tells it: the moment buzzes as it comes on screen, and nothing is felt
    /// twice.
    pub buzz: bool,
}

/// At most this many beats a turn: the most consequential.
const MAX_BEATS: usize = 4;

/// How consequential each beat is (`priority` in `turnFeedback.ts`).
fn weight(feel: &str) -> u32 {
    match feel {
        "buildingComplete" => 10,
        "vpGained" => 20,
        "battleWon" => 30,
        "techComplete" => 40,
        "discovery" => 44,
        "cityFounded" => 45,
        "warning" => 50,
        "vpLost" => 60,
        "battleLost" => 70,
        "greatWork" => 80,
        "cityCaptured" => 85,
        "cityLost" => 90,
        "warDeclared" => 95,
        "eliminated" => 100,
        "victory" | "defeat" => 110,
        _ => 0,
    }
}

/// The feedback of a resolved turn, in the order it is played: `events` are the player's own report, `before` their view
/// as they planned it (None: not known), `after` the new one, `moments` the game moments the turn brings.
pub fn turn_sounds(
    events: &[Event],
    before: Option<&PlayerView>,
    after: &PlayerView,
    moments: &[Moment],
) -> Vec<TurnSound> {
    let stings = stings(events, before, after);
    beats(events, before, after)
        .into_iter()
        .map(|feel| TurnSound {
            feel,
            sound: stings.get(feel).map_or(feel, |t| t.sound()),
            buzz: !moments.iter().any(|m| told_by(feel, m)),
        })
        .collect()
}

/// A turn watched in AI-vs-AI observer mode (`app/src/store.ts` `applyTurn` with `obs.active`): `events` are the
/// chosen perspective's events (all of them for God view, or one empire's fog-filtered report), `before` and `after`
/// its views. Observer mode shows no celebration moment cards, so each beat keeps its own sound and haptic.
pub fn observer_turn(
    events: &[Event],
    before: Option<&PlayerView>,
    after: &PlayerView,
) -> Vec<TurnSound> {
    beats(events, before, after)
        .into_iter()
        .map(|feel| TurnSound {
            feel,
            sound: feel,
            buzz: true,
        })
        .collect()
}

/// A turn watched once the player's empire is out: the view may be any empire's, so only the new turn and the game's end
/// (as `seat_view`, the view from the player's own seat, has it) are theirs.
pub fn watched_turn(events: &[Event], seat_view: &PlayerView) -> Vec<TurnSound> {
    let mut calls = Vec::new();
    if !seat_view.finished {
        calls.push("turnResolved");
    }
    calls.extend(events.iter().find_map(|e| outcome(e, seat_view)));
    calls
        .into_iter()
        .map(|feel| TurnSound {
            feel,
            sound: feel,
            buzz: feel == "turnResolved",
        })
        .collect()
}

fn outcome(e: &Event, view: &PlayerView) -> Option<&'static str> {
    match e {
        Event::GameWon { team, .. } if *team == view.team => Some("victory"),
        Event::GameWon { .. } => Some("defeat"),
        _ => None,
    }
}

/// Whether moment `m` tells beat `feel`, with a buzz of its own (`momentFeel` in NativeMoments.swift).
fn told_by(feel: &str, m: &Moment) -> bool {
    match feel {
        "techComplete" => matches!(m.kind, "era" | "tech"),
        "greatWork" => matches!(m.kind, "wonder" | "vp") || (m.kind == "hold" && m.tone == "good"),
        "cityLost" => m.kind == "city_lost",
        "vpLost" => m.kind == "wonder_lost",
        "warDeclared" => {
            matches!(m.kind, "war" | "ally_war") || (m.kind == "hold" && m.tone != "good")
        }
        "eliminated" => m.kind == "fallen",
        "victory" | "defeat" => m.kind == feel,
        _ => false,
    }
}

/// `feedbackForTurn`: what happened to the player, each once, the [`MAX_BEATS`] that matter most in the order told.
fn beats(events: &[Event], before: Option<&PlayerView>, after: &PlayerView) -> Vec<&'static str> {
    let mut calls = Vec::new();
    if !after.finished {
        calls.push("turnResolved");
    }
    let known = before.map(warnings).unwrap_or_default();
    for call in events.iter().flat_map(|e| calls_of(e, after, &known)) {
        if !calls.contains(&call) {
            calls.push(call);
        }
    }
    if !calls.contains(&"warning") && warnings(after).iter().any(|w| !known.contains(w)) {
        calls.push("warning");
    }
    let mut ranked: Vec<usize> = (0..calls.len()).collect();
    ranked.sort_by_key(|&i| std::cmp::Reverse(weight(calls[i])));
    ranked.truncate(MAX_BEATS);
    ranked.sort_unstable();
    ranked.into_iter().map(|i| calls[i]).collect()
}

fn calls_of(e: &Event, view: &PlayerView, known: &[Warning]) -> Vec<&'static str> {
    let me = view.me;
    let one = |yes: bool, call: &'static str| yes.then_some(call);
    let call = match e {
        Event::Battle {
            attacker,
            attacker_owner,
            defender,
            damage_to_attacker,
            damage_to_defender,
            attacker_hp_after,
            defender_hp_after,
            ..
        } => {
            // A city's routine shot only counts when it destroys the unit.
            let struck = *attacker_owner == me
                && *attacker_hp_after > 0
                && (*defender_hp_after <= 0
                    || (*damage_to_attacker == 0 && matches!(attacker, Attacker::Unit(_))));
            let held = matches!(defender, Defender::Unit { owner, .. } if *owner == me)
                && *defender_hp_after > 0
                && (*attacker_hp_after <= 0 || *damage_to_defender == 0);
            one(struck || held, "battleWon")
        }
        Event::UnitDestroyed { owner, .. } => one(*owner == me, "battleLost"),
        Event::RuinExplored { owner, .. } => one(*owner == me, "discovery"),
        Event::CityFounded { owner, .. } => one(*owner == me, "cityFounded"),
        Event::CityCaptured { from, to, .. } => {
            one(*to == me, "cityCaptured").or(one(*from == me, "cityLost"))
        }
        Event::TechResearched { player, .. } | Event::EraEntered { player, .. } => {
            one(*player == me, "techComplete")
        }
        Event::ProductionCompleted {
            owner,
            item: ProductionItem::Building { building } | ProductionItem::Wonder { building, .. },
            ..
        } if *owner == me => Some(if is_great_work(*building) {
            "greatWork"
        } else {
            "buildingComplete"
        }),
        Event::EraObjectiveScored { player, .. } => one(*player == me, "greatWork"),
        Event::MissionCompleted { player, again, .. } if *player == me => {
            Some(if *again { "vpGained" } else { "greatWork" })
        }
        Event::MissionLost { player, vp, .. } => one(*player == me && *vp > 0, "vpLost"),
        Event::FactionGoalCompleted {
            player, vp, again, ..
        }
        | Event::GreatWorkCompleted {
            player, vp, again, ..
        } if *player == me && *vp > 0 => Some(if *again { "vpGained" } else { "greatWork" }),
        Event::FactionGoalLost { player, .. } | Event::GreatWorkLost { player, .. } => {
            one(*player == me, "vpLost")
        }
        Event::CityStarved { city, owner, .. } => one(
            *owner == me && !known.contains(&Warning::Starving(city.0)),
            "warning",
        ),
        // Another empire declared war on the player's team.
        Event::WarDeclared { relation: r } => one(
            (r.a == view.team || r.b == view.team) && !r.declarers.contains(&view.team),
            "warDeclared",
        ),
        // Everyone is told: your own hold is a triumph, a rival's the same alarm as a war on you.
        Event::VictoryHoldStarted { team, .. } => Some(if *team == view.team {
            "greatWork"
        } else {
            "warDeclared"
        }),
        // A broken hold hurts that team and its allies, and relieves everyone else.
        Event::VictoryHoldBroken { team, .. } => {
            let allied = view.diplomacy.relations.iter().any(|r| {
                r.state == RelationState::Alliance
                    && ((r.a == view.team && r.b == *team) || (r.b == view.team && r.a == *team))
            });
            Some(if *team == view.team || allied {
                "vpLost"
            } else {
                "vpGained"
            })
        }
        // A treaty took effect for the player's team.
        Event::ProposalAccepted { proposal: p, .. } => {
            one(p.from == view.team || p.to == view.team, "vpGained")
        }
        Event::PlayerEliminated { player, .. } => one(*player == me, "eliminated"),
        Event::GameWon { .. } => outcome(e, view),
        _ => None,
    };
    call.into_iter().collect()
}

/// What the player should hear about once, when it first shows in their view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Warning {
    Bankruptcy,
    Starving(u32),
    EnemyAt(u32),
}

fn warnings(view: &PlayerView) -> Vec<Warning> {
    let me = view.me;
    if view.finished || view.players.iter().any(|p| p.id == me && !p.alive) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let bankrupt = view.economy.bankruptcy.as_ref();
    if bankrupt.is_some_and(|b| b.disband.is_some() && b.gold.total < 0) {
        out.push(Warning::Bankruptcy);
    }
    // Barbarians never attack the Celts, so they are no warning to them.
    let spared = view.barbarians_spare_me();
    let enemy = |owner: PlayerId| {
        if owner == PlayerId::BARBARIAN {
            !spared
        } else {
            view.players
                .iter()
                .any(|p| p.id == owner && p.team != view.team)
        }
    };
    for city in view.cities.iter().filter(|c| c.owner == me) {
        let food = city.detail.as_ref().map(|d| d.yields.total.food);
        if food.is_some_and(|f| f < city.population * 2) {
            out.push(Warning::Starving(city.id.0));
        }
        if view
            .units
            .iter()
            .any(|u| enemy(u.owner) && u.pos.distance(city.pos) == 1)
        {
            out.push(Warning::EnemyAt(city.id.0));
        }
    }
    out
}

/// How big a card the web gives an event (`Tier` in `moments.ts`): its sting takes the beat's own sound's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Minor,
    Notable,
    Major,
    Legendary,
}

impl Tier {
    fn sound(self) -> &'static str {
        match self {
            Tier::Minor => "sting.minor",
            Tier::Notable => "sting.notable",
            Tier::Major => "sting.major",
            Tier::Legendary => "fanfare.legendary",
        }
    }
}

/// `soundHooksForMoments` over `momentsForTurn`: the biggest sting each beat takes. Only the player's own gains have one:
/// a loss keeps its own sound, and a teammate's news has none.
fn stings(
    events: &[Event],
    before: Option<&PlayerView>,
    after: &PlayerView,
) -> BTreeMap<&'static str, Tier> {
    let me = after.me;
    let mut out: BTreeMap<&'static str, Tier> = BTreeMap::new();
    let counted = before.unwrap_or(after);
    let mut cities = counted
        .players
        .iter()
        .find(|p| p.id == me)
        .map_or(0, |p| p.cities);
    for e in events {
        let sting = match e {
            Event::WonderDiscovered { owner, .. } if *owner == me => {
                Some(("discovery", Tier::Major))
            }
            Event::RuinExplored { owner, reward, .. } if *owner == me => {
                let big = match reward {
                    RuinReward::Gold { affordable, .. } => affordable.is_some(),
                    RuinReward::Science { research, .. } => {
                        research.as_ref().is_some_and(|r| r.completes)
                    }
                    RuinReward::Population { .. } | RuinReward::FreeScout { .. } => true,
                };
                Some(("discovery", if big { Tier::Major } else { Tier::Notable }))
            }
            Event::TechResearched { player, .. } if *player == me => {
                Some(("techComplete", Tier::Major))
            }
            Event::EraEntered { player, .. } if *player == me => {
                Some(("techComplete", Tier::Legendary))
            }
            Event::CityFounded { owner, .. } if *owner == me => {
                cities += 1;
                let first = cities == 1;
                Some((
                    "cityFounded",
                    if first { Tier::Major } else { Tier::Notable },
                ))
            }
            Event::CityCaptured { city, from, to, .. } if *to == me => {
                capture_sting(events, after, *city, *from).map(|t| ("cityCaptured", t))
            }
            Event::ProductionCompleted { owner, item, .. } if *owner == me => match item {
                ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
                    Some(if is_great_work(*building) {
                        ("greatWork", Tier::Legendary)
                    } else {
                        ("buildingComplete", Tier::Minor)
                    })
                }
                ProductionItem::Unit { unit } if legatum_core::data::is_aircraft(*unit) => {
                    Some(("buildingComplete", Tier::Notable))
                }
                _ => None,
            },
            Event::EraObjectiveScored { player, .. } if *player == me => {
                Some(("greatWork", Tier::Major))
            }
            // Your living unit or aircraft earning its name: the great-work lift, voiced by the major sting
            // (`app/src/celebrate/naming.ts` and `app/src/celebrate/feedback.ts`).
            Event::UnitNamed { unit, owner, .. }
                if *owner == me
                    && (after.units.iter().any(|u| u.id == *unit && u.owner == me)
                        || after
                            .aircraft
                            .iter()
                            .any(|a| a.id == *unit && a.owner == me)) =>
            {
                Some(("greatWork", Tier::Major))
            }
            Event::FactionGoalCompleted {
                player,
                faction,
                again,
                ..
            } if *player == me => {
                let taken = match faction {
                    // The Colonia and the Royal Tomb stand in a city, and are taken with it.
                    Faction::Rome | Faction::Egypt => events
                        .iter()
                        .any(|x| matches!(x, Event::CityCaptured { to, .. } if *to == me)),
                    Faction::Mongols => {
                        *again
                            || events.iter().any(|x| {
                                matches!(x, Event::FactionGoalLost { faction: f, .. } if f == faction)
                            })
                    }
                    _ => *again,
                };
                Some((
                    "greatWork",
                    if taken { Tier::Major } else { Tier::Legendary },
                ))
            }
            Event::ProposalAccepted { proposal: p, .. }
                if p.from == after.team || p.to == after.team =>
            {
                Some((
                    "vpGained",
                    if p.kind == TreatyKind::Alliance {
                        Tier::Major
                    } else {
                        Tier::Notable
                    },
                ))
            }
            _ => None,
        };
        if let Some((feel, tier)) = sting {
            let best = out.entry(feel).or_insert(tier);
            *best = tier.max(*best);
        }
    }
    out
}

/// The sting of a city the player took; None when another card tells it (a capital's points, a station, a goal city), so
/// the capture keeps its own sound.
fn capture_sting(
    events: &[Event],
    after: &PlayerView,
    city: legatum_core::CityId,
    from: PlayerId,
) -> Option<Tier> {
    let me = after.me;
    let goal_city = after
        .colonias
        .iter()
        .chain(&after.royal_tombs)
        .any(|g| g.city == city);
    let told = events.iter().any(|x| match x {
        Event::CapitalTaken { capital, .. } => *capital == city,
        Event::CapitalFell {
            capital, cities, ..
        } => *capital == city || cities.contains(&city),
        Event::FactionGoalCompleted {
            player, faction, ..
        } => goal_city && *player == me && matches!(faction, Faction::Rome | Faction::Egypt),
        _ => false,
    });
    if told || after.courier_halls.iter().any(|h| h.city == city) {
        return None;
    }
    if after
        .players
        .iter()
        .any(|p| p.id == from && p.team == after.team)
    {
        return None;
    }
    // Your own world wonder, back with its city.
    let regained = events.iter().any(|x| match x {
        Event::GreatWorkCompleted {
            player,
            building,
            again: true,
            ..
        } => {
            *player == me
                && after.tiles.iter().any(|t| {
                    t.landmark
                        .as_ref()
                        .is_some_and(|l| l.city == city && l.building == *building)
                })
        }
        _ => false,
    });
    Some(if regained {
        Tier::Legendary
    } else {
        Tier::Major
    })
}

// ---- An order ----

/// The feedback of a request that changed the plan: what the firmest changed order calls for on the web. None when the
/// plan stands. (An attack by moving is told apart by its preview, `Feel.after`.)
pub fn order_feel(before: &[Order], after: &[Order]) -> Option<&'static str> {
    let given = after.iter().filter(|o| !before.contains(o));
    let dropped = before.iter().filter(|o| !after.contains(o));
    given
        .map(|o| (o, true))
        .chain(dropped.map(|o| (o, false)))
        .map(|(o, given)| match o {
            // Taking an attack back is no strike.
            Order::RangedAttack { .. } | Order::AirStrike { .. } if given => (3, "commitAttack"),
            Order::BuyItem { .. } | Order::BuyTile { .. } => (2, "purchase"),
            Order::SetProduction { .. }
            | Order::SetProductionQueue { .. }
            | Order::SetResearch { .. }
            | Order::SetResearchQueue { .. }
            | Order::SetResearchGoal { .. }
            | Order::SetScienceConversion { .. }
            | Order::ProposeTreaty { .. }
            | Order::WithdrawProposal { .. }
            | Order::Coalition { .. }
            | Order::GiveGold { .. }
            | Order::Action {
                action: Action::ChooseFreeTechs { .. },
            } => (1, "queue"),
            _ => (0, "commit"),
        })
        .max_by_key(|(rank, _)| *rank)
        .map(|(_, feel)| feel)
}

// ---- The fights on the map ----

/// A turn with twenty fights is a wall of noise: this many sounds carry it.
const MAX_BATTLE_CUES: usize = 10;
/// The same sound twice inside this window (ms) reads as one.
const CUE_MERGE_MS: f64 = 160.0;
const HOOVES_LEAD_MS: f64 = 450.0;
const AIRCRAFT_LEAD_MS: f64 = 1500.0;
/// A sound this late (ms) still plays at once.
const LATE_MS: f64 = 50.0;

/// What a crowded turn keeps, most consequential first, with how many of each (`CUE_QUOTA`).
const CUE_QUOTA: [(&str, usize); 19] = [
    ("collapse", MAX_BATTLE_CUES),
    ("death", 2),
    ("fall", 2),
    ("explosion", 2),
    ("airGuns", 3),
    ("clash", 2),
    ("gunshot", 2),
    ("cannon", 2),
    ("musket", 2),
    ("shellFire", 2),
    ("rocketLaunch", 2),
    ("aircraft", 2),
    ("jet", 2),
    ("drone", 1),
    ("siegeHit", 2),
    ("arrowHit", 2),
    ("bow", 2),
    ("siegeLaunch", 1),
    ("hooves", 1),
];

/// A battle sound: ms into the fights, and the seed that picks its take.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cue {
    t: f64,
    sound: &'static str,
    seed: i64,
}

fn engine(craft: Option<UnitKind>) -> &'static str {
    use UnitKind::*;
    match craft {
        Some(JetBomber | JetFighter | StealthBomber | StealthFighter) => "jet",
        _ => "aircraft",
    }
}

/// How a unit is heard to fall: a cry from before gunpowder, another set from later soldiers, a blast for a machine.
fn fall(kind: UnitKind) -> Option<&'static str> {
    use UnitKind::*;
    Some(match kind {
        Settler => return None,
        Scout | Spearman | Archer | Pikeman | Crossbowman | Horseman | Knight | Phalangite
        | CompositeArcher | Cataphract => "death",
        Tank | EarlyTank | MainBattleTank | AutonomousArmour | HunterKiller
        | MechanisedInfantry | Artillery | Howitzer | RocketArtillery | CombatDrone | Biplane
        | Fighter | Bomber | JetFighter | JetBomber | StealthFighter | StealthBomber => "explosion",
        _ => "fall",
    })
}

/// `battleSoundCues`: read off the plan the map draws, so a volley is heard as it leaves the bow and a clash as the lines
/// meet.
fn battle_cues(plan: &CombatPlan) -> Vec<Cue> {
    let mut all: Vec<Cue> = Vec::new();
    let mut add = |t: f64, sound: &'static str, seed: i64| {
        all.push(Cue {
            t: t.round().max(0.0),
            sound,
            seed,
        })
    };
    for s in &plan.shots {
        let lands = s.launch + s.flight;
        match s.kind {
            ShotKind::Arrows | ShotKind::Bolts => {
                add(s.launch, "bow", s.seed);
                if s.hit {
                    add(lands, "arrowHit", s.seed);
                }
            }
            ShotKind::Stone => {
                add(s.launch, "siegeLaunch", s.seed);
                add(lands, "siegeHit", s.seed);
            }
            ShotKind::Shot => add(s.launch, "musket", s.seed),
            ShotKind::Ball => add(s.launch, "cannon", s.seed),
            ShotKind::Drone | ShotKind::Shell | ShotKind::Rocket | ShotKind::Bombs => {
                match s.kind {
                    ShotKind::Drone => add(s.launch, "drone", s.seed),
                    ShotKind::Shell => add(s.launch, "shellFire", s.seed),
                    ShotKind::Rocket => add(s.launch, "rocketLaunch", s.seed),
                    // An aircraft is heard on its way in.
                    _ => add(s.launch - AIRCRAFT_LEAD_MS, engine(s.craft), s.seed),
                }
                add(lands, "explosion", s.seed);
            }
        }
    }
    // A strike met in the air: both engines (or the Air Defence's guns), the bursts, and a blast where one comes down.
    for x in &plan.intercepts {
        add(x.t0, engine(Some(x.striker)), x.seed);
        match x.fighter {
            Some(f) => add(x.t_meet - FIGHTER_CLIMB_MS, engine(Some(f)), x.seed + 1),
            None => add(x.t_meet - 120.0, "shellFire", x.seed + 1),
        }
        for (i, burst) in INTERCEPT_BURSTS.into_iter().enumerate() {
            add(x.t_meet + burst, "airGuns", x.seed + i as i64);
        }
        if x.striker_down || x.fighter_down {
            add(x.t_out + INTERCEPT_FALL_MS, "explosion", x.seed);
        }
    }
    for c in &plan.clashes {
        if c.armour {
            add(c.t, "shellFire", c.seed);
            continue;
        }
        if c.mounted {
            add(c.t - HOOVES_LEAD_MS, "hooves", c.seed);
        }
        let blow = match (c.guns, c.rifles) {
            (true, true) => "gunshot",
            (true, false) => "musket",
            _ => "clash",
        };
        add(c.t, blow, c.seed);
    }
    for d in &plan.deaths {
        if let Some(sound) = fall(d.unit.kind) {
            add(d.t, sound, d.seed);
        }
    }
    for c in plan.captures.iter().filter(|c| c.razed) {
        add(c.t, "collapse", i64::from(c.city.0));
    }
    all.sort_by(|a, b| a.t.total_cmp(&b.t));
    let mut last: BTreeMap<&str, f64> = BTreeMap::new();
    all.retain(|c| {
        let merged = last
            .get(c.sound)
            .is_some_and(|before| c.t - before < CUE_MERGE_MS);
        if !merged {
            last.insert(c.sound, c.t);
        }
        !merged
    });
    let mut kept: Vec<Cue> = CUE_QUOTA
        .iter()
        .flat_map(|&(sound, most)| all.iter().filter(move |c| c.sound == sound).take(most))
        .take(MAX_BATTLE_CUES)
        .copied()
        .collect();
    kept.sort_by(|a, b| a.t.total_cmp(&b.t));
    kept
}

/// A battle sound for Swift to play: the file under public/audio, its level, its speed and in how many seconds.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Heard {
    pub file: &'static str,
    pub gain: f64,
    pub rate: f64,
    pub delay: f64,
}

/// The takes of a battle sound, in the manifest's order ("fx:bow:1").
fn takes(sound: &str) -> Vec<&'static Entry> {
    let is = |ev: &String| {
        let mut parts = ev.split(':');
        parts.next() == Some("fx") && parts.next() == Some(sound)
    };
    manifest()
        .iter()
        .filter(|e| e.events.iter().any(is))
        .collect()
}

/// The sounds of `plan` still to come at `elapsed` ms into it. After a skip (`moved_on`) nothing already past is heard.
pub(crate) fn heard(plan: &CombatPlan, elapsed: f64, moved_on: bool) -> Vec<Heard> {
    battle_cues(plan)
        .into_iter()
        .filter_map(|cue| {
            let left = cue.t - elapsed;
            if if moved_on {
                left <= 0.0
            } else {
                left < -LATE_MS
            } {
                return None;
            }
            let takes = takes(cue.sound);
            let seed = cue.seed.unsigned_abs() as usize;
            let take = takes.get(seed.checked_rem(takes.len())?)?;
            Some(Heard {
                file: &take.file,
                gain: take.gain.unwrap_or(1.0),
                // A sound with one take is never quite the same twice in a row.
                rate: if takes.len() == 1 {
                    0.94 + (seed % 7) as f64 * 0.02
                } else {
                    1.0
                },
                delay: left.max(0.0) / 1000.0,
            })
        })
        .collect()
}

// ---- The land under the view ----

/// How often the land is listened to, in seconds.
const LISTEN_EVERY: f64 = 1.5;

/// `ambienceFor`: unexplored map is silent.
fn ambience(terrain: Option<Terrain>) -> Option<&'static str> {
    use Terrain::*;
    Some(match terrain? {
        Grassland | Plains | Forest => "ambience:birds",
        Desert | Hills | Mountains => "ambience:wind",
        Tundra => "ambience:snow",
        Ocean | Coast => "ambience:sea",
    })
}

/// The commonest sound over tile `at` and its neighbours; of equals, the one met first.
fn land_at(view: &PlayerView, at: Hex) -> Option<&'static str> {
    let mut counts: Vec<(Option<&'static str>, usize)> = Vec::new();
    for (q, r) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)] {
        let tile = view.tile(Hex::new(at.q + q, at.r + r));
        let sound = tile
            .filter(|t| t.explored)
            .and_then(|t| ambience(t.terrain));
        match counts.iter_mut().find(|c| c.0 == sound) {
            Some(c) => c.1 += 1,
            None => counts.push((sound, 1)),
        }
    }
    let most = counts.iter().map(|c| c.1).max()?;
    counts.iter().find(|c| c.1 == most)?.0
}

/// The land or sea heard under the middle of the view. It changes only when two readings in a row agree, so one hill in
/// a meadow does not flip it back and forth.
#[derive(Default)]
pub struct LandSound {
    game: Option<u32>,
    due: f64,
    seen: Option<Option<&'static str>>,
    on: Option<Option<&'static str>>,
}

impl LandSound {
    /// At second `now`, with game `game` shown from `view` and `middle` under the middle of the map: the loop's file from
    /// now on ("" for none), when that changes.
    pub fn listen(
        &mut self,
        now: f64,
        game: u32,
        view: &PlayerView,
        middle: Hex,
    ) -> Option<&'static str> {
        if self.game != Some(game) {
            *self = LandSound {
                game: Some(game),
                ..LandSound::default()
            };
        } else if now < self.due {
            return None;
        }
        self.due = now + LISTEN_EVERY;
        let land = land_at(view, middle);
        let sure = self.seen.replace(land).is_none_or(|before| before == land);
        if !sure || self.on == Some(land) {
            return None;
        }
        self.on = Some(land);
        Some(land.map_or("", |sound| {
            manifest()
                .iter()
                .find(|e| e.events.iter().any(|ev| ev == sound))
                .map_or("", |e| &e.file)
        }))
    }
}

/// What the map asks to hear after a frame (`legatum_map_sounds`); a part left out has not changed.
#[derive(Debug, Serialize)]
pub struct MapSounds {
    /// Every battle sound from now on: they replace any still playing or to come.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battle: Option<Vec<Heard>>,
    /// The land or sea loop's file from now on; "" for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub land: Option<&'static str>,
}

#[cfg(test)]
mod tests;
