//! Aircraft in a city's hangar, from the player's side: what each can strike, scout or move to, what it is doing in
//! plain words, and what it can upgrade to. Mirrors `app/src/airWing.ts` (`spotsIn`, `airState`, `airHeadline`,
//! `reconTargets`, `reconBlocker`, `rebaseOptions`, `airUpgrades`, `upgradeEffect`), `app/src/airText.ts` and
//! `app/src/map/airOverlay.ts::airRings`, over the core's rules (`data::unit_stats`, `has_unlimited_air_range`,
//! `fighter_guard_radius`, `air_base_cap`); the core validates every order (`rules::air`).
//!
//! Hold is a local answer for this turn. Heal is an order because it stands Fighters down during raids.

use crate::diplomacy::{relation_with, war_declaration, war_queued, war_queued_now};
use crate::rel::{allied_owner, at_war, team_of};
use legatum_core::data::{
    self, fighter_guard_radius, has_unlimited_air_range, is_aircraft, is_fighter, unit_name,
};
use legatum_core::kind_set::KindSet;
use legatum_core::view::{AircraftView, CityView, PlayerView};
use legatum_core::{CityId, Hex, Order, PlayerId, TeamId, UnitId, UnitKind};
use serde::{Deserialize, Serialize};

/// How far an aircraft strikes and scouts from its city (core `unit_stats(..).range`).
pub fn strike_range(kind: UnitKind) -> i32 {
    data::unit_stats(kind).range
}

/// The strike reach for target lists: None for aircraft that reach the whole map.
pub fn reach(kind: UnitKind) -> Option<i32> {
    (!has_unlimited_air_range(kind)).then(|| strike_range(kind))
}

/// TS `airOrderPlane`: the aircraft an air order is for (a Disband of an aircraft counts).
pub fn air_order_plane(view: &PlayerView, order: &Order) -> Option<UnitId> {
    match order {
        Order::AirStrike { plane, .. }
        | Order::Rebase { plane, .. }
        | Order::AirHeal { plane }
        | Order::AirRecon { plane, .. }
        | Order::UpgradeAircraft { plane, .. } => Some(*plane),
        Order::DisbandUnit { unit } if view.aircraft.iter().any(|a| a.id == *unit) => Some(*unit),
        _ => None,
    }
}

/// TS `pendingAirOrder`: this turn's one order for the aircraft, if any.
pub fn pending_air_order<'o>(
    view: &PlayerView,
    orders: &'o [Order],
    plane: UnitId,
) -> Option<&'o Order> {
    orders
        .iter()
        .find(|o| air_order_plane(view, o) == Some(plane))
}

/// Replace the aircraft's order for this turn (one per aircraft), or clear it with None.
pub fn set_air_order(
    view: &PlayerView,
    orders: &mut Vec<Order>,
    plane: UnitId,
    order: Option<Order>,
) {
    orders.retain(|o| air_order_plane(view, o) != Some(plane));
    orders.extend(order);
}

/// TS `ownerName`: "Barbarians", "You", or the empire's name ("Byzantium", "Athens · AI 7" for a twin).
pub fn owner_name(view: &PlayerView, owner: PlayerId) -> String {
    if owner.is_barbarian() {
        "Barbarians".into()
    } else if owner == view.me {
        "You".into()
    } else {
        crate::founding::empire_of_player(view, owner)
    }
}

/// An owner in a target's name (TS `rowOwner`). An ally's sight shows empires you haven't met, and those stay unnamed.
/// The no-break space keeps "Unknown empire" on one line in a target's title.
fn row_owner(view: &PlayerView, owner: PlayerId) -> String {
    if unmet(view, owner) {
        "Unknown\u{a0}empire".into()
    } else {
        owner_name(view, owner)
    }
}

fn unmet(view: &PlayerView, owner: PlayerId) -> bool {
    team_of(view, owner).is_some_and(|t| crate::diplomacy::unmet_team(view, t))
}

/// One target tile (TS `Spot`): a city and its garrison are one target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Spot {
    pub at: Hex,
    /// "Surat (Rifleman) · Mughals", "Rifleman, Cannon · Mughals", "Barbarian camp".
    pub name: String,
    pub owner: PlayerId,
    pub city: bool,
    pub camp: bool,
    /// At Peace now, but a War declared this turn opens before the strike resolves.
    pub surprise: bool,
}

/// TS `spotsIn`: visible enemy military units, cities and empty barbarian camps within `range` of `from` (None: the
/// whole map), one per tile, never your team's. `hostile` can be struck this turn; `peaceful` needs War first.
pub fn spots_in(
    view: &PlayerView,
    from: Hex,
    range: Option<i32>,
    orders: &[Order],
) -> (Vec<Spot>, Vec<Spot>) {
    let near = |at: Hex| range.is_none_or(|r| at.distance(from) <= r);
    let units: Vec<_> = view
        .units
        .iter()
        .filter(|u| u.military && u.owner != view.me && near(u.pos))
        .collect();
    let kinds_at = |at: Hex| {
        units
            .iter()
            .filter(|u| u.pos == at)
            .map(|u| unit_name(u.kind))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut spots: Vec<Spot> = Vec::new();
    for c in view
        .cities
        .iter()
        .filter(|c| c.owner != view.me && c.visible && near(c.pos))
    {
        let garrison = kinds_at(c.pos);
        let empire = row_owner(view, c.owner);
        let mut name = if garrison.is_empty() {
            c.name.clone()
        } else {
            format!("{} ({garrison})", c.name)
        };
        if empire != c.name {
            name = format!("{name} · {empire}");
        }
        spots.push(Spot {
            at: c.pos,
            name,
            owner: c.owner,
            city: true,
            camp: false,
            surprise: false,
        });
    }
    for (i, u) in units.iter().enumerate() {
        let first = units.iter().position(|o| o.pos == u.pos) == Some(i);
        if !first
            || view
                .cities
                .iter()
                .any(|c| c.pos == u.pos && c.owner != view.me && c.visible && near(c.pos))
        {
            continue;
        }
        spots.push(Spot {
            at: u.pos,
            name: format!(
                "{} · {}",
                kinds_at(u.pos),
                row_owner(view, u.owner)
                    .split(" · ")
                    .next()
                    .unwrap_or_default()
            ),
            owner: u.owner,
            city: false,
            camp: false,
            surprise: false,
        });
    }
    for c in view
        .barbarian_camps
        .iter()
        .filter(|c| c.visible && near(c.pos) && !view.units.iter().any(|u| u.pos == c.pos))
    {
        spots.push(Spot {
            at: c.pos,
            name: "Barbarian camp".into(),
            owner: PlayerId::BARBARIAN,
            city: false,
            camp: true,
            surprise: false,
        });
    }
    spots.retain(|s| team_of(view, s.owner) != Some(view.team));
    // War on an ally starts next turn, so it opens no strike now.
    let surprise = |s: &Spot| {
        !at_war(view, s.owner)
            && team_of(view, s.owner).is_some_and(|t| war_queued_now(view, orders, t))
    };
    let (mut hostile, peaceful): (Vec<Spot>, Vec<Spot>) = spots
        .into_iter()
        .partition(|s| at_war(view, s.owner) || surprise(s));
    for s in &mut hostile {
        s.surprise = !at_war(view, s.owner);
    }
    (hostile, peaceful)
}

/// The viewer's empire never attacked by barbarians (the Celts, TS `barbariansSpareMe`).
fn barbarians_spare_me(view: &PlayerView) -> bool {
    view.faction_of(view.me) == legatum_core::Faction::Celts
}

/// What one aircraft is doing this turn (TS `AirState`, less asleep).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AirState {
    /// A strike, heal, recon, rebase, upgrade or disband is queued.
    Ordered { order: Order },
    /// Enemies in reach and nothing decided yet.
    Ready { targets: usize },
    /// A Fighter with nothing to strike, or kept home: it automatically escorts and intercepts.
    Superiority { targets: usize, held: bool },
    /// A Bomber with no target, or held.
    Idle {
        targets: usize,
        held: bool,
        /// Who is in reach but not at War with you, as a sentence (`peaceful_in_reach`).
        peaceful: Option<String>,
    },
}

/// TS `aircraftAsUnit`: the selected aircraft as a unit standing on its base, for the map to paint it there (the web
/// map draws it among the tile's units). None if its base is not in view.
pub fn aircraft_as_unit(
    view: &PlayerView,
    plane: &AircraftView,
) -> Option<legatum_core::view::UnitView> {
    let city = view.cities.iter().find(|c| c.id == plane.city)?;
    let stats = legatum_core::data::unit_stats(plane.kind);
    Some(legatum_core::view::UnitView {
        id: plane.id,
        owner: plane.owner,
        kind: plane.kind,
        pos: city.pos,
        hp: plane.hp,
        moves_left: 1,
        max_moves: 1,
        goto: None,
        path: Vec::new(),
        automation: None,
        needs_orders: false,
        attack_target: None,
        fortify: 0,
        created_turn: None,
        strength: stats.strength,
        ranged: stats.ranged,
        range: stats.range,
        military: true,
        level: plane.level,
        xp: None,
        xp_next: None,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
        promotion_choices: None,
        occupation_lock: None,
        upgrade_cost: None,
        upgrade_to: None,
        upgrade_steps: Vec::new(),
        upgrade_breakdown: None,
        upgrade_need: None,
        upgrade_supply_needs: Vec::new(),
        unsupplied: None,
        unsupplied_manufactured: None,
        unsupplied_siege_steel: false,
        unsupplied_steel: false,
        unsupplied_loss: None,
        upgrade_supply_blocker: None,
        upgrade_held_back: None,
        upgrade_full_plan: None,
        siege: false,
        siege_offer: None,
        sight: None,
        resting_heal: None,
        disband_saves: None,
        standing_order: None,
        pillage: None,
    })
}

/// TS `airState`: `held` is the player's "keep it as it is" for this turn.
pub fn air_state(
    view: &PlayerView,
    city: &CityView,
    plane: &AircraftView,
    orders: &[Order],
    held: bool,
) -> AirState {
    if let Some(order) = pending_air_order(view, orders, plane.id) {
        return AirState::Ordered {
            order: order.clone(),
        };
    }
    let (struck, peaceful) = spots_in(view, city.pos, reach(plane.kind), orders);
    let spared = barbarians_spare_me(view);
    let targets = struck
        .iter()
        .filter(|s| !s.camp && !(spared && s.owner.is_barbarian()))
        .count();
    if targets > 0 && !held {
        return AirState::Ready { targets };
    }
    if is_fighter(plane.kind) {
        AirState::Superiority { targets, held }
    } else {
        AirState::Idle {
            targets,
            held,
            peaceful: (!peaceful.is_empty()).then(|| peaceful_in_reach(view, &peaceful)),
        }
    }
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// Who is in range but not at War with you, each once (TS `peaceWith`). Empires not met go last and are counted:
/// "the Mongols", "2 unknown empires". Three or more are only counted: "3 empires".
pub fn peace_with(view: &PlayerView, peaceful: &[Spot]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut hidden: Vec<PlayerId> = Vec::new();
    let mut owners: Vec<PlayerId> = Vec::new();
    for s in peaceful {
        if !owners.contains(&s.owner) {
            owners.push(s.owner);
        }
        if unmet(view, s.owner) {
            if !hidden.contains(&s.owner) {
                hidden.push(s.owner);
            }
        } else {
            let n = crate::report::with_the(&owner_name(view, s.owner));
            if !names.contains(&n) {
                names.push(n);
            }
        }
    }
    if owners.len() >= 3 {
        return vec![format!("{} empires", owners.len())];
    }
    match hidden.len() {
        0 => {}
        1 => names.push(crate::coalition::UNKNOWN_EMPIRE.into()),
        n => names.push(format!("{n} unknown empires")),
    }
    names
}

/// `peace_with` to start a sentence: "Byzantium is" / "The Mongols are" / "Byzantium and an unknown empire are".
pub fn is_are(names: &[String]) -> String {
    let one = names.len() == 1 && !names[0].starts_with("the ") && !names[0].ends_with("empires");
    format!(
        "{} {}",
        crate::coalition::capitalised(&names.join(" and ")),
        if one { "is" } else { "are" }
    )
}

/// How you stand with the empires a strike would need War on (TS `peaceWord`): "at Peace", "allied", or "not at War"
/// when they differ.
pub fn peace_word(view: &PlayerView, peaceful: &[Spot]) -> &'static str {
    match peaceful
        .iter()
        .filter(|s| allied_owner(view, s.owner))
        .count()
    {
        0 => "at Peace",
        n if n == peaceful.len() => "allied",
        _ => "not at War",
    }
}

/// "The Mongols are within reach, but at Peace", or "but allied with you".
pub fn peaceful_in_reach(view: &PlayerView, peaceful: &[Spot]) -> String {
    let word = peace_word(view, peaceful);
    let you = if word == "at Peace" { "" } else { " with you" };
    format!(
        "{} within reach, but {word}{you}",
        is_are(&peace_with(view, peaceful))
    )
}

/// Why there is nothing to strike when every target in reach needs War first (TS `noTargetReason`).
pub fn peaceful_reason(view: &PlayerView, peaceful: &[Spot], orders: &[Order]) -> String {
    let next = war_to_strike(view, peaceful, orders);
    // "Declare War" already says you are not at War, and the longest hint has no room to say it twice. An alliance is
    // worth saying.
    if peace_word(view, peaceful) != "allied" && next.starts_with(": declare War") {
        return format!(
            "{} within reach{next}.",
            is_are(&peace_with(view, peaceful))
        );
    }
    format!("{}{next}.", peaceful_in_reach(view, peaceful))
}

/// What a strike on `owner` waits for, as its row says it (TS `peaceStrikeText`). Here the row can't declare the War
/// itself, so at Peace it says to do that first.
pub fn peace_strike_text(view: &PlayerView, owner: PlayerId, orders: &[Order]) -> String {
    let Some(team) = team_of(view, owner) else {
        return String::new();
    };
    if war_queued(orders, team) {
        return "War starts next turn".into();
    }
    match war_declaration(view, team) {
        Err(_) => match relation_with(view, team).map_or(0, |r| r.guarantee_until) {
            until if until > view.turn => format!("No War before turn {until}"),
            _ => "Can't declare War now".into(),
        },
        Ok(a) if a.effective_turn > view.turn => "Declare War, strike next turn".into(),
        Ok(_) => "Declare War first".into(),
    }
}

/// Whether something in reach can be struck, or have War declared on it now: not so under a Peace guarantee, or with War
/// on an ally already queued (TS `airChoices`, `canStrike`).
pub fn can_strike(
    view: &PlayerView,
    hostile: &[Spot],
    peaceful: &[Spot],
    orders: &[Order],
) -> bool {
    !hostile.is_empty()
        || peaceful.iter().any(|s| {
            team_of(view, s.owner)
                .is_some_and(|t| !war_queued(orders, t) && war_declaration(view, t).is_ok())
        })
}

/// What War would do about targets you are not at War with, after `peaceful_in_reach` (TS `warToStrike`). A War is
/// with a whole team, so it is teams that make it a choice. War on an ally starts next turn, so there is no strike this
/// turn; and during a Peace guarantee no War can be declared.
pub fn war_to_strike(view: &PlayerView, peaceful: &[Spot], orders: &[Order]) -> String {
    // A team whose War is already queued needs no declaration: only the others are a choice. Queued and still at Peace,
    // it is War on an ally (TS `warQueuedLater`).
    let open: Vec<Spot> = peaceful
        .iter()
        .filter(|s| !team_of(view, s.owner).is_some_and(|t| war_queued(orders, t)))
        .cloned()
        .collect();
    let mut teams: Vec<TeamId> = Vec::new();
    for t in open.iter().filter_map(|s| team_of(view, s.owner)) {
        if !teams.contains(&t) {
            teams.push(t);
        }
    }
    if teams.is_empty() {
        return ": War starts next turn".into();
    }
    let starts: Vec<u32> = teams
        .iter()
        .filter_map(|t| war_declaration(view, *t).ok())
        .map(|a| a.effective_turn)
        .collect();
    if starts.is_empty() {
        let until: Vec<u32> = teams
            .iter()
            .map(|t| relation_with(view, *t).map_or(0, |r| r.guarantee_until))
            .collect();
        return match until.iter().min() {
            Some(turn) if *turn > view.turn => {
                format!(": you can't declare War before turn {turn}")
            }
            _ => ": you can't declare War now".into(),
        };
    }
    let strike = match (teams.len() > 1, open.len() < peaceful.len()) {
        (true, false) => "declare War on one to strike it".to_string(),
        (true, true) => "declare War on one of the others to strike it".into(),
        (false, false) => "declare War to strike".into(),
        (false, true) => format!(
            "declare War on {} to strike",
            peace_with(view, &open).join(" and ")
        ),
    };
    if starts.iter().all(|t| *t > view.turn) {
        return format!(": {strike} next turn");
    }
    let when = if starts.iter().any(|t| *t > view.turn) {
        "War on an ally starts next turn"
    } else {
        "You can strike the same turn"
    };
    format!(": {strike}. {when}")
}

/// A target's name as a title (TS `spotTitle`): when it wraps, the "·" goes with the owner, not at the end of the line.
pub fn spot_title(name: &str) -> String {
    name.replace(" · ", " ·\u{a0}")
}

/// What a queued air order aims at, in a word or two: "Surat", "the Rifleman", "the barbarian camp".
pub fn target_words(view: &PlayerView, at: Hex) -> String {
    if let Some(c) = view.cities.iter().find(|c| c.pos == at) {
        return c.name.clone();
    }
    if let Some(u) = view
        .units
        .iter()
        .find(|u| u.pos == at && u.owner != view.me)
    {
        return format!("the {}", unit_name(u.kind));
    }
    if view.barbarian_camps.iter().any(|c| c.pos == at) {
        return "the barbarian camp".into();
    }
    "a tile".into()
}

/// TS `teammateMayMeetDefence`: a teammate has an aircraft built before `plane` that can reach `target`, so a strike by
/// it would meet the Air Defence first. The view shows a teammate's aircraft but never their air orders (#2532).
pub fn teammate_may_meet_defence(view: &PlayerView, plane: UnitId, target: Hex) -> bool {
    view.aircraft.iter().any(|a| {
        a.owner != view.me
            && a.id < plane
            && a.kind != UnitKind::StealthBomber
            && view
                .cities
                .iter()
                .any(|c| c.id == a.city && c.pos.distance(target) <= strike_range(a.kind))
    })
}

/// TS `orderedStrikeDefence`: what an Air Defence does to a strike you ordered, after "Striking Surat this turn".
fn ordered_strike_defence(
    view: &PlayerView,
    orders: &[Order],
    plane: &AircraftView,
    target: Hex,
) -> &'static str {
    let defended = view
        .cities
        .iter()
        .any(|c| c.pos == target && c.has_air_defence);
    if plane.kind == UnitKind::StealthBomber || !defended {
        ""
    } else {
        let spent = air_defence_spent(view, orders, plane.id, target);
        match (spent, teammate_may_meet_defence(view, plane.id, target)) {
            (true, true) => " · Air Defence stops another strike",
            (true, false) => " · Air Defence stops your other strike",
            (false, true) => " · Air Defence may stop it",
            (false, false) => " · Air Defence stops the strike",
        }
    }
}

/// Health recovered by resting this turn, capped at full health.
pub fn heal_amount(plane: &AircraftView, orders: &[Order]) -> i32 {
    use legatum_core::VeteranPerk::GroundCrew;
    let crew = if crate::unit_orders::pending_promotion(orders, plane.id) == Some(GroundCrew)
        && plane
            .promotion_choices
            .is_some_and(|choices| choices.contains(&GroundCrew))
    {
        legatum_core::rules::promotion::GROUND_CREW_HEAL
    } else {
        0
    };
    (plane.resting_heal.total + crew).min(data::UNIT_HP - plane.hp)
}

/// The order's present-tense line, naming its target: "Striking Surat this turn", "Moving to Bern this turn".
fn ordered_line(
    view: &PlayerView,
    orders: &[Order],
    plane: &AircraftView,
    order: &Order,
    fighter: bool,
) -> String {
    let cut = if fighter { ", no Air Superiority" } else { "" };
    match order {
        Order::AirStrike { target, .. } => {
            // The Air Defence's part matters more than the guard a Fighter gives up; a row has no room for both.
            let defence = ordered_strike_defence(view, orders, plane, *target);
            let tail = if defence.is_empty() { cut } else { defence };
            format!("Striking {} this turn{tail}", target_words(view, *target))
        }
        Order::AirHeal { .. } => format!(
            "Healing {} health this turn{cut}",
            heal_amount(plane, orders)
        ),
        Order::AirRecon { .. } if fighter => "Scouting with Air Superiority this turn".into(),
        Order::AirRecon { .. } => "Scouting this turn".into(),
        Order::UpgradeAircraft { .. } => "Upgrading this turn".into(),
        Order::Rebase { to, .. } => {
            let name = view
                .cities
                .iter()
                .find(|c| c.id == *to)
                .map_or("another city", |c| c.name.as_str());
            format!("Moving to {name} this turn")
        }
        Order::DisbandUnit { .. } => "Disbands at turn end".into(),
        _ => "Has its order this turn".into(),
    }
}

/// TS `airHeadline`: the one line of what the aircraft is doing now (a queued order names its target).
pub fn air_headline(
    view: &PlayerView,
    plane: &AircraftView,
    city: &CityView,
    state: &AirState,
    orders: &[Order],
) -> String {
    let unlimited = has_unlimited_air_range(plane.kind);
    let range = strike_range(plane.kind);
    let fighter = is_fighter(plane.kind);
    if let AirState::Ordered { order } = state {
        return ordered_line(view, orders, plane, order, fighter);
    }
    if fighter {
        return match state {
            AirState::Ready { targets } => {
                format!("{} within {range} tiles", plural(*targets, "target"))
            }
            _ => format!(
                "Air Superiority within {} tiles of {}",
                fighter_guard_radius(plane.kind),
                city.name
            ),
        };
    }
    match state {
        AirState::Ready { targets } if unlimited => {
            format!("{} visible", plural(*targets, "target"))
        }
        AirState::Ready { targets } => {
            format!("{} within {range} tiles", plural(*targets, "target"))
        }
        AirState::Idle { held: true, .. } => "Waiting this turn".into(),
        AirState::Idle {
            peaceful: Some(line),
            ..
        } => line.clone(),
        _ if unlimited => "No visible targets on the map".into(),
        _ => format!("No targets within {range} tiles"),
    }
}

/// TS `reconTargets`: every tile an aircraft can scout, 1 to its strike range from its city (any other tile on the
/// map for unlimited-range aircraft).
pub fn recon_targets(view: &PlayerView, from: Hex, kind: UnitKind) -> Vec<Hex> {
    let range = reach(kind);
    let w = view.width.max(1);
    (0..view.tiles.len() as i32)
        .map(|i| Hex::from_offset(i % w, i / w))
        .filter(|at| {
            let d = at.distance(from);
            d >= 1 && range.is_none_or(|r| d <= r)
        })
        .collect()
}

/// TS `reconBlocker`: why an aircraft cannot scout now, or None.
pub fn recon_blocker(
    view: &PlayerView,
    city: &CityView,
    plane: &AircraftView,
    orders: &[Order],
) -> Option<String> {
    if view.finished {
        return Some("Can't scout: the game is over.".into());
    }
    if pending_air_order(view, orders, plane.id).is_some() {
        return Some("Can't scout: it already has an order this turn.".into());
    }
    if !recon_targets(view, city.pos, plane.kind).is_empty() {
        return None;
    }
    Some(match reach(plane.kind) {
        None => "Can't scout: no other tile is on the map.".into(),
        Some(r) => format!(
            "Can't scout: no tile within {r} tiles of {} is on the map.",
            city.name
        ),
    })
}

/// One own city an aircraft could move to (TS `rebaseOptions`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RebaseOption {
    pub city: CityId,
    pub name: String,
    pub pos: Hex,
    /// Aircraft there once this turn's rebases land.
    pub count: usize,
    pub cap: usize,
    pub available: bool,
    /// Why it cannot take the aircraft ("The hangar is full").
    pub blocker: Option<String>,
}

/// TS `rebaseOptions`: every other own city, with its hangar room after this turn's rebases and disbands. A city
/// being razed away this turn takes none.
pub fn rebase_options(view: &PlayerView, from: CityId, orders: &[Order]) -> Vec<RebaseOption> {
    let known: KindSet<_> = view.research.known.iter().copied().collect();
    let cap = data::air_base_cap(&known);
    let disbanded: Vec<UnitId> = orders
        .iter()
        .filter_map(|o| match o {
            Order::DisbandUnit { unit } if view.aircraft.iter().any(|a| a.id == *unit) => {
                Some(*unit)
            }
            _ => None,
        })
        .collect();
    view.cities
        .iter()
        .filter(|c| c.owner == view.me && c.id != from)
        .map(|c| {
            let queued = orders
                .iter()
                .filter(|o| matches!(o, Order::Rebase { to, .. } if *to == c.id))
                .count();
            let count = view
                .aircraft
                .iter()
                .filter(|a| a.city == c.id && !disbanded.contains(&a.id))
                .count()
                + queued;
            let blocker = if crate::plan::effective_unannexed_outpost(view, c, orders) {
                Some(format!(
                    "{} is an occupied outpost and cannot base incoming aircraft",
                    c.name
                ))
            } else {
                match crate::plan::raze_forecast_with_rebase(view, c, orders, Some((from, c.id))) {
                    crate::plan::RazeForecast::Razed => {
                        Some(format!("{} is razed this turn", c.name))
                    }
                    crate::plan::RazeForecast::Uncertain(reason) => Some(match reason {
                        crate::plan::RazeUncertainty::FreeTechReveal => format!(
                            "{} may be razed this turn: a free technology could reveal a hidden resource that changes what completes",
                            c.name
                        ),
                        crate::plan::RazeUncertainty::ResumedImport => format!(
                            "{} may be razed this turn: reconnecting a suspended resource lease could deliver less than contracted and change what completes",
                            c.name
                        ),
                        crate::plan::RazeUncertainty::Both => format!(
                            "{} may be razed this turn: a free technology reveal or a reconnected resource lease could change what completes",
                            c.name
                        ),
                    }),
                    crate::plan::RazeForecast::Survives if count >= cap => {
                        Some("The hangar is full".into())
                    }
                    crate::plan::RazeForecast::Survives => None,
                }
            };
            RebaseOption {
                city: c.id,
                name: c.name.clone(),
                pos: c.pos,
                count,
                cap,
                available: blocker.is_none(),
                blocker,
            }
        })
        .collect()
}

/// TS `upgradeEffect`: what an aircraft upgrade gives, in a few words.
pub fn upgrade_effect(to: UnitKind) -> String {
    use UnitKind::*;
    let siege = data::siege_city_bonus(to);
    match to {
        // One distance for both: a fighter guards as far as it strikes (the test below holds it).
        Fighter | JetFighter => format!(
            "Air Superiority and strikes within {} tiles",
            strike_range(to)
        ),
        Bomber | JetBomber => format!(
            "Strikes {} tiles away, +{siege} against city health",
            strike_range(to)
        ),
        StealthFighter => "Intercepts Stealth Bombers".into(),
        StealthBomber => {
            "Strikes and scouts anywhere on the map; only a Stealth Fighter can stop it".into()
        }
        _ if has_unlimited_air_range(to) => "Strikes and scouts anywhere on the map".into(),
        _ => format!("Strikes {} tiles away", strike_range(to)),
    }
}

/// One upgrade an aircraft can take (TS `airUpgrades` options).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UpgradeRow {
    /// `Order::UpgradeAircraft::to`.
    pub via: UnitKind,
    pub to: UnitKind,
    pub name: String,
    pub cost: i32,
    pub effect: String,
    /// The supply the new form uses, when it changes.
    pub need: Option<String>,
    /// "Uses 1 Oil": the supply the new form draws, if any.
    pub uses: Option<String>,
    /// Why it cannot be bought now.
    pub blocker: Option<String>,
}

/// Gold already spent this turn by queued purchases and upgrades (the core counts them in order).
fn gold_spent(view: &PlayerView, orders: &[Order], except: UnitId) -> i32 {
    orders
        .iter()
        .map(|o| match o {
            Order::UpgradeAircraft { plane, to } if *plane != except => view
                .aircraft
                .iter()
                .find(|a| a.id == *plane)
                .and_then(|a| {
                    a.upgrade_options
                        .iter()
                        .find(|u| to.is_none_or(|t| t == u.via))
                        .map(|u| u.cost)
                })
                .unwrap_or(0),
            Order::BuyTile { city, tile } => view
                .cities
                .iter()
                .find(|c| c.id == *city)
                .and_then(|c| c.detail.as_deref())
                .and_then(|d| d.buyable_tiles.iter().find(|t| t.tile == *tile))
                .map_or(0, |t| t.price),
            _ => 0,
        })
        .sum()
}

/// TS `airUpgrades`: the upgrades an aircraft can take now, none while it has an order this turn.
pub fn air_upgrades(view: &PlayerView, plane: &AircraftView, orders: &[Order]) -> Vec<UpgradeRow> {
    if pending_air_order(view, orders, plane.id).is_some() {
        return Vec::new();
    }
    let gold = view.economy.gold - gold_spent(view, orders, plane.id);
    let raw = |kind| legatum_core::resources::unit_need_in(view.rule_experiments, kind);
    let supply = raw(plane.kind);
    plane
        .upgrade_options
        .iter()
        .map(|option| {
            let machines = view.rule_experiments.industry
                && legatum_core::industry::unit_machines_need(option.to);
            let need = raw(option.to).filter(|n| Some(*n) != supply);
            let spare = need.map(|n| {
                view.supply
                    .iter()
                    .find(|s| s.resource == n)
                    .map_or(0, |s| s.spare)
            });
            let need_name = need.map(|n| legatum_core::resources::name(n).to_string());
            let blocker = if gold < option.cost {
                Some(format!(
                    "Not enough Gold: the upgrade costs {} and you have {}.",
                    option.cost,
                    gold.max(0)
                ))
            } else if machines
                && plane.unsupplied_manufactured == Some(legatum_core::ManufacturedGood::Machines)
            {
                Some("Requires Machines.".into())
            } else if spare.is_some_and(|s| s <= 0) {
                Some(format!(
                    "Needs 1 spare {} supply, and you have none.",
                    need_name.as_deref().unwrap_or("")
                ))
            } else {
                None
            };
            UpgradeRow {
                via: option.via,
                to: option.to,
                name: unit_name(option.to).into(),
                cost: option.cost,
                effect: upgrade_effect(option.to),
                need: need_name,
                uses: match (machines, raw(option.to).map(legatum_core::resources::name)) {
                    (true, Some(name)) => Some(format!("Uses 1 Machines · 1 {name}")),
                    (true, None) => Some("Uses 1 Machines".into()),
                    (false, raw) => raw.map(|name| format!("Uses 1 {name}")),
                },
                blocker,
            }
        })
        .collect()
}

