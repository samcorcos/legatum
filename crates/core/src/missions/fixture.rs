//! Missions put in place by hand, for the fixtures and tests of every crate.
use super::{HELD_FROM, Slot, fresh_record, wonder_verdict};
use crate::state::GameState;
use crate::types::{BuildingKind, CityId, PlayerId};

fn begin(state: &mut GameState, slot: Slot, city: CityId) {
    let c = &state.cities[&city];
    let p = c.owner;
    let record = fresh_record(state, p, c, slot.mission(state.player(p).faction));
    state.player_mut(p).missions.insert(slot.key(), record);
}

/// Put the mission that asks for `p`'s great deed under way in `p`'s first city. Nothing happens
/// when `p` has no such mission or no city.
pub fn begin_great_deed(state: &mut GameState, p: PlayerId) {
    let faction = state.player(p).faction;
    let slot = Slot::all().find(|s| s.has_great_deed(faction));
    let city = state.cities_of(p).next().map(|c| c.id);
    if let (Some(slot), Some(city)) = (slot, city) {
        begin(state, slot, city);
    }
}

/// Put a mission that asks for the world wonder `building` under way in `city`, moved there from
/// any other. False when the owner's people have none.
pub fn begin_wonder(state: &mut GameState, city: CityId, building: BuildingKind) -> bool {
    let faction = state.player(state.cities[&city].owner).faction;
    let slot = Slot::all().find(|s| wonder_verdict(faction, building, |x| x == *s).is_none());
    if let Some(slot) = slot {
        begin(state, slot, city);
    }
    slot.is_some()
}

/// Give `p` `n` more VP from finished missions that nobody can take away.
pub fn score(state: &mut GameState, p: PlayerId, n: u32) {
    let city = state.cities_of(p).next();
    let (city, city_name) = city.map_or((CityId(0), String::new()), |c| (c.id, c.name.clone()));
    let open: Vec<Slot> = Slot::all()
        .filter(|s| s.chapter < HELD_FROM && !state.player(p).missions.contains_key(&s.key()))
        .take(n as usize)
        .collect();
    assert_eq!(open.len(), n as usize, "too few early missions for {n} VP");
    for slot in open {
        let record = super::MissionRecord {
            fires: Default::default(),
            city,
            city_name: city_name.clone(),
            started: 1,
            base_population: 1,
            base_gold: 0,
            active: false,
            done: Some(1),
            scoring: true,
            counts: Vec::new(),
            ran: None,
            auto: false,
            cut_off: false,
            targets: Vec::new(),
            demand: None,
            travellers: Default::default(),
            gifts: Default::default(),
            done_in: None,
        };
        state.player_mut(p).missions.insert(slot.key(), record);
    }
}
