#![allow(dead_code)]
//! Shared hand-built game and view builders for `legatum-client` parity integration tests.

use legatum_core::diplomacy::{Relation, RelationState, SecurityTreaty};
use legatum_core::event_visibility::VisibleEvent;
use legatum_core::state::{Aircraft, City, GameSetup, Map, PlayerSetup};
use legatum_core::view::{AircraftView, CityView, PlayerView, UnitView, player_view};
use legatum_core::*;

/// A `width` x `height` all-Grassland game, one player per entry of `teams`, every team pair at
/// `relation` and mutually met.
pub fn game_sized(
    width: i32,
    height: i32,
    teams: &[u8],
    factions: &[Faction],
    relation: RelationState,
) -> GameState {
    let players = teams
        .iter()
        .enumerate()
        .map(|(i, t)| PlayerSetup {
            name: format!("P{i}"),
            faction: factions.get(i).copied().unwrap_or(Faction::Switzerland),
            team: TeamId(*t),
            is_human: i == 0,
            difficulty: Default::default(),
            search: false,
            experimental: false,
        })
        .collect();
    let setup = GameSetup {
        seed: 7,
        width,
        height,
        players,
        turn_limit: Some(150),
        legacy_all_war: false,
        ai_alliances: false,
        barbarians: false,
        rule_experiments: Default::default(),
        deals: true,
        blitz: false,
        industry: false,
    };
    let mut state =
        legatum_core::game::blank_game(&setup, Map::new(width, height, Terrain::Grassland));
    if let Some(d) = state.diplomacy.as_mut() {
        for r in &mut d.relations {
            r.state = relation;
            r.guarantee_until = 0;
        }
        let mut contacts = std::collections::BTreeSet::new();
        let unique_teams: Vec<TeamId> = teams
            .iter()
            .copied()
            .map(TeamId)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        for (i, &a) in unique_teams.iter().enumerate() {
            for &b in &unique_teams[i + 1..] {
                contacts.insert((a, b));
            }
        }
        d.contacts = Some(contacts);
    }
    state.turn = 5;
    state
}

/// A 12 x 10 all-Grassland game, every team pair at `relation` and met.
pub fn game_with(teams: &[u8], factions: &[Faction], relation: RelationState) -> GameState {
    game_sized(12, 10, teams, factions, relation)
}

pub fn hex(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

pub fn spawn_unit(s: &mut GameState, owner: u8, kind: UnitKind, at: Hex) -> UnitId {
    legatum_core::game::spawn_unit(s, PlayerId(owner), kind, at)
}

pub fn spawn_city(s: &mut GameState, owner: u8, name: &str, at: Hex) -> CityId {
    let id = s.alloc_city_id();
    let first = !s.cities.values().any(|c| c.founder == PlayerId(owner));
    s.cities.insert(
        id,
        City {
            last_attacked_turn: None,
            id,
            owner: PlayerId(owner),
            founder: PlayerId(owner),
            name: name.to_string(),
            pos: at,
            population: 3,
            food_stored: 5,
            production_stored: 7,
            producing: None,
            bought: None,
            production_queue: Vec::new(),
            build_automation: None,
            last_auto_pick: None,
            auto_queued: None,
            production_banked: Vec::new(),
            production_queue_notified: Default::default(),
            wonder_lost: None,
            last_purchase_turn: None,
            buildings: Default::default(),
            walls_level: 0,
            walls_upgrades: 0,
            walls_damage: 0,
            hp: data::CITY_HP,
            grown_tiles: Vec::new(),
            tiles_claimed: 0,
            is_capital: first,
            original_capital: first,
            greece_captive_paid: Default::default(),
            occupied_from: None,
            walls_breached_by: None,
            founded_turn: 1,
            resistance: 0,
            razing: false,
            campaign_reinforcement: None,
            province_seat: false,
            province_programme: None,
            province_pattern: Vec::new(),
            province_manual_override: false,
            disposition: legatum_core::CityDisposition::Annexed,
        },
    );
    for h in at.within(1) {
        if let Some(t) = s.map.get_mut(h) {
            t.owner = Some(PlayerId(owner));
            t.city = Some(id);
        }
    }
    id
}

pub fn spawn_aircraft(s: &mut GameState, city: CityId, kind: UnitKind) -> UnitId {
    let id = s.alloc_unit_id();
    s.aircraft.push(Aircraft {
        id,
        kind,
        city,
        hp: 100,
        xp: 0,
        promotions: Vec::new(),
        name: None,
        record: Default::default(),
    });
    id
}

/// Player `me`'s view with the whole map explored and visible.
pub fn view_of(mut s: GameState, me: u8) -> PlayerView {
    legatum_core::visibility::reveal_all_to_team(&mut s, PlayerId(me));
    let mut v = player_view(&s, PlayerId(me));
    for t in &mut v.tiles {
        t.explored = true;
        t.visible = true;
    }
    for c in &mut v.cities {
        c.visible = true;
    }
    v
}

pub fn unit_view(view: &PlayerView, id: UnitId) -> &UnitView {
    view.units
        .iter()
        .find(|u| u.id == id)
        .expect("unit in view")
}

pub fn city_view(view: &PlayerView, id: CityId) -> &CityView {
    view.cities
        .iter()
        .find(|c| c.id == id)
        .expect("city in view")
}

pub fn aircraft_view(view: &PlayerView, id: UnitId) -> &AircraftView {
    view.aircraft
        .iter()
        .find(|a| a.id == id)
        .expect("aircraft in view")
}

pub fn complete(events: Vec<Event>) -> Vec<VisibleEvent> {
    events.into_iter().map(VisibleEvent::Complete).collect()
}

pub fn rel(a: u8, b: u8, state: RelationState, effective_turn: u32) -> Relation {
    Relation {
        a: TeamId(a),
        b: TeamId(b),
        state,
        effective_turn,
        guarantee_until: 0,
        version: 1,
        security: None,
        war_id: (state == RelationState::War).then_some(1),
        declarers: Vec::new(),
    }
}

pub fn alliance_rel(a: u8, b: u8, started_turn: u32, protected_until: u32) -> Relation {
    Relation {
        a: TeamId(a),
        b: TeamId(b),
        state: RelationState::Alliance,
        effective_turn: started_turn,
        guarantee_until: 0,
        version: 1,
        security: Some(SecurityTreaty {
            id: 7,
            started_turn,
            protected_until,
            coalition_target: None,
        }),
        war_id: None,
        declarers: Vec::new(),
    }
}

pub fn proposal(
    id: u32,
    kind: legatum_core::diplomacy::TreatyKind,
    from: u8,
    to: u8,
    proposer: u8,
    respond_by: u32,
) -> legatum_core::diplomacy::PeaceProposal {
    legatum_core::diplomacy::PeaceProposal {
        explanation: None,
        id: legatum_core::diplomacy::ProposalId(id),
        kind,
        from: TeamId(from),
        to: TeamId(to),
        proposer: PlayerId(proposer),
        created_turn: respond_by.saturating_sub(2),
        respond_by,
        relation_version: 0,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
        required_teams: Vec::new(),
        consents: Vec::new(),
        needs: Vec::new(),
    }
}

pub fn breakdown(total: i32, parts: &[(&str, i32)]) -> Breakdown {
    Breakdown {
        total,
        parts: parts.iter().map(|(s, v)| ((*s).to_string(), *v)).collect(),
    }
}