/// One range ring around a base (TS `AirRing`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AirRing {
    pub radius: i32,
    /// "Bomber strikes 8 tiles".
    pub label: String,
    /// A Fighter's ring (dashed): it guards as far as it strikes. Otherwise a Bomber's strike ring (solid).
    pub guard: bool,
}

/// TS `airRings`: the rings for the kinds based in a city, widest first; unlimited-range aircraft have none.
pub fn air_rings(kinds: &[UnitKind]) -> Vec<AirRing> {
    use UnitKind::*;
    let mut rings = Vec::new();
    for kind in [
        Bomber,
        JetBomber,
        StealthBomber,
        Fighter,
        JetFighter,
        StealthFighter,
        Biplane,
    ] {
        if !kinds.contains(&kind) {
            continue;
        }
        let name = unit_name(kind);
        // A Fighter guards as far as it strikes (rules 164), so one ring shows both.
        if is_fighter(kind) {
            let r = fighter_guard_radius(kind);
            rings.push(AirRing {
                radius: r,
                label: format!("{name} Air Superiority and strikes within {r} tiles"),
                guard: true,
            });
        } else if let Some(r) = reach(kind) {
            rings.push(AirRing {
                radius: r,
                label: format!("{name} strikes {r} tiles"),
                guard: false,
            });
        }
    }
    rings.sort_by_key(|r| std::cmp::Reverse(r.radius));
    rings
}

/// What an aircraft's map picker chooses (TS `AirPick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AirPick {
    Strike,
    Recon,
    Rebase,
}

/// TS `pickerCandidates`: the tiles the picker offers, a tap on one being the pick. A strike's targets at Peace are
/// offered too (the tap asks about War first); a rebase offers each city with room in its hangar.
pub fn picker_tiles(
    view: &PlayerView,
    city: &CityView,
    plane: &AircraftView,
    what: AirPick,
    orders: &[Order],
) -> Vec<Hex> {
    match what {
        AirPick::Strike => {
            let (hostile, peaceful) = spots_in(view, city.pos, reach(plane.kind), orders);
            hostile.iter().chain(&peaceful).map(|s| s.at).collect()
        }
        AirPick::Recon => recon_targets(view, city.pos, plane.kind),
        AirPick::Rebase => rebase_options(view, city.id, orders)
            .into_iter()
            .filter(|o| o.available)
            .map(|o| o.pos)
            .collect(),
    }
}

/// What a base shows on the map (TS `AirOverlay`): its aircraft's range rings and the open picker's tiles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AirOverlay {
    pub center: Hex,
    /// Widest first.
    pub rings: Vec<AirRing>,
    pub candidates: Vec<Hex>,
    /// What the open picker chooses; None while none is open.
    pub pick: Option<AirPick>,
    /// The candidate pointed at (its target row hovered, or tapped once on a phone).
    pub hover: Option<Hex>,
}

/// A plane standing down for repairs contributes no range ring until it resumes.
pub fn healing(orders: &[Order], id: UnitId) -> bool {
    orders
        .iter()
        .any(|o| matches!(o, Order::AirHeal { plane } if *plane == id))
}

/// TS `airOverlayFor`: the viewer's city `city` with aircraft in its hangar, while the game goes on. `plane` and `what`
/// are the picker open on one of them (the web's `air` in its store).
pub fn air_overlay(
    view: &PlayerView,
    city: CityId,
    plane: Option<UnitId>,
    what: Option<AirPick>,
    hover: Option<Hex>,
    orders: &[Order],
) -> Option<AirOverlay> {
    let base = view
        .cities
        .iter()
        .find(|c| c.id == city && c.owner == view.me)?;
    let planes: Vec<&AircraftView> = view
        .aircraft
        .iter()
        .filter(|a| a.city == city && a.owner == view.me)
        .collect();
    if planes.is_empty() || view.finished {
        return None;
    }
    let open = planes.iter().find(|a| Some(a.id) == plane).zip(what);
    let kinds: Vec<UnitKind> = planes
        .iter()
        .filter(|a| !healing(orders, a.id) || open.is_some_and(|(selected, _)| selected.id == a.id))
        .map(|a| a.kind)
        .collect();
    Some(AirOverlay {
        center: base.pos,
        rings: air_rings(&kinds),
        candidates: open.map_or_else(Vec::new, |(a, what)| {
            picker_tiles(view, base, a, what, orders)
        }),
        pick: open.map(|(_, what)| what),
        hover,
    })
}

/// A queued strike, recon or rebase as a line on the map, from the aircraft's base (TS `airOrderLines`; attack ink
/// for a strike). None for any other order, or an aircraft not the viewer's.
pub fn air_order_line(view: &PlayerView, order: &Order) -> Option<crate::marks::PendingLine> {
    let (plane, to, attack) = match order {
        Order::AirStrike { plane, target } => (*plane, *target, true),
        Order::AirRecon { plane, target } => (*plane, *target, false),
        Order::Rebase { plane, to } => {
            (*plane, view.cities.iter().find(|c| c.id == *to)?.pos, false)
        }
        _ => return None,
    };
    let a = view
        .aircraft
        .iter()
        .find(|a| a.id == plane && a.owner == view.me)?;
    let base = view
        .cities
        .iter()
        .find(|c| c.id == a.city && c.owner == view.me)?;
    Some(crate::marks::PendingLine {
        from: base.pos,
        to,
        attack,
    })
}

/// Own aircraft with a target in reach and no answer yet this turn, by id (the native subset of TS
/// `aircraftNeedingOrders`: an aircraft with nothing to strike guards or waits by itself).
pub fn aircraft_needing_orders<'v>(
    view: &'v PlayerView,
    orders: &[Order],
    held: &[UnitId],
) -> Vec<(&'v AircraftView, &'v CityView)> {
    if view.finished {
        return Vec::new();
    }
    let mut out: Vec<_> = view
        .aircraft
        .iter()
        .filter(|a| a.owner == view.me && is_aircraft(a.kind))
        .filter_map(|a| {
            let city = view
                .cities
                .iter()
                .find(|c| c.id == a.city && c.owner == view.me)?;
            matches!(
                air_state(view, city, a, orders, held.contains(&a.id)),
                AirState::Ready { .. }
            )
            .then_some((a, city))
        })
        .collect();
    out.sort_by_key(|(a, _)| a.id);
    out
}

/// TS `airDefenceSpent`: another strike you ordered on `target` meets its Air Defence, so `plane`'s passes it. The
/// Air Defence meets one strike a turn, the lowest aircraft id's whatever the order they were given in; a Stealth
/// Bomber's never counts (core `rules::air::air_defence_at`).
pub fn air_defence_spent(view: &PlayerView, orders: &[Order], plane: UnitId, target: Hex) -> bool {
    view.aircraft.iter().any(|a| {
        a.id < plane
            && a.owner == view.me
            && a.kind != UnitKind::StealthBomber
            && matches!(pending_air_order(view, orders, a.id),
                Some(Order::AirStrike { target: t, .. }) if *t == target)
    })
}

