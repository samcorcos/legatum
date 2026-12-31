use legatum_core::diplomacy::RelationState;
use legatum_core::state::{City, GameSetup, Map, PlayerSetup};
use legatum_core::view::{PlayerView, player_view};
use legatum_core::*;

// ---- builders ----

/// A 12 x 10 all-Grassland game, one player per entry of `teams`, every team pair at `state`.
pub(crate) fn game_with(teams: &[u8], factions: &[Faction], relation: RelationState) -> GameState {
    let players = teams
        .iter()
        .enumerate()
        .map(|(i, t)| PlayerSetup {
            name: format!("P{i}"),
            faction: factions.get(i).copied().unwrap_or(Faction::Switzerland),
            team: TeamId(*t),
            is_human: i == 0,
            difficulty: legatum_core::AiDifficulty::Normal,
            search: false,
            experimental: false,
        })
        .collect();
    let setup = GameSetup {
        seed: 7,
        width: 12,
        height: 10,
        players,
        turn_limit: Some(150),
        legacy_all_war: false,
        ai_alliances: false,
        barbarians: false,
        rule_experiments: Default::default(),
        deals: false,
        industry: false,
    };
    let mut state = legatum_core::game::blank_game(&setup, Map::new(12, 10, Terrain::Grassland));
    for r in &mut state.diplomacy.as_mut().unwrap().relations {
        r.state = relation;
    }
    state.turn = 5;
    state
}

pub(crate) fn hex(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

pub(crate) fn unit(s: &mut GameState, owner: u8, kind: UnitKind, at: Hex) -> UnitId {
    legatum_core::game::spawn_unit(s, PlayerId(owner), kind, at)
}

/// Put `amount` of each kind in `owner`'s stockpiles.
pub(crate) fn stock(s: &mut GameState, owner: u8, held: &[(industry::SupplyKind, i32)]) {
    s.player_mut(PlayerId(owner))
        .stock
        .extend(held.iter().copied());
}

/// A city owning its radius-1 tiles (the core's `test_support::city`).
pub(crate) fn city(s: &mut GameState, owner: u8, at: Hex) -> CityId {
    let id = s.alloc_city_id();
    let first = !s.cities.values().any(|c| c.founder == PlayerId(owner));
    s.cities.insert(
        id,
        City {
            last_attacked_turn: None,
            id,
            owner: PlayerId(owner),
            founder: PlayerId(owner),
            name: format!("City {}", id.0),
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
            governor_pick: None,
            forge_declined: false,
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

/// Player `me`'s view with the whole map explored.
pub(crate) fn view_of(mut s: GameState, me: u8) -> PlayerView {
    legatum_core::visibility::reveal_all_to_team(&mut s, PlayerId(me));
    player_view(&s, PlayerId(me))
}