/// TS `strikeOutcome`: what a strike that lands does, in a few words.
pub fn strike_outcome(
    f: &legatum_core::forecast::BattleForecast,
    city: bool,
    walls: &str,
) -> String {
    if let Some(b) = &f.bombard {
        return if b.camp {
            "Destroys the camp (no Gold)".into()
        } else if b.destroys {
            "Destroys the city".into()
        } else {
            format!("−{} population", b.population_lost)
        };
    }
    if let Some(s) = &f.spill {
        return if s.destroys {
            "Destroys the garrison and the city".into()
        } else {
            format!("Destroys the garrison · −{} population", s.population_lost)
        };
    }
    if f.win_chance >= 100 {
        return if !city {
            "Destroys it".into()
        } else if f.garrison.as_ref().is_some_and(|g| !g.shielded) {
            "Destroys the garrison".into()
        } else {
            "Drops it to 0 health".into()
        };
    }
    let walls_hit = if city {
        f.walls
            .map_or(0, |w| w.expected_damage)
            .min(f.expected_damage_to_defender)
    } else {
        0
    };
    let health = f.expected_damage_to_defender - walls_hit;
    if walls_hit == 0 && health <= 0 {
        return "No damage".into();
    }
    let mut parts = Vec::new();
    if walls_hit > 0 {
        parts.push(format!("−{walls_hit} {walls}"));
    }
    if health > 0 {
        parts.push(format!(
            "−{health} {}",
            if city { "city health" } else { "health" }
        ));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_follow_the_web_widest_first() {
        let rings = air_rings(&[UnitKind::Fighter, UnitKind::Bomber]);
        let got: Vec<(i32, bool, &str)> = rings
            .iter()
            .map(|r| (r.radius, r.guard, r.label.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                (8, false, "Bomber strikes 8 tiles"),
                (
                    5,
                    true,
                    "Fighter Air Superiority and strikes within 5 tiles"
                ),
            ]
        );
        // A Stealth Bomber reaches the whole map: no ring.
        assert!(air_rings(&[UnitKind::StealthBomber]).is_empty());
    }

    /// Which strikes the Air Defence meets, as `air_defence_spent` says it and as the turn resolves it.
    #[test]
    fn an_air_defence_is_spent_on_the_strike_that_resolution_says_it_meets() {
        use legatum_core::state::{Aircraft, GameSetup, Map};
        use legatum_core::{BuildingKind, Event, Faction, Terrain, game, resolve_turn};
        let setup = GameSetup::standard(3, [Faction::Switzerland, Faction::Byzantium]);
        let map = Map::new(setup.width, setup.height, Terrain::Grassland);
        let mut s = game::blank_game(&setup, map);
        s.turn = 5;
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            r.state = legatum_core::diplomacy::RelationState::War;
        }
        let me = PlayerId(0);
        let foe = s
            .players
            .iter()
            .find(|p| p.team != s.team_of(me))
            .unwrap()
            .id;
        let target = Hex::from_offset(9, 5);
        let mut found = |owner, at| {
            let settler = game::spawn_unit(&mut s, owner, UnitKind::Settler, at);
            legatum_core::rules::cities::found_city(&mut s, settler, &mut Vec::new()).unwrap()
        };
        let (home, city) = (found(me, Hex::from_offset(3, 5)), found(foe, target));
        let buildings = &mut s.cities.get_mut(&city).unwrap().buildings;
        buildings.insert(BuildingKind::AirDefence);
        game::spawn_unit(&mut s, me, UnitKind::Scout, Hex::from_offset(7, 5));
        let mut base = |kind| {
            let id = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id,
                kind,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            id
        };
        let stealth = base(UnitKind::StealthBomber);
        let (first, second) = (base(UnitKind::Bomber), base(UnitKind::Bomber));
        legatum_core::visibility::update_explored(&mut s);
        let view = legatum_core::player_view(&s, me);
        for ordered in [
            vec![first],
            vec![second],
            vec![first, second],
            vec![second, first],
            vec![stealth, second],
            vec![second, stealth, first],
        ] {
            let orders: Vec<Order> = ordered
                .iter()
                .map(|&plane| Order::AirStrike { plane, target })
                .collect();
            let (_, events) = resolve_turn(&s, &[(me, orders.clone())].into());
            for &plane in ordered.iter().filter(|p| **p != stealth) {
                let met = events.iter().any(|e| {
                    matches!(e, Event::Battle { attacker, ranged: false, .. }
                        if attacker.unit() == Some(plane))
                });
                let landed = events.iter().any(|e| {
                    matches!(e, Event::Battle { attacker, ranged: true, .. }
                        if attacker.unit() == Some(plane))
                });
                assert_ne!(met, landed, "{ordered:?}: {plane:?} fought once");
                let spent = air_defence_spent(&view, &orders, plane, target);
                assert_eq!(spent, landed, "{ordered:?}: {plane:?}");
            }
        }
        // A teammate's older aircraft in reach may strike first; their orders are not in the view (#2532).
        let ours = view.aircraft.iter().find(|a| a.id == second).unwrap();
        let order = [Order::AirStrike {
            plane: second,
            target,
        }];
        let says = |id: UnitId, kind: UnitKind, city: CityId| {
            let mut view = view.clone();
            let mate = view.aircraft.iter_mut().find(|a| a.id == first).unwrap();
            (mate.id, mate.owner, mate.kind, mate.city) = (id, PlayerId(9), kind, city);
            ordered_strike_defence(&view, &order, ours, target)
        };
        // With a strike of yours ahead of it too, this one lands whichever of them is stopped.
        let mut both = view.clone();
        let mut mate = both.aircraft[0].clone();
        (mate.id, mate.owner, mate.kind) = (UnitId(1), PlayerId(9), UnitKind::Bomber);
        both.aircraft.push(mate);
        let two = [first, second].map(|plane| Order::AirStrike { plane, target });
        assert_eq!(
            ordered_strike_defence(&both, &two, ours, target),
            " · Air Defence stops another strike"
        );
        let later = UnitId(second.0 + 1);
        let stops = " · Air Defence stops the strike";
        assert_eq!(
            says(first, UnitKind::Bomber, home),
            " · Air Defence may stop it"
        );
        assert_eq!(says(later, UnitKind::Bomber, home), stops);
        assert_eq!(says(first, UnitKind::StealthBomber, home), stops);
        assert_eq!(
            says(first, UnitKind::Biplane, home),
            stops,
            "out of its reach"
        );
    }

    #[test]
    fn upgrade_effects_say_the_new_reach() {
        assert_eq!(
            upgrade_effect(UnitKind::Fighter),
            "Air Superiority and strikes within 5 tiles"
        );
        for kind in [UnitKind::Fighter, UnitKind::JetFighter] {
            assert_eq!(
                fighter_guard_radius(kind),
                strike_range(kind),
                "{kind:?}: one distance"
            );
        }
        assert!(upgrade_effect(UnitKind::Bomber).starts_with("Strikes 8 tiles away, +"));
    }

    /// `rebase_options` excludes final-turn razing destinations, respecting queued `Order::Raze`
    /// start/stop orders and queued Settler purchases (TS `airWing.ts::rebaseOptions`, `airWing.test.ts`).
    #[test]
    fn rebase_options_respects_queued_raze_and_settler_buys() {
        use crate::tests::{city, game_with, hex, view_of};
        use legatum_core::Faction;
        use legatum_core::diplomacy::RelationState;

        let mut state = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::Peace,
        );
        state.player_mut(PlayerId(0)).gold = 1000;
        let home = city(&mut state, 0, hex(1, 2));
        let dest = city(&mut state, 0, hex(6, 2));
        let mut view = view_of(state, 0);
        let d = view.cities.iter_mut().find(|c| c.id == dest).unwrap();
        d.name = "Emain Macha".into();
        d.population = 1;
        d.razing = false;

        let opt = |v: &PlayerView, orders: &[Order]| {
            rebase_options(v, home, orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap()
        };

        // Free hangar normally available.
        assert!(opt(&view, &[]).available);
        // Queued Raze start at pop 1 makes it unavailable.
        let started = opt(
            &view,
            &[Order::Raze {
                city: dest,
                razing: true,
            }],
        );
        assert!(!started.available);
        assert_eq!(
            started.blocker.as_deref(),
            Some("Emain Macha is razed this turn")
        );

        // Ongoing raze at pop 1 is unavailable unless a Stop raze order is queued.
        view.cities
            .iter_mut()
            .find(|c| c.id == dest)
            .unwrap()
            .razing = true;
        assert!(!opt(&view, &[]).available);
        assert!(
            opt(
                &view,
                &[Order::Raze {
                    city: dest,
                    razing: false,
                }]
            )
            .available
        );

        // Multi-turn raze (pop 2) stays available unless a queued Settler buy drops pop to 1.
        view.cities
            .iter_mut()
            .find(|c| c.id == dest)
            .unwrap()
            .population = 2;
        assert!(opt(&view, &[]).available);
        let bought = opt(
            &view,
            &[Order::BuyItem {
                city: dest,
                item: legatum_core::ProductionItem::Unit {
                    unit: UnitKind::Settler,
                },
            }],
        );
        assert!(!bought.available);
        assert_eq!(
            bought.blocker.as_deref(),
            Some("Emain Macha is razed this turn")
        );
    }

    /// Two German cities at pop 2 building Settlers 1 Production short: when the earlier city
    /// has `no_room = true` its Settler does not complete, so the destination's price does not
    /// rise, the destination finishes its Settler and razes away, and `rebase_options` blocks the
    /// rebase — matching `projected_raze_lost_aircraft` and `resolve_turn`. When the earlier city
    /// has spawn room (or the destination itself has `no_room = true`), the destination survives
    /// and `rebase_options` allows the rebase.
    #[test]
    fn rebase_options_respects_settler_no_room_and_matches_core() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::state::Aircraft;
        use legatum_core::{Faction, ProductionItem, game, player_view, resolve_turn};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);

        let build_case = |block_earlier: bool, block_dest: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Germany, Faction::Rome],
                RelationState::Peace,
            );
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let earlier = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            let home = city(&mut s, 0, hex(2, 8));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            let fill_around = |s: &mut legatum_core::GameState, center: Hex| {
                game::spawn_unit(s, p0, UnitKind::Settler, center);
                for n in center.neighbors() {
                    game::spawn_unit(s, p0, UnitKind::Settler, n);
                }
            };
            if block_earlier {
                fill_around(&mut s, hex(2, 2));
            }
            if block_dest {
                fill_around(&mut s, hex(8, 2));
            }

            let initial_cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let c = s.cities.get_mut(&earlier).unwrap();
                c.population = 2;
                c.producing = (!block_dest).then_some(settler);
                c.production_stored = if block_dest { 0 } else { initial_cost - 1 };
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.producing = Some(settler);
                c.production_stored = initial_cost - 1;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            (s, home, earlier, dest, plane)
        };

        for (label, block_earlier, block_dest, expect_available) in [
            ("earlier city has no_room", true, false, false),
            ("earlier city has spawn room", false, false, true),
            ("destination city has no_room", false, true, true),
        ] {
            let (s, home, earlier, dest, plane) = build_case(block_earlier, block_dest);
            let view = player_view(&s, p0);
            let earlier_no_room = view
                .cities
                .iter()
                .find(|c| c.id == earlier)
                .unwrap()
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .find(|o| o.item == settler)
                .unwrap()
                .no_room;
            let dest_no_room = view
                .cities
                .iter()
                .find(|c| c.id == dest)
                .unwrap()
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .find(|o| o.item == settler)
                .unwrap()
                .no_room;
            assert_eq!(earlier_no_room, block_earlier, "{label}");
            assert_eq!(dest_no_room, block_dest, "{label}");

            let opt = rebase_options(&view, home, &[])
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let rebase = vec![Order::Rebase { plane, to: dest }];
            let projected_lost =
                legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &rebase);
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, rebase)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// With `rule_experiments.settler_escalation`, an earlier Settler completion raises the
    /// destination's Settler cost to 370 (instead of standard 170): a destination with 222 stored
    /// Production cannot finish this turn, so both city and incoming Fighter survive and
    /// `rebase_options` agrees with `projected_raze_lost_aircraft` and `resolve_turn`.
    #[test]
    fn rebase_options_respects_settler_escalation_rule_experiment() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::state::Aircraft;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);
        let mut s = game_with(
            &[0, 1],
            &[Faction::Germany, Faction::Rome],
            RelationState::Peace,
        );
        s.setup.rule_experiments.settler_escalation = true;
        let _enemy_cap = city(&mut s, 1, hex(10, 8));
        let earlier = city(&mut s, 0, hex(2, 2));
        let dest = city(&mut s, 1, hex(8, 2));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

        let initial_cost = legatum_core::economy::production_cost(&s, p0, settler);
        assert_eq!(initial_cost, 220);
        let escalated_cost = legatum_core::economy::settler_production_cost_for(
            &s.setup.rule_experiments,
            Faction::Germany,
            false,
            2,
        );
        assert_eq!(escalated_cost, 370);

        {
            let c = s.cities.get_mut(&earlier).unwrap();
            c.population = 2;
            c.producing = Some(settler);
            c.production_stored = initial_cost - 1;
        }
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.razing = true;
            c.producing = Some(settler);
            // Above standard escalated price (170), well below settler_escalation price (370).
            c.production_stored = 222;
        }
        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: earlier,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        legatum_core::visibility::update_explored(&mut s);

        let view = player_view(&s, p0);
        let opt = rebase_options(&view, earlier, &[])
            .into_iter()
            .find(|o| o.city == dest)
            .unwrap();
        let rebase = vec![Order::Rebase { plane, to: dest }];
        let projected_lost =
            legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &rebase);
        let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, rebase)]));

        assert!(opt.available);
        assert!(projected_lost.is_empty());
        assert!(next.cities.contains_key(&dest));
        assert!(next.aircraft.iter().any(|a| a.id == plane));
    }

    /// Egypt's queued Royal Tomb Build/Pause toggle flips whether a size-2 razing city finishes
    /// its Settler this turn, and `rebase_options` matches `projected_raze_lost_aircraft` and
    /// `resolve_turn` in both directions.
    #[test]
    fn rebase_options_respects_royal_tomb_build_and_pause_toggle() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::state::Aircraft;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);

        for (start_working, order_build) in [(false, true), (true, false)] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Egypt, Faction::Rome],
                RelationState::Peace,
            );
            s.player_mut(p0).tomb_work = start_working;
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            let cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.producing = Some(settler);
                // 1 short of cost: finishes when tomb is paused, waits when tomb is built.
                c.production_stored = cost - 1;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);

            let plan_orders = vec![
                Order::Action {
                    action: legatum_core::orders::Action::Tomb { build: order_build },
                },
                Order::Raze {
                    city: dest,
                    razing: true,
                },
            ];
            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();

            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            // Tomb Build pauses production -> Settler waits -> city & Fighter survive.
            // Tomb Pause restores production -> Settler finishes -> pop 2->1 -> city & Fighter razed.
            assert_eq!(
                opt.available, order_build,
                "start_working={start_working}, order_build={order_build}"
            );
            assert_eq!(
                projected_lost.is_empty(),
                order_build,
                "start_working={start_working}, order_build={order_build}"
            );
            assert_eq!(
                survived, order_build,
                "start_working={start_working}, order_build={order_build}"
            );
        }
    }

    /// Disbanding a friendly unit standing on a surrounded razing city frees a spawn tile before
    /// city production runs: with the disband, the Settler completes (pop 2 -> 1) and both city
    /// and rebased Fighter are destroyed; without it, both survive. `rebase_options` must agree
    /// with `validate_orders`, `projected_raze_lost_aircraft`, and `resolve_turn`.
    #[test]
    fn rebase_options_accounts_for_disband_freeing_spawn_space() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::state::Aircraft;
        use legatum_core::{
            Faction, ProductionItem, game, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);
        let mut s = game_with(
            &[0, 1],
            &[Faction::Germany, Faction::Rome],
            RelationState::Peace,
        );
        let _enemy_cap = city(&mut s, 1, hex(10, 8));
        let home = city(&mut s, 0, hex(2, 2));
        let dest = city(&mut s, 1, hex(8, 2));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

        let center_settler = game::spawn_unit(&mut s, p0, UnitKind::Settler, hex(8, 2));
        for n in hex(8, 2).neighbors() {
            game::spawn_unit(&mut s, p0, UnitKind::Settler, n);
        }

        let initial_cost = legatum_core::economy::production_cost(&s, p0, settler);
        assert_eq!(initial_cost, 470);
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.razing = true;
            c.producing = Some(settler);
            c.production_stored = initial_cost - 1;
        }
        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: home,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        legatum_core::visibility::update_explored(&mut s);

        let view = player_view(&s, p0);
        assert!(
            view.cities
                .iter()
                .find(|c| c.id == dest)
                .unwrap()
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .find(|o| o.item == settler)
                .unwrap()
                .no_room,
            "pre-disband view must report no_room"
        );

        for (label, plan_orders, expect_available) in [
            (
                "1a: disband center Settler frees spawn room",
                vec![Order::DisbandUnit {
                    unit: center_settler,
                }],
                false,
            ),
            ("1b: without disband, spawn room stays full", vec![], true),
        ] {
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "{label}: orders must validate"
            );
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Disbanding an Oil-using unit before `SetProduction` frees Oil so Russia's captured razing
    /// city can start and finish a banked Early Tank this turn, losing a citizen to Mass
    /// Conscription and destroying both city and incoming Fighter; without the disband, the
    /// production switch is blocked by Oil shortage and both survive.
    #[test]
    fn rebase_options_accounts_for_disband_freeing_strategic_resource() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::{
            Faction, ProductionItem, TechId, game, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let p0 = PlayerId(0);
        let mut s = game_with(
            &[0, 1],
            &[Faction::Russia, Faction::Rome],
            RelationState::Peace,
        );
        s.player_mut(p0).techs.insert(TechId::Combustion);
        s.player_mut(p0).techs.insert(TechId::AirPower);
        let _enemy_cap = city(&mut s, 1, hex(10, 8));
        let home = city(&mut s, 0, hex(2, 2));
        let dest = city(&mut s, 1, hex(8, 2));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

        // One improved Oil deposit supplies exactly 3 Oil (2 base + 1 well).
        let oil_tile = hex(3, 2);
        {
            let t = s.map.get_mut(oil_tile).unwrap();
            t.owner = Some(p0);
            t.city = Some(home);
            t.resource = Some(Resource::Oil);
            t.improved = true;
        }
        let tank1 = game::spawn_unit(&mut s, p0, UnitKind::EarlyTank, hex(2, 3));
        let _tank2 = game::spawn_unit(&mut s, p0, UnitKind::EarlyTank, hex(3, 3));
        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: home,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });

        let tank_cost = legatum_core::economy::production_cost(&s, p0, early_tank);
        assert_eq!(tank_cost, 220);
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.razing = true;
            c.producing = None;
            c.production_stored = 0;
            c.production_banked.push(BankedProduction {
                item: early_tank,
                progress: tank_cost - 1,
            });
        }
        legatum_core::visibility::update_explored(&mut s);

        let view = player_view(&s, p0);
        let oil_view = view
            .supply
            .iter()
            .find(|r| r.resource == Resource::Oil)
            .expect("Oil supply view");
        assert_eq!(oil_view.spare, 0, "all 3 Oil must be allocated");
        assert!(
            view.cities
                .iter()
                .find(|c| c.id == dest)
                .unwrap()
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .find(|o| o.item == early_tank)
                .unwrap()
                .resource_blocker
                .is_some(),
            "pre-disband view must report Oil resource_blocker"
        );

        // 2a: disband an Early Tank -> frees 1 Oil -> SetProduction succeeds -> conscription razes city & plane.
        let with_disband = vec![
            Order::DisbandUnit { unit: tank1 },
            Order::SetProduction {
                city: dest,
                item: early_tank,
            },
        ];
        let mut with_disband_turn = with_disband.clone();
        with_disband_turn.push(Order::Rebase { plane, to: dest });
        assert!(
            validate_orders(&s, p0, &with_disband_turn).is_empty(),
            "2a: orders must validate"
        );
        let opt_with = rebase_options(&view, home, &with_disband)
            .into_iter()
            .find(|o| o.city == dest)
            .unwrap();
        let projected_with = legatum_core::rules::cities::projected_raze_lost_aircraft(
            &s,
            p0,
            dest,
            &with_disband_turn,
        );
        let (next_with, _) = resolve_turn(&s, &BTreeMap::from([(p0, with_disband_turn)]));
        assert!(!opt_with.available, "2a: rebase must be blocked");
        assert_eq!(projected_with, vec![plane], "2a: core predicts plane lost");
        assert!(
            !next_with.cities.contains_key(&dest)
                && !next_with.aircraft.iter().any(|a| a.id == plane),
            "2a: city and Fighter must be destroyed"
        );

        // 2b: without disband, Oil stays at 0 -> SetProduction is rejected -> city & Fighter survive.
        let without_disband = vec![Order::SetProduction {
            city: dest,
            item: early_tank,
        }];
        let mut without_disband_turn = without_disband.clone();
        without_disband_turn.push(Order::Rebase { plane, to: dest });
        let opt_without = rebase_options(&view, home, &without_disband)
            .into_iter()
            .find(|o| o.city == dest)
            .unwrap();
        let projected_without = legatum_core::rules::cities::projected_raze_lost_aircraft(
            &s,
            p0,
            dest,
            &without_disband_turn,
        );
        let (next_without, _) = resolve_turn(&s, &BTreeMap::from([(p0, without_disband_turn)]));
        assert!(opt_without.available, "2b: rebase must remain available");
        assert!(
            projected_without.is_empty(),
            "2b: core predicts no lost plane"
        );
        assert!(
            next_without.cities.contains_key(&dest)
                && next_without.aircraft.iter().any(|a| a.id == plane),
            "2b: city and Fighter must survive"
        );
    }

    /// Disbanding a distant Settler lowers Settler escalation cost (170 -> 120) so a razing city
    /// at 150/170 (+3/turn) finishes its Settler this turn and destroys the city and incoming
    /// Fighter; pairing that disband with a Settler purchase elsewhere (or omitting the disband)
    /// keeps the cost at 170 so both survive.
    #[test]
    fn rebase_options_accounts_for_disband_lowering_settler_escalation_cost() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::state::Aircraft;
        use legatum_core::{
            Faction, ProductionItem, game, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);
        let mut s = game_with(
            &[0, 1],
            &[Faction::Germany, Faction::Rome],
            RelationState::Peace,
        );
        s.player_mut(p0).gold = 5000;
        let _enemy_cap = city(&mut s, 1, hex(10, 8));
        let home = city(&mut s, 0, hex(2, 2));
        let dest = city(&mut s, 1, hex(8, 2));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

        let distant_settler = game::spawn_unit(&mut s, p0, UnitKind::Settler, hex(2, 6));
        assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 170);
        {
            let c = s.cities.get_mut(&home).unwrap();
            c.population = 3;
        }
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.razing = true;
            c.producing = Some(settler);
            c.production_stored = 150;
        }
        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: home,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        legatum_core::visibility::update_explored(&mut s);

        let view = player_view(&s, p0);
        for (label, plan_orders, expect_available) in [
            (
                "3a: disband distant Settler drops cost 170 -> 120",
                vec![Order::DisbandUnit {
                    unit: distant_settler,
                }],
                false,
            ),
            (
                "3b: disband + Settler buy at home keeps cost at 170",
                vec![
                    Order::DisbandUnit {
                        unit: distant_settler,
                    },
                    Order::BuyItem {
                        city: home,
                        item: settler,
                    },
                ],
                true,
            ),
            ("3c: without disband, cost stays 170", vec![], true),
        ] {
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "{label}: orders must validate"
            );
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Buying an explored unowned Oil tile supplies Oil immediately in Phase 1 so Russia's
    /// captured razing destination can start (`SetProduction` or `SetProductionQueue`) or buy
    /// (`BuyItem`) an Early Tank, losing a citizen to Mass Conscription and burning this turn;
    /// reversing the order (`SetProduction` before `BuyTile`) or omitting `BuyTile` keeps Oil at
    /// 0, rejects the build/buy, and spares both city and incoming Fighter. Also verifies the
    /// `#3297` idle production prompt (`pending_decisions`) skips the city when `BuyTile` +
    /// `BuyItem` burns it and still prompts when `BuyTile` is omitted.
    #[test]
    fn rebase_options_and_idle_prompt_account_for_buy_tile_strategic_supply() {
        use crate::plan::{Decision, pending_decisions};
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::{
            Faction, ProductionItem, TechId, game, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let p0 = PlayerId(0);
        let mut s = game_with(
            &[0, 1],
            &[Faction::Russia, Faction::Rome],
            RelationState::Peace,
        );
        s.player_mut(p0).techs.insert(TechId::Combustion);
        s.player_mut(p0).techs.insert(TechId::AirPower);
        s.player_mut(p0).gold = 5000;
        let _enemy_cap = city(&mut s, 1, hex(10, 8));
        let home = city(&mut s, 0, hex(2, 2));
        let dest = city(&mut s, 1, hex(8, 2));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

        // One improved Oil deposit supplies 3 Oil (2 base + 1 well); 2 Early Tanks + 1 Fighter
        // consume all 3/3 Oil.
        let owned_oil = hex(3, 2);
        {
            let t = s.map.get_mut(owned_oil).unwrap();
            t.owner = Some(p0);
            t.city = Some(home);
            t.resource = Some(Resource::Oil);
            t.improved = true;
        }
        // Explored unowned Oil deposit beside home's borders at offset (4, 2).
        let buy_oil = hex(4, 2);
        {
            let t = s.map.get_mut(buy_oil).unwrap();
            t.owner = None;
            t.city = None;
            t.resource = Some(Resource::Oil);
            t.improved = false;
        }
        let _tank1 = game::spawn_unit(&mut s, p0, UnitKind::EarlyTank, hex(2, 3));
        let _tank2 = game::spawn_unit(&mut s, p0, UnitKind::EarlyTank, hex(3, 3));
        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: home,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });

        let tank_cost = legatum_core::economy::production_cost(&s, p0, early_tank);
        assert_eq!(tank_cost, 220);
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.razing = true;
            c.producing = None;
            c.production_stored = 0;
            c.production_banked.push(BankedProduction {
                item: early_tank,
                progress: tank_cost - 1,
            });
        }
        legatum_core::visibility::update_explored(&mut s);

        let view = player_view(&s, p0);
        let oil_view = view
            .supply
            .iter()
            .find(|r| r.resource == Resource::Oil)
            .expect("Oil supply view");
        assert_eq!(oil_view.spare, 0, "all 3 Oil must be allocated");
        assert!(
            view.cities
                .iter()
                .find(|c| c.id == home)
                .unwrap()
                .detail
                .as_ref()
                .unwrap()
                .buyable_tiles
                .iter()
                .any(|bt| bt.tile == buy_oil),
            "Oil tile at (4, 2) must be buyable by home"
        );

        let buy_tile = Order::BuyTile {
            city: home,
            tile: buy_oil,
        };
        let set_prod = Order::SetProduction {
            city: dest,
            item: early_tank,
        };
        let set_queue = Order::SetProductionQueue {
            city: dest,
            queue: vec![early_tank],
        };

        for (label, plan_orders, expect_valid, expect_available) in [
            (
                "1a: BuyTile(Oil) + SetProduction(EarlyTank) burns city and Fighter",
                vec![buy_tile.clone(), set_prod.clone()],
                true,
                false,
            ),
            (
                "1b: BuyTile(Oil) + SetProductionQueue([EarlyTank]) burns city and Fighter",
                vec![buy_tile.clone(), set_queue],
                true,
                false,
            ),
            (
                "1c: reversed SetProduction before BuyTile fails validation and spares Fighter",
                vec![set_prod.clone(), buy_tile.clone()],
                false,
                true,
            ),
            (
                "1d: no-BuyTile control rejects SetProduction and spares Fighter",
                vec![set_prod],
                false,
                true,
            ),
        ] {
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            let errs = validate_orders(&s, p0, &turn_orders);
            assert_eq!(
                errs.is_empty(),
                expect_valid,
                "{label}: validate_orders = {errs:?}"
            );
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }

        // Idle prompt variant (#3297): BuyTile(Oil) + BuyItem(EarlyTank) validates and burns
        // dest (pop 2 -> 1 -> 0), so pending_decisions must skip dest; without BuyTile, BuyItem
        // fails validation, dest survives, and pending_decisions must still prompt for dest.
        let has_dest_prompt = |orders: &[Order]| {
            pending_decisions(&view, orders)
                .iter()
                .any(|d| matches!(d, Decision::City { id, .. } if *id == dest))
        };
        let buy_tank = Order::BuyItem {
            city: dest,
            item: early_tank,
        };
        for (label, plan_orders, expect_valid, expect_dest_survives) in [
            (
                "1e: BuyTile(Oil) + BuyItem(EarlyTank) burns dest and skips idle prompt",
                vec![buy_tile, buy_tank.clone()],
                true,
                false,
            ),
            (
                "1f: BuyItem(EarlyTank) without BuyTile fails and keeps idle prompt",
                vec![buy_tank],
                false,
                true,
            ),
        ] {
            let errs = validate_orders(&s, p0, &plan_orders);
            assert_eq!(
                errs.is_empty(),
                expect_valid,
                "{label}: validate_orders = {errs:?}"
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, plan_orders.clone())]));
            assert_eq!(
                next.cities.contains_key(&dest),
                expect_dest_survives,
                "{label}: core city survival"
            );
            assert_eq!(
                has_dest_prompt(&plan_orders),
                expect_dest_survives,
                "{label}: idle city prompt"
            );
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert_eq!(
                opt.available, expect_dest_survives,
                "{label}: rebase availability"
            );
        }
    }

    /// Purchasing a Workshop in a razing pop-2 German city can push a Settler over the finish
    /// line this turn via (a) Workshop's +2 Production bonus, (b) banked Workshop progress
    /// transferring to the active Settler, or (c) clearing an active Workshop and advancing the
    /// queue to a banked Settler. Verifies `rebase_options` against `validate_orders`,
    /// `projected_raze_lost_aircraft`, and `resolve_turn` with and without `BuyItem(Workshop)`,
    /// plus an insufficient-gold control.
    #[test]
    fn rebase_options_accounts_for_buy_item_building_bonus_bank_and_queue_advance() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::{
            BuildingKind, Faction, ProductionItem, TechId, player_view, resolve_turn,
            validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let workshop = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let p0 = PlayerId(0);

        enum Case {
            SettlerYieldDelta,
            SettlerBankedWorkshop,
            WorkshopQueuedSettler,
        }

        let build = |case: Case, gold: i32| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Germany, Faction::Rome],
                RelationState::Peace,
            );
            s.player_mut(p0).techs.insert(TechId::BronzeWorking);
            s.player_mut(p0).gold = gold;
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 120);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                match case {
                    Case::SettlerYieldDelta => {
                        c.producing = Some(settler);
                        c.production_stored = 116;
                    }
                    Case::SettlerBankedWorkshop => {
                        c.producing = Some(settler);
                        c.production_stored = 90;
                        c.production_banked.push(BankedProduction {
                            item: workshop,
                            progress: 29,
                        });
                    }
                    Case::WorkshopQueuedSettler => {
                        c.producing = Some(workshop);
                        c.production_stored = 0;
                        c.production_queue = vec![settler];
                        c.production_banked.push(BankedProduction {
                            item: settler,
                            progress: 119,
                        });
                    }
                }
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            (s, home, dest, plane)
        };

        for (label, case, gold, with_buy, expect_valid, expect_available) in [
            (
                "2a: active Settler 116/120 + BuyItem(Workshop) (+2 Prod) burns city & Fighter",
                Case::SettlerYieldDelta,
                5000,
                true,
                true,
                false,
            ),
            (
                "2a control: active Settler 116/120 without BuyItem(Workshop) survives",
                Case::SettlerYieldDelta,
                5000,
                false,
                true,
                true,
            ),
            (
                "2a unaffordable: BuyItem(Workshop) with 0 Gold fails validation and spares Fighter",
                Case::SettlerYieldDelta,
                0,
                true,
                false,
                true,
            ),
            (
                "2b: active Settler 90/120 + 29 banked Workshop + BuyItem(Workshop) burns city & Fighter",
                Case::SettlerBankedWorkshop,
                5000,
                true,
                true,
                false,
            ),
            (
                "2b control: active Settler 90/120 + 29 banked Workshop without BuyItem survives",
                Case::SettlerBankedWorkshop,
                5000,
                false,
                true,
                true,
            ),
            (
                "2c: active Workshop + queued Settler (119 banked) + BuyItem(Workshop) advances queue and burns",
                Case::WorkshopQueuedSettler,
                5000,
                true,
                true,
                false,
            ),
            (
                "2c control: active Workshop + queued Settler without BuyItem survives",
                Case::WorkshopQueuedSettler,
                5000,
                false,
                true,
                true,
            ),
        ] {
            let (s, home, dest, plane) = build(case, gold);
            let view = player_view(&s, p0);
            let plan_orders = if with_buy {
                vec![Order::BuyItem {
                    city: dest,
                    item: workshop,
                }]
            } else {
                Vec::new()
            };
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            let errs = validate_orders(&s, p0, &turn_orders);
            assert_eq!(
                errs.is_empty(),
                expect_valid,
                "{label}: validate_orders = {errs:?}"
            );
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// An active all-resource Levy holds newly purchased Oil at zero even when starting Oil
    /// supply is zero (so core omits the "Given up for the Levy" breakdown line). Buying the
    /// first Oil tile + buying the active Workshop leaves Early Tank unsupplied so the queue
    /// skips it and finishes the banked Settler, burning the city and incoming Fighter; without
    /// the Levy, Early Tank starts and both survive. Matches `check_state`, `validate_orders`,
    /// `pending_decisions`, `projected_raze_lost_aircraft`, and `resolve_turn`.
    #[test]
    fn rebase_options_accounts_for_levy_on_first_oil_deposit() {
        use crate::plan::{Decision, pending_decisions};
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::objectives::Levy;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::validation::check_state;
        use legatum_core::{
            BuildingKind, Faction, ProductionItem, game, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let workshop = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let p0 = PlayerId(0);

        let build = |with_levy: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            if with_levy {
                s.player_mut(p0).levy = Some(Levy {
                    until: s.turn + 5,
                    resources: Resource::STRATEGIC.to_vec(),
                });
            }
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            // Improved Iron deposit + 3 Phalangites (valid Levy preconditions) and no owned Oil.
            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Iron);
                t.improved = true;
            }
            for at in [hex(1, 2), hex(2, 3), hex(3, 3)] {
                game::spawn_unit(&mut s, p0, UnitKind::Phalangite, at);
            }
            // Unowned Oil deposit buyable from home at offset (4, 2).
            let buy_oil = hex(4, 2);
            {
                let t = s.map.get_mut(buy_oil).unwrap();
                t.owner = None;
                t.city = None;
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });

            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.producing = Some(workshop);
                c.production_stored = 0;
                c.production_queue = vec![early_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: 107,
                });
            }
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");
            (s, home, dest, plane, buy_oil)
        };

        for (label, with_levy, expect_available) in [
            (
                "active all-resource Levy holds bought Oil at 0 -> EarlyTank skipped -> Settler burns city & Fighter",
                true,
                false,
            ),
            (
                "control without Levy -> bought Oil supplies EarlyTank -> city & Fighter survive",
                false,
                true,
            ),
        ] {
            let (s, home, dest, plane, buy_oil) = build(with_levy);
            let view = player_view(&s, p0);
            let oil_view = view
                .supply
                .iter()
                .find(|r| r.resource == Resource::Oil)
                .expect("Oil supply view");
            // With zero starting Oil, core omits any Levy line from supplied.parts.
            assert!(
                oil_view.supplied.parts.is_empty(),
                "{label}: starting Oil supply parts must be empty"
            );

            let plan_orders = vec![
                Order::BuyTile {
                    city: home,
                    tile: buy_oil,
                },
                Order::BuyItem {
                    city: dest,
                    item: workshop,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);
            let has_dest_prompt = pending_decisions(&view, &plan_orders)
                .iter()
                .any(|d| matches!(d, Decision::City { id, .. } if *id == dest));

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
            assert!(!has_dest_prompt, "{label}: dest is actively producing");
        }
    }

    /// Russian Mass Conscription (`BuyItem` of Spearman or Early Tank) immediately releases a
    /// grown tile (`rules::cities::shrink_territory`). When home owns grown Hills at (0,2) and
    /// (4,2) and purchased Desert at (2,0), buying a conscript unit releases a Hill, dropping
    /// home from +7 to +5 so home stops at 106/108 instead of completing its Settler, keeping
    /// the destination's Settler at 108 and burning both city and incoming Fighter. Omitting the
    /// purchase, or swapping which of (4,2) and (2,0) was purchased so Desert is released
    /// instead, lets home complete its Settler and spares both city and Fighter.
    #[test]
    fn rebase_options_accounts_for_mass_conscription_releasing_worked_tile() {
        use crate::plan::{Decision, pending_decisions};
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let p0 = PlayerId(0);

        let build = |desert_purchased: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            let enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            // Unimproved Oil at (3,2) in home's founding ring supplies 2 Oil (1 Fighter +
            // 1 EarlyTank) with no Production bonus, so home produces +7 (1 center + 2 capital +
            // 2 Hill + 2 Hill).
            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            // Ring-2 tiles owned by home: Hills at (0,2) and (4,2), Desert at (2,0).
            let hill_a = hex(0, 2);
            let hill_b = hex(4, 2);
            let desert = hex(2, 0);
            for (at, terrain) in [
                (hill_a, Terrain::Hills),
                (hill_b, Terrain::Hills),
                (desert, Terrain::Desert),
            ] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(home);
            }
            {
                let c = s.cities.get_mut(&home).unwrap();
                c.population = 3;
                c.tiles_claimed = 3;
                c.grown_tiles = if desert_purchased {
                    vec![hill_a, hill_b]
                } else {
                    vec![hill_a, desert]
                };
                c.producing = Some(settler);
                c.production_stored = 101;
            }
            assert_eq!(
                legatum_core::economy::city_totals(&s, &s.cities[&home]).production,
                7,
                "home must start at +7 Production"
            );
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);

            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.producing = Some(settler);
                c.production_stored = 107;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");
            (s, enemy_cap, home, dest, plane)
        };

        // Views differing only in `grown_tiles` must serialize differently; a seated rival view
        // seeing a foreign city with nonempty `grown_tiles` omits `CityDetail` / `grown_tiles`
        // (while omniscient `observer_view` intentionally exposes full `CityDetail` for every
        // owner), and `tactical_view` omits `grown_tiles` for all cities.
        let (s_desert_bought, enemy_cap, _, _, _) = build(true);
        let (s_hill_bought, _, _, _, _) = build(false);
        let v_desert_bought = player_view(&s_desert_bought, p0);
        let v_hill_bought = player_view(&s_hill_bought, p0);
        assert_ne!(
            serde_json::to_string(&v_desert_bought).unwrap(),
            serde_json::to_string(&v_hill_bought).unwrap(),
            "PlayerView must distinguish grown_tiles for own cities"
        );
        {
            let mut s_privacy = s_desert_bought.clone();
            let enemy_grown = hex(8, 8);
            {
                let t = s_privacy.map.get_mut(enemy_grown).unwrap();
                t.owner = Some(PlayerId(1));
                t.city = Some(enemy_cap);
            }
            {
                let c = s_privacy.cities.get_mut(&enemy_cap).unwrap();
                c.population = 2;
                c.tiles_claimed = 1;
                c.grown_tiles = vec![enemy_grown];
            }
            legatum_core::game::spawn_unit(&mut s_privacy, p0, UnitKind::Scout, hex(9, 8));
            legatum_core::visibility::update_explored(&mut s_privacy);
            check_state(&s_privacy).expect("privacy fixture must satisfy check_state");
            assert!(
                !s_privacy.cities[&enemy_cap].grown_tiles.is_empty(),
                "rival city must have nonempty grown_tiles on GameState"
            );
            let seated_view = player_view(&s_privacy, p0);
            let visible_rival = seated_view
                .cities
                .iter()
                .find(|c| c.id == enemy_cap)
                .expect("rival city must be visible to seated player");
            assert!(
                visible_rival.detail.is_none(),
                "seated rival view must omit CityDetail / grown_tiles for visible foreign cities"
            );
            let tac_pub = legatum_core::view::tactical_public_view(&s_privacy);
            let tac_view = legatum_core::view::tactical_view(&s_privacy, p0, &tac_pub);
            assert!(
                tac_view
                    .cities
                    .iter()
                    .all(|c| c.detail.as_ref().is_none_or(|d| d.grown_tiles.is_empty())),
                "tactical_view must leave grown_tiles empty"
            );
        }

        for (label, desert_purchased, buy_item, expect_available) in [
            (
                "grown Hills + BuyItem(home, Spearman) releases Hill -> home stops at 106 -> dest burns",
                true,
                Some(spearman),
                false,
            ),
            (
                "grown Hills + BuyItem(home, EarlyTank) releases Hill -> home stops at 106 -> dest burns",
                true,
                Some(early_tank),
                false,
            ),
            (
                "control: no purchase -> home finishes Settler at 108 -> dest cost rises -> both survive",
                true,
                None,
                true,
            ),
            (
                "swapped grown_tiles + BuyItem(home, Spearman) releases Desert -> home finishes -> both survive",
                false,
                Some(spearman),
                true,
            ),
            (
                "swapped grown_tiles + BuyItem(home, EarlyTank) releases Desert -> home finishes -> both survive",
                false,
                Some(early_tank),
                true,
            ),
        ] {
            let (s, _, home, dest, plane) = build(desert_purchased);
            let view = player_view(&s, p0);
            let plan_orders: Vec<Order> = buy_item
                .map(|item| Order::BuyItem { city: home, item })
                .into_iter()
                .collect();
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);
            let has_dest_prompt = pending_decisions(&view, &plan_orders)
                .iter()
                .any(|d| matches!(d, Decision::City { id, .. } if *id == dest));

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
            assert!(!has_dest_prompt, "{label}: dest is actively producing");
        }
    }

    /// Russian Mass Conscription (`BuyItem` of Spearman) in a razing destination releases the
    /// most recently grown tile. When that tile holds the active Mine improvement (either queued
    /// via `SetProductionQueue([Mine(6,2), Settler])` or already active with Settler queued and
    /// 107/108 banked), Phase 6 rejects the now-invalid Mine and advances to the Settler
    /// (restoring its 107 banked progress), completing it, burning the city, and destroying the
    /// incoming Fighter. Reversing `grown_tiles` order (so Desert is released instead) or
    /// omitting the purchase keeps the Mine valid and saves both. Matches `check_state`,
    /// `validate_orders`, `rebase_options`, `projected_raze_lost_aircraft`, and `resolve_turn`.
    #[test]
    fn rebase_options_accounts_for_conscription_releasing_active_mine_site() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::ImprovementKind;
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };
        let p0 = PlayerId(0);

        #[derive(Clone, Copy)]
        enum Variant {
            QueueMineThenSettler,
            MineAlreadyActive,
        }

        let build = |variant: Variant, reverse_grown: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(dest);
            }
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.razing = true;
                c.tiles_claimed = 2;
                c.grown_tiles = if reverse_grown {
                    vec![hill, desert]
                } else {
                    vec![desert, hill]
                };
                match variant {
                    Variant::QueueMineThenSettler => {
                        c.producing = Some(settler);
                        c.production_stored = 107;
                    }
                    Variant::MineAlreadyActive => {
                        c.producing = Some(mine);
                        c.production_stored = 0;
                        c.production_queue = vec![settler];
                        c.production_banked.push(BankedProduction {
                            item: settler,
                            progress: 107,
                        });
                    }
                }
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");
            (s, home, dest, plane)
        };

        for (label, variant, reverse_grown, with_buy, expect_available) in [
            (
                "Variant A: SetProductionQueue([Mine(6,2), Settler]) + BuyItem(Spearman) releases Hill -> Settler burns",
                Variant::QueueMineThenSettler,
                false,
                true,
                false,
            ),
            (
                "Variant B: active Mine(6,2) + queued Settler + BuyItem(Spearman) releases Hill -> Settler burns",
                Variant::MineAlreadyActive,
                false,
                true,
                false,
            ),
            (
                "Control A1: reversed grown_tiles [Hill, Desert] releases Desert -> Mine stays valid -> safe",
                Variant::QueueMineThenSettler,
                true,
                true,
                true,
            ),
            (
                "Control B1: reversed grown_tiles [Hill, Desert] releases Desert -> active Mine stays valid -> safe",
                Variant::MineAlreadyActive,
                true,
                true,
                true,
            ),
            (
                "Control A2: no BuyItem -> Mine stays active -> safe",
                Variant::QueueMineThenSettler,
                false,
                false,
                true,
            ),
            (
                "Control B2: no BuyItem -> active Mine stays valid -> safe",
                Variant::MineAlreadyActive,
                false,
                false,
                true,
            ),
        ] {
            let (s, home, dest, plane) = build(variant, reverse_grown);
            let view = player_view(&s, p0);
            let mut plan_orders = Vec::new();
            if matches!(variant, Variant::QueueMineThenSettler) {
                plan_orders.push(Order::SetProductionQueue {
                    city: dest,
                    queue: vec![mine, settler],
                });
            }
            if with_buy {
                plan_orders.push(Order::BuyItem {
                    city: dest,
                    item: spearman,
                });
            }
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// A queued `Order::SetScienceConversion` after completing the tech tree changes each city's
    /// Production this turn (+50% of city Science when switching to Production, or losing that
    /// bonus when switching away to Gold). With a pop-2 razing destination's Settler at 98/108
    /// (9 Production on Gold conversion, 10 on Production conversion), switching Gold ->
    /// Production completes the Settler and destroys the incoming Fighter, while switching
    /// Production -> Gold drops Production from 10 to 9 and makes the rebase safe. Matches
    /// `check_state`, `validate_orders`, `rebase_options`, `projected_raze_lost_aircraft`, and
    /// `resolve_turn`.
    #[test]
    fn rebase_options_accounts_for_queued_science_conversion() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::types::ScienceConversion;
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);

        let build = |initial_conversion: ScienceConversion| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter() {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            s.player_mut(p0).science_conversion = initial_conversion;
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.producing = Some(settler);
                c.production_stored = 98;
            }
            let expected_prod = match initial_conversion {
                ScienceConversion::Production => 10,
                _ => 9,
            };
            assert_eq!(
                legatum_core::economy::city_totals(&s, &s.cities[&dest]).production,
                expected_prod,
                "dest Production must match initial science_conversion"
            );
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");
            (s, home, dest, plane)
        };

        for (label, initial, switch_to, expect_available) in [
            (
                "Gold -> Production raises dest Production 9 -> 10 (98+10=108) -> Settler burns",
                ScienceConversion::Gold,
                Some(ScienceConversion::Production),
                false,
            ),
            (
                "Control: Gold without conversion order stays at 9 (98+9=107) -> safe",
                ScienceConversion::Gold,
                None,
                true,
            ),
            (
                "Inverse: Production -> Gold lowers dest Production 10 -> 9 (98+9=107) -> safe",
                ScienceConversion::Production,
                Some(ScienceConversion::Gold),
                true,
            ),
            (
                "Inverse control: Production without conversion order stays at 10 (98+10=108) -> burns",
                ScienceConversion::Production,
                None,
                false,
            ),
        ] {
            let (s, home, dest, plane) = build(initial);
            let view = player_view(&s, p0);
            let plan_orders: Vec<Order> = switch_to
                .map(|to| Order::SetScienceConversion { to })
                .into_iter()
                .collect();
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Blocker 1 (R6): An incoming Fighter rebase fills the destination's 2/2 hangar (1 resident
    /// Fighter + 1 incoming) in Phase 2 BEFORE Phase 6 production. With
    /// `SetProductionQueue([Fighter, Settler])` and Settler banked at 107/108, the Fighter build
    /// is deferred for lack of hangar room, the banked Settler completes, and razing destroys the
    /// city and BOTH Fighters. Removing the resident Fighter (or disbanding/rebasing it away)
    /// leaves hangar room for the build and saves the city and plane. Also checks that ordinary
    /// idle-city / non-rebase forecasts (`is_razing_final_turn`, `pending_decisions`) are NOT
    /// polluted by a hypothetical candidate rebase, while already-queued `Order::Rebase` orders
    /// ARE projected.
    #[test]
    fn rebase_options_accounts_for_incoming_plane_filling_hangar() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::BTreeMap;

        let fighter = ProductionItem::Unit {
            unit: UnitKind::Fighter,
        };
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);

        #[derive(Clone, Copy)]
        enum ResidentMode {
            Stays,
            Absent,
            Disbanded,
            RebasedAway,
        }

        for (label, mode, expect_available) in [
            (
                "Resident Fighter stays -> incoming fills 2/2 hangar -> Fighter deferred -> Settler burns both",
                ResidentMode::Stays,
                false,
            ),
            (
                "Control: no resident Fighter -> 1/2 hangar -> Fighter builds -> safe",
                ResidentMode::Absent,
                true,
            ),
            (
                "Control: resident Fighter disbanded -> 1/2 hangar -> Fighter builds -> safe",
                ResidentMode::Disbanded,
                true,
            ),
            (
                "Control: resident Fighter rebases away -> 1/2 hangar -> Fighter builds -> safe",
                ResidentMode::RebasedAway,
                true,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let annex =
                matches!(mode, ResidentMode::RebasedAway).then(|| city(&mut s, 0, hex(2, 6)));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = true;
            }
            let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.producing = Some(settler);
                c.production_stored = settler_cost - 1;
            }
            let incoming = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: incoming,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            let resident = if !matches!(mode, ResidentMode::Absent) {
                let id = s.alloc_unit_id();
                s.aircraft.push(Aircraft {
                    id,
                    kind: UnitKind::Fighter,
                    city: dest,
                    hp: 100,
                    xp: 0,
                    promotions: Vec::new(),
                    name: None,
                    record: Default::default(),
                });
                Some(id)
            } else {
                None
            };
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let mut plan_orders = vec![Order::SetProductionQueue {
                city: dest,
                queue: vec![fighter, settler],
            }];
            match mode {
                ResidentMode::Disbanded => {
                    plan_orders.push(Order::DisbandUnit {
                        unit: resident.unwrap(),
                    });
                }
                ResidentMode::RebasedAway => {
                    plan_orders.push(Order::Rebase {
                        plane: resident.unwrap(),
                        to: annex.unwrap(),
                    });
                }
                ResidentMode::Stays | ResidentMode::Absent => {}
            }

            // Ordinary non-rebase forecast must NOT assume a hypothetical candidate rebase.
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            assert!(
                !crate::plan::is_razing_final_turn(&view, dest_view, &plan_orders),
                "{label}: without candidate rebase, dest stays 1/2 hangar and survives"
            );

            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase {
                plane: incoming,
                to: dest,
            });
            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            // Once the rebase IS queued in `orders`, ordinary raze forecast reflects it.
            assert_eq!(
                crate::plan::is_razing_final_turn(&view, dest_view, &turn_orders),
                !expect_available,
                "{label}: queued rebase must update is_razing_final_turn"
            );

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == incoming);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            if !expect_available {
                let mut expected_lost = vec![incoming, resident.unwrap()];
                expected_lost.sort();
                assert_eq!(projected_lost, expected_lost, "{label}: both planes lost");
            }
            assert_eq!(survived, expect_available, "{label}");
        }

        // Verify ordinary idle-city decisions (`pending_decisions`) are NOT polluted by any
        // hypothetical candidate rebase when `home` holds a Fighter and `dest` is idle/razing at
        // pop 2.
        let mut s = game_with(
            &[0, 1],
            &[Faction::Russia, Faction::Rome],
            RelationState::Peace,
        );
        for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
            s.player_mut(p0).techs.insert(t.id);
        }
        let _enemy_cap = city(&mut s, 1, hex(10, 8));
        let home = city(&mut s, 0, hex(2, 2));
        let dest = city(&mut s, 1, hex(8, 2));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.razing = true;
            c.producing = None;
        }
        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: home,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        legatum_core::visibility::update_explored(&mut s);
        let view = player_view(&s, p0);
        assert!(
            crate::plan::pending_decisions(&view, &[])
                .iter()
                .any(|d| matches!(d, crate::plan::Decision::City { id, .. } if *id == dest)),
            "pop-2 razing idle city must still appear in pending_decisions"
        );
    }

    /// Blocker 2 (R6): An earlier city (`home`, lower `CityId`) completes a non-population build
    /// (`Workshop` at `cost - 1`) and advances its queue to `EarlyTank`, reserving the empire's
    /// last Oil. When `BuyItem(Spearman)` conscription releases `dest`'s active Mine site, `dest`
    /// skips its queued `EarlyTank` (0 Oil left), restores 107 banked progress on `Settler`,
    /// completes it, razes `dest`, and destroys the incoming Fighter. Setting `home`'s Workshop
    /// progress to 0 or improving the Oil deposit saves the city and plane. Matches `check_state`,
    /// `validate_orders`, `rebase_options`, `projected_raze_lost_aircraft`, and `resolve_turn`.
    #[test]
    fn rebase_options_accounts_for_earlier_workshop_completion_reserving_last_oil() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::{BuildingKind, ImprovementKind};
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let workshop = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };
        let p0 = PlayerId(0);

        for (label, workshop_about_to_finish, oil_improved, expect_available) in [
            (
                "Home finishes Workshop and advances to EarlyTank reserving last Oil -> dest burns",
                true,
                false,
                false,
            ),
            (
                "Control: home Workshop progress 0 -> Oil stays free -> dest builds EarlyTank -> safe",
                false,
                false,
                true,
            ),
            (
                "Control: improved Oil supplies 3 Oil -> both cities reserve Oil -> safe",
                true,
                true,
                true,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = oil_improved;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(dest);
            }
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);
            let workshop_cost = legatum_core::economy::production_cost(&s, p0, workshop);
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.producing = Some(workshop);
                h.production_stored = if workshop_about_to_finish {
                    workshop_cost - 1
                } else {
                    0
                };
                h.production_queue = vec![early_tank];
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.razing = true;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.producing = Some(mine);
                c.production_stored = 0;
                c.production_queue = vec![early_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: 107,
                });
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let plan_orders = vec![Order::BuyItem {
                city: dest,
                item: spearman,
            }];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Blocker 3 (R6): Competing `Order::UpgradeUnit` orders fall back to Coal when Oil runs out.
    /// With 1 spare Oil and 2 spare Coal, three home Spearmen upgrade in order to `Infantry` (Oil),
    /// `Rifleman` (Coal #1), and `Rifleman` (Coal #2) — consuming the last Oil AND both Coal.
    /// After `BuyItem(Spearman)` releases `dest`'s active Mine site, `dest` skips its queued
    /// `Rifleman` (0 Coal left), restores 107 banked progress on `Settler`, completes it, razes
    /// `dest`, and destroys the incoming Fighter. Omitting the third upgrade or disbanding that
    /// Spearman instead leaves 1 Coal for `dest` and saves both. Matches `check_state`,
    /// `validate_orders`, `rebase_options`, `projected_raze_lost_aircraft`, and `resolve_turn`.
    #[test]
    fn rebase_options_accounts_for_competing_upgrades_falling_back_to_coal() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::ImprovementKind;
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, game, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let rifleman = ProductionItem::Unit {
            unit: UnitKind::Rifleman,
        };
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };
        let p0 = PlayerId(0);

        #[derive(Clone, Copy)]
        enum ThirdUnitOrder {
            Upgrade,
            Omit,
            Disband,
        }

        for (label, third_order, expect_available) in [
            (
                "3 upgrades -> Infantry (Oil), Rifleman (Coal), Rifleman (Coal) -> dest skips Rifleman -> burns",
                ThirdUnitOrder::Upgrade,
                false,
            ),
            (
                "Control: omit 3rd upgrade -> 1 Coal spare -> dest builds Rifleman -> safe",
                ThirdUnitOrder::Omit,
                true,
            ),
            (
                "Control: disband 3rd Spearman -> 1 Coal spare -> dest builds Rifleman -> safe",
                ThirdUnitOrder::Disband,
                true,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            {
                let t = s.map.get_mut(hex(2, 3)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Coal);
                t.improved = false;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(dest);
            }
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.razing = true;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.producing = Some(mine);
                c.production_stored = 0;
                c.production_queue = vec![rifleman, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: 107,
                });
            }
            let s1 = game::spawn_unit(&mut s, p0, UnitKind::Spearman, hex(1, 2));
            let s2 = game::spawn_unit(&mut s, p0, UnitKind::Spearman, hex(2, 3));
            let s3 = game::spawn_unit(&mut s, p0, UnitKind::Spearman, hex(2, 1));
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let mut plan_orders = vec![
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
                Order::UpgradeUnit { unit: s1 },
                Order::UpgradeUnit { unit: s2 },
            ];
            match third_order {
                ThirdUnitOrder::Upgrade => plan_orders.push(Order::UpgradeUnit { unit: s3 }),
                ThirdUnitOrder::Disband => plan_orders.push(Order::DisbandUnit { unit: s3 }),
                ThirdUnitOrder::Omit => {}
            }
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(next.units[&s1].kind, UnitKind::Infantry, "{label}");
            assert_eq!(next.units[&s2].kind, UnitKind::Rifleman, "{label}");
            if matches!(third_order, ThirdUnitOrder::Upgrade) {
                assert_eq!(next.units[&s3].kind, UnitKind::Rifleman, "{label}");
            }
            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Blocker 1 (R7): City growth unlocks a queued population-gated unit (`EarlyTank` under
    /// Russian Mass Conscription, absent from pre-growth `d.options` at pop 1). Starting from the
    /// R6 Workshop fixture with `home` at pop 1, Workshop at 59/60, `EarlyTank` queued, and
    /// `BuyItem(Spearman)` at `dest`: at 50–64 stored Food `home` grows 1 -> 2, completes
    /// Workshop, and reserves the empire's last Oil for `EarlyTank`, causing `dest` to skip its
    /// queued `EarlyTank`, finish its banked Settler, raze, and destroy the incoming Fighter.
    /// At 49 Food (`49 + 15 < 65`), with Workshop at 0, or with improved Oil, both survive.
    #[test]
    fn rebase_options_accounts_for_growth_unlocking_queued_early_tank() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::{BuildingKind, ImprovementKind};
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let workshop = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };
        let p0 = PlayerId(0);

        for (label, home_food, workshop_about_to_finish, oil_improved, expect_available) in [
            (
                "Home pop 1 with 64 Food grows to 2, finishes Workshop, reserves last Oil -> dest burns",
                64,
                true,
                false,
                false,
            ),
            (
                "Boundary: home pop 1 with 50 Food (50 + 15 == 65) grows to 2 -> dest burns",
                50,
                true,
                false,
                false,
            ),
            (
                "Control: home pop 1 with 49 Food (49 + 15 == 64 < 65) stays pop 1 -> EarlyTank discarded -> safe",
                49,
                true,
                false,
                true,
            ),
            (
                "Control: home pop 1 with 64 Food but Workshop at 0 -> Oil stays free -> safe",
                64,
                false,
                false,
                true,
            ),
            (
                "Control: home pop 1 with 64 Food and improved Oil -> both reserve Oil -> safe",
                64,
                true,
                true,
                true,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let t = s.map.get_mut(hex(3, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = oil_improved;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(dest);
            }
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);
            let workshop_cost = legatum_core::economy::production_cost(&s, p0, workshop);
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 1;
                h.food_stored = home_food;
                h.producing = Some(workshop);
                h.production_stored = if workshop_about_to_finish {
                    workshop_cost - 1
                } else {
                    0
                };
                h.production_queue = vec![early_tank];
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.razing = true;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.producing = Some(mine);
                c.production_stored = 0;
                c.production_queue = vec![early_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: 107,
                });
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let plan_orders = vec![Order::BuyItem {
                city: dest,
                item: spearman,
            }];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Blocker 2 (R7): A Phase 1 conscript purchase drops `home` from pop 2 to pop 1, raising
    /// its growth threshold from `data::growth_threshold(2) = 46` to `FIRST_GROWTH = 65` (scaled
    /// by decadence). With founding rings only, both cities at pop 2 building Settlers at 107/108,
    /// and `dest` razing: buying a Spearman at `home` with 31–49 Food leaves `home` at pop 1
    /// (`food_stored + 15 < 65`), so `home` banks its Settler and `dest` finishes at 108, razes,
    /// and destroys the incoming Fighter. Reusing the pre-purchase threshold (46) falsely regrew
    /// `home` at 31–45 Food. Omitting the purchase, reaching 50 Food (65 total), or testing
    /// decadence scaling (20% raises 65 to 81, so 50 burns and 66 survives) all match core.
    #[test]
    fn rebase_options_accounts_for_post_purchase_growth_threshold() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let p0 = PlayerId(0);

        for (label, home_food, buy_home_spearman, decadence_pct, expect_available) in [
            (
                "30 Food + home Spearman (30 + 15 = 45 < 65) -> home stays pop 1 -> dest burns",
                30,
                true,
                0,
                false,
            ),
            (
                "31 Food + home Spearman (31 + 15 = 46 < 65) -> home stays pop 1 -> dest burns",
                31,
                true,
                0,
                false,
            ),
            (
                "45 Food + home Spearman (45 + 15 = 60 < 65) -> home stays pop 1 -> dest burns",
                45,
                true,
                0,
                false,
            ),
            (
                "Boundary: 49 Food + home Spearman (49 + 15 = 64 < 65) -> home stays pop 1 -> dest burns",
                49,
                true,
                0,
                false,
            ),
            (
                "Boundary: 50 Food + home Spearman (50 + 15 = 65 == 65) -> home regrows -> dest price rises -> safe",
                50,
                true,
                0,
                true,
            ),
            (
                "Control: 31 Food, omit home Spearman -> home stays pop 2 and finishes Settler -> safe",
                31,
                false,
                0,
                true,
            ),
            (
                "Decadence 20%: 50 Food + home Spearman (65 < 81) -> home stays pop 1 -> dest burns",
                50,
                true,
                20,
                false,
            ),
            (
                "Decadence 20% boundary: 66 Food + home Spearman (66 + 15 = 81 >= 81) -> home regrows -> safe",
                66,
                true,
                20,
                true,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;
            if decadence_pct > 0 {
                s.setup.rule_experiments.decadence_slope = Some(100);
                s.player_mut(p0).decadence_percent = decadence_pct;
            }
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 2;
                h.food_stored = home_food;
                h.producing = Some(settler);
                h.production_stored = 107;
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.producing = Some(settler);
                c.production_stored = 107;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let plan_orders = if buy_home_spearman {
                vec![Order::BuyItem {
                    city: home,
                    item: spearman,
                }]
            } else {
                Vec::new()
            };
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Blocker 1 (R8): A newly queued Inca Food Tribute (`Action::PayAgeCard`) prevents city
    /// growth on THIS turn (matching core's `food_tribute` active state), so an earlier pop-1
    /// city stops regrowing, banks its Settler instead of raising Settler cost, and the razing
    /// pop-2 destination finishes its Settler and destroys the incoming Fighter. Verifies both
    /// `rebase_options` and `projected_raze_lost_aircraft` against `check_state`,
    /// `validate_orders`, and `resolve_turn`, plus omit-payment and already-active controls.
    #[test]
    fn rebase_options_accounts_for_queued_food_tribute_age_payment() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::objectives::{Objective, card_of};
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);
        let pay_tribute = Order::Action {
            action: Action::PayAgeCard {
                era: 2,
                units: Vec::new(),
            },
        };

        let setup_and_advance = |start_tribute_early: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Inca, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.seed = 7;
            assert_eq!(card_of(&s.setup, 2), Some(Objective::Tribute));
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 0;

            let _rome_cap = city(&mut s, 1, hex(10, 8));
            let base = city(&mut s, 0, hex(2, 8));
            let earlier = city(&mut s, 1, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, earlier, p0, &mut Vec::new());
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let c = s.cities.get_mut(&earlier).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.food_stored = 52;
                c.producing = Some(settler);
                c.production_stored = 146;
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 4;
                c.food_stored = 0;
                c.producing = Some(settler);
                c.production_stored = 146;
            }
            {
                let t = s.map.get_mut(hex(3, 8)).unwrap();
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: base,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 153);
            check_state(&s).expect("initial fixture must satisfy check_state");

            // Turn 1: start razing both (and optionally start Tribute early).
            let mut t1_orders = vec![
                Order::Raze {
                    city: earlier,
                    razing: true,
                },
                Order::Raze {
                    city: dest,
                    razing: true,
                },
            ];
            if start_tribute_early {
                t1_orders.push(pay_tribute.clone());
            }
            assert!(validate_orders(&s, p0, &t1_orders).is_empty());
            let (s, _) = resolve_turn(&s, &BTreeMap::from([(p0, t1_orders)]));
            // Turn 2: empty turn -> populations 1 and 2, both at 152/153.
            let (s, _) = resolve_turn(&s, &BTreeMap::new());
            assert_eq!(s.cities[&earlier].population, 1);
            assert_eq!(s.cities[&dest].population, 2);
            assert_eq!(s.cities[&earlier].production_stored, 152);
            assert_eq!(s.cities[&dest].production_stored, 152);
            check_state(&s).expect("post-setup state must satisfy check_state");
            (s, base, earlier, dest, plane)
        };

        for (label, start_early, queue_pay_now, expect_available) in [
            (
                "R8 Case 1: Stop raze earlier + newly queued Food Tribute -> earlier does not regrow -> dest burns & kills Fighter",
                false,
                true,
                false,
            ),
            (
                "R8 Case 1 control: Stop raze earlier without Food Tribute -> earlier regrows & raises cost -> Fighter survives",
                false,
                false,
                true,
            ),
            (
                "R8 Case 1 active control: Food Tribute started two turns earlier -> dest burns & kills Fighter",
                true,
                false,
                false,
            ),
        ] {
            let (s, base, earlier, dest, plane) = setup_and_advance(start_early);
            let view = player_view(&s, p0);
            let mut plan_orders = vec![Order::Raze {
                city: earlier,
                razing: false,
            }];
            if queue_pay_now {
                plan_orders.push(pay_tribute.clone());
            }
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, base, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            if !expect_available {
                assert_eq!(projected_lost, vec![plane], "{label}");
            }
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Blocker 2 (R8): A queued Emigration Age payment selects target cities from post-purchase
    /// populations (e.g. Russia conscription BuyItem drops dest 5 -> 4 first, then Emigration
    /// halves 4 -> 2, and Settler completion drops 2 -> 1 before the raze tick destroys dest and
    /// the incoming Fighter). Also verifies omitting payment, starting dest at pop 6, and the
    /// Inca no-purchase pop-4 variant against `check_state`, `validate_orders`, `rebase_options`,
    /// `projected_raze_lost_aircraft`, and `resolve_turn`.
    #[test]
    fn rebase_options_accounts_for_queued_emigration_age_payment() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::objectives::{Objective, card_of};
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let p0 = PlayerId(0);
        let pay_emigration = Order::Action {
            action: Action::PayAgeCard {
                era: 2,
                units: Vec::new(),
            },
        };

        for (label, faction, gold, dest_pop, buy_spearman, pay_now, expect_available) in [
            (
                "R8 Case 2: Russia dest pop 5 + BuyItem(Spearman) (5->4) + Raze + Emigration (4->2) + Settler (2->1) -> destroys Fighter",
                Faction::Russia,
                5000,
                5,
                true,
                true,
                false,
            ),
            (
                "R8 Case 2 control: omit Emigration payment -> dest stays pop 3 -> Fighter survives",
                Faction::Russia,
                5000,
                5,
                true,
                false,
                true,
            ),
            (
                "R8 Case 2 control: dest pop 6 -> conscription 5 -> Emigration 3 -> Settler 2 -> Fighter survives",
                Faction::Russia,
                5000,
                6,
                true,
                true,
                true,
            ),
            (
                "R8 Case 2 Inca: pop 4 at both cities, no purchase + Raze + Emigration (4->2) + Settler (2->1) -> destroys Fighter",
                Faction::Inca,
                0,
                4,
                false,
                true,
                false,
            ),
            (
                "R8 Case 2 Inca control: omit Emigration -> dest stays pop 3 -> Fighter survives",
                Faction::Inca,
                0,
                4,
                false,
                false,
                true,
            ),
        ] {
            let mut s = game_with(&[0, 1], &[faction, Faction::Rome], RelationState::Peace);
            s.setup.seed = 9;
            assert_eq!(card_of(&s.setup, 2), Some(Objective::Emigration));
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = gold;

            let _rome_cap = city(&mut s, 1, hex(10, 8));
            let base = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let b = s.cities.get_mut(&base).unwrap();
                b.population = 4;
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = dest_pop;
                c.producing = Some(settler);
                c.production_stored = settler_cost - 1;
            }
            {
                let t = s.map.get_mut(hex(3, 8)).unwrap();
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: base,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());
            check_state(&s).expect("fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let mut plan_orders = Vec::new();
            if buy_spearman {
                plan_orders.push(Order::BuyItem {
                    city: dest,
                    item: spearman,
                });
            }
            plan_orders.push(Order::Raze {
                city: dest,
                razing: true,
            });
            if pay_now {
                plan_orders.push(pay_emigration.clone());
            }
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, base, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            if !expect_available {
                assert_eq!(projected_lost, vec![plane], "{label}");
            }
            assert_eq!(survived, expect_available, "{label}");
        }
    }

    /// Additional Age-card payment parity controls (Levy & Triumph):
    /// 1) Paying a Levy `PayAgeCard` surrenders Oil supply in Phase 1 actions before Phase 6
    ///    queue advancement, forcing an idle razing city to skip its queued Early Tank and
    ///    complete a banked Settler (burning city & Fighter); omitting the Levy leaves spare Oil
    ///    so Early Tank starts and both survive.
    /// 2) Paying a Triumph `PayAgeCard` retires level-3 Oil-using veterans in Phase 1 actions
    ///    before Phase 6, freeing Oil supply so a queued Early Tank starts instead of a banked
    ///    Settler (saving city & Fighter); omitting Triumph leaves 0 Oil and burns both.
    #[test]
    fn rebase_options_accounts_for_queued_levy_and_triumph_age_payments() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::objectives::{Objective, card_of};
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, game, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let p0 = PlayerId(0);

        // --- Part A: Queued Levy turns off Oil supply before Phase 6 ---
        {
            let build_levy = || {
                let mut s = game_with(
                    &[0, 1],
                    &[Faction::Russia, Faction::Rome],
                    RelationState::Peace,
                );
                s.setup.seed = 7;
                for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                    s.player_mut(p0).techs.insert(t.id);
                }
                s.player_mut(p0).gold = 5000;
                let levy_era = (2..=7u8)
                    .find(|&e| card_of(&s.setup, e) == Some(Objective::Levy))
                    .expect("a 1-VP Levy card exists in eras 2..=7");

                let _rome_cap = city(&mut s, 1, hex(10, 8));
                let base = city(&mut s, 0, hex(2, 8));
                let dest = city(&mut s, 1, hex(8, 2));
                legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

                // Mined Oil deposit gives 3 Oil: Fighter (1) + EarlyTank (1) -> 2 Oil users & 1 spare Oil.
                {
                    let t = s.map.get_mut(hex(3, 8)).unwrap();
                    t.resource = Some(Resource::Oil);
                    t.improved = true;
                }
                game::spawn_unit(&mut s, p0, UnitKind::EarlyTank, hex(1, 8));
                let plane = s.alloc_unit_id();
                s.aircraft.push(Aircraft {
                    id: plane,
                    kind: UnitKind::Fighter,
                    city: base,
                    hp: 100,
                    xp: 0,
                    promotions: Vec::new(),
                    name: None,
                    record: Default::default(),
                });

                let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
                {
                    let c = s.cities.get_mut(&dest).unwrap();
                    c.resistance = 0;
                    c.occupied_from = None;
                    c.population = 2;
                    c.razing = true;
                    c.producing = None;
                    c.production_stored = 0;
                    c.production_queue = vec![early_tank, settler];
                    c.production_banked.push(BankedProduction {
                        item: settler,
                        progress: settler_cost - 1,
                    });
                }
                legatum_core::visibility::update_explored(&mut s);
                legatum_core::scoring::update(&mut s, &mut Vec::new());
                check_state(&s).expect("levy fixture must satisfy check_state");
                (s, base, dest, plane, levy_era)
            };

            for (label, pay_levy, expect_available) in [
                (
                    "Queued Levy cuts Oil supply to 0 -> EarlyTank skipped -> Settler burns dest & Fighter",
                    true,
                    false,
                ),
                (
                    "Control without Levy -> spare Oil starts EarlyTank -> dest & Fighter survive",
                    false,
                    true,
                ),
            ] {
                let (s, base, dest, plane, levy_era) = build_levy();
                let view = player_view(&s, p0);
                let plan_orders = if pay_levy {
                    vec![Order::Action {
                        action: Action::PayAgeCard {
                            era: levy_era,
                            units: Vec::new(),
                        },
                    }]
                } else {
                    Vec::new()
                };
                let mut turn_orders = plan_orders.clone();
                turn_orders.push(Order::Rebase { plane, to: dest });

                let errs = validate_orders(&s, p0, &turn_orders);
                assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

                let opt = rebase_options(&view, base, &plan_orders)
                    .into_iter()
                    .find(|o| o.city == dest)
                    .unwrap();
                let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &s,
                    p0,
                    dest,
                    &turn_orders,
                );
                let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
                let survived =
                    next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

                assert_eq!(opt.available, expect_available, "{label}");
                assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
                assert_eq!(survived, expect_available, "{label}");
            }
        }

        // --- Part B: Queued Triumph retires Oil-using veterans, freeing Oil before Phase 6 ---
        {
            let build_triumph = || {
                let mut s = game_with(
                    &[0, 1],
                    &[Faction::Russia, Faction::Rome],
                    RelationState::Peace,
                );
                s.setup.seed = 7;
                for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                    s.player_mut(p0).techs.insert(t.id);
                }
                s.player_mut(p0).gold = 5000;
                let triumph_era = (2..=7u8)
                    .find(|&e| card_of(&s.setup, e) == Some(Objective::Triumph))
                    .expect("a 1-VP Triumph card exists in eras 2..=7");

                let _rome_cap = city(&mut s, 1, hex(10, 8));
                let base = city(&mut s, 0, hex(2, 8));
                let dest = city(&mut s, 1, hex(8, 2));
                legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

                // Mined Oil deposit gives 3 Oil: Fighter (1) + 2 veteran EarlyTanks (2) -> 0 spare Oil.
                {
                    let t = s.map.get_mut(hex(3, 8)).unwrap();
                    t.resource = Some(Resource::Oil);
                    t.improved = true;
                }
                let vet1 = game::spawn_unit(&mut s, p0, UnitKind::EarlyTank, hex(1, 8));
                let vet2 = game::spawn_unit(&mut s, p0, UnitKind::EarlyTank, hex(2, 7));
                for v in [vet1, vet2] {
                    s.units.get_mut(&v).unwrap().xp = 500;
                }
                let plane = s.alloc_unit_id();
                s.aircraft.push(Aircraft {
                    id: plane,
                    kind: UnitKind::Fighter,
                    city: base,
                    hp: 100,
                    xp: 0,
                    promotions: Vec::new(),
                    name: None,
                    record: Default::default(),
                });

                let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
                {
                    let c = s.cities.get_mut(&dest).unwrap();
                    c.resistance = 0;
                    c.occupied_from = None;
                    c.population = 2;
                    c.razing = true;
                    c.producing = None;
                    c.production_stored = 0;
                    c.production_queue = vec![early_tank, settler];
                    c.production_banked.push(BankedProduction {
                        item: settler,
                        progress: settler_cost - 1,
                    });
                }
                legatum_core::visibility::update_explored(&mut s);
                legatum_core::scoring::update(&mut s, &mut Vec::new());
                check_state(&s).expect("triumph fixture must satisfy check_state");
                (s, base, dest, plane, triumph_era, vec![vet1, vet2])
            };

            for (label, pay_triumph, expect_available) in [
                (
                    "Queued Triumph retires 2 Oil veterans -> frees Oil -> EarlyTank starts -> dest & Fighter survive",
                    true,
                    true,
                ),
                (
                    "Control without Triumph -> 0 spare Oil -> EarlyTank skipped -> Settler burns dest & Fighter",
                    false,
                    false,
                ),
            ] {
                let (s, base, dest, plane, triumph_era, vets) = build_triumph();
                let view = player_view(&s, p0);
                let plan_orders = if pay_triumph {
                    vec![Order::Action {
                        action: Action::PayAgeCard {
                            era: triumph_era,
                            units: vets,
                        },
                    }]
                } else {
                    Vec::new()
                };
                let mut turn_orders = plan_orders.clone();
                turn_orders.push(Order::Rebase { plane, to: dest });

                let errs = validate_orders(&s, p0, &turn_orders);
                assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

                let opt = rebase_options(&view, base, &plan_orders)
                    .into_iter()
                    .find(|o| o.city == dest)
                    .unwrap();
                let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &s,
                    p0,
                    dest,
                    &turn_orders,
                );
                let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
                let survived =
                    next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

                assert_eq!(opt.available, expect_available, "{label}");
                assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
                assert_eq!(survived, expect_available, "{label}");
            }
        }
    }

    /// R9 regression: `ChooseFreeTechs([FusionPower])` waives Factory's Coal supply in Phase 1
    /// actions while retaining Forge's Iron requirement (`resources::idle_tier_with`). Restoring
    /// an idle Factory (+5 Production) and its Assembly Line bonus (+2 Production) lets the
    /// razing city finish its Settler this turn and burn the incoming Fighter.
    ///
    /// Covers both:
    /// 1) Reproducer 1 (Russia seed-9 Emigration + Athens Broadcast + Factory + Settler 93/108 +
    ///    Iron at `(2,7)` + no Coal + `ChooseFreeTechs([FusionPower])`) and its controls (omit
    ///    Fusion Power, missing Iron so Forge stays idle, supplied Coal).
    /// 2) Reproducer 2 (no purchase/payment: seed 7, dest pop 6 57/108 -> raze 4 turns with
    ///    Athens broadcasting on the fourth -> pop 2 93/108) across every remaining cost `14..=22`
    ///    plus missing-Iron and supplied-Coal controls.
    #[test]
    fn rebase_options_accounts_for_fusion_power_waking_idle_factory() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::objectives::{Objective, card_of};
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{
            BuildingKind, Faction, ProductionItem, TechId, player_view, resolve_turn,
            validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let pay_emigration = Order::Action {
            action: Action::PayAgeCard {
                era: 2,
                units: Vec::new(),
            },
        };
        let choose_fusion = Order::Action {
            action: Action::ChooseFreeTechs {
                techs: vec![TechId::FusionPower],
            },
        };

        // --- Reproducer 1 + controls ---
        for (label, has_iron, has_coal, pick_fusion, expect_available) in [
            (
                "R9 Reproducer 1: Fusion Power wakes Coal-idle Factory (+5) & Assembly Line (+2) -> Settler finishes (21 >= 15) -> destroys Fighter",
                true,
                false,
                true,
                false,
            ),
            (
                "R9 control: omit Fusion Power -> Factory stays idle (9 < 15) -> Fighter survives",
                true,
                false,
                false,
                true,
            ),
            (
                "R9 control: missing Iron -> Forge stays idle -> Fusion Power does not wake Factory (14 < 15) -> Fighter survives",
                false,
                false,
                true,
                true,
            ),
            (
                "R9 control: Coal already supplied -> Factory already active (21 >= 15) -> destroys Fighter",
                true,
                true,
                true,
                false,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Athens],
                RelationState::Peace,
            );
            s.setup.seed = 9;
            assert_eq!(card_of(&s.setup, 2), Some(Objective::Emigration));
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;

            let _athens_cap = city(&mut s, 1, hex(10, 8));
            let base = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            assert_eq!(settler_cost, 108, "{label}: expected Settler cost 108");
            {
                let b = s.cities.get_mut(&base).unwrap();
                b.population = 4;
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 5;
                c.buildings.insert(BuildingKind::Factory);
                c.producing = Some(settler);
                c.production_stored = 93;
            }
            {
                let t = s.map.get_mut(hex(3, 8)).unwrap();
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            if has_iron {
                let t = s.map.get_mut(hex(2, 7)).unwrap();
                t.resource = Some(Resource::Iron);
                t.improved = false;
            }
            if has_coal {
                let t = s.map.get_mut(hex(1, 8)).unwrap();
                t.resource = Some(Resource::Coal);
                t.improved = false;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: base,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::rules::actions::apply_actions(
                &mut s,
                p1,
                &[Order::Action {
                    action: Action::Broadcast,
                }],
                &mut Vec::new(),
            );
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());
            check_state(&s).expect("R9 reproducer 1 fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let mut plan_orders = vec![
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                pay_emigration.clone(),
            ];
            if pick_fusion {
                plan_orders.push(choose_fusion.clone());
            }
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, base, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}");
            assert_eq!(projected_lost.is_empty(), expect_available, "{label}");
            if !expect_available {
                assert_eq!(projected_lost, vec![plane], "{label}");
            }
            assert_eq!(survived, expect_available, "{label}");
        }

        // --- Reproducer 2 (no purchase or payment, remaining costs 14..=22 + controls) ---
        let build_no_purchase_turn4 = |has_iron: bool, has_coal: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Athens],
                RelationState::Peace,
            );
            s.setup.seed = 7;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 7) {
                s.player_mut(p0).techs.insert(t.id);
            }

            let _athens_cap = city(&mut s, 1, hex(10, 8));
            let base = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let b = s.cities.get_mut(&base).unwrap();
                b.population = 4;
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 6;
                c.buildings.insert(BuildingKind::Factory);
                c.producing = Some(settler);
                c.production_stored = 57;
            }
            {
                let t = s.map.get_mut(hex(3, 8)).unwrap();
                t.resource = Some(Resource::Oil);
                t.improved = false;
            }
            if has_iron {
                let t = s.map.get_mut(hex(2, 7)).unwrap();
                t.resource = Some(Resource::Iron);
                t.improved = false;
            }
            if has_coal {
                let t = s.map.get_mut(hex(1, 8)).unwrap();
                t.resource = Some(Resource::Coal);
                t.improved = false;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: base,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());

            for turn_idx in 0..4 {
                let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                if turn_idx == 0 {
                    orders.insert(
                        p0,
                        vec![Order::Raze {
                            city: dest,
                            razing: true,
                        }],
                    );
                }
                if turn_idx == 3 {
                    orders.insert(
                        p1,
                        vec![Order::Action {
                            action: Action::Broadcast,
                        }],
                    );
                }
                let (next, _) = resolve_turn(&s, &orders);
                s = next;
            }
            check_state(&s).expect("R9 reproducer 2 fixture must satisfy check_state");
            (s, base, dest, plane)
        };

        let (base_state, base, dest, plane) = build_no_purchase_turn4(true, false);
        assert_eq!(base_state.cities[&dest].population, 2);
        let settler_cost = legatum_core::economy::production_cost(&base_state, p0, settler);
        assert_eq!(settler_cost, 108);
        assert_eq!(base_state.cities[&dest].production_stored, 93);

        // Sweep every remaining cost 14..=22 (and also verify missing Iron / supplied Coal controls).
        for remaining in 14..=22 {
            let mut s = base_state.clone();
            s.cities.get_mut(&dest).unwrap().production_stored = settler_cost - remaining;
            let view = player_view(&s, p0);
            let plan_orders = vec![choose_fusion.clone()];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(
                errs.is_empty(),
                "R9 no-purchase remaining={remaining}: validate_orders = {errs:?}"
            );

            let opt = rebase_options(&view, base, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            // With Fusion Power waking Factory (+5) and Assembly Line (+2), dest produces 21:
            // remaining <= 21 finishes the Settler and destroys the Fighter; remaining == 22 survives.
            let expect_available = remaining > 21;
            assert_eq!(
                opt.available, expect_available,
                "R9 no-purchase remaining={remaining}: rebase_options"
            );
            assert_eq!(
                projected_lost.is_empty(),
                expect_available,
                "R9 no-purchase remaining={remaining}: projected_raze_lost_aircraft"
            );
            assert_eq!(
                survived, expect_available,
                "R9 no-purchase remaining={remaining}: resolve_turn"
            );
        }

        // Missing-Iron, supplied-Coal, and omit-Fusion controls on the no-purchase pop-2 state.
        for (label, has_iron, has_coal, pick_fusion, remaining, expect_available) in [
            (
                "R9 no-purchase omit Fusion control",
                true,
                false,
                false,
                15,
                true,
            ),
            (
                "R9 no-purchase missing Iron control",
                false,
                false,
                true,
                15,
                true,
            ),
            (
                "R9 no-purchase supplied Coal control",
                true,
                true,
                true,
                15,
                false,
            ),
        ] {
            let mut s = base_state.clone();
            if !has_iron {
                s.map.get_mut(hex(2, 7)).unwrap().resource = None;
            }
            if has_coal {
                let t = s.map.get_mut(hex(1, 8)).unwrap();
                t.resource = Some(Resource::Coal);
                t.improved = false;
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            let cost = legatum_core::economy::production_cost(&s, p0, settler);
            s.cities.get_mut(&dest).unwrap().production_stored = cost - remaining;
            check_state(&s).expect("R9 control fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let plan_orders = if pick_fusion {
                vec![choose_fusion.clone()]
            } else {
                Vec::new()
            };
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, base, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}: rebase_options");
            assert_eq!(
                projected_lost.is_empty(),
                expect_available,
                "{label}: projected_raze_lost_aircraft"
            );
            if !expect_available {
                assert_eq!(projected_lost, vec![plane], "{label}");
            }
            assert_eq!(survived, expect_available, "{label}: resolve_turn");
        }
    }

    /// R10 Blocker 1: Phase 6 Production uses the pre-growth yield snapshot, not post-growth
    /// population (Inca choosing Fusion Power / Recursive AI / Stealth Technology as the final
    /// tech, and Russia switching Gold -> Production, plus stored-Production & Food=0 controls).
    #[test]
    fn rebase_options_uses_pre_growth_production_snapshot() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, ScienceConversion, TechId, player_view, resolve_turn,
            validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);

        let build_base =
            |faction: Faction, omit_tech: Option<TechId>, home_food: i32, home_prod: i32| {
                let mut s = game_with(&[0, 1], &[faction, Faction::Athens], RelationState::Peace);
                s.setup.seed = 7;
                for def in legatum_core::eras::TECHS.iter() {
                    if Some(def.id) != omit_tech {
                        s.player_mut(p0).techs.insert(def.id);
                    }
                }
                s.player_mut(p0).science_conversion = if faction == Faction::Inca {
                    ScienceConversion::Production
                } else {
                    ScienceConversion::Gold
                };

                let _athens_cap = city(&mut s, 1, hex(10, 8));
                let home = city(&mut s, 0, hex(2, 8));
                let dest = city(&mut s, 1, hex(8, 2));
                legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

                {
                    let h = s.cities.get_mut(&home).unwrap();
                    h.population = 5;
                    h.food_stored = home_food;
                    h.producing = Some(settler);
                    h.production_stored = home_prod;
                }
                {
                    let d = s.cities.get_mut(&dest).unwrap();
                    d.resistance = 0;
                    d.occupied_from = None;
                    d.razing = true;
                    d.population = 2;
                    d.buildings.clear();
                    d.producing = Some(settler);
                    d.production_stored = 107;
                }
                s.map.get_mut(hex(3, 8)).unwrap().resource = Some(Resource::Oil);
                s.map.get_mut(hex(2, 7)).unwrap().resource = Some(Resource::Iron);
                let plane = s.alloc_unit_id();
                s.aircraft.push(Aircraft {
                    id: plane,
                    kind: UnitKind::Fighter,
                    city: home,
                    hp: 100,
                    xp: 0,
                    promotions: Vec::new(),
                    name: None,
                    record: Default::default(),
                });
                legatum_core::resources::update_supply(&mut s, &mut Vec::new());
                if omit_tech.is_some() {
                    legatum_core::rules::actions::apply_actions(
                        &mut s,
                        p1,
                        &[Order::Action {
                            action: Action::Broadcast,
                        }],
                        &mut Vec::new(),
                    );
                }
                legatum_core::visibility::update_explored(&mut s);
                legatum_core::scoring::update(&mut s, &mut Vec::new());
                check_state(&s).expect("R10 Blocker 1 fixture must satisfy check_state");
                (s, home, dest, plane)
            };

        // Inca last-tech cases: Fusion Power, Recursive AI, Stealth Technology + stored/food controls.
        for (label, omit, home_food, home_prod, expect_available) in [
            (
                "Inca FusionPower pop 5->6 stored 93 (pre-growth 14 -> 107 < 108 -> dest razes)",
                TechId::FusionPower,
                93,
                93,
                false,
            ),
            (
                "Inca FusionPower control stored 92 -> dest razes",
                TechId::FusionPower,
                93,
                92,
                false,
            ),
            (
                "Inca FusionPower control stored 94 -> home finishes Settler, dest survives",
                TechId::FusionPower,
                93,
                94,
                true,
            ),
            (
                "Inca FusionPower control food 0 stored 93 -> dest razes",
                TechId::FusionPower,
                0,
                93,
                false,
            ),
            (
                "Inca RecursiveAi pop 5->6 stored 93 -> dest razes",
                TechId::RecursiveAi,
                93,
                93,
                false,
            ),
            (
                "Inca StealthTechnology pop 5->6 stored 93 -> dest razes",
                TechId::StealthTechnology,
                93,
                93,
                false,
            ),
        ] {
            let (s, home, dest, plane) =
                build_base(Faction::Inca, Some(omit), home_food, home_prod);
            let view = player_view(&s, p0);
            let plan_orders = vec![Order::Action {
                action: Action::ChooseFreeTechs { techs: vec![omit] },
            }];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}: rebase_options");
            assert_eq!(
                projected_lost.is_empty(),
                expect_available,
                "{label}: projected_raze_lost_aircraft"
            );
            assert_eq!(survived, expect_available, "{label}: resolve_turn");
        }

        // Russia all techs switching Gold -> Production while home grows pop 5 -> 6.
        // Compute Russia's exact pre-growth Production after Gold->Production so the boundary case
        // sits 1 Production short of 108 pre-growth (and would falsely reach 108 post-growth).
        let (probe, probe_home, _, _) = build_base(Faction::Russia, None, 93, 0);
        let mut probe_prod_state = probe;
        probe_prod_state.player_mut(p0).science_conversion = ScienceConversion::Production;
        let russia_pre_prod = legatum_core::economy::city_totals(
            &probe_prod_state,
            &probe_prod_state.cities[&probe_home],
        )
        .production;
        let boundary = 108 - russia_pre_prod - 1;
        for (label, home_food, home_prod, expect_available) in [
            (
                "Russia Gold->Prod pop 5->6 at pre-growth boundary (would falsely complete post-growth)",
                93,
                boundary,
                false,
            ),
            ("Russia Gold->Prod control food 0", 0, boundary, false),
            (
                "Russia Gold->Prod control stored -1",
                93,
                boundary - 1,
                false,
            ),
            (
                "Russia Gold->Prod control stored +1 (completes pre-growth)",
                93,
                boundary + 1,
                true,
            ),
        ] {
            let (s, home, dest, plane) = build_base(Faction::Russia, None, home_food, home_prod);
            let view = player_view(&s, p0);
            let plan_orders = vec![Order::SetScienceConversion {
                to: ScienceConversion::Production,
            }];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}: rebase_options");
            assert_eq!(
                projected_lost.is_empty(),
                expect_available,
                "{label}: projected_raze_lost_aircraft"
            );
            assert_eq!(survived, expect_available, "{label}: resolve_turn");
        }
    }

    /// R10 Blocker 2: Inca Mit'a army Food upkeep (`economy::inca_city_food_upkeep_for`) causes
    /// home to starve and drop its Settler, leaving dest's Settler cost at 108 so dest razes
    /// (tested with Fusion Power, Autonomous Systems, Fusion Power + Age 2 Food Tribute, plus
    /// omit-choice and disband-Spearman controls).
    #[test]
    fn rebase_options_accounts_for_inca_army_food_upkeep() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, ScienceConversion, TechId, Terrain, player_view, resolve_turn,
            validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);

        let build_inca_upkeep = |seed: u64| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Inca, Faction::Athens],
                RelationState::Peace,
            );
            s.setup.seed = seed;
            for def in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 7) {
                s.player_mut(p0).techs.insert(def.id);
            }
            s.player_mut(p0).science_conversion = ScienceConversion::Production;

            let _athens_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            let home_pos = s.cities[&home].pos;
            s.map.get_mut(home_pos).unwrap().terrain = Terrain::Grassland;
            let mut spearmen = Vec::new();
            for (idx, n) in home_pos.neighbors().into_iter().enumerate() {
                s.map.get_mut(n).unwrap().terrain = Terrain::Desert;
                if idx < 3 {
                    spearmen.push(legatum_core::game::spawn_unit(
                        &mut s,
                        p0,
                        UnitKind::Spearman,
                        n,
                    ));
                }
            }
            s.map.get_mut(hex(3, 8)).unwrap().resource = Some(Resource::Oil);

            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 2;
                h.food_stored = 0;
                h.producing = Some(settler);
                h.production_stored = 107;
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.resistance = 0;
                d.occupied_from = None;
                d.razing = true;
                d.population = 2;
                d.buildings.clear();
                d.producing = Some(settler);
                d.production_stored = 107;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::rules::actions::apply_actions(
                &mut s,
                p1,
                &[Order::Action {
                    action: Action::Broadcast,
                }],
                &mut Vec::new(),
            );
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());
            check_state(&s).expect("R10 Blocker 2 fixture must satisfy check_state");
            (s, home, dest, plane, spearmen)
        };

        for (label, pick_tech, disband_one, pay_tribute, expect_available) in [
            (
                "Inca upkeep + FusionPower -> home starves, dest razes",
                Some(TechId::FusionPower),
                false,
                false,
                false,
            ),
            (
                "Inca upkeep + AutonomousSystems -> home starves, dest razes",
                Some(TechId::AutonomousSystems),
                false,
                false,
                false,
            ),
            (
                "Inca upkeep + FusionPower + Food Tribute -> home starves, dest razes",
                Some(TechId::FusionPower),
                false,
                true,
                false,
            ),
            (
                "Inca upkeep control: omit tech choice -> home still starves, dest razes",
                None,
                false,
                false,
                false,
            ),
            (
                "Inca upkeep control: disband 1 Spearman -> 0 upkeep, home finishes Settler, dest survives",
                Some(TechId::FusionPower),
                true,
                false,
                true,
            ),
        ] {
            // Seed 7 has Age 2 objective FoodTribute for Inca (verify when paying tribute).
            let (s, home, dest, plane, spearmen) = build_inca_upkeep(7);
            let view = player_view(&s, p0);
            let mut plan_orders = Vec::new();
            if disband_one {
                plan_orders.push(Order::DisbandUnit { unit: spearmen[0] });
            }
            if let Some(tech) = pick_tech {
                plan_orders.push(Order::Action {
                    action: Action::ChooseFreeTechs { techs: vec![tech] },
                });
            }
            if pay_tribute {
                let (_, price) = legatum_core::objectives::price_for(&s, p0, 2)
                    .expect("Age 2 objective must have a price");
                assert!(
                    matches!(price, legatum_core::objectives::Price::Food { .. }),
                    "{label}: expected Age 2 Food Tribute price for Inca, got {price:?}"
                );
                plan_orders.push(Order::Action {
                    action: Action::PayAgeCard {
                        era: 2,
                        units: Vec::new(),
                    },
                });
            }
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}: rebase_options");
            assert_eq!(
                projected_lost.is_empty(),
                expect_available,
                "{label}: projected_raze_lost_aircraft"
            );
            assert_eq!(survived, expect_available, "{label}: resolve_turn");
        }
    }

    /// R10 Blocker 3: Science converted to Food grows home pop 1->2 so its finished Workshop
    /// starts Early Tank and reserves the last Oil, causing dest to skip Early Tank and complete
    /// its banked Settler (plus 48/50 Food, keeping Gold, and improved-Oil controls).
    #[test]
    fn rebase_options_accounts_for_science_conversion_to_food() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::validation::check_state;
        use legatum_core::{
            BuildingKind, Faction, ProductionItem, ScienceConversion, player_view, resolve_turn,
            validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let workshop = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let p0 = PlayerId(0);

        for (label, home_food, switch_to_food, improve_oil, expect_available) in [
            (
                "Russia Gold->Food at 49 Food: home grows 1->2, Workshop starts EarlyTank, dest razes",
                49,
                true,
                false,
                false,
            ),
            (
                "Control 48 Food: home stays pop 1, Workshop skips EarlyTank, dest starts EarlyTank & survives",
                48,
                true,
                false,
                true,
            ),
            (
                "Control 50 Food: home grows even without conversion, dest razes",
                50,
                false,
                false,
                false,
            ),
            (
                "Control keep Gold at 49 Food: home stays pop 1, dest survives",
                49,
                false,
                false,
                true,
            ),
            (
                "Control improved Oil at 49 Food: spare Oil for both tanks, dest survives",
                49,
                true,
                true,
                true,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Athens],
                RelationState::Peace,
            );
            s.setup.seed = 7;
            for def in legatum_core::eras::TECHS.iter() {
                s.player_mut(p0).techs.insert(def.id);
            }
            s.player_mut(p0).science_conversion = ScienceConversion::Gold;

            let _athens_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 1;
                h.food_stored = home_food;
                h.producing = Some(workshop);
                h.production_stored = 59;
                h.production_queue = vec![early_tank];
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.resistance = 0;
                d.occupied_from = None;
                d.razing = true;
                d.population = 2;
                d.buildings.clear();
                d.producing = None;
                d.production_stored = 0;
                d.production_queue = vec![early_tank, settler];
                d.production_banked = vec![BankedProduction {
                    item: settler,
                    progress: 107,
                }];
            }
            {
                let t = s.map.get_mut(hex(3, 8)).unwrap();
                t.resource = Some(Resource::Oil);
                t.improved = improve_oil;
            }
            s.map.get_mut(hex(2, 7)).unwrap().resource = Some(Resource::Iron);
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());
            check_state(&s).expect("R10 Blocker 3 fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let plan_orders = if switch_to_food {
                vec![Order::SetScienceConversion {
                    to: ScienceConversion::Food,
                }]
            } else {
                Vec::new()
            };
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_available, "{label}: rebase_options");
            assert_eq!(
                projected_lost.is_empty(),
                expect_available,
                "{label}: projected_raze_lost_aircraft"
            );
            assert_eq!(survived, expect_available, "{label}: resolve_turn");
        }
    }

    /// R10 Blocker 4: Autonomous Systems revealing Silicon on a masked center tile raises
    /// Production from 9 to 12 (or 21 to 24 with Fusion Power). `rebase_options` preserves fog
    /// (returning identical output whether Silicon is hidden on the tile or absent), flags
    /// uncertainty instead of offering a misleading safe destination in the ambiguous ranges
    /// 10..=12 and 22..=24, proves survival above them (>= 13 / >= 25), and agrees exactly when
    /// Autonomous Systems is not chosen or already researched.
    #[test]
    fn rebase_options_flags_fog_safe_uncertainty_for_autonomous_systems_silicon_reveal() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{
            BuildingKind, Faction, ProductionItem, TechId, Terrain, player_view, resolve_turn,
            validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);

        let build_turn4 = |has_silicon: bool, already_knows_auto: bool, start_stored: i32| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Athens],
                RelationState::Peace,
            );
            s.setup.seed = 7;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 7) {
                s.player_mut(p0).techs.insert(t.id);
            }
            if already_knows_auto {
                s.player_mut(p0).techs.insert(TechId::AutonomousSystems);
            }

            let _athens_cap = city(&mut s, 1, hex(10, 8));
            let base = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            {
                let b = s.cities.get_mut(&base).unwrap();
                b.population = 4;
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 6;
                c.buildings.insert(BuildingKind::Factory);
                c.producing = Some(settler);
                c.production_stored = start_stored;
            }
            {
                let t = s.map.get_mut(hex(8, 2)).unwrap();
                t.terrain = Terrain::Hills;
                t.resource = has_silicon.then_some(Resource::Silicon);
            }
            s.map.get_mut(hex(3, 8)).unwrap().resource = Some(Resource::Oil);
            s.map.get_mut(hex(2, 7)).unwrap().resource = Some(Resource::Iron);
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: base,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());

            for turn_idx in 0..4 {
                let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                if turn_idx == 0 {
                    orders.insert(
                        p0,
                        vec![Order::Raze {
                            city: dest,
                            razing: true,
                        }],
                    );
                }
                if turn_idx == 3 {
                    orders.insert(
                        p1,
                        vec![Order::Action {
                            action: Action::Broadcast,
                        }],
                    );
                }
                let (next, _) = resolve_turn(&s, &orders);
                s = next;
            }
            check_state(&s).expect("R10 Blocker 4 fixture must satisfy check_state");
            (s, base, dest, plane)
        };

        let (with_si, base, dest, plane) = build_turn4(true, false, 62);
        let (no_si, _, _, _) = build_turn4(false, false, 62);
        assert_eq!(with_si.cities[&dest].population, 2);
        assert_eq!(with_si.cities[&dest].production_stored, 98);
        let cost = legatum_core::economy::production_cost(&with_si, p0, settler);
        assert_eq!(cost, 108);

        // Verify fog preservation in PlayerView: hidden Silicon is NOT exposed on dest center.
        let view_with_si = player_view(&with_si, p0);
        let view_no_si = player_view(&no_si, p0);
        assert_eq!(view_with_si.tile(hex(8, 2)).unwrap().resource, None);
        assert_eq!(view_no_si.tile(hex(8, 2)).unwrap().resource, None);

        // Sweep AutonomousSystems alone across remaining 9..=13 (base prod 9, max with Silicon 12).
        let choose_auto = vec![Order::Action {
            action: Action::ChooseFreeTechs {
                techs: vec![TechId::AutonomousSystems],
            },
        }];
        for remaining in 9..=13 {
            let mut s_si = with_si.clone();
            let mut s_no = no_si.clone();
            s_si.cities.get_mut(&dest).unwrap().production_stored = cost - remaining;
            s_no.cities.get_mut(&dest).unwrap().production_stored = cost - remaining;

            let v_si = player_view(&s_si, p0);
            let v_no = player_view(&s_no, p0);
            let opt_si = rebase_options(&v_si, base, &choose_auto)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let opt_no = rebase_options(&v_no, base, &choose_auto)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();

            // Strict Pillar 6 fog preservation: identical RebaseOption with or without hidden Silicon.
            assert_eq!(opt_si, opt_no, "remaining={remaining}: fog leak!");

            let mut turn_orders = choose_auto.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&s_si, p0, &turn_orders).is_empty());
            let lost_si = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s_si,
                p0,
                dest,
                &turn_orders,
            );
            let (next_si, _) = resolve_turn(&s_si, &BTreeMap::from([(p0, turn_orders)]));
            let survived_si = next_si.cities.contains_key(&dest)
                && next_si.aircraft.iter().any(|a| a.id == plane);
            assert_eq!(
                lost_si.is_empty(),
                survived_si,
                "remaining={remaining}: core parity"
            );

            if remaining <= 9 {
                assert!(!opt_si.available, "remaining={remaining}: definitely razed");
                assert!(
                    opt_si
                        .blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("is razed this turn")),
                    "remaining={remaining}: expected definite raze blocker, got {:?}",
                    opt_si.blocker
                );
            } else if remaining <= 12 {
                // Ambiguous range 10..=12: core destroys Fighter when Silicon is present; client
                // refuses to offer a misleading safe destination and flags uncertainty.
                assert!(
                    !survived_si,
                    "remaining={remaining}: Silicon finishes Settler in core"
                );
                assert!(
                    !opt_si.available,
                    "remaining={remaining}: must not offer unsafe rebase"
                );
                assert!(
                    opt_si
                        .blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("may be razed")),
                    "remaining={remaining}: expected uncertainty blocker, got {:?}",
                    opt_si.blocker
                );
            } else {
                // remaining >= 13: provably survives even with hidden Silicon (+3 -> 12 < 13).
                assert!(survived_si);
                assert!(opt_si.available, "remaining={remaining}: provably safe");
            }
        }

        // Sweep AutonomousSystems + FusionPower across remaining 21..=25 (base 21, max 24).
        let choose_both = vec![Order::Action {
            action: Action::ChooseFreeTechs {
                techs: vec![TechId::AutonomousSystems, TechId::FusionPower],
            },
        }];
        for remaining in 21..=25 {
            let mut s_si = with_si.clone();
            let mut s_no = no_si.clone();
            s_si.cities.get_mut(&dest).unwrap().production_stored = cost - remaining;
            s_no.cities.get_mut(&dest).unwrap().production_stored = cost - remaining;

            let v_si = player_view(&s_si, p0);
            let v_no = player_view(&s_no, p0);
            let opt_si = rebase_options(&v_si, base, &choose_both)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let opt_no = rebase_options(&v_no, base, &choose_both)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert_eq!(opt_si, opt_no, "both remaining={remaining}: fog leak!");

            let mut turn_orders = choose_both.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&s_si, p0, &turn_orders).is_empty());
            let (next_si, _) = resolve_turn(&s_si, &BTreeMap::from([(p0, turn_orders)]));
            let survived_si = next_si.cities.contains_key(&dest)
                && next_si.aircraft.iter().any(|a| a.id == plane);

            if remaining <= 21 {
                assert!(!opt_si.available);
            } else if remaining <= 24 {
                assert!(
                    !survived_si,
                    "both remaining={remaining}: Silicon finishes Settler"
                );
                assert!(
                    !opt_si.available,
                    "both remaining={remaining}: must flag uncertainty"
                );
                assert!(
                    opt_si
                        .blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("may be razed"))
                );
            } else {
                assert!(survived_si);
                assert!(
                    opt_si.available,
                    "both remaining={remaining}: provably safe"
                );
            }
        }

        // Control: omit AutonomousSystems -> no reveal -> exact agreement at remaining 10.
        let opt_no_reveal = rebase_options(&view_with_si, base, &[])
            .into_iter()
            .find(|o| o.city == dest)
            .unwrap();
        assert!(
            opt_no_reveal.available,
            "without reveal, remaining 10 survives"
        );

        // Control: AutonomousSystems already researched -> Silicon visible in view -> exact
        // agreement on both sides of the 12-prod threshold (start at 50 so dest still has pop 2
        // and active Settler after four 12-prod turns).
        let (known_si, k_base, k_dest, k_plane) = build_turn4(true, true, 50);
        assert_eq!(known_si.cities[&k_dest].population, 2);
        assert_eq!(known_si.cities[&k_dest].producing, Some(settler));
        assert_eq!(known_si.cities[&k_dest].production_stored, 98);
        for (remaining, expect_survives) in [(12, false), (13, true)] {
            let mut s_known = known_si.clone();
            s_known.cities.get_mut(&k_dest).unwrap().production_stored = cost - remaining;
            let v_known = player_view(&s_known, p0);
            assert_eq!(
                v_known.tile(hex(8, 2)).unwrap().resource,
                Some(Resource::Silicon)
            );
            let rebase = vec![Order::Rebase {
                plane: k_plane,
                to: k_dest,
            }];
            assert!(
                validate_orders(&s_known, p0, &rebase).is_empty(),
                "known Silicon remaining={remaining}: rebase must be legal"
            );
            let opt_known = rebase_options(&v_known, k_base, &[])
                .into_iter()
                .find(|o| o.city == k_dest)
                .unwrap();
            assert_eq!(
                opt_known.available, expect_survives,
                "known Silicon remaining={remaining}"
            );
            if !expect_survives {
                assert!(
                    opt_known
                        .blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("is razed this turn")),
                    "known Silicon remaining={remaining}: got {:?}",
                    opt_known.blocker
                );
            }
            let (next_known, _) = resolve_turn(&s_known, &BTreeMap::from([(p0, rebase)]));
            let survived = next_known.cities.contains_key(&k_dest)
                && next_known.aircraft.iter().any(|a| a.id == k_plane);
            assert_eq!(
                survived, expect_survives,
                "known Silicon remaining={remaining}: core parity"
            );
        }
    }

    /// R11 Blocker 1: a queued free-tech reveal (Autonomous Systems -> Silicon) can invalidate a
    /// front `Improvement` build (`Mine` on unmasked Hills `(9,2)` needs a `QuartzMine` once
    /// Silicon is revealed), causing core to drop the `Mine` and advance to a banked `Settler`
    /// that completes and razes the destination city. Both active-build and idle-queue paths
    /// (with and without `FusionPower`) must flag fog-safe uncertainty identically with or without
    /// hidden Silicon, while omitting the reveal survives.
    #[test]
    fn rebase_options_flags_uncertainty_when_reveal_can_invalidate_front_improvement() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{
            BuildingKind, Faction, ImprovementKind, ProductionItem, TechId, Terrain, player_view,
            resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let mine_9_2 = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hex(9, 2),
        };
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);

        let build_fixture = |has_tile_silicon: bool, start_stored: i32| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Athens],
                RelationState::Peace,
            );
            s.setup.seed = 7;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 7) {
                s.player_mut(p0).techs.insert(t.id);
            }
            let _athens_cap = city(&mut s, 1, hex(10, 8));
            let base = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            s.cities.get_mut(&base).unwrap().population = 4;
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 6;
                c.buildings.insert(BuildingKind::Factory);
                c.producing = Some(settler);
                c.production_stored = start_stored;
            }
            s.map.get_mut(hex(8, 2)).unwrap().terrain = Terrain::Hills;
            {
                let t = s.map.get_mut(hex(9, 2)).unwrap();
                t.terrain = Terrain::Hills;
                t.resource = has_tile_silicon.then_some(Resource::Silicon);
            }
            s.map.get_mut(hex(3, 8)).unwrap().resource = Some(Resource::Oil);
            s.map.get_mut(hex(2, 7)).unwrap().resource = Some(Resource::Iron);
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: base,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());

            for turn_idx in 0..4 {
                let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                if turn_idx == 0 {
                    orders.insert(
                        p0,
                        vec![Order::Raze {
                            city: dest,
                            razing: true,
                        }],
                    );
                }
                if turn_idx == 3 {
                    orders.insert(
                        p1,
                        vec![Order::Action {
                            action: Action::Broadcast,
                        }],
                    );
                }
                let (next, _) = resolve_turn(&s, &orders);
                s = next;
            }
            check_state(&s).expect("R11 Blocker 1 fixture must satisfy check_state");
            (s, base, dest, plane)
        };

        for (label, start_stored, techs) in [
            ("auto_only", 54, vec![TechId::AutonomousSystems]),
            (
                "auto_plus_fusion",
                42,
                vec![TechId::AutonomousSystems, TechId::FusionPower],
            ),
        ] {
            let (with_si, base, dest, plane) = build_fixture(true, start_stored);
            let (no_si, _, _, _) = build_fixture(false, start_stored);
            assert_eq!(with_si.cities[&dest].population, 2);

            let choose = Order::Action {
                action: Action::ChooseFreeTechs { techs },
            };

            // 1. Active build: SetProductionQueue([Mine at (9,2), Settler]) + ChooseFreeTechs.
            let active_orders = vec![
                Order::SetProductionQueue {
                    city: dest,
                    queue: vec![mine_9_2, settler],
                },
                choose.clone(),
            ];
            let v_si = player_view(&with_si, p0);
            let v_no = player_view(&no_si, p0);
            assert_eq!(v_si.tile(hex(9, 2)).unwrap().resource, None);
            assert_eq!(v_no.tile(hex(9, 2)).unwrap().resource, None);

            let opt_si = rebase_options(&v_si, base, &active_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let opt_no = rebase_options(&v_no, base, &active_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert_eq!(opt_si, opt_no, "{label} active: fog leak!");
            assert!(!opt_si.available, "{label} active: must warn");
            assert!(
                opt_si
                    .blocker
                    .as_deref()
                    .is_some_and(|b| b.contains("may be razed")),
                "{label} active: expected uncertainty blocker, got {:?}",
                opt_si.blocker
            );

            let mut full_active = active_orders.clone();
            full_active.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&with_si, p0, &full_active).is_empty());
            assert!(validate_orders(&no_si, p0, &full_active).is_empty());
            assert_eq!(
                legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &with_si,
                    p0,
                    dest,
                    &full_active
                ),
                vec![plane],
                "{label} active: core destroys Fighter with Silicon"
            );
            let (next_si, _) = resolve_turn(&with_si, &BTreeMap::from([(p0, full_active.clone())]));
            assert!(!next_si.cities.contains_key(&dest));
            assert!(!next_si.aircraft.iter().any(|a| a.id == plane));
            let (next_no, _) = resolve_turn(&no_si, &BTreeMap::from([(p0, full_active)]));
            assert!(next_no.cities.contains_key(&dest));
            assert!(next_no.aircraft.iter().any(|a| a.id == plane));

            // Control: omitting ChooseFreeTechs -> Mine stays valid -> survives.
            let no_reveal_orders = vec![Order::SetProductionQueue {
                city: dest,
                queue: vec![mine_9_2, settler],
            }];
            let opt_safe = rebase_options(&v_si, base, &no_reveal_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(
                opt_safe.available,
                "{label} active no-reveal control must survive, got {:?}",
                opt_safe.blocker
            );

            // 2. Idle queue with banked Settler: producing = None, queue = [Mine at (9,2), Settler].
            let make_idle = |base_state: &legatum_core::GameState| {
                let mut s = base_state.clone();
                let c = s.cities.get_mut(&dest).unwrap();
                c.switch_production(None);
                c.production_queue = vec![mine_9_2, settler];
                check_state(&s).expect("idle queue state must satisfy check_state");
                s
            };
            let idle_si = make_idle(&with_si);
            let idle_no = make_idle(&no_si);
            let idle_orders = vec![choose];
            let opt_idle_si = rebase_options(&player_view(&idle_si, p0), base, &idle_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let opt_idle_no = rebase_options(&player_view(&idle_no, p0), base, &idle_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert_eq!(opt_idle_si, opt_idle_no, "{label} idle: fog leak!");
            assert!(!opt_idle_si.available, "{label} idle: must warn");
            assert!(
                opt_idle_si
                    .blocker
                    .as_deref()
                    .is_some_and(|b| b.contains("may be razed")),
                "{label} idle: expected uncertainty blocker, got {:?}",
                opt_idle_si.blocker
            );

            let mut full_idle = idle_orders.clone();
            full_idle.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&idle_si, p0, &full_idle).is_empty());
            let (next_idle_si, _) =
                resolve_turn(&idle_si, &BTreeMap::from([(p0, full_idle.clone())]));
            assert!(!next_idle_si.cities.contains_key(&dest));
            let (next_idle_no, _) = resolve_turn(&idle_no, &BTreeMap::from([(p0, full_idle)]));
            assert!(next_idle_no.cities.contains_key(&dest));

            // Control: omitting ChooseFreeTechs on idle queue -> Mine starts -> survives.
            let opt_idle_safe = rebase_options(&player_view(&idle_si, p0), base, &[])
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(
                opt_idle_safe.available,
                "{label} idle no-reveal control must survive, got {:?}",
                opt_idle_safe.blocker
            );
        }
    }

    /// R11 Blocker 2: when the masked forecast predicts razing, a hidden deposit revealed by
    /// `ChooseFreeTechs` in an earlier city can finish that city's Settler first, raising `dest`'s
    /// Settler cost and saving `dest` (and the plane). Both fog-equivalent views must report
    /// uncertainty (`"may be razed"`) instead of definite razing (`"is razed this turn"`).
    #[test]
    fn rebase_options_flags_uncertainty_when_earlier_city_reveal_can_save_dest() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::orders::Action;
        use legatum_core::resources::Resource;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{
            BuildingKind, Faction, ProductionItem, TechId, Terrain, player_view, resolve_turn,
            validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);

        let build_base = || {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Athens],
                RelationState::Peace,
            );
            s.setup.seed = 7;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 7) {
                s.player_mut(p0).techs.insert(t.id);
            }
            let _athens_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 8));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            s.cities.get_mut(&home).unwrap().population = 4;
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 6;
                c.buildings.insert(BuildingKind::Factory);
                c.producing = Some(settler);
                c.production_stored = 62;
            }
            s.map.get_mut(hex(8, 2)).unwrap().terrain = Terrain::Hills;
            s.map.get_mut(hex(3, 8)).unwrap().resource = Some(Resource::Oil);
            s.map.get_mut(hex(2, 7)).unwrap().resource = Some(Resource::Iron);
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            legatum_core::scoring::update(&mut s, &mut Vec::new());

            for turn_idx in 0..4 {
                let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                if turn_idx == 0 {
                    orders.insert(
                        p0,
                        vec![Order::Raze {
                            city: dest,
                            razing: true,
                        }],
                    );
                }
                if turn_idx == 3 {
                    orders.insert(
                        p1,
                        vec![Order::Action {
                            action: Action::Broadcast,
                        }],
                    );
                }
                let (next, _) = resolve_turn(&s, &orders);
                s = next;
            }
            (s, home, dest, plane)
        };

        let (turn4, home, dest, plane) = build_base();
        assert!(home < dest);
        assert_eq!(turn4.cities[&dest].population, 2);

        for (label, home_stored, dest_stored, techs) in [
            ("auto_only", 100, 100, vec![TechId::AutonomousSystems]),
            (
                "auto_plus_fusion",
                95,
                88,
                vec![TechId::AutonomousSystems, TechId::FusionPower],
            ),
        ] {
            let prep = |home_has_silicon: bool| {
                let mut s = turn4.clone();
                {
                    let t = s.map.get_mut(hex(2, 8)).unwrap();
                    t.terrain = Terrain::Hills;
                    t.resource = home_has_silicon.then_some(Resource::Silicon);
                }
                {
                    let h = s.cities.get_mut(&home).unwrap();
                    h.producing = Some(settler);
                    h.production_stored = home_stored;
                }
                {
                    let d = s.cities.get_mut(&dest).unwrap();
                    d.producing = Some(settler);
                    d.production_stored = dest_stored;
                }
                legatum_core::resources::update_supply(&mut s, &mut Vec::new());
                legatum_core::visibility::update_explored(&mut s);
                legatum_core::scoring::update(&mut s, &mut Vec::new());
                check_state(&s).expect("R11 Blocker 2 state must satisfy check_state");
                s
            };
            let with_si = prep(true);
            let no_si = prep(false);

            let choose = vec![Order::Action {
                action: Action::ChooseFreeTechs { techs },
            }];
            let v_si = player_view(&with_si, p0);
            let v_no = player_view(&no_si, p0);
            assert_eq!(v_si.tile(hex(2, 8)).unwrap().resource, None);
            assert_eq!(v_no.tile(hex(2, 8)).unwrap().resource, None);

            let opt_si = rebase_options(&v_si, home, &choose)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let opt_no = rebase_options(&v_no, home, &choose)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert_eq!(opt_si, opt_no, "{label}: fog leak!");
            assert!(!opt_si.available, "{label}: must warn");
            assert!(
                opt_si
                    .blocker
                    .as_deref()
                    .is_some_and(|b| b.contains("may be razed")),
                "{label}: expected uncertainty blocker ('may be razed'), got {:?}",
                opt_si.blocker
            );

            let mut full = choose.clone();
            full.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&with_si, p0, &full).is_empty());
            assert!(validate_orders(&no_si, p0, &full).is_empty());

            // Without Silicon on home's center: home does not finish, dest burns with the plane.
            let (next_no, _) = resolve_turn(&no_si, &BTreeMap::from([(p0, full.clone())]));
            assert!(
                !next_no.cities.contains_key(&dest)
                    && !next_no.aircraft.iter().any(|a| a.id == plane),
                "{label}: without Silicon, dest must burn"
            );
            // With Silicon on home's center: home finishes its Settler first, raising dest's cost
            // and saving dest and the plane.
            let (next_si, _) = resolve_turn(&with_si, &BTreeMap::from([(p0, full)]));
            assert!(
                next_si.cities.contains_key(&dest)
                    && next_si.aircraft.iter().any(|a| a.id == plane),
                "{label}: with Silicon, home's Settler must save dest"
            );

            // Control: without ChooseFreeTechs (no reveal), auto_only case is definitely razed.
            if label == "auto_only" {
                let opt_no_reveal = rebase_options(&v_si, home, &[])
                    .into_iter()
                    .find(|o| o.city == dest)
                    .unwrap();
                assert!(!opt_no_reveal.available);
                assert!(
                    opt_no_reveal
                        .blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("is razed this turn")),
                    "without reveal, dest is definitely razed; got {:?}",
                    opt_no_reveal.blocker
                );
            }
        }
    }

    /// R15 Finding 2: Under Industry mode, starting Armour/Aircraft requires `Machines`
    /// (`min(steel_supply, oil_supply)`) on top of raw strategic supply (plus `Silicon` for
    /// Future Armour). With 1 Factory, 2 spare Oil, and 1 Fighter consuming the sole Machine,
    /// Conscription releases the Mine tile, core skips `EarlyTank` for lack of `Machines`, the
    /// banked Settler completes, and the incoming Fighter dies. A second Factory saves it unless
    /// a `Cavalry` upgrade consumes the spare Machine first. Same for `AutonomousArmour` with
    /// `Machines` + `Silicon`.
    #[test]
    fn rebase_options_accounts_for_industry_machines_and_upgrade_supply_r15() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::{BuildingKind, ImprovementKind};
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let auto_armour = ProductionItem::Unit {
            unit: UnitKind::AutonomousArmour,
        };
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };
        let p0 = PlayerId(0);

        for (
            label,
            max_era,
            queued_tank,
            two_factories,
            upgrade_cavalry,
            has_silicon,
            expect_safe,
        ) in [
            (
                "EarlyTank: 1 Factory (sole Machine held by Fighter) -> skipped -> dest razes",
                6u8,
                early_tank,
                false,
                false,
                false,
                false,
            ),
            (
                "EarlyTank control: 2 Factories -> spare Machine starts EarlyTank -> safe",
                6u8,
                early_tank,
                true,
                false,
                false,
                true,
            ),
            (
                "EarlyTank: 2 Factories + Cavalry upgrade consumes spare Machine -> dest razes",
                6u8,
                early_tank,
                true,
                true,
                false,
                false,
            ),
            (
                "AutonomousArmour: 1 Factory with Silicon -> lack of Machines -> dest razes",
                8u8,
                auto_armour,
                false,
                false,
                true,
                false,
            ),
            (
                "AutonomousArmour control: 2 Factories with Silicon -> safe",
                8u8,
                auto_armour,
                true,
                false,
                true,
                true,
            ),
            (
                "AutonomousArmour control: 2 Factories without Silicon -> blocked -> dest razes",
                8u8,
                auto_armour,
                true,
                false,
                false,
                false,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.industry = true;
            legatum_core::industry::rules(&mut s.setup.rule_experiments);
            for t in legatum_core::eras::TECHS
                .iter()
                .filter(|t| t.era <= max_era)
            {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;

            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            for (at, res) in [
                (hex(3, 2), Resource::Oil),
                (hex(1, 2), Resource::Iron),
                (hex(2, 1), Resource::Coal),
            ] {
                let t = s.map.get_mut(at).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(res);
                t.improved = true;
            }
            if has_silicon {
                let t = s.map.get_mut(hex(2, 3)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Silicon);
                t.improved = true;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(dest);
            }
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 108);
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 4;
                h.food_stored = 5;
                h.producing = None;
                h.production_queue.clear();
                if two_factories {
                    h.buildings.insert(BuildingKind::Factory);
                }
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.razing = true;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.buildings.insert(BuildingKind::Factory);
                c.producing = Some(mine);
                c.production_stored = 0;
                c.production_queue = vec![queued_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: 107,
                });
            }
            let cav = upgrade_cavalry.then(|| unit(&mut s, 0, UnitKind::Cavalry, hex(2, 2)));
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("R15 Finding 2 fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let mut plan_orders = Vec::new();
            if let Some(cavalry_id) = cav {
                plan_orders.push(Order::UpgradeUnit { unit: cavalry_id });
            }
            plan_orders.push(Order::BuyItem {
                city: dest,
                item: spearman,
            });
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_safe, "{label}: picker={opt:?}");
            assert_eq!(
                projected_lost.is_empty(),
                expect_safe,
                "{label}: core projected_lost={projected_lost:?}"
            );
            assert_eq!(survived, expect_safe, "{label}: actual resolution survival");
        }
    }

    /// R15 Finding 3: Under Industry mode, a donor Factory city exporting Production along an
    /// unblocked road corridor spends **net** Production (`base + corridor_in - corridor_out`) on
    /// queue completions (`crates/core/src/rules/cities.rs:1403-1412`). When exporting all 16
    /// Production leaves a banked queued Settler at `152/153`, the razing destination survives;
    /// removing the road destroys it. Also covers the resolved-turn Granary + disbanded blocking
    /// Settler path.
    #[test]
    fn rebase_options_accounts_for_industry_road_corridor_net_production_r15() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::BuildingKind;
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let workshop = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let p0 = PlayerId(0);

        let build_base = |with_road: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.industry = true;
            legatum_core::industry::rules(&mut s.setup.rule_experiments);
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;

            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
            let recip = city(&mut s, 0, hex(8, 7));

            for (at, res) in [
                (hex(3, 2), Resource::Oil),
                (hex(1, 2), Resource::Iron),
                (hex(2, 1), Resource::Coal),
            ] {
                let t = s.map.get_mut(at).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(res);
                t.improved = true;
            }
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 4;
                h.food_stored = 5;
                h.producing = None;
                h.production_queue.clear();
                h.buildings.insert(BuildingKind::Factory);
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.buildings.insert(BuildingKind::Factory);
            }
            {
                let r = s.cities.get_mut(&recip).unwrap();
                r.population = 5;
                r.producing = Some(workshop);
                r.production_stored = 0;
            }
            if with_road {
                assert!(legatum_core::roads::connect(&mut s.map, hex(8, 2), &[hex(8, 7)]) > 0);
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            (s, home, dest, recip, plane)
        };

        // 1. Direct idle destination with queued Settler banked at 152/153 (road vs no-road).
        for (label, with_road, expect_safe) in [
            (
                "Road corridor exports all 16 Production -> Settler stays 152/153 -> safe",
                true,
                true,
            ),
            (
                "No-road control -> destination spends 16 Production -> Settler finishes -> razed",
                false,
                false,
            ),
        ] {
            let (mut s, home, dest, _recip, plane) = build_base(with_road);
            let cost = legatum_core::economy::production_cost(&s, p0, settler);
            assert_eq!(cost, 153);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.producing = None;
                c.production_stored = 0;
                c.production_queue = vec![settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: cost - 1,
                });
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("R15 Finding 3 direct fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &[])
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let turn_orders = vec![Order::Rebase { plane, to: dest }];
            assert!(validate_orders(&s, p0, &turn_orders).is_empty(), "{label}");
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_safe, "{label}: picker={opt:?}");
            if !expect_safe {
                assert!(
                    opt.blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("is razed this turn")),
                    "{label}: expected raze blocker, got {:?}",
                    opt.blocker
                );
            }
            assert_eq!(projected_lost.is_empty(), expect_safe, "{label}");
            assert_eq!(survived, expect_safe, "{label}");
        }

        // 2. Resolved-turn path: completed Granary leaves Settler waiting for a free spawn tile,
        //    then disbanding a blocking Settler frees a tile on the next turn (road vs no-road).
        for (label, with_road, expect_safe) in [
            (
                "Resolved Granary + disbanded blocking Settler with road corridor -> safe",
                true,
                true,
            ),
            (
                "Resolved Granary + disbanded blocking Settler without road -> dest razes",
                false,
                false,
            ),
        ] {
            let (mut s, home, dest, _recip, plane) = build_base(with_road);
            let granary_cost = legatum_core::economy::production_cost(&s, p0, granary);
            let dest_prod = legatum_core::economy::city_yields(&s, &s.cities[&dest])
                .total
                .production;
            // Place 6 friendly Settlers on all 6 neighbors first so `post_disband_settler_cost`
            // reflects the exact live-Settler count once the center Settler is disbanded next turn.
            for nb in hex(8, 2).neighbors() {
                unit(&mut s, 0, UnitKind::Settler, nb);
            }
            let post_disband_settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            let blocker_settler = unit(&mut s, 0, UnitKind::Settler, hex(8, 2));
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.razing = false;
                c.producing = Some(granary);
                c.production_stored = (granary_cost - dest_prod).max(0);
                c.production_queue = vec![settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: post_disband_settler_cost - 1,
                });
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("R15 Finding 3 pre-turn fixture must satisfy check_state");

            let (s, _) = resolve_turn(&s, &BTreeMap::new());
            // Granary completed with zero overflow and left `dest` idle with `Settler` waiting
            // in the queue for a free civilian spawn tile.
            assert_eq!(s.cities[&dest].producing, None, "{label}");
            assert_eq!(s.cities[&dest].production_queue, vec![settler], "{label}");
            assert_eq!(s.cities[&dest].production_stored, 0, "{label}");
            check_state(&s).expect("R15 Finding 3 post-Granary state must satisfy check_state");

            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::DisbandUnit {
                    unit: blocker_settler,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "{label}: validate_orders failed"
            );

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_safe, "{label}: picker={opt:?}");
            assert_eq!(projected_lost.is_empty(), expect_safe, "{label}");
            assert_eq!(survived, expect_safe, "{label}");
        }
    }

    /// Provinces Beta (#3351): `rebase_options`, `projected_raze_lost_aircraft`, `validate_orders`,
    /// and `resolve_turn` agree on `Pending`/`Occupied` outposts and `SetCityDisposition` orders
    /// (`Occupy`, `Raze`, `Annex`).
    #[test]
    fn rebase_options_and_projected_raze_match_core_for_provinces_conquest_disposition() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::provinces::{CityDisposition, CityDispositionChoice};
        use legatum_core::state::Aircraft;
        use legatum_core::{
            Faction, Order, PlayerId, TechId, UnitKind, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let p0 = PlayerId(0);
        let mut s = game_with(
            &[0, 1],
            &[Faction::Switzerland, Faction::Rome],
            RelationState::Peace,
        );
        s.setup.rule_experiments.provinces = true;
        s.player_mut(p0).techs.insert(TechId::Flight);
        let home = city(&mut s, 0, hex(2, 2));
        let dest = city(&mut s, 0, hex(6, 2));
        let _enemy = city(&mut s, 1, hex(10, 6));
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.founder = PlayerId(1);
            c.is_capital = false;
            c.original_capital = false;
            c.population = 1;
            c.resistance = 0;
            c.disposition = CityDisposition::Pending;
        }
        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: home,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        legatum_core::resources::update_supply(&mut s, &mut Vec::new());
        legatum_core::visibility::update_explored(&mut s);

        let view = player_view(&s, p0);

        // 1. Unanswered Pending (defaults to Occupied) and explicit Occupy both block rebasing.
        for (label, plan_orders) in [
            ("Unanswered Pending -> Occupied", vec![]),
            (
                "Explicit Occupy",
                vec![Order::SetCityDisposition {
                    city: dest,
                    disposition: CityDispositionChoice::Occupy,
                }],
            ),
        ] {
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(!opt.available, "{label}: expected unavailable, got {opt:?}");
            assert!(
                opt.blocker
                    .as_deref()
                    .is_some_and(|b| b.contains("occupied outpost")),
                "{label}: expected occupied-outpost blocker, got {:?}",
                opt.blocker
            );
            let mut turn_orders = plan_orders;
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                !validate_orders(&s, p0, &turn_orders).is_empty(),
                "{label}: core validate_orders should reject rebase into outpost"
            );
        }

        // 2. SetCityDisposition(Raze) on pop-1 outpost blocks rebasing as final-turn raze.
        let raze_orders = vec![Order::SetCityDisposition {
            city: dest,
            disposition: CityDispositionChoice::Raze,
        }];
        let opt_raze = rebase_options(&view, home, &raze_orders)
            .into_iter()
            .find(|o| o.city == dest)
            .unwrap();
        assert!(!opt_raze.available, "Raze pop-1 should block rebase");
        assert!(
            opt_raze
                .blocker
                .as_deref()
                .is_some_and(|b| b.contains("is razed this turn")),
            "Raze pop-1 blocker mismatch: {:?}",
            opt_raze.blocker
        );
        let mut raze_turn = raze_orders.clone();
        raze_turn.push(Order::Rebase { plane, to: dest });
        assert!(
            !validate_orders(&s, p0, &raze_turn).is_empty(),
            "core validate_orders should reject rebase into pop-1 city set to Raze"
        );
        assert!(
            legatum_core::rules::cities::projected_raze_lost_aircraft(&s, p0, dest, &raze_turn)
                .is_empty(),
            "rejected rebase into pop-1 razing city leaves plane at home"
        );

        // 3. SetCityDisposition(Annex) unlocks rebasing cleanly in both client and core.
        let annex_orders = vec![Order::SetCityDisposition {
            city: dest,
            disposition: CityDispositionChoice::Annex,
        }];
        let opt_annex = rebase_options(&view, home, &annex_orders)
            .into_iter()
            .find(|o| o.city == dest)
            .unwrap();
        assert!(
            opt_annex.available,
            "Annexed city should allow rebase, got {opt_annex:?}"
        );
        let mut annex_turn = annex_orders;
        annex_turn.push(Order::Rebase { plane, to: dest });
        assert!(
            validate_orders(&s, p0, &annex_turn).is_empty(),
            "core validate_orders should allow Annex + Rebase"
        );
        let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, annex_turn)]));
        assert!(next.cities.contains_key(&dest));
        assert!(
            next.aircraft
                .iter()
                .any(|a| a.id == plane && a.city == dest),
            "plane should rebase safely into newly Annexed city"
        );
    }

    /// R16 Finding 2: Disbanding the sole garrison of an `Occupied` outpost suppresses that
    /// outpost's strategic deposits (`resources::deposits_only` / `provinces::deposit_suppressed_by_occupation`),
    /// which cuts Oil supply (and `Machines` supply under Industry), blocking `EarlyTank` so the
    /// banked Settler completes and destroys the razing destination and rebased Fighter. Keeping
    /// the guard or annexing the outpost after disband restores Oil and saves the Fighter. Holds
    /// with both Industry on and Industry off (Provinces on).
    #[test]
    fn rebase_options_accounts_for_outpost_garrison_loss_and_annexation_r16() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::provinces::{CityDisposition, CityDispositionChoice};
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::{BuildingKind, ImprovementKind};
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };
        let p0 = PlayerId(0);

        for industry_on in [true, false] {
            for (label, disband_guard, annex_outpost, expect_safe) in [
                (
                    "Disband sole outpost guard -> Oil suppressed -> EarlyTank skipped -> dest razes",
                    true,
                    false,
                    false,
                ),
                (
                    "Keep outpost guard -> Oil active -> EarlyTank starts -> safe",
                    false,
                    false,
                    true,
                ),
                (
                    "Disband guard + Annex outpost -> Oil restored once -> EarlyTank starts -> safe",
                    true,
                    true,
                    true,
                ),
            ] {
                let mut s = game_with(
                    &[0, 1],
                    &[Faction::Russia, Faction::Rome],
                    RelationState::Peace,
                );
                s.setup.rule_experiments.provinces = true;
                if industry_on {
                    s.setup.industry = true;
                    legatum_core::industry::rules(&mut s.setup.rule_experiments);
                }
                for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                    s.player_mut(p0).techs.insert(t.id);
                }
                s.player_mut(p0).gold = 5000;

                let _enemy_cap = city(&mut s, 1, hex(10, 8));
                let home = city(&mut s, 0, hex(2, 2));
                let dest = city(&mut s, 1, hex(8, 2));
                legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
                let outpost = city(&mut s, 1, hex(2, 7));
                legatum_core::rules::battle::capture_city(&mut s, outpost, p0, &mut Vec::new());
                // Under #3378, active resource leases require a commercial road connecting P0 and P1.
                legatum_core::roads::connect(&mut s.map, hex(2, 2), &[hex(10, 8)]);
                for i in 0..s.map.len() {
                    if s.map.tiles[i].is_road() {
                        s.player_mut(p0).explored.set(i);
                    }
                }

                // Iron & Coal in home; the ONLY improved Oil lies in the Occupied outpost at (3,7).
                for (at, res) in [(hex(1, 2), Resource::Iron), (hex(2, 1), Resource::Coal)] {
                    let t = s.map.get_mut(at).unwrap();
                    t.owner = Some(p0);
                    t.city = Some(home);
                    t.resource = Some(res);
                    t.improved = true;
                }
                {
                    let t = s.map.get_mut(hex(3, 7)).unwrap();
                    t.owner = Some(p0);
                    t.city = Some(outpost);
                    t.resource = Some(Resource::Oil);
                    t.improved = true;
                }
                for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                    let t = s.map.get_mut(at).unwrap();
                    t.terrain = terrain;
                    t.owner = Some(p0);
                    t.city = Some(dest);
                }
                let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
                assert_eq!(settler_cost, 153);
                {
                    let h = s.cities.get_mut(&home).unwrap();
                    h.population = 4;
                    h.food_stored = 5;
                    h.producing = None;
                    h.production_queue.clear();
                    h.buildings.insert(BuildingKind::Factory);
                }
                {
                    let o = s.cities.get_mut(&outpost).unwrap();
                    o.resistance = 0;
                    o.occupied_from = None;
                    o.disposition = CityDisposition::Occupied;
                    o.producing = None;
                    o.production_queue.clear();
                }
                {
                    let c = s.cities.get_mut(&dest).unwrap();
                    c.resistance = 0;
                    c.occupied_from = None;
                    c.disposition = CityDisposition::Annexed;
                    c.population = 3;
                    c.razing = true;
                    c.tiles_claimed = 2;
                    c.grown_tiles = vec![desert, hill];
                    c.buildings.insert(BuildingKind::Factory);
                    c.producing = Some(mine);
                    c.production_stored = 0;
                    c.production_queue = vec![early_tank, settler];
                    c.production_banked.push(BankedProduction {
                        item: settler,
                        progress: settler_cost - 1,
                    });
                }
                let guard = unit(&mut s, 0, UnitKind::Spearman, hex(2, 7));
                let plane = s.alloc_unit_id();
                s.aircraft.push(Aircraft {
                    id: plane,
                    kind: UnitKind::Fighter,
                    city: home,
                    hp: 100,
                    xp: 0,
                    promotions: Vec::new(),
                    name: None,
                    record: Default::default(),
                });
                legatum_core::resources::update_supply(&mut s, &mut Vec::new());
                legatum_core::visibility::update_explored(&mut s);
                check_state(&s).expect("R16 Finding 2 fixture must satisfy check_state");

                let view = player_view(&s, p0);
                let mut plan_orders = Vec::new();
                if disband_guard {
                    plan_orders.push(Order::DisbandUnit { unit: guard });
                }
                if annex_outpost {
                    plan_orders.push(Order::SetCityDisposition {
                        city: outpost,
                        disposition: CityDispositionChoice::Annex,
                    });
                }
                plan_orders.push(Order::BuyItem {
                    city: dest,
                    item: spearman,
                });
                let mut turn_orders = plan_orders.clone();
                turn_orders.push(Order::Rebase { plane, to: dest });

                let errs = validate_orders(&s, p0, &turn_orders);
                assert!(
                    errs.is_empty(),
                    "industry={industry_on} {label}: validate_orders = {errs:?}"
                );

                let opt = rebase_options(&view, home, &plan_orders)
                    .into_iter()
                    .find(|o| o.city == dest)
                    .unwrap();
                let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &s,
                    p0,
                    dest,
                    &turn_orders,
                );
                let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
                let survived =
                    next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

                assert_eq!(
                    opt.available, expect_safe,
                    "industry={industry_on} {label}: picker={opt:?}"
                );
                assert_eq!(
                    projected_lost.is_empty(),
                    expect_safe,
                    "industry={industry_on} {label}: core projected_lost={projected_lost:?}"
                );
                assert_eq!(
                    survived, expect_safe,
                    "industry={industry_on} {label}: actual resolution survival"
                );
            }
        }
    }

    /// R16 Finding 3: Under Provinces + Industry, core schedules idle province member builds
    /// (`provinces::schedule_member_builds_except`) BEFORE taking Phase 6 yields and matching
    /// Factory road corridors. When home (Seat on `Industrialize`) schedules an idle connected
    /// member's `Workshop`, `dest` exports its Production and survives; removing the road, setting
    /// manual override, or issuing an explicit manual skip (`SetProductionQueue([])`) prevents
    /// scheduling/export and destroys `dest` and the Fighter.
    #[test]
    fn rebase_options_accounts_for_province_scheduled_corridor_recipient_r16() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::provinces::{CityDisposition, ProvinceProgramme};
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::BuildingKind;
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let p0 = PlayerId(0);

        for (label, with_road, manual_override, manual_skip, expect_safe) in [
            (
                "Road + Province Industrialize schedules recipient Workshop -> dest exports -> safe",
                true,
                false,
                false,
                true,
            ),
            (
                "No road -> no corridor export -> dest completes Settler and razes",
                false,
                false,
                false,
                false,
            ),
            (
                "Road + recipient manual override -> no Workshop scheduled -> dest razes",
                true,
                true,
                false,
                false,
            ),
            (
                "Road + recipient manual skip (empty queue) -> no Workshop scheduled -> dest razes",
                true,
                false,
                true,
                false,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.industry = true;
            legatum_core::industry::rules(&mut s.setup.rule_experiments);
            s.setup.rule_experiments.provinces = true;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                s.player_mut(p0).techs.insert(t.id);
            }
            s.player_mut(p0).gold = 5000;

            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
            let recip = city(&mut s, 0, hex(8, 7));

            for (at, res) in [
                (hex(3, 2), Resource::Oil),
                (hex(1, 2), Resource::Iron),
                (hex(2, 1), Resource::Coal),
            ] {
                let t = s.map.get_mut(at).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(res);
                t.improved = true;
            }
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 4;
                h.food_stored = 5;
                h.producing = None;
                h.production_queue.clear();
                h.buildings.insert(BuildingKind::Factory);
                h.buildings.insert(BuildingKind::Roadworks);
            }
            legatum_core::provinces::on_building_completed(
                &mut s,
                home,
                BuildingKind::Roadworks,
                &mut Vec::new(),
            );
            assert!(
                s.cities[&home].province_seat,
                "{label}: home must become provincial Seat"
            );
            s.cities.get_mut(&home).unwrap().province_programme =
                Some(ProvinceProgramme::Industrialize);

            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.disposition = CityDisposition::Annexed;
                c.population = 2;
                c.razing = true;
                c.buildings.insert(BuildingKind::Factory);
                c.producing = None;
                c.production_queue = vec![settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: 152,
                });
            }
            {
                let r = s.cities.get_mut(&recip).unwrap();
                r.population = 5;
                r.producing = None;
                r.production_queue.clear();
                r.production_stored = 0;
            }
            if with_road {
                assert!(legatum_core::roads::connect(&mut s.map, hex(8, 2), &[hex(8, 7)]) > 0);
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            assert_eq!(legatum_core::economy::production_cost(&s, p0, settler), 153);
            check_state(&s).expect("R16 Finding 3 fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let mut plan_orders = Vec::new();
            if manual_override {
                plan_orders.push(Order::SetCityProvinceOverride {
                    city: recip,
                    manual: true,
                });
            }
            if manual_skip {
                plan_orders.push(Order::SetProductionQueue {
                    city: recip,
                    queue: Vec::new(),
                });
            }
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_safe, "{label}: picker={opt:?}");
            assert_eq!(
                projected_lost.is_empty(),
                expect_safe,
                "{label}: core projected_lost={projected_lost:?}"
            );
            assert_eq!(survived, expect_safe, "{label}: actual resolution survival");
        }
    }

    /// R17 Finding 1: A Swiss mountain road (`roads::extend_roadworks`) stays connected for
    /// Switzerland before capture, but once Russia captures both cities, non-alpine Russia cannot
    /// cross `Terrain::Mountains` (`roads::road_tile_passable`), so the Factory corridor cannot
    /// carry Russian Production. Removing the mountains makes the road safe; omitting the road
    /// rejects the rebase. Covers both the direct 152/153 Settler case and the post-Granary
    /// disbanded-Settler case.
    #[test]
    fn rebase_options_rejects_captured_swiss_mountain_road_for_non_alpine_r17() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::resources::Resource;
        use legatum_core::roads::RoadLinkStatus;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::BuildingKind;
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let workshop = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let library = ProductionItem::Building {
            building: BuildingKind::Library,
        };
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);

        let build_base = |with_road: bool, with_mountains: bool, home_build: ProductionItem| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Switzerland],
                RelationState::Peace,
            );
            s.setup.industry = true;
            legatum_core::industry::rules(&mut s.setup.rule_experiments);
            for p in [p0, p1] {
                for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                    s.player_mut(p).techs.insert(t.id);
                }
            }
            s.player_mut(p0).gold = 5000;

            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            let recip = city(&mut s, 1, hex(8, 7));

            if with_mountains {
                for x in 0..s.map.width {
                    if let Some(t) = s.map.get_mut(hex(x, 4)) {
                        t.terrain = Terrain::Mountains;
                    }
                }
            }
            if with_road {
                s.cities
                    .get_mut(&dest)
                    .unwrap()
                    .buildings
                    .insert(BuildingKind::Roadworks);
                legatum_core::roads::extend_roadworks(&mut s);
                assert!(
                    matches!(
                        legatum_core::roads::connected_unblocked(&s, p1, hex(8, 2), hex(8, 7)),
                        RoadLinkStatus::Connected { .. }
                    ),
                    "Switzerland must connect (8,2) and (8,7) before capture"
                );
            }

            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
            legatum_core::rules::battle::capture_city(&mut s, recip, p0, &mut Vec::new());

            for (at, res) in [
                (hex(3, 2), Resource::Oil),
                (hex(1, 2), Resource::Iron),
                (hex(2, 1), Resource::Coal),
            ] {
                let t = s.map.get_mut(at).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(res);
                t.improved = true;
            }
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 4;
                h.food_stored = 5;
                h.producing = Some(home_build);
                h.production_stored = 0;
                h.production_queue.clear();
                h.buildings.insert(BuildingKind::Factory);
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.razing = true;
                c.buildings.insert(BuildingKind::Factory);
            }
            {
                let r = s.cities.get_mut(&recip).unwrap();
                r.resistance = 0;
                r.occupied_from = None;
                r.population = 5;
                r.producing = Some(workshop);
                r.production_stored = 0;
            }
            let len = s.map.len();
            for i in 0..len {
                s.player_mut(p0).explored.set(i);
            }
            let expect_connected = with_road && !with_mountains;
            assert_eq!(
                matches!(
                    legatum_core::roads::connected_unblocked(&s, p0, hex(8, 2), hex(8, 7)),
                    RoadLinkStatus::Connected { .. }
                ),
                expect_connected,
                "post-capture Russian link connectivity mismatch"
            );
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            (s, home, dest, plane)
        };

        let cases = [
            (
                "Captured Swiss mountain road -> disconnected for Russia -> dest razes",
                true,
                true,
                false,
            ),
            (
                "Removing mountains control -> connected for Russia -> safe",
                true,
                false,
                true,
            ),
            (
                "Omitting road control -> no corridor -> dest razes",
                false,
                false,
                false,
            ),
        ];

        // 1. Direct 152/153 Settler case with home building Granary.
        for (label, with_road, with_mountains, expect_safe) in cases {
            let (mut s, home, dest, plane) = build_base(with_road, with_mountains, granary);
            let cost = legatum_core::economy::production_cost(&s, p0, settler);
            assert_eq!(cost, 153);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.producing = None;
                c.production_stored = 0;
                c.production_queue = vec![settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: cost - 1,
                });
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("R17 Finding 1 direct fixture must satisfy check_state");

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &[])
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let turn_orders = vec![Order::Rebase { plane, to: dest }];
            assert!(validate_orders(&s, p0, &turn_orders).is_empty(), "{label}");
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_safe, "direct {label}: picker={opt:?}");
            if !expect_safe {
                assert_eq!(projected_lost, vec![plane], "direct {label}");
                assert!(
                    opt.blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("is razed this turn")),
                    "direct {label}: expected raze blocker, got {:?}",
                    opt.blocker
                );
            } else {
                assert!(projected_lost.is_empty(), "direct {label}");
            }
            assert_eq!(survived, expect_safe, "direct {label}: actual survival");
        }

        // 2. Post-Granary case that disbands blocking Settler, starts razing, then rebases.
        for (label, with_road, with_mountains, expect_safe) in cases {
            let (mut s, home, dest, plane) = build_base(with_road, with_mountains, library);
            let granary_cost = legatum_core::economy::production_cost(&s, p0, granary);
            let dest_prod = legatum_core::economy::city_yields(&s, &s.cities[&dest])
                .total
                .production;
            for nb in hex(8, 2).neighbors() {
                unit(&mut s, 0, UnitKind::Settler, nb);
            }
            let post_disband_settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            let blocker_settler = unit(&mut s, 0, UnitKind::Settler, hex(8, 2));
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.razing = false;
                c.producing = Some(granary);
                c.production_stored = (granary_cost - dest_prod).max(0);
                c.production_queue = vec![settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: post_disband_settler_cost - 1,
                });
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("R17 Finding 1 pre-turn fixture must satisfy check_state");

            let (s, _) = resolve_turn(&s, &BTreeMap::new());
            assert_eq!(s.cities[&dest].producing, None, "post-Granary {label}");
            assert_eq!(
                s.cities[&dest].production_queue,
                vec![settler],
                "post-Granary {label}"
            );
            assert_eq!(s.cities[&dest].production_stored, 0, "post-Granary {label}");
            check_state(&s).expect("R17 Finding 1 post-Granary state must satisfy check_state");

            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::DisbandUnit {
                    unit: blocker_settler,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "post-Granary {label}: validate_orders failed"
            );

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(
                opt.available, expect_safe,
                "post-Granary {label}: picker={opt:?}"
            );
            if !expect_safe {
                assert_eq!(projected_lost, vec![plane], "post-Granary {label}");
                assert!(
                    opt.blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("is razed this turn")),
                    "post-Granary {label}: expected raze blocker, got {:?}",
                    opt.blocker
                );
            } else {
                assert!(projected_lost.is_empty(), "post-Granary {label}");
            }
            assert_eq!(
                survived, expect_safe,
                "post-Granary {label}: actual survival"
            );
        }
    }

    /// R17 Finding 2: Annexing an unguarded Oil outpost restores its 3-Oil deposit, which resumes
    /// active outgoing Oil leases (`resources::capped_outgoing_exports`). With a 2-Oil lease, only
    /// 1 Oil remains for the existing Fighter so Early Tank cannot start and the banked Settler
    /// destroys the razing destination and rebased Fighter. With a 1-Oil lease, 2 Oil remains so
    /// Early Tank starts and the Fighter survives. Holds with both Industry on and Industry off.
    #[test]
    fn rebase_options_accounts_for_capped_exports_on_outpost_annex_r17() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::{ActiveResourceDeal, RelationState};
        use legatum_core::provinces::{CityDisposition, CityDispositionChoice};
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::{BuildingKind, ImprovementKind};
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let hill = hex(6, 2);
        let desert = hex(10, 2);
        let mine = ProductionItem::Improvement {
            improvement: ImprovementKind::Mine,
            tile: hill,
        };
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);

        for industry_on in [true, false] {
            for (label, lease_oil, expect_safe) in [
                (
                    "2-Oil lease resumes on Annex -> 1 Oil left -> EarlyTank blocked -> dest razes",
                    2,
                    false,
                ),
                (
                    "1-Oil lease control -> 2 Oil left -> EarlyTank starts -> safe",
                    1,
                    true,
                ),
            ] {
                let mut s = game_with(
                    &[0, 1],
                    &[Faction::Russia, Faction::Rome],
                    RelationState::Peace,
                );
                s.setup.deals = true;
                s.setup.rule_experiments.provinces = true;
                if industry_on {
                    s.setup.industry = true;
                    legatum_core::industry::rules(&mut s.setup.rule_experiments);
                }
                for p in [p0, p1] {
                    for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                        s.player_mut(p).techs.insert(t.id);
                    }
                }
                s.player_mut(p0).gold = 5000;
                s.diplomacy
                    .as_mut()
                    .unwrap()
                    .resource_deals
                    .push(ActiveResourceDeal {
                        from: p0,
                        to: p1,
                        resource: Resource::Oil,
                        amount: lease_oil,
                        turns_left: 10,
                    });

                let _enemy_cap = city(&mut s, 1, hex(10, 8));
                let home = city(&mut s, 0, hex(2, 2));
                let dest = city(&mut s, 1, hex(8, 2));
                legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
                let outpost = city(&mut s, 1, hex(2, 7));
                legatum_core::rules::battle::capture_city(&mut s, outpost, p0, &mut Vec::new());
                // Under #3378, active resource leases require a commercial road connecting P0 and P1.
                legatum_core::roads::connect(&mut s.map, hex(2, 2), &[hex(10, 8)]);
                for i in 0..s.map.len() {
                    if s.map.tiles[i].is_road() {
                        s.player_mut(p0).explored.set(i);
                    }
                }

                for (at, res) in [(hex(1, 2), Resource::Iron), (hex(2, 1), Resource::Coal)] {
                    let t = s.map.get_mut(at).unwrap();
                    t.owner = Some(p0);
                    t.city = Some(home);
                    t.resource = Some(res);
                    t.improved = true;
                }
                {
                    let t = s.map.get_mut(hex(3, 7)).unwrap();
                    t.owner = Some(p0);
                    t.city = Some(outpost);
                    t.resource = Some(Resource::Oil);
                    t.improved = true;
                }
                for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                    let t = s.map.get_mut(at).unwrap();
                    t.terrain = terrain;
                    t.owner = Some(p0);
                    t.city = Some(dest);
                }
                let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
                assert_eq!(settler_cost, 153);
                {
                    let h = s.cities.get_mut(&home).unwrap();
                    h.population = 4;
                    h.food_stored = 5;
                    h.producing = None;
                    h.production_queue.clear();
                    h.buildings.insert(BuildingKind::Factory);
                }
                {
                    let o = s.cities.get_mut(&outpost).unwrap();
                    o.resistance = 0;
                    o.occupied_from = None;
                    o.disposition = CityDisposition::Occupied;
                    o.producing = None;
                    o.production_queue.clear();
                }
                {
                    let c = s.cities.get_mut(&dest).unwrap();
                    c.resistance = 0;
                    c.occupied_from = None;
                    c.disposition = CityDisposition::Annexed;
                    c.population = 3;
                    c.razing = false;
                    c.food_stored = 4;
                    c.tiles_claimed = 2;
                    c.grown_tiles = vec![desert, hill];
                    c.buildings.insert(BuildingKind::Factory);
                    c.producing = Some(mine);
                    c.production_stored = 0;
                    c.production_queue = vec![early_tank, settler];
                    c.production_banked.push(BankedProduction {
                        item: settler,
                        progress: settler_cost - 1,
                    });
                }
                let guard = unit(&mut s, 0, UnitKind::Spearman, hex(2, 7));
                let plane = s.alloc_unit_id();
                s.aircraft.push(Aircraft {
                    id: plane,
                    kind: UnitKind::Fighter,
                    city: home,
                    hp: 100,
                    xp: 0,
                    promotions: Vec::new(),
                    name: None,
                    record: Default::default(),
                });
                legatum_core::resources::update_supply(&mut s, &mut Vec::new());
                legatum_core::visibility::update_explored(&mut s);
                check_state(&s).expect("R17 Finding 2 pre-turn fixture must satisfy check_state");

                // Resolve one turn with only the guard disband so the lease stays active (9 turns
                // left) and delivers 0 Oil while the outpost is unguarded.
                let disband_orders = vec![Order::DisbandUnit { unit: guard }];
                assert!(
                    validate_orders(&s, p0, &disband_orders).is_empty(),
                    "industry={industry_on} {label}: pre-turn disband invalid"
                );
                let (s, _) = resolve_turn(&s, &BTreeMap::from([(p0, disband_orders)]));
                check_state(&s).expect("R17 Finding 2 post-disband state must satisfy check_state");
                let deals = &s.diplomacy.as_ref().unwrap().resource_deals;
                assert_eq!(deals.len(), 1);
                assert_eq!(deals[0].turns_left, 9);
                assert!(
                    legatum_core::resources::effective_resource_transfers(&s).is_empty(),
                    "industry={industry_on} {label}: unguarded outpost should suppress exports to 0"
                );

                let view = player_view(&s, p0);
                let plan_orders = vec![
                    Order::Raze {
                        city: dest,
                        razing: true,
                    },
                    Order::SetCityDisposition {
                        city: outpost,
                        disposition: CityDispositionChoice::Annex,
                    },
                    Order::BuyItem {
                        city: dest,
                        item: spearman,
                    },
                ];
                let mut turn_orders = plan_orders.clone();
                turn_orders.push(Order::Rebase { plane, to: dest });

                let errs = validate_orders(&s, p0, &turn_orders);
                assert!(
                    errs.is_empty(),
                    "industry={industry_on} {label}: validate_orders = {errs:?}"
                );

                let opt = rebase_options(&view, home, &plan_orders)
                    .into_iter()
                    .find(|o| o.city == dest)
                    .unwrap();
                let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                    &s,
                    p0,
                    dest,
                    &turn_orders,
                );
                let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
                let survived =
                    next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

                assert_eq!(
                    opt.available, expect_safe,
                    "industry={industry_on} {label}: picker={opt:?}"
                );
                if !expect_safe {
                    assert_eq!(
                        projected_lost,
                        vec![plane],
                        "industry={industry_on} {label}: core projected_lost"
                    );
                    assert!(
                        opt.blocker
                            .as_deref()
                            .is_some_and(|b| b.contains("is razed this turn")),
                        "industry={industry_on} {label}: expected raze blocker, got {:?}",
                        opt.blocker
                    );
                } else {
                    assert!(
                        projected_lost.is_empty(),
                        "industry={industry_on} {label}: core projected_lost={projected_lost:?}"
                    );
                }
                assert_eq!(
                    survived, expect_safe,
                    "industry={industry_on} {label}: actual resolution survival"
                );
            }
        }
    }

    /// #3378 surplus Food sharing + fog-of-war parity:
    /// - `feeder` (`CityId > dest`, `industry` OFF) shares surplus Food over an explored road with
    ///   `earlier` (`CityId < dest`), pushing `earlier` from pop 1 -> 2 so `earlier` completes a
    ///   Settler, escalates Settler cost, and saves `dest` (pop 2, razing, Settler banked at
    ///   base_cost - 1) and the rebased Fighter.
    /// - When a hostile P1 military unit stands on a fogged road tile between `feeder` and
    ///   `earlier` (even when P0 queues `BuyItem` for a Scout near the road!), neither
    ///   `rebase_options`, `projected_raze_lost_aircraft_view`, nor core's
    ///   `projected_raze_lost_aircraft` leaks the hidden blocker: all three agree `dest` survives
    ///   under planning visibility.
    /// - When a start-of-turn P0 Scout reveals that hostile blocker, the road is visibly severed:
    ///   `earlier` receives no shared Food and stays pop 1, `dest` completes its Settler and razes,
    ///   and client forecast, core `projected_raze_lost_aircraft`, and `resolve_turn` all agree.
    #[test]
    fn rebase_options_and_projected_raze_account_for_shared_food_and_fog_3378() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::ImprovementKind;
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let p0 = PlayerId(0);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let scout_item = ProductionItem::Unit {
            unit: UnitKind::Scout,
        };

        for (label, has_enemy, reveal_enemy, expect_client_safe, expect_resolve_safe) in [
            (
                "open road: feeder shares Food -> earlier grows & completes Settler -> dest survives",
                false,
                false,
                true,
                true,
            ),
            (
                "hidden enemy on fogged road + BuyItem Scout: planning visibility does not leak blocker",
                true,
                false,
                true,
                false,
            ),
            (
                "visible enemy on road: road severed -> earlier stays pop 1 -> dest razes",
                true,
                true,
                false,
                false,
            ),
        ] {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Athens, Faction::Sparta],
                RelationState::War,
            );
            s.player_mut(p0).gold = 2000;
            for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 5) {
                s.player_mut(p0).techs.insert(t.id);
            }
            // Create P1's original capital first so `dest` is not an original capital and can raze.
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let earlier = city(&mut s, 0, hex(0, 2));
            let dest = city(&mut s, 1, hex(0, 7));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
            let feeder = city(&mut s, 0, hex(11, 2));
            assert!(earlier < dest && dest < feeder);

            // Connect `earlier` and `feeder` directly by road (leaving `dest` off the road).
            legatum_core::roads::connect(&mut s.map, hex(0, 2), &[hex(11, 2)]);
            // Give `earlier` Desert neighbours so it has minimal local surplus, while `feeder`
            // has Grassland Farms generating a large surplus to share along the road.
            for h in hex(0, 2).neighbors() {
                if let Some(t) = s.map.get_mut(h) {
                    t.terrain = Terrain::Desert;
                }
            }
            for h in hex(11, 2).neighbors() {
                if let Some(t) = s.map.get_mut(h) {
                    t.terrain = Terrain::Grassland;
                    t.owner = Some(p0);
                    t.city = Some(feeder);
                    t.terrain_improvement = Some(ImprovementKind::Farm);
                }
            }
            // Tune `earlier` at pop 1 so it falls 1 Food short of growing without shared Food,
            // and grows to pop 2 with shared Food from `feeder`.
            {
                let f = s.cities.get_mut(&feeder).unwrap();
                f.population = 3;
                f.buildings
                    .insert(legatum_core::types::BuildingKind::Granary);
                f.producing = None;
            }
            {
                let e = s.cities.get_mut(&earlier).unwrap();
                e.population = 1;
                e.producing = Some(settler);
            }
            let base_settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            let earlier_local_y = legatum_core::economy::city_yield_totals(
                &s,
                &s.cities[&earlier],
                Some(settler),
                None,
            );
            let earlier_thresh =
                legatum_core::economy::growth_threshold(&s, &s.cities[&earlier]).total;
            let earlier_local_net = earlier_local_y.food - legatum_core::data::FOOD_PER_POP;
            {
                let e = s.cities.get_mut(&earlier).unwrap();
                e.food_stored = (earlier_thresh - earlier_local_net - 1).max(0);
                e.production_stored = base_settler_cost - 1;
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.resistance = 0;
                d.occupied_from = None;
                d.population = 2;
                d.razing = false;
                d.producing = Some(settler);
                d.production_stored = base_settler_cost - 1;
                d.production_banked.push(BankedProduction {
                    item: settler,
                    progress: 0,
                });
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: earlier,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });

            // Pick a road tile midway between `earlier` (1,2) and `feeder` (10,2) that is
            // outside both cities' sight radius.
            let mid_road = hex(6, 2);
            assert!(
                s.map.is_road(mid_road),
                "{label}: expected road on midpoint {mid_road:?}"
            );
            if has_enemy {
                unit(&mut s, 1, UnitKind::Spearman, mid_road);
            }
            if reveal_enemy {
                unit(&mut s, 0, UnitKind::Scout, hex(5, 2));
            }
            // Mark all road tiles explored so the road network itself is known to P0.
            legatum_core::visibility::update_explored(&mut s);
            for i in 0..s.map.len() {
                if s.map.tiles[i].is_road() {
                    s.player_mut(p0).explored.set(i);
                }
            }
            check_state(&s).expect("shared-food test state must satisfy check_state");
            if has_enemy && !reveal_enemy {
                let vis = legatum_core::visibility::visible_tiles(&s, s.team_of(p0));
                assert!(
                    !vis.get(s.map.index(mid_road).unwrap()),
                    "{label}: midpoint road blocker must be in fog"
                );
            }

            let mut plan_orders = vec![Order::Raze {
                city: dest,
                razing: true,
            }];
            if has_enemy && !reveal_enemy {
                // Buy a Scout in `earlier` to confirm newly bought units in order projection
                // never expand visibility and leak the fogged road blocker.
                plan_orders.push(Order::BuyItem {
                    city: earlier,
                    item: scout_item,
                });
            }
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, earlier, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            let client_safe = !crate::plan::is_razing_final_turn(&view, dest_view, &turn_orders);
            let core_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let resolved_safe =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(
                opt.available, expect_client_safe,
                "{label}: rebase_options={opt:?}"
            );
            assert_eq!(
                client_safe, expect_client_safe,
                "{label}: is_razing_final_turn mismatch"
            );
            assert_eq!(
                core_lost.is_empty(),
                expect_client_safe,
                "{label}: core_lost={core_lost:?}"
            );
            assert_eq!(
                resolved_safe, expect_resolve_safe,
                "{label}: resolve_turn survival"
            );
        }
    }

    /// #3378 road-gated resource lease parity + fog-of-war:
    /// - Case A: Disconnected outgoing Oil lease delivers 0 even after annexing an Oil outpost,
    ///   so `SimSupply` keeps all 3 Oil, `EarlyTank` starts, and `dest` survives.
    /// - Case B: Razing P0's sole commercial road endpoint (`dest`) disconnects P0's active Oil
    ///   import lease from P1, dropping Oil to 0 so `EarlyTank` is supply-blocked and `dest`
    ///   falls through to `Settler` and razes (destroying the Fighter).
    /// - Case C: When a hidden hostile P2 unit sits on a fogged road tile carrying P0's active Oil
    ///   import lease (with `home` also on the road), `rebase_options` and core's
    ///   `projected_raze_lost_aircraft` both count the Oil as not arriving, as resolution does, so
    ///   the Fighter is not sent to a city it would be lost in (#3695).
    #[test]
    fn rebase_options_and_projected_raze_account_for_road_gated_leases_and_fog_3378() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::{ActiveResourceDeal, RelationState};
        use legatum_core::provinces::{CityDisposition, CityDispositionChoice};
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::{BuildingKind, ImprovementKind};
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };

        // --- Case A: Disconnected outgoing 2-Oil lease stays suspended on outpost Annex ---
        {
            let hill = hex(6, 2);
            let desert = hex(10, 2);
            let mine = ProductionItem::Improvement {
                improvement: ImprovementKind::Mine,
                tile: hill,
            };
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.deals = true;
            s.setup.rule_experiments.provinces = true;
            for p in [p0, p1] {
                for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                    s.player_mut(p).techs.insert(t.id);
                }
            }
            s.player_mut(p0).gold = 5000;
            s.diplomacy
                .as_mut()
                .unwrap()
                .resource_deals
                .push(ActiveResourceDeal {
                    from: p0,
                    to: p1,
                    resource: Resource::Oil,
                    amount: 2,
                    turns_left: 10,
                });
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
            let outpost = city(&mut s, 1, hex(2, 7));
            legatum_core::rules::battle::capture_city(&mut s, outpost, p0, &mut Vec::new());
            // Deliberately NO road between P0 and P1: lease is suspended!
            {
                let t = s.map.get_mut(hex(3, 7)).unwrap();
                t.owner = Some(p0);
                t.city = Some(outpost);
                t.resource = Some(Resource::Oil);
                t.improved = true;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(dest);
            }
            let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let o = s.cities.get_mut(&outpost).unwrap();
                o.resistance = 0;
                o.occupied_from = None;
                o.disposition = CityDisposition::Occupied;
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.disposition = CityDisposition::Annexed;
                c.population = 3;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.producing = Some(mine);
                c.production_queue = vec![early_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: settler_cost - 1,
                });
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            check_state(&s).expect("Case A state must satisfy check_state");

            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&s, p0, &turn_orders).is_empty());

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let core_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            assert!(
                opt.available,
                "Case A: disconnected lease should leave Oil free: {opt:?}"
            );
            assert!(core_lost.is_empty(), "Case A: core_lost={core_lost:?}");
            assert!(
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane),
                "Case A: dest should survive"
            );
        }

        // --- Case B & C: Active Oil import lease disconnected by razing sole road endpoint (B),
        //     vs kept active under planning visibility when a hidden P2 enemy blocks the road (C) ---
        for (label, connect_home, hidden_blocker, expect_client_safe, expect_resolve_safe) in [
            (
                "Case B: razing sole road endpoint disconnects Oil import -> EarlyTank blocked -> dest razes",
                false,
                false,
                false,
                false,
            ),
            (
                "Case C: hidden P2 enemy on fogged road -> P0's own deal delivers nothing -> planning agrees with resolution",
                true,
                true,
                false,
                false,
            ),
        ] {
            let hill = hex(6, 2);
            let desert = hex(10, 2);
            let mine = ProductionItem::Improvement {
                improvement: ImprovementKind::Mine,
                tile: hill,
            };
            let mut s = game_with(
                &[0, 1, 2],
                &[Faction::Russia, Faction::Rome, Faction::Sparta],
                RelationState::Peace,
            );
            let p2 = PlayerId(2);
            // P2 is at War with P0 (and Peace with P1), so a P2 military unit on a road blocks
            // P0's commercial routes when visible/resolved.
            let t0 = s.team_of(p0);
            let t2 = s.team_of(p2);
            if let Some(d) = s.diplomacy.as_mut() {
                for r in &mut d.relations {
                    if r.between(t0, t2) {
                        r.state = RelationState::War;
                    }
                }
            }
            s.setup.deals = true;
            for p in [p0, p1] {
                for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                    s.player_mut(p).techs.insert(t.id);
                }
            }
            s.player_mut(p0).gold = 5000;
            // P1 leases 2 Oil to P0 (P0 has 0 own Oil deposits; Fighter uses 1 Oil, EarlyTank needs 2nd Oil).
            s.diplomacy
                .as_mut()
                .unwrap()
                .resource_deals
                .push(ActiveResourceDeal {
                    from: p1,
                    to: p0,
                    resource: Resource::Oil,
                    amount: 2,
                    turns_left: 10,
                });
            let p1_cap = city(&mut s, 1, hex(10, 8));
            let _p2_cap = city(&mut s, 2, hex(10, 1));
            let home = city(&mut s, 0, hex(1, 8));
            let dest = city(&mut s, 1, hex(7, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            // Give P1 an improved Oil deposit (3 Oil) to fund the 2-Oil lease.
            {
                let t = s.map.get_mut(hex(9, 8)).unwrap();
                t.owner = Some(p1);
                t.city = Some(p1_cap);
                t.resource = Some(Resource::Oil);
                t.improved = true;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(dest);
            }
            // Connect road: in Case B only `dest` connects to `p1_cap` (`home` is off-road);
            // in Case C `home` connects to `p1_cap` through a fogged midpoint at (6, 8).
            if connect_home {
                legatum_core::roads::connect(&mut s.map, hex(1, 8), &[hex(10, 8)]);
            } else {
                legatum_core::roads::connect(&mut s.map, hex(7, 2), &[hex(10, 8)]);
            }
            let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 3;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.buildings.insert(BuildingKind::Factory);
                c.producing = Some(mine);
                c.production_queue = vec![early_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: settler_cost - 1,
                });
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            if hidden_blocker {
                let blocker_hex = hex(6, 8);
                assert!(
                    s.map.is_road(blocker_hex),
                    "{label}: expected road at {blocker_hex:?}"
                );
                unit(&mut s, 2, UnitKind::Spearman, blocker_hex);
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            for i in 0..s.map.len() {
                if s.map.tiles[i].is_road() {
                    s.player_mut(p0).explored.set(i);
                }
            }
            check_state(&s).expect("Case B/C state must satisfy check_state");
            if hidden_blocker {
                let vis = legatum_core::visibility::visible_tiles(&s, s.team_of(p0));
                assert!(
                    !vis.get(s.map.index(hex(6, 8)).unwrap()),
                    "{label}: P2 road blocker must stay in fog"
                );
            }

            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            let errs = validate_orders(&s, p0, &turn_orders);
            assert!(errs.is_empty(), "{label}: validate_orders = {errs:?}");

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            let client_safe = !crate::plan::is_razing_final_turn(&view, dest_view, &turn_orders);
            let core_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let resolved_safe =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_client_safe, "{label}: picker={opt:?}");
            assert_eq!(
                client_safe, expect_client_safe,
                "{label}: is_razing_final_turn mismatch"
            );
            assert_eq!(
                core_lost.is_empty(),
                expect_client_safe,
                "{label}: core_lost={core_lost:?}"
            );
            assert_eq!(
                resolved_safe, expect_resolve_safe,
                "{label}: resolve_turn survival"
            );
        }
    }

    /// #3378 active `ActiveFoodDeal` over a commercial road: P1 ships Food per turn to P0's
    /// road-connected `earlier` city, pushing `earlier` from pop 1 -> 2 so `earlier` completes its
    /// Settler, escalates Settler cost, and saves `dest` (and the rebased Fighter).
    #[test]
    fn rebase_options_and_projected_raze_account_for_active_food_deal_3378() {
        use crate::tests::{city, game_with, hex, unit};
        use legatum_core::diplomacy::{ActiveFoodDeal, RelationState};
        use legatum_core::state::Aircraft;
        use legatum_core::types::ImprovementKind;
        use legatum_core::validation::check_state;
        use legatum_core::{
            Faction, ProductionItem, Terrain, player_view, resolve_turn, validate_orders,
        };
        use std::collections::BTreeMap;

        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };

        const SOLD: &str = "earlier sells its spare Food: stays pop 1 -> dest razes (#3695)";
        type Row = (&'static str, bool, bool, bool, &'static [(i32, i32)], bool);
        let rows: [Row; 7] = [
            (SOLD, true, false, false, &[], false),
            (
                "without Food deal: earlier stays pop 1 -> dest razes",
                false,
                false,
                false,
                &[],
                false,
            ),
            (
                "Food deal cut by a unit out of sight: nothing ships -> dest razes (#3695)",
                true,
                true,
                false,
                &[],
                false,
            ),
            (
                "the seller's near city is connected but has no Food, its rich one is cut off out of sight -> dest razes (#3695)",
                true,
                true,
                true,
                &[],
                false,
            ),
            (
                "the deal runs by a road never seen: it still feeds earlier -> dest survives (#3695)",
                true,
                false,
                false,
                &[(8, 2)],
                true,
            ),
            (
                "the deal runs by a road never seen, to a city never seen: it still feeds earlier -> dest survives (#3695)",
                true,
                false,
                false,
                &[(8, 2), (10, 2)],
                true,
            ),
            (
                "with active Food deal over road: earlier grows -> completes Settler -> dest survives",
                true,
                false,
                false,
                &[],
                true,
            ),
        ];
        for (label, with_food_deal, hidden_blocker, near_city, unseen, expect_safe) in rows {
            let mut s = game_with(
                &[0, 1, 2],
                &[Faction::Athens, Faction::Athens, Faction::Rome],
                RelationState::Peace,
            );
            if label == SOLD {
                let mut setup = s.setup.clone();
                setup.width = 26;
                let relations = s.diplomacy.as_ref().unwrap().relations.clone();
                let map = legatum_core::state::Map::new(26, 10, Terrain::Grassland);
                s = legatum_core::game::blank_game(&setup, map);
                s.diplomacy.as_mut().unwrap().relations = relations;
                s.turn = 5;
            }
            let (t0, t2) = (s.team_of(p0), s.team_of(PlayerId(2)));
            for r in &mut s.diplomacy.as_mut().unwrap().relations {
                if r.between(t0, t2) {
                    r.state = RelationState::War;
                }
            }
            s.setup.deals = true;
            let t1 = s.team_of(p1);
            s.diplomacy.as_mut().unwrap().meet(t0, t1);
            for p in [p0, p1] {
                for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 5) {
                    s.player_mut(p).techs.insert(t.id);
                }
            }
            let p1_cap = city(&mut s, 1, hex(10, 2));
            let earlier = city(&mut s, 0, hex(2, 2));
            city(&mut s, 2, hex(10, 8));
            let dest = city(&mut s, 1, hex(2, 7));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
            if label == SOLD {
                // A hungry city beyond the buyer, by a road cut out of sight: the seller thinks
                // earlier feeds it and has nothing to sell.
                let far = city(&mut s, 0, hex(22, 2));
                s.cities.get_mut(&far).unwrap().population = 60;
                legatum_core::roads::connect(&mut s.map, hex(2, 2), &[hex(10, 2), hex(22, 2)]);
                unit(&mut s, 2, UnitKind::Spearman, hex(16, 2));
            }

            // Give P1 rich Grassland Farms + Granary so P1 has ample surplus to export 3 Food/turn.
            for h in hex(10, 2).neighbors() {
                if let Some(t) = s.map.get_mut(h) {
                    t.terrain = Terrain::Grassland;
                    t.owner = Some(p1);
                    t.city = Some(p1_cap);
                    t.terrain_improvement = Some(ImprovementKind::Farm);
                }
            }
            legatum_core::roads::connect(&mut s.map, hex(2, 2), &[hex(10, 2)]);
            if near_city {
                let near = city(&mut s, 1, hex(6, 2));
                s.cities.get_mut(&near).unwrap().population = 9;
            }
            if with_food_deal {
                s.diplomacy
                    .as_mut()
                    .unwrap()
                    .food_deals
                    .push(ActiveFoodDeal {
                        from: if label == SOLD { p0 } else { p1 },
                        to: if label == SOLD { p1 } else { p0 },
                        food_per_turn: if label == SOLD { 20 } else { 3 },
                        turns_left: 10,
                    });
            }
            {
                let c1 = s.cities.get_mut(&p1_cap).unwrap();
                c1.population = 3;
                c1.buildings
                    .insert(legatum_core::types::BuildingKind::Granary);
            }
            {
                let e = s.cities.get_mut(&earlier).unwrap();
                e.population = 1;
                e.producing = Some(settler);
            }
            let base_settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            let earlier_local_y = legatum_core::economy::city_yield_totals(
                &s,
                &s.cities[&earlier],
                Some(settler),
                None,
            );
            let earlier_thresh =
                legatum_core::economy::growth_threshold(&s, &s.cities[&earlier]).total;
            let earlier_local_net = earlier_local_y.food - legatum_core::data::FOOD_PER_POP;
            {
                let e = s.cities.get_mut(&earlier).unwrap();
                // Grows with what it keeps (half goes to the far city) unless that is sold too.
                let sold = earlier_thresh - (earlier_local_net - earlier_local_net / 2);
                let other = earlier_thresh - earlier_local_net - 1;
                e.food_stored = if label == SOLD { sold } else { other }.max(0);
                e.production_stored = base_settler_cost - 1;
            }
            {
                let d = s.cities.get_mut(&dest).unwrap();
                d.resistance = 0;
                d.occupied_from = None;
                d.population = 2;
                d.razing = false;
                d.producing = Some(settler);
                d.production_stored = base_settler_cost - 1;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: earlier,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            if hidden_blocker {
                let at = hex(8, 2);
                assert!(s.map.is_road(at), "{label}: no road at {at:?}");
                unit(&mut s, 2, UnitKind::Spearman, at);
                let seen = legatum_core::visibility::visible_tiles(&s, t0);
                assert!(
                    !seen.get(s.map.index(at).unwrap()),
                    "{label}: blocker in sight"
                );
            }
            legatum_core::visibility::update_explored(&mut s);
            for i in 0..s.map.len() {
                if s.map.tiles[i].is_road() {
                    s.player_mut(p0).explored.set(i);
                }
            }
            let unseen_road = !unseen.is_empty();
            if unseen_road {
                let hide: Vec<usize> = unseen
                    .iter()
                    .map(|&(col, row)| s.map.index(hex(col, row)).unwrap())
                    .collect();
                let tiles = s.map.len();
                let known: Vec<usize> = (0..tiles)
                    .filter(|i| !hide.contains(i) && s.player(p0).explored.get(*i))
                    .collect();
                s.player_mut(p0).explored = legatum_core::bitset::BitSet::new(tiles);
                for i in known {
                    s.player_mut(p0).explored.set(i);
                }
            }
            check_state(&s).expect("food-deal test state must satisfy check_state");

            let plan_orders = vec![Order::Raze {
                city: dest,
                razing: true,
            }];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&s, p0, &turn_orders).is_empty());

            let view = player_view(&s, p0);
            let blocked = &view.diplomacy.blocked_partners;
            assert_eq!(!blocked.is_empty(), hidden_blocker && !near_city, "{label}");
            if with_food_deal && !hidden_blocker {
                let open = view.diplomacy.commercial_partners.contains(&p1);
                assert_eq!(open, !unseen_road, "{label}");
            }
            let opt = rebase_options(&view, earlier, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let dest_view = view.cities.iter().find(|c| c.id == dest).unwrap();
            let client_safe = !crate::plan::is_razing_final_turn(&view, dest_view, &turn_orders);
            if label == SOLD {
                assert!(view.units.iter().all(|u| u.owner == p0));
                assert_eq!(view.diplomacy.food_sent_fixed, vec![p1]);
                assert!(view.diplomacy.effective_food_transfers[0].1 < 0);
                // By the known roads alone the Food would stay and earlier would grow.
                let mut kept = view.clone();
                kept.diplomacy.effective_food_transfers.clear();
                kept.diplomacy.food_sent_fixed.clear();
                let dest_view = kept.cities.iter().find(|c| c.id == dest).unwrap();
                assert!(!crate::plan::is_razing_final_turn(
                    &kept,
                    dest_view,
                    &turn_orders
                ));
            }
            let core_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let resolved_safe =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);

            assert_eq!(opt.available, expect_safe, "{label}: picker={opt:?}");
            assert_eq!(
                client_safe, expect_safe,
                "{label}: is_razing_final_turn mismatch"
            );
            assert_eq!(
                core_lost.is_empty(),
                expect_safe,
                "{label}: core_lost={core_lost:?}"
            );
            assert_eq!(resolved_safe, expect_safe, "{label}: resolve_turn survival");
        }
    }

    /// R18: Reconnecting a suspended incoming strategic-resource lease (via outpost `Annex` or
    /// stopping a raze) has unknown supplier capacity whenever `spare_supply == 0`:
    /// - Reproducer: intact Oil (3) saves `dest`, pillaged Oil (2) razes `dest` + Fighter ->
    ///   picker must return `available: false` with resumed-import wording (not "free technology").
    /// - Definite controls: own Oil covering demand -> `available: true`; proven full via
    ///   `spare_supply > 0` -> `available: true`; impossible even at full contract (4 Fighters) ->
    ///   definite `"is razed this turn"`.
    /// - Non-monotonic intermediate control: `d = 0` and `d = 3` both survive while intermediate
    ///   `d = 2` (pillaged Oil) razes `dest` -> exhaustive check still catches `Uncertain`.
    #[test]
    fn rebase_options_treats_reconnected_suspended_import_as_uncertain_r18() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::{ActiveResourceDeal, RelationState};
        use legatum_core::provinces::{CityDisposition, CityDispositionChoice};
        use legatum_core::resources::Resource;
        use legatum_core::state::{Aircraft, BankedProduction};
        use legatum_core::types::{ImprovementKind, Terrain};
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::BTreeMap;

        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };

        let build_r18 = |oil_pillaged: bool,
                         p0_own_oil: bool,
                         p1_extra_oil: bool,
                         home_fighters: usize,
                         reconnect_via_stop_raze: bool| {
            let hill = hex(6, 2);
            let desert = hex(10, 2);
            let mine = ProductionItem::Improvement {
                improvement: ImprovementKind::Mine,
                tile: hill,
            };
            let mut s = game_with(
                &[0, 1],
                &[Faction::Russia, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.deals = true;
            s.setup.rule_experiments.provinces = true;
            let t0 = s.team_of(p0);
            let t1 = s.team_of(p1);
            s.diplomacy.as_mut().unwrap().meet(t0, t1);
            for p in [p0, p1] {
                for t in legatum_core::eras::TECHS.iter().filter(|t| t.era <= 6) {
                    s.player_mut(p).techs.insert(t.id);
                }
            }
            s.player_mut(p0).gold = 5000;
            s.diplomacy
                .as_mut()
                .unwrap()
                .resource_deals
                .push(ActiveResourceDeal {
                    from: p1,
                    to: p0,
                    resource: Resource::Oil,
                    amount: 3,
                    turns_left: 10,
                });
            let p1_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());
            let outpost = city(&mut s, 1, hex(2, 7));
            legatum_core::rules::battle::capture_city(&mut s, outpost, p0, &mut Vec::new());

            // Connect only `outpost` (2,7) to `p1_cap` (10,8); leave `home` and `dest` off-road.
            assert!(legatum_core::roads::connect(&mut s.map, hex(2, 7), &[hex(10, 8)]) > 0);
            {
                let t = s.map.get_mut(hex(11, 8)).unwrap();
                t.owner = Some(p1);
                t.city = Some(p1_cap);
                t.resource = Some(Resource::Oil);
                t.improved = true;
                t.pillaged = oil_pillaged;
            }
            if p1_extra_oil {
                let t = s.map.get_mut(hex(10, 9)).unwrap();
                t.owner = Some(p1);
                t.city = Some(p1_cap);
                t.resource = Some(Resource::Oil);
                t.improved = true;
            }
            if p0_own_oil {
                let t = s.map.get_mut(hex(1, 2)).unwrap();
                t.owner = Some(p0);
                t.city = Some(home);
                t.resource = Some(Resource::Oil);
                t.improved = true;
            }
            for (at, terrain) in [(desert, Terrain::Desert), (hill, Terrain::Hills)] {
                let t = s.map.get_mut(at).unwrap();
                t.terrain = terrain;
                t.owner = Some(p0);
                t.city = Some(dest);
            }
            let settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let o = s.cities.get_mut(&outpost).unwrap();
                o.resistance = 0;
                o.occupied_from = None;
                if reconnect_via_stop_raze {
                    o.disposition = CityDisposition::Annexed;
                    o.razing = true;
                    o.population = 3;
                } else {
                    o.disposition = CityDisposition::Occupied;
                }
            }
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.disposition = CityDisposition::Annexed;
                c.population = 3;
                c.tiles_claimed = 2;
                c.grown_tiles = vec![desert, hill];
                c.producing = Some(mine);
                c.production_queue = vec![early_tank, settler];
                c.production_banked.push(BankedProduction {
                    item: settler,
                    progress: settler_cost - 1,
                });
            }
            let mut planes = Vec::new();
            for _ in 0..home_fighters {
                let id = s.alloc_unit_id();
                s.aircraft.push(Aircraft {
                    id,
                    kind: UnitKind::Fighter,
                    city: home,
                    hp: 100,
                    xp: 0,
                    promotions: Vec::new(),
                    name: None,
                    record: Default::default(),
                });
                planes.push(id);
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            for i in 0..s.map.len() {
                if s.map.tiles[i].is_road() {
                    s.player_mut(p0).explored.set(i);
                }
            }
            check_state(&s).expect("R18 fixture must satisfy check_state");
            (s, home, dest, outpost, planes[0])
        };

        // 1. Exact R18 reproducer: intact Oil vs pillaged Oil (via Annex, and via Stop Raze).
        for (label, oil_pillaged, via_stop_raze, expect_resolved_safe) in [
            ("R18 Annex intact Oil", false, false, true),
            ("R18 Annex pillaged Oil", true, false, false),
            ("R18 Stop Raze pillaged Oil", true, true, false),
        ] {
            let (s, home, dest, outpost, plane) =
                build_r18(oil_pillaged, false, false, 2, via_stop_raze);
            let reconnect_order = if via_stop_raze {
                Order::Raze {
                    city: outpost,
                    razing: false,
                }
            } else {
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                }
            };
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                reconnect_order,
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "{label}: validate_orders failed"
            );

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(
                !opt.available,
                "{label}: picker must block fatal/uncertain rebase: {opt:?}"
            );
            let blocker = opt.blocker.as_deref().unwrap_or("");
            assert!(
                blocker.contains("suspended resource lease"),
                "{label}: expected resumed-import wording, got {blocker:?}"
            );
            assert!(
                !blocker.contains("free technology"),
                "{label}: must not mention free technology when none is queued: {blocker:?}"
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            let survived =
                next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane);
            assert_eq!(survived, expect_resolved_safe, "{label}: resolve_turn");
        }

        // 2. Definite controls:
        // (a) P0's own Oil already covers 2 Fighters + EarlyTank -> available: true.
        {
            let (s, home, dest, outpost, plane) = build_r18(true, true, false, 2, false);
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&s, p0, &turn_orders).is_empty());
            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(
                opt.available,
                "own Oil control must be definite safe: {opt:?}"
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            assert!(next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane));
        }

        // (b) P1 has public spare Oil > 0 (proves full 3-Oil delivery) -> available: true.
        {
            let (s, home, dest, outpost, plane) = build_r18(false, false, true, 2, false);
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&s, p0, &turn_orders).is_empty());
            let view = player_view(&s, p0);
            assert!(
                view.diplomacy
                    .spare_supply
                    .get(&p1)
                    .and_then(|m| m.get(&Resource::Oil))
                    .copied()
                    .unwrap_or(0)
                    > 0
            );
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(
                opt.available,
                "spare_supply > 0 control must be definite safe: {opt:?}"
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            assert!(next.cities.contains_key(&dest) && next.aircraft.iter().any(|a| a.id == plane));
        }

        // (c) 4 Fighters at home: even full 3-Oil delivery leaves spare -1 < 1 -> definite Razed.
        {
            let (s, home, dest, outpost, plane) = build_r18(false, false, false, 4, false);
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&s, p0, &turn_orders).is_empty());
            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(!opt.available);
            assert!(
                opt.blocker
                    .as_deref()
                    .is_some_and(|b| b.ends_with("is razed this turn")),
                "impossible-even-at-full-contract control must be definite Razed: {opt:?}"
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            assert!(!next.cities.contains_key(&dest));
        }

        // 3. Non-monotonic intermediate control:
        // P0 has 1 Fighter at home (spare = -1). P1 leases 3 Oil (pillaged Oil delivers 2!).
        // Earlier city `home` (id < dest) is idle with queue [EarlyTank, Settler] (banked Settler
        // ready to complete). `dest` has queue [EarlyTank, Settler] (banked Settler ready to
        // complete at base cost, NOT at escalated cost).
        // - d = 0 (low): home cannot start EarlyTank -> home completes Settler -> dest cost rises -> SURVIVES.
        // - d = 3 (high, intact Oil): home starts EarlyTank (spare +1), dest starts EarlyTank -> SURVIVES.
        // - d = 2 (intermediate, pillaged Oil): home starts EarlyTank (spare 0), dest CANNOT start
        //   EarlyTank -> dest completes Settler -> RAZES!
        {
            let (mut s, home, dest, outpost, plane) = build_r18(true, false, false, 1, false);
            assert!(home < dest, "home must process before dest");
            let base_settler_cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let h = s.cities.get_mut(&home).unwrap();
                h.population = 3;
                h.producing = None;
                h.production_queue = vec![early_tank, settler];
                h.production_banked.push(BankedProduction {
                    item: settler,
                    progress: base_settler_cost - 1,
                });
            }
            legatum_core::resources::update_supply(&mut s, &mut Vec::new());
            legatum_core::visibility::update_explored(&mut s);
            for i in 0..s.map.len() {
                if s.map.tiles[i].is_road() {
                    s.player_mut(p0).explored.set(i);
                }
            }
            check_state(&s).expect("non-monotonic R18 fixture must satisfy check_state");

            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::SetCityDisposition {
                    city: outpost,
                    disposition: CityDispositionChoice::Annex,
                },
                Order::BuyItem {
                    city: dest,
                    item: spearman,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(validate_orders(&s, p0, &turn_orders).is_empty());

            // Confirm pillaged Oil (d = 2) actually destroys dest and the incoming Fighter!
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));
            assert!(
                !next.cities.contains_key(&dest) && !next.aircraft.iter().any(|a| a.id == plane),
                "non-monotonic d=2 pillaged Oil must destroy dest and Fighter"
            );

            // Exhaustive intermediate check must flag Uncertain despite d=0 and d=3 both surviving.
            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            assert!(
                !opt.available
                    && opt
                        .blocker
                        .as_deref()
                        .is_some_and(|b| b.contains("suspended resource lease")),
                "non-monotonic intermediate d=2 must be flagged Uncertain: {opt:?}"
            );
        }
    }

    /// R20 regression: stopping (or stop-then-restarting) Egypt's Great Deed mission
    /// ("The hidden kings", chapter 3 route 2) drops Royal Tomb work and progress in core,
    /// resuming city production so a size-2 razing city finishes its Settler (119/120) and
    /// destroys the city and rebased Fighter. `rebase_options` must agree with
    /// `projected_raze_lost_aircraft` and `resolve_turn` across stop, keep-working,
    /// stop-then-restart, stop+Tomb, start+Tomb, and invalid-PursueMission controls.
    #[test]
    fn rebase_options_respects_egypt_great_deed_mission_stop_and_transitions() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::missions::{MissionRecord, Slot};
        use legatum_core::orders::Action;
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{Faction, ProductionItem, player_view, resolve_turn, validate_orders};
        use std::collections::{BTreeMap, BTreeSet};

        let p0 = PlayerId(0);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let great_deed_slot = Slot::all()
            .find(|s| s.has_great_deed(Faction::Egypt))
            .expect("Egypt GreatDeed slot");
        let (chapter, route) = (great_deed_slot.chapter, great_deed_slot.route);

        let build_base = |start_mission_and_tomb: bool| {
            let mut s = game_with(
                &[0, 1],
                &[Faction::Egypt, Faction::Rome],
                RelationState::Peace,
            );
            s.setup.rule_experiments.missions = true;
            s.mission_edition = legatum_core::missions::EDITION;
            for era in 2..=great_deed_slot.age() {
                s.player_mut(p0).eras.insert(era, Default::default());
            }
            let _enemy_cap = city(&mut s, 1, hex(10, 8));
            let home = city(&mut s, 0, hex(2, 2));
            let dest = city(&mut s, 1, hex(8, 2));
            // The mission asks for a town far from the capital.
            let host = city(&mut s, 0, hex(2, 9));
            legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

            // Complete one mission of every Age before it, so the great deed's is unlocked.
            for ch in 1..chapter {
                let slot = Slot::new(ch, route).unwrap();
                let record = {
                    let c = &s.cities[&home];
                    MissionRecord {
                        auto: false,
                        city: home,
                        city_name: c.name.clone(),
                        started: s.turn,
                        base_population: c.population,
                        base_gold: s.player(p0).gold,
                        active: false,
                        done: Some(1),
                        scoring: true,
                        counts: vec![0; slot.mission(Faction::Egypt).deeds.len()],
                        taken: BTreeSet::new(),
                        gifts: Default::default(),
                        done_in: None,
                        ran: None,
                    }
                };
                s.player_mut(p0).missions.insert(slot.key(), record);
            }

            let cost = legatum_core::economy::production_cost(&s, p0, settler);
            {
                let c = s.cities.get_mut(&dest).unwrap();
                c.resistance = 0;
                c.occupied_from = None;
                c.population = 2;
                c.producing = Some(settler);
                c.production_stored = cost - 1;
            }
            let plane = s.alloc_unit_id();
            s.aircraft.push(Aircraft {
                id: plane,
                kind: UnitKind::Fighter,
                city: home,
                hp: 100,
                xp: 0,
                promotions: Vec::new(),
                name: None,
                record: Default::default(),
            });
            legatum_core::visibility::update_explored(&mut s);

            if start_mission_and_tomb {
                // Start the mission via validate_city_orders_projected, then
                // resolve a turn with Action::Tomb { build: true } so Settler stays at cost - 1
                // and Tomb progress reaches 1.
                let start_order = vec![Order::PursueMission {
                    chapter,
                    route,
                    city: Some(host),
                }];
                let (errs, started) = legatum_core::rules::cities::validate_city_orders_projected(
                    &s,
                    p0,
                    &start_order,
                );
                assert!(errs.is_empty(), "start mission errors: {errs:?}");
                assert!(legatum_core::missions::great_deed_open(&started, p0));

                let (after, _) = resolve_turn(
                    &started,
                    &BTreeMap::from([(
                        p0,
                        vec![Order::Action {
                            action: Action::Tomb { build: true },
                        }],
                    )]),
                );
                assert_eq!(after.cities[&dest].production_stored, cost - 1);
                assert!(after.player(p0).tomb_work);
                assert_eq!(after.player(p0).tomb_turns, 1);
                s = after;
            }

            check_state(&s).expect("Egypt mission fixture must satisfy check_state");
            (s, home, host, dest, plane)
        };

        // 1. Exact R20 reproducer: stopping "The hidden kings" drops Tomb work, resuming
        // production -> Settler completes -> dest & Fighter are destroyed.
        {
            let (s, home, _, dest, plane) = build_base(true);
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::PursueMission {
                    chapter,
                    route,
                    city: None,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "stop + rebase orders must be valid"
            );

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));

            assert!(
                !opt.available && opt.blocker.is_some(),
                "stop must block rebase: {opt:?}"
            );
            assert_eq!(projected_lost, vec![plane]);
            assert!(!next.cities.contains_key(&dest));
            assert!(!next.aircraft.iter().any(|a| a.id == plane));
        }

        // 2. Keep-working control (omitting the stop order): Tomb keeps production paused ->
        // Settler waits -> dest & Fighter survive.
        {
            let (s, home, _, dest, plane) = build_base(true);
            let plan_orders = vec![Order::Raze {
                city: dest,
                razing: true,
            }];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "keep-working + rebase orders must be valid"
            );

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));

            assert!(
                opt.available && opt.blocker.is_none(),
                "keep-working must allow rebase: {opt:?}"
            );
            assert!(projected_lost.is_empty());
            assert!(next.cities.contains_key(&dest));
            assert!(next.aircraft.iter().any(|a| a.id == plane));
        }

        // 3. Stop-then-restart control: stopping then restarting in the capital leaves
        // great_deed_open true, yet drops Tomb work -> Settler completes -> dest & Fighter razed.
        {
            let (s, home, host, dest, plane) = build_base(true);
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::PursueMission {
                    chapter,
                    route,
                    city: None,
                },
                Order::PursueMission {
                    chapter,
                    route,
                    city: Some(host),
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "stop-then-restart + rebase orders must be valid"
            );

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));

            assert!(!opt.available, "stop-then-restart drops Tomb work: {opt:?}");
            assert_eq!(projected_lost, vec![plane]);
            assert!(!next.cities.contains_key(&dest));
            assert!(!next.aircraft.iter().any(|a| a.id == plane));
        }

        // 4. Stop + Action::Tomb { build: true }: stopping closes the Great Deed before Phase 1
        // actions, so Action::Tomb is refused in apply_actions -> Settler completes -> razed.
        {
            let (s, home, _, dest, plane) = build_base(true);
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::PursueMission {
                    chapter,
                    route,
                    city: None,
                },
                Order::Action {
                    action: Action::Tomb { build: true },
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));

            assert!(!opt.available, "stop + Tomb build must still raze: {opt:?}");
            assert_eq!(projected_lost, vec![plane]);
            assert!(!next.cities.contains_key(&dest));
            assert!(!next.aircraft.iter().any(|a| a.id == plane));
        }

        // 5. Same-turn start + Action::Tomb { build: true }: mission not yet active at turn start
        // (view.actions.tomb == None); starting it opens the Great Deed before Phase 1 actions so
        // Action::Tomb pauses production -> Settler waits -> dest & Fighter survive. The same for
        // an empire whose capital was taken and won back: it has no capital, and its first one
        // counts (`missions::home`).
        for has_capital in [true, false] {
            let (mut s, home, host, dest, plane) = build_base(false);
            let first = s.cities.get_mut(&home).unwrap();
            (first.original_capital, first.is_capital) = (true, has_capital);
            let view = player_view(&s, p0);
            assert!(
                view.actions.tomb.is_none(),
                "tomb action must be absent before starting the Great Deed mission"
            );
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::PursueMission {
                    chapter,
                    route,
                    city: Some(host),
                },
                Order::Action {
                    action: Action::Tomb { build: true },
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));

            assert!(
                opt.available,
                "start + Tomb build pauses production: {opt:?}"
            );
            assert!(projected_lost.is_empty());
            assert!(next.cities.contains_key(&dest));
            assert!(next.aircraft.iter().any(|a| a.id == plane));
        }

        // 6. Invalid PursueMission (wrong site: the capital) while Tomb is working must be
        // ignored so Tomb keeps working and dest & Fighter survive.
        {
            let (s, home, _, dest, plane) = build_base(true);
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::PursueMission {
                    chapter,
                    route,
                    city: Some(home),
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));

            assert!(
                opt.available,
                "invalid PursueMission must not drop Tomb work: {opt:?}"
            );
            assert!(projected_lost.is_empty());
            assert!(next.cities.contains_key(&dest));
            assert!(next.aircraft.iter().any(|a| a.id == plane));
        }
    }

    /// Stopping India's Great Deed mission ("The chain of justice") closes Imperial Diwan
    /// eligibility for subsequent city orders in the same turn: `SetProduction { ImperialDiwan }`
    /// is refused, so the razing city keeps building its Settler (cost - 1) and destroys the city
    /// and rebased Fighter, whereas omitting the stop order lets Imperial Diwan switch production
    /// off the Settler and saves both.
    #[test]
    fn rebase_options_respects_india_great_deed_mission_stop_for_diwan() {
        use crate::tests::{city, game_with, hex};
        use legatum_core::diplomacy::RelationState;
        use legatum_core::missions::{MissionRecord, Slot};
        use legatum_core::state::Aircraft;
        use legatum_core::validation::check_state;
        use legatum_core::{
            BuildingKind, Faction, ProductionItem, TechId, player_view, resolve_turn,
            validate_orders,
        };
        use std::collections::{BTreeMap, BTreeSet};

        let p0 = PlayerId(0);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let diwan = ProductionItem::Building {
            building: BuildingKind::ImperialDiwan,
        };
        let great_deed_slot = Slot::all()
            .find(|s| s.has_great_deed(Faction::India))
            .expect("India GreatDeed slot");

        let mut s = game_with(
            &[0, 1],
            &[Faction::India, Faction::Rome],
            RelationState::Peace,
        );
        s.setup.rule_experiments.missions = true;
        s.mission_edition = legatum_core::missions::EDITION;
        s.player_mut(p0).techs.insert(TechId::Currency);
        for era in 2..=great_deed_slot.age() {
            s.player_mut(p0).eras.insert(era, Default::default());
        }
        let _enemy_cap = city(&mut s, 1, hex(10, 8));
        let home = city(&mut s, 0, hex(2, 2));
        let dest = city(&mut s, 1, hex(8, 2));
        legatum_core::rules::battle::capture_city(&mut s, dest, p0, &mut Vec::new());

        for cid in [home, dest] {
            let c = s.cities.get_mut(&cid).unwrap();
            c.buildings.insert(BuildingKind::Market);
        }
        let cost = legatum_core::economy::production_cost(&s, p0, settler);
        {
            let c = s.cities.get_mut(&dest).unwrap();
            c.resistance = 0;
            c.occupied_from = None;
            c.population = 2;
            c.producing = Some(settler);
            c.production_stored = cost - 1;
        }
        // Unlock and start India's Great Deed mission in the provincial city `dest`.
        for ch in 1..great_deed_slot.chapter {
            let prev = Slot::new(ch, great_deed_slot.route).unwrap();
            let record = {
                let c = &s.cities[&home];
                MissionRecord {
                    auto: false,
                    city: home,
                    city_name: c.name.clone(),
                    started: s.turn,
                    base_population: c.population,
                    base_gold: s.player(p0).gold,
                    active: false,
                    done: Some(1),
                    scoring: true,
                    counts: vec![0; prev.mission(Faction::India).deeds.len()],
                    taken: BTreeSet::new(),
                    gifts: Default::default(),
                    done_in: None,
                    ran: None,
                }
            };
            s.player_mut(p0).missions.insert(prev.key(), record);
        }
        let start_order = vec![Order::PursueMission {
            chapter: great_deed_slot.chapter,
            route: great_deed_slot.route,
            city: Some(dest),
        }];
        let (errs, mut s) =
            legatum_core::rules::cities::validate_city_orders_projected(&s, p0, &start_order);
        assert!(errs.is_empty(), "start India mission errors: {errs:?}");
        assert!(legatum_core::missions::great_deed_open(&s, p0));

        let plane = s.alloc_unit_id();
        s.aircraft.push(Aircraft {
            id: plane,
            kind: UnitKind::Fighter,
            city: home,
            hp: 100,
            xp: 0,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
        });
        legatum_core::visibility::update_explored(&mut s);
        check_state(&s).expect("India GreatDeed fixture must satisfy check_state");

        // With stop: SetProduction { ImperialDiwan } is refused -> Settler completes -> razed.
        {
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::PursueMission {
                    chapter: great_deed_slot.chapter,
                    route: great_deed_slot.route,
                    city: None,
                },
                Order::SetProduction {
                    city: dest,
                    item: diwan,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));

            assert!(
                !opt.available,
                "stopping India mission blocks Diwan switch: {opt:?}"
            );
            assert_eq!(projected_lost, vec![plane]);
            assert!(!next.cities.contains_key(&dest));
            assert!(!next.aircraft.iter().any(|a| a.id == plane));
        }

        // Without stop: SetProduction { ImperialDiwan } succeeds -> Settler paused -> survives.
        {
            let plan_orders = vec![
                Order::Raze {
                    city: dest,
                    razing: true,
                },
                Order::SetProduction {
                    city: dest,
                    item: diwan,
                },
            ];
            let mut turn_orders = plan_orders.clone();
            turn_orders.push(Order::Rebase { plane, to: dest });
            assert!(
                validate_orders(&s, p0, &turn_orders).is_empty(),
                "open-mission Diwan switch + rebase must be valid"
            );

            let view = player_view(&s, p0);
            let opt = rebase_options(&view, home, &plan_orders)
                .into_iter()
                .find(|o| o.city == dest)
                .unwrap();
            let projected_lost = legatum_core::rules::cities::projected_raze_lost_aircraft(
                &s,
                p0,
                dest,
                &turn_orders,
            );
            let (next, _) = resolve_turn(&s, &BTreeMap::from([(p0, turn_orders)]));

            assert!(
                opt.available,
                "open India mission allows Diwan switch: {opt:?}"
            );
            assert!(projected_lost.is_empty());
            assert!(next.cities.contains_key(&dest));
            assert!(next.aircraft.iter().any(|a| a.id == plane));
        }
    }
}
