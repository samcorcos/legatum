//! Checks for untrusted setups and saved states before generation or session construction.

use crate::{GameSetup, GameState, PlayerId, TeamId};
use std::collections::BTreeSet;

/// More than a full map's possible unit population, leaving room for one turn of spawns.
pub const COUNTER_HEADROOM: u32 = 65_536;
/// Treasury headroom keeps long games and interest safely inside i32 arithmetic.
pub const MAX_GOLD: i32 = 100_000_000;
pub const MAX_STORED: i32 = 1_000_000;
pub const MAX_POPULATION: i32 = 1_000;

pub fn add_stored(current: i32, amount: i32) -> i32 {
    (i64::from(current) + i64::from(amount)).clamp(0, i64::from(MAX_STORED)) as i32
}

/// Credits stop at the treasury cap. Costs still subtract their actual amount.
pub fn credit_gold(current: i32, amount: i32) -> i32 {
    (i64::from(current) + i64::from(amount)).clamp(0, i64::from(MAX_GOLD)) as i32
}

pub fn check_setup(setup: &GameSetup) -> Result<(), String> {
    let (width, height) = (setup.width, setup.height);
    if width.checked_mul(height).is_none()
        || !(8..=128).contains(&width)
        || !(8..=128).contains(&height)
        || !(1..=8).contains(&setup.players.len())
        || setup.turn_limit.is_some_and(|n| n == 0 || n == u32::MAX)
    {
        return Err("Invalid map dimensions, player count, or turn limit".into());
    }
    if setup.players.iter().any(|p| p.team == TeamId::BARBARIAN) {
        return Err("A player cannot use the barbarian team".into());
    }
    // Starts are at least seven hexes apart. A 4x4 offset block can hold at most one;
    // only the interior can contain land. This cheap necessary bound rejects setups
    // that cannot possibly have enough starts before map generation allocates anything.
    let interior_blocks = ((width - 4 + 3) / 4) * ((height - 4 + 3) / 4);
    if setup.players.len() as i32 > interior_blocks {
        return Err("Map is too small for the requested starting positions".into());
    }
    Ok(())
}

pub fn check_state(state: &GameState) -> Result<(), String> {
    crate::missions::check_edition(state)?;
    check_setup(&state.setup)?;
    let map = &state.map;
    let damaged = |what: &str| format!("The save is damaged: {what}");
    let area = map
        .width
        .checked_mul(map.height)
        .ok_or_else(|| damaged("the map size is out of range"))? as usize;
    if map.width != state.setup.width || map.height != state.setup.height {
        return Err(damaged("the map size does not match the game setup"));
    }
    if map.tiles.len() != area {
        return Err(damaged(&format!(
            "the map lists {} tiles but its size needs {area}",
            map.tiles.len()
        )));
    }
    if state.players.len() != state.setup.players.len() {
        return Err(damaged(&format!(
            "the game has {} players but its setup lists {}",
            state.players.len(),
            state.setup.players.len()
        )));
    }
    if state.turn == 0 || state.turn >= u32::MAX - COUNTER_HEADROOM {
        return Err(damaged("the turn number is out of range"));
    }
    if state.next_unit_id >= u32::MAX - COUNTER_HEADROOM
        || state.next_city_id >= u32::MAX - COUNTER_HEADROOM
    {
        return Err(damaged("a unit or city id counter is out of range"));
    }
    if state.units.len() > area * 2 || state.cities.len() > area {
        return Err(damaged("it holds more units or cities than the map can"));
    }
    if state
        .market
        .values()
        .any(|q| *q == 0 || !(crate::market::MIN_Q..=crate::market::MAX_Q).contains(q))
    {
        return Err(damaged("a market price is out of range"));
    }
    let player = |id: PlayerId| (id.0 as usize) < state.players.len();
    // One trade for each empire and material a turn, oldest turn first, none from a turn not yet
    // played. `settle` keeps the last `NEWS_TURNS`.
    let trades = &state.market_trades;
    let mut traded = std::collections::BTreeSet::new();
    if !trades.is_sorted_by_key(|t| t.turn)
        || trades.iter().any(|t| {
            !player(t.player)
                || t.turn >= state.turn
                || t.turn + crate::market::NEWS_TURNS < state.turn
                || t.amount == 0
                || t.amount.unsigned_abs() > crate::market::MOST_A_TURN as u32
                || !traded.insert((t.turn, t.player, t.kind))
        })
    {
        return Err(damaged("the market's trades are out of range"));
    }
    for p in &state.players {
        if !p.formations.is_empty() {
            let mut seen_ids = BTreeSet::new();
            let mut seen_units = BTreeSet::new();
            for f in &p.formations {
                if f.owner != p.id
                    || f.id.0 >= p.next_formation_id
                    || !seen_ids.insert(f.id)
                    || f.general_slot
                        .is_some_and(|s| s >= crate::formations::GENERALS_PER_FACTION)
                {
                    return Err(damaged("a Named Army record is out of range"));
                }
                for &uid in &f.units {
                    if !seen_units.insert(uid) {
                        return Err(damaged("a unit appears in more than one Named Army"));
                    }
                }
            }
        }
        if p.fallen_generals
            .iter()
            .any(|&s| s >= crate::formations::GENERALS_PER_FACTION)
        {
            return Err(damaged("a fallen General slot is out of range"));
        }
        if crate::missions::demand::missing_demand(p) {
            return Err(damaged("an active payment mission has no demand"));
        }
        if !(0..=MAX_GOLD).contains(&p.gold) {
            return Err(format!(
                "Player {} Gold must be between 0 and {MAX_GOLD}",
                p.id.0
            ));
        }
        if !(0..=MAX_STORED).contains(&p.science_stored) {
            return Err(format!("Player {} stored Science is out of range", p.id.0));
        }
        let again = p.recursive_ai;
        if !(0..=crate::recursive_ai::MAX_STEPS).contains(&again.done)
            || (again.under_way && again.done == crate::recursive_ai::MAX_STEPS)
        {
            return Err(format!(
                "Player {} repeats of Recursive AI are out of range",
                p.id.0
            ));
        }
        if !again.is_none()
            && (!state.setup.rule_experiments.industry || !crate::eras::all_researched(&p.techs))
        {
            return Err(format!(
                "Player {} repeats Recursive AI before it is possible",
                p.id.0
            ));
        }
        if !(0..=MAX_STORED).contains(&p.settlers_trained) {
            return Err(format!("Player {} counters are out of range", p.id.0));
        }
        if !p.arriving.is_empty() {
            return Err(format!(
                "Player {} has market purchases that never arrived",
                p.id.0
            ));
        }
        if p.sell_above.values().any(|n| !(0..=MAX_STORED).contains(n))
            || p.buy_rules.values().any(|rule| rule.check().is_err())
        {
            return Err(format!("Player {} market rules are out of range", p.id.0));
        }
        if p.stock.values().any(|n| !(1..=MAX_STORED).contains(n)) {
            return Err(format!("Player {} stockpiles are out of range", p.id.0));
        }
        if p.science_history
            .iter()
            .any(|&n| !(0..=MAX_STORED).contains(&n))
            || p.power_history
                .iter()
                .any(|&n| !(0..=MAX_STORED).contains(&n))
        {
            return Err(format!("Player {} yield history is out of range", p.id.0));
        }
        if p.tile_memory.iter().flatten().any(|memory| {
            memory.city.as_ref().is_some_and(|city| {
                !(1..=MAX_POPULATION).contains(&city.population) || !(0..=1_000).contains(&city.hp)
            })
        }) {
            return Err(format!(
                "Player {} remembered city values are out of range",
                p.id.0
            ));
        }
    }
    for c in state.cities.values() {
        if !(0..=c.walls_max_hp()).contains(&c.walls_damage) {
            return Err(format!("City {} Walls damage is out of range", c.id.0));
        }
        if c.walls_level > crate::data::MAX_WALL_TIER {
            return Err(format!("City {} Walls level is out of range", c.id.0));
        }
        if !(1..=MAX_POPULATION).contains(&c.population) {
            return Err(format!("City {} population is out of range", c.id.0));
        }
        if !(0..=MAX_STORED).contains(&c.food_stored)
            || !(0..=MAX_STORED).contains(&c.production_stored)
            || c.production_banked
                .iter()
                .any(|bank| !(0..=MAX_STORED).contains(&bank.progress))
        {
            return Err(format!("City {} stored yields are out of range", c.id.0));
        }
        if !(0..=1_000).contains(&c.hp)
            || !(0..=MAX_STORED).contains(&c.tiles_claimed)
            || !(0..=MAX_STORED).contains(&c.resistance)
        {
            return Err(format!(
                "City {} health or counters are out of range",
                c.id.0
            ));
        }
        if c.bought.as_ref().is_some_and(|b| {
            !(0..=MAX_GOLD).contains(&b.cost)
                || !(0..=MAX_STORED).contains(&b.progress)
                || b.progress > c.production_stored
        }) {
            return Err(format!(
                "City {} purchased production is out of range",
                c.id.0
            ));
        }
    }
    for u in state.units.values() {
        if !(0..=1_000).contains(&u.hp)
            || !(0..=1_000).contains(&u.moves_left)
            || !(0..=1_000).contains(&u.fortify)
        {
            return Err(format!(
                "Unit {} health or movement is out of range",
                u.id.0
            ));
        }
    }
    if state.aircraft.iter().any(|a| !(0..=1_000).contains(&a.hp)) {
        return Err("Aircraft health is out of range".into());
    }
    let teams: BTreeSet<_> = state.players.iter().map(|p| p.team).collect();
    let mut aircraft_ids = BTreeSet::new();
    if state.players.iter().enumerate().any(|(i, p)| {
        let setup = &state.setup.players[i];
        p.id != PlayerId(i as u8)
            || p.is_human != setup.is_human
            || p.team != setup.team
            || p.explored.len() != area
            || !p.explored.has_valid_storage()
            || p.tile_memory.len() > area
            || p.science_history.len() > crate::data::SCIENCE_HISTORY_TURNS
            || p.tile_memory
                .iter()
                .flatten()
                .any(|memory| memory.owner.is_some_and(|id| !player(id)))
            || p.observed_threats
                .iter()
                .any(|threat| !(player(threat.owner) || threat.owner.is_barbarian()))
    }) {
        return Err(damaged(
            "a player's record does not match the game setup, its explored map or its memory",
        ));
    }
    if state.units.iter().any(|(id, u)| {
        *id != u.id
            || id.0 > state.next_unit_id
            || !(player(u.owner) || u.owner.is_barbarian())
            || map.index(u.pos).is_none()
    }) {
        return Err(damaged(
            "a unit has a wrong id, an unknown owner or a position off the map",
        ));
    }
    if state.cities.iter().any(|(id, c)| {
        *id != c.id
            || id.0 > state.next_city_id
            || !player(c.owner)
            || !player(c.founder)
            || map.index(c.pos).is_none()
    }) {
        return Err(damaged(
            "a city has a wrong id, an unknown owner or a position off the map",
        ));
    }
    // Production prices depend on the owner, now known to exist.
    for c in state.cities.values().filter(|c| c.walls_fraction != 0) {
        let price = crate::economy::production_cost(state, c.owner, crate::rules::cities::WALLS);
        if c.walls_damage == 0 || !(1..price).contains(&c.walls_fraction) {
            return Err(damaged("a city has invalid fractional Walls health"));
        }
    }
    if map.tiles.iter().any(|t| {
        t.owner.is_some_and(|id| !player(id))
            || t.city.is_some_and(|id| !state.cities.contains_key(&id))
    }) {
        return Err(damaged("a map tile names an unknown owner or city"));
    }
    if map.tiles.iter().any(|t| !crate::resources::ground_holds(t))
        || map
            .tiles
            .iter()
            .any(|t| t.low_warned.is_some_and(|id| !player(id)))
    {
        return Err(damaged("a deposit holds more or less than it can"));
    }
    if state.aircraft.iter().any(|a| {
        a.id.0 > state.next_unit_id
            || !aircraft_ids.insert(a.id)
            || state.units.contains_key(&a.id)
            || !state.cities.contains_key(&a.city)
    }) {
        return Err(damaged(
            "an aircraft has a repeated id or sits in an unknown city",
        ));
    }
    if state
        .air_recons
        .iter()
        .any(|r| !player(r.owner) || map.index(r.target).is_none())
    {
        return Err(damaged(
            "an air reconnaissance names an unknown player or a tile off the map",
        ));
    }
    if state.era_firsts.values().any(|&id| !player(id)) {
        return Err(damaged("an era first names an unknown player"));
    }
    if state.winner.is_some_and(|team| !teams.contains(&team)) {
        return Err(damaged("the winner is not a team in this game"));
    }
    if state.vp_holds.keys().any(|team| !teams.contains(team)) {
        return Err(damaged("a victory-point hold names an unknown team"));
    }
    if state.fought.iter().any(|team| !teams.contains(team)) {
        return Err(damaged("a record of who has fought names an unknown team"));
    }
    if map.road_hub.is_some_and(|hex| map.index(hex).is_none()) {
        return Err(damaged("the road hub is off the map"));
    }
    check_references(state).map_err(|what| damaged(&what))
}

/// Every player and tile a saved state names must be one this game has, because rules index
/// `players` by player id (`GameState::player`, `player_mut`) and the map by tile. A player id is
/// a seat in `players`, or the barbarians where they may appear; a tile is on the map.
///
/// Team, city and unit ids are deliberately not checked here. States `resolve_turn` produces keep
/// references to things that are gone: a razed Station or Diwan city, a captured city's old records,
/// camp rosters pruned only at the next barbarian planning, memories, relations
/// and chronicle entries of a team whose empires are all eliminated. Every reader looks those up
/// (`.get`, `contains`, team-member filters) and treats a miss as "gone"; none indexes by them, so
/// a stale or unknown one cannot panic.
fn check_references(state: &GameState) -> Result<(), String> {
    use crate::types::ProductionItem;
    let map = &state.map;
    let player = |id: PlayerId| (id.0 as usize) < state.players.len();
    let player_or_barbarian = |id: PlayerId| player(id) || id.is_barbarian();
    let tile = |h: crate::hex::Hex| map.index(h).is_some();
    let item_ok = |item: &ProductionItem| match item {
        ProductionItem::Wonder { tile: h, .. } | ProductionItem::Improvement { tile: h, .. } => {
            tile(*h)
        }
        _ => true,
    };
    let fail = |what: &str| Err(what.to_string());

    if state.wonders_discovered.iter().any(|&h| !tile(h)) {
        return fail("a discovered wonder is off the map");
    }
    if map
        .tiles
        .iter()
        .any(|t| t.landmark.as_ref().is_some_and(|l| !player(l.of)))
    {
        return fail("a landmark names an unknown empire");
    }
    for p in &state.players {
        if p.free_techs_from.is_some_and(|id| !player(id)) {
            return fail("a player's free technology names an unknown empire");
        }
        if p.missions
            .keys()
            .any(|key| !crate::missions::Slot::all().any(|s| s.key() == *key))
        {
            return fail("a player's mission is not in the tree");
        }
        if p.failed_city_sites.iter().any(|&h| !tile(h)) {
            return fail("a player's failed city site is off the map");
        }
        if p.observed_threats
            .iter()
            .any(|t| !player_or_barbarian(t.owner) || !tile(t.pos))
        {
            return fail("a remembered threat names an unknown owner or tile");
        }
        if p.tile_memory.iter().flatten().any(|m| {
            m.owner.is_some_and(|id| !player(id))
                || m.city.as_ref().is_some_and(|c| !player(c.owner))
        }) {
            return fail("a remembered tile names an unknown owner");
        }
    }
    for u in state.units.values() {
        if u.goto.is_some_and(|h| !tile(h)) || u.path.iter().any(|&h| !tile(h)) {
            return fail("a unit's destination or route is off the map");
        }
    }
    for c in state.cities.values() {
        if c.occupied_from.is_some_and(|id| !player(id))
            || c.greece_captive_paid.iter().any(|&id| !player(id))
        {
            return fail("a city's occupation or captive record names an unknown empire");
        }
        if c.grown_tiles.iter().any(|&h| !tile(h)) {
            return fail("a city's grown tile is off the map");
        }
        if !c.producing.iter().all(item_ok)
            || !c.production_queue.iter().all(item_ok)
            || !c.production_banked.iter().all(|b| item_ok(&b.item))
            || !c.production_queue_notified.iter().all(item_ok)
            || !c.bought.iter().all(|b| item_ok(&b.item))
        {
            return fail("a city's production names a tile off the map");
        }
    }
    if state
        .air_contacts
        .iter()
        .any(|(owner, contacts)| !player(*owner) || contacts.iter().any(|c| !player(c.owner)))
    {
        return fail("an aircraft sighting names an unknown empire");
    }
    if let Some(b) = &state.barbarians {
        if b.camps
            .iter()
            .any(|camp| !tile(camp.pos) || camp.rite.is_some_and(|id| !player(id)))
        {
            return fail("a barbarian camp is off the map or names an unknown empire");
        }
        if b.known.values().flatten().any(|&h| !tile(h)) {
            return fail("a team's barbarian camp memory is off the map");
        }
    }
    if let Some(d) = &state.diplomacy {
        if d.proposals.iter().any(|p| {
            !player(p.proposer)
                || p.settlement.as_ref().is_some_and(|s| {
                    s.claims
                        .iter()
                        .any(|c| !player(c.legal) || !player(c.holder))
                        || s.cities
                            .iter()
                            .any(|id| !s.claims.iter().any(|c| c.city == *id))
                })
        }) || d.replies.iter().any(|r| !player(r.proposal.proposer))
            || d.superseded
                .iter()
                .any(|s| !player(s.player) || !player(s.winner))
        {
            return fail("a treaty offer or superseded order names an unknown empire");
        }
        if d.gpt_deals.iter().any(|g| {
            !player(g.from)
                || !player(g.to)
                || g.from == g.to
                || g.gold_per_turn <= 0
                || g.gold_per_turn > crate::diplomacy::MAX_DEAL_GPT
                || g.turns_left == 0
                || g.turns_left > crate::diplomacy::GPT_DEAL_TURNS
        }) {
            return fail("a Gold-per-turn deal has invalid empires, amount or duration");
        }
        // A payment names both its empires (`concessions::check` judges the rest at each step).
        let bad_terms = |c: &crate::concessions::Concession| {
            !player(c.payer)
                || !player(c.recipient)
                || c.payer == c.recipient
                || !(0..=crate::diplomacy::MAX_DEAL_GOLD).contains(&c.gold)
                || !(0..=crate::diplomacy::MAX_DEAL_GPT).contains(&c.gold_per_turn)
                || (c.gold > 0 && c.gold_per_turn > 0)
                || (c.resource.is_none() && (c.all_gold() == 0 || c.at_once))
                || c.resource.is_some_and(|t| {
                    !crate::resources::is_strategic(t.resource)
                        || !(1..=crate::diplomacy::MAX_DEAL_RESOURCE).contains(&t.amount)
                })
        };
        let offered =
            |p: &crate::diplomacy::PeaceProposal| p.settlement.as_ref().and_then(|s| s.concession);
        if (d
            .proposals
            .iter()
            .chain(d.replies.iter().map(|r| &r.proposal)))
        .filter_map(offered)
        .any(|c| bad_terms(&c))
            || d.concessions.iter().any(|r| {
                bad_terms(&r.terms)
                    || !(0..=r.terms.gold).contains(&r.gold_paid)
                    || r.paid.len() > crate::concessions::TURNS as usize
                    || (r.paid.iter())
                        .any(|n| !(0..=r.terms.resource.map_or(0, |t| t.amount)).contains(n))
                    || r.gold_each.len() > crate::concessions::TURNS as usize
                    || (r.gold_each.iter()).any(|n| !(0..=r.terms.gold_per_turn).contains(n))
                    || (r.ended.is_none() && r.left() == 0)
            })
        {
            return fail("a payment agreed in a Peace has invalid empires or amounts");
        }
        let bad_food = |p: &crate::diplomacy::PeaceProposal| {
            !(-crate::diplomacy::MAX_DEAL_FOOD..=crate::diplomacy::MAX_DEAL_FOOD)
                .contains(&p.food_per_turn)
        };
        if d.proposals.iter().any(bad_food)
            || d.replies.iter().any(|r| bad_food(&r.proposal))
            || d.food_deals.iter().any(|g| {
                !player(g.from)
                    || !player(g.to)
                    || g.from == g.to
                    || !(1..=crate::diplomacy::MAX_DEAL_FOOD).contains(&g.food_per_turn)
                    || !(1..=crate::diplomacy::FOOD_DEAL_TURNS).contains(&g.turns_left)
            })
        {
            return fail("invalid Food trade");
        }
        let bad_proposal_resources = |p: &crate::diplomacy::PeaceProposal| {
            let mut seen = BTreeSet::new();
            p.resources.iter().any(|t| {
                (t.resource.as_resource().is_none() && !state.setup.rule_experiments.industry)
                    || t.amount == 0
                    || !(-crate::diplomacy::MAX_DEAL_RESOURCE..=crate::diplomacy::MAX_DEAL_RESOURCE)
                        .contains(&t.amount)
                    || !seen.insert(t.resource)
            })
        };
        if d.proposals.iter().any(bad_proposal_resources)
            || d.replies
                .iter()
                .any(|r| bad_proposal_resources(&r.proposal))
        {
            return fail("a treaty offer has invalid strategic resource terms");
        }
    }
    use crate::history::Chronicle;
    let chronicle_ok = |c: &Chronicle| match c {
        Chronicle::Founded { player: p, .. }
        | Chronicle::Era { player: p, .. }
        | Chronicle::GreatWork { player: p, .. }
        | Chronicle::Wonder { player: p, .. }
        | Chronicle::Eliminated { player: p, .. } => player_or_barbarian(*p),
        Chronicle::Liberated {
            by,
            from,
            freed_by: Some(friend),
            ..
        } => [by, from, friend].iter().all(|p| player_or_barbarian(**p)),
        Chronicle::Captured { by, from, .. }
        | Chronicle::Liberated { by, from, .. }
        | Chronicle::Razed { by, from, .. } => {
            player_or_barbarian(*by) && player_or_barbarian(*from)
        }
        _ => true,
    };
    if !state.history.chronicle.iter().all(chronicle_ok) {
        return fail("the game's chronicle names an unknown empire");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    /// A few turns into an ordinary game, so cities, units, diplomacy and barbarians exist.
    fn saved() -> Value {
        let mut state = crate::new_game(&GameSetup::all_ai(11));
        for _ in 0..3 {
            state = crate::resolve_turn(&state, &BTreeMap::new()).0;
        }
        check_state(&state).expect("a resolved game is a valid save");
        serde_json::to_value(&state).unwrap()
    }

    fn first_key(v: &Value) -> String {
        v.as_object().unwrap().keys().next().unwrap().clone()
    }

    /// Each case sets one reference in a valid save to a player, team, city, unit or tile the game
    /// does not have. `true` cases (an unknown player or a tile off the map) must be refused;
    /// `false` cases are stale team, city or unit references, which real games produce (a razed
    /// Station city, a pruned camp roster, a team with no members left) and must load.
    fn mutations(base: &Value) -> Vec<(bool, &'static str, Value, String)> {
        let c = first_key(&base["cities"]);
        let u = first_key(&base["units"]);
        let city = |field: &str| format!("cities/{c}/{field}");
        let unit = |field: &str| format!("units/{u}/{field}");
        let off = json!({"q": 9_999, "r": 9_999});
        let origin = json!({"q": 0, "r": 0});
        let wonder_off = json!({"kind": "Wonder", "building": "Walls", "tile": off});
        let farm_off = json!({"kind": "Improvement", "improvement": "Farm", "tile": off});
        let camp = |extra: Value| {
            let mut camp = json!({"id": 1, "pos": origin, "founded_turn": 1, "guard": null,
                "scout": null, "next_spawn_turn": 1});
            for (k, v) in extra.as_object().unwrap() {
                camp[k] = v.clone();
            }
            json!([camp])
        };
        let threat = |unit: Value, pos: Value| json!([{"unit": unit, "owner": 1, "kind": "Spearman", "pos": pos, "seen_turn": 1}]);
        vec![
            (
                true,
                "city occupied_from",
                json!(200),
                city("occupied_from"),
            ),
            (
                true,
                "city greece_captive_paid",
                json!([200]),
                city("greece_captive_paid"),
            ),
            (true, "city grown_tiles", json!([off]), city("grown_tiles")),
            (
                true,
                "city producing",
                wonder_off.clone(),
                city("producing"),
            ),
            (
                true,
                "city production_queue",
                json!([farm_off]),
                city("production_queue"),
            ),
            (
                true,
                "city production_banked",
                json!([{"item": farm_off, "progress": 1}]),
                city("production_banked"),
            ),
            (
                true,
                "player free_techs_from",
                json!(200),
                "players/0/free_techs_from".to_string(),
            ),
            (
                false,
                "player hall_city",
                json!(9_999_999),
                "players/0/hall_city".to_string(),
            ),
            (
                false,
                "player diwan_city",
                json!(9_999_999),
                "players/0/diwan_city".to_string(),
            ),
            (
                false,
                "player free_techs_captured",
                json!(9_999_999),
                "players/0/free_techs_captured".to_string(),
            ),
            (
                false,
                "player capitals_taken",
                json!({"9999999": "Nowhere"}),
                "players/0/capitals_taken".to_string(),
            ),
            (
                true,
                "player failed_city_sites",
                json!([off]),
                "players/0/failed_city_sites".to_string(),
            ),
            (
                true,
                "player observed_threats pos",
                threat(json!(1), off.clone()),
                "players/0/observed_threats".to_string(),
            ),
            (
                false,
                "player observed_threats unit",
                threat(json!(9_999_999), origin.clone()),
                "players/0/observed_threats".to_string(),
            ),
            (
                true,
                "player tile_memory city owner",
                json!({"owner": null, "ruin": false, "city": {"id": 1, "owner": 200, "name": "X",
                    "population": 1, "hp": 100, "walls": false, "is_capital": false}}),
                "players/0/tile_memory/0".to_string(),
            ),
            (true, "unit goto", off.clone(), unit("goto")),
            (true, "unit path", json!([off]), unit("path")),
            (
                false,
                "unit attack_target",
                json!(9_999_999),
                unit("attack_target"),
            ),
            (
                false,
                "unit attack_revealed_to",
                json!([77]),
                unit("attack_revealed_to"),
            ),
            (
                true,
                "air_contacts key",
                json!({"200": []}),
                "air_contacts".to_string(),
            ),
            (
                true,
                "air_contacts owner",
                json!({"0": [{"owner": 200, "turn": 1}]}),
                "air_contacts".to_string(),
            ),
            (
                false,
                "air_contacts city",
                json!({"0": [{"owner": 1, "turn": 1, "city": 9_999_999}]}),
                "air_contacts".to_string(),
            ),
            (
                true,
                "wonders_discovered",
                json!([off]),
                "wonders_discovered".to_string(),
            ),
            (
                true,
                "tile landmark",
                json!({"building": "YamRelayStation", "city": 1, "of": 200}),
                "map/tiles/0/landmark".to_string(),
            ),
            (
                true,
                "barbarian camp pos",
                camp(json!({"pos": off})),
                "barbarians/camps".to_string(),
            ),
            (
                false,
                "barbarian camp raider",
                camp(json!({"raiders": [9_999_999]})),
                "barbarians/camps".to_string(),
            ),
            (
                false,
                "barbarian camp guard",
                camp(json!({"guard": 9_999_999})),
                "barbarians/camps".to_string(),
            ),
            (
                true,
                "barbarian camp rite",
                camp(json!({"rite": 200})),
                "barbarians/camps".to_string(),
            ),
            (
                false,
                "barbarian camp raid",
                camp(
                    json!({"raid": {"city": 9_999_999, "to_spawn": 0, "next_spawn_turn": 1,
                    "until_turn": 2}}),
                ),
                "barbarians/camps".to_string(),
            ),
            (
                false,
                "barbarian known",
                json!({"77": []}),
                "barbarians/known".to_string(),
            ),
            (
                false,
                "diplomacy relation",
                json!(77),
                "diplomacy/relations/0/a".to_string(),
            ),
            (
                false,
                "diplomacy declarers",
                json!([77]),
                "diplomacy/relations/0/declarers".to_string(),
            ),
            (
                false,
                "diplomacy contacts",
                json!([[0, 77]]),
                "diplomacy/contacts".to_string(),
            ),
            (
                true,
                "diplomacy proposal",
                json!([{"id": 1, "from": 0, "to": 1, "proposer": 200, "created_turn": 1,
                    "respond_by": 2, "relation_version": 0}]),
                "diplomacy/proposals".to_string(),
            ),
            (
                false,
                "diplomacy cooldown",
                json!([{"from": 0, "to": 77, "retry_turn": 2}]),
                "diplomacy/peace_cooldowns".to_string(),
            ),
            (
                true,
                "tile low_warned",
                json!(200),
                "map/tiles/0/low_warned".to_string(),
            ),
            (
                true,
                "chronicle",
                json!([{"kind": "Eliminated", "turn": 1, "player": 200}]),
                "history/chronicle".to_string(),
            ),
        ]
    }

    fn slot<'a>(v: &'a mut Value, path: &str) -> &'a mut Value {
        path.split('/').fold(v, |v, key| match v {
            Value::Array(items) => &mut items[key.parse::<usize>().unwrap()],
            _ => &mut v[key],
        })
    }

    #[test]
    fn unknown_players_and_off_map_tiles_are_refused_but_stale_ids_load() {
        let base = saved();
        for (refused, name, value, path) in mutations(&base) {
            let mut save = base.clone();
            *slot(&mut save, &path) = value;
            let state: GameState = serde_json::from_value(save)
                .unwrap_or_else(|e| panic!("{name}: the mutated save must still decode: {e}"));
            match check_state(&state) {
                Err(error) if refused => assert!(
                    error.starts_with("The save is damaged: "),
                    "{name}: {error}"
                ),
                Ok(()) if !refused => {}
                other => panic!("{name}: expected refused={refused}, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_deposit_that_disagrees_with_itself_is_refused() {
        use crate::resources::{DepositSize, Resource::*};
        let base: GameState = serde_json::from_value(saved()).unwrap();
        let with = |resource, size, dug, emptied| {
            let mut state = base.clone();
            let t = &mut state.map.tiles[0];
            (t.resource, t.deposit_size, t.dug, t.emptied) = (resource, size, dug, emptied);
            check_state(&state).is_ok()
        };
        let (medium, small) = (DepositSize::Medium, DepositSize::Small);
        assert!(with(Some(Iron), medium, 99, None));
        assert!(!with(Some(Iron), medium, 100, None), "nothing left");
        assert!(!with(Some(Iron), medium, -1, None), "more than it holds");
        assert!(
            !with(Some(Iron), medium, 0, Some(Iron)),
            "both there and gone"
        );
        assert!(with(None, medium, 0, Some(Iron)));
        assert!(!with(None, medium, 0, Some(Wheat)), "Wheat never runs out");
        assert!(!with(None, medium, 1, None));
        assert!(!with(Some(Wheat), small, 0, None));
    }

    /// The app's fixtures build these states (`hall.wasm.test.ts`, `actions.wasm.test.ts`): a
    /// Station record pointing at a city that no longer exists, and a team left with no empire
    /// after a player moves to another team. Both are reachable in play and must load.
    #[test]
    fn a_razed_hall_city_and_an_emptied_team_load() {
        let mut state: GameState = serde_json::from_value(saved()).unwrap();
        state.players[0].hall_city = Some(crate::types::CityId(state.next_city_id + 99));
        state.players[0].diwan_city = Some(crate::types::CityId(state.next_city_id + 77));
        state.players[2].team = state.players[1].team;
        state.setup.players[2].team = state.players[1].team;
        check_state(&state).expect("stale city and team references load");
    }

    #[test]
    fn food_deals_require_known_parties_positive_food_and_a_valid_term() {
        use crate::diplomacy::{ActiveFoodDeal, FOOD_DEAL_TURNS, MAX_DEAL_FOOD};
        use crate::types::PlayerId;
        let mut state: GameState = serde_json::from_value(saved()).unwrap();
        let deal = ActiveFoodDeal {
            from: PlayerId(0),
            to: PlayerId(1),
            food_per_turn: 3,
            turns_left: FOOD_DEAL_TURNS,
        };
        state
            .diplomacy
            .as_mut()
            .unwrap()
            .food_deals
            .push(deal.clone());
        check_state(&state).unwrap();
        for bad in [
            ActiveFoodDeal {
                to: deal.from,
                ..deal
            },
            ActiveFoodDeal {
                from: PlayerId(250),
                ..deal
            },
            ActiveFoodDeal {
                food_per_turn: 0,
                ..deal
            },
            ActiveFoodDeal {
                food_per_turn: MAX_DEAL_FOOD + 1,
                ..deal
            },
            ActiveFoodDeal {
                turns_left: 0,
                ..deal
            },
            ActiveFoodDeal {
                turns_left: FOOD_DEAL_TURNS + 1,
                ..deal
            },
        ] {
            state.diplomacy.as_mut().unwrap().food_deals[0] = bad;
            assert!(check_state(&state).is_err());
        }
    }

    #[test]
    fn malformed_gpt_deals_are_refused_and_valid_ones_resolve() {
        use crate::diplomacy::{ActiveGptDeal, GPT_DEAL_TURNS, MAX_DEAL_GPT};
        use crate::types::PlayerId;

        let base: GameState = serde_json::from_value(saved()).unwrap();
        let bad_cases = [
            (
                "unknown from",
                ActiveGptDeal {
                    from: PlayerId(250),
                    to: PlayerId(1),
                    gold_per_turn: 5,
                    turns_left: 5,
                },
            ),
            (
                "unknown to",
                ActiveGptDeal {
                    from: PlayerId(0),
                    to: PlayerId(250),
                    gold_per_turn: 5,
                    turns_left: 5,
                },
            ),
            (
                "same player",
                ActiveGptDeal {
                    from: PlayerId(0),
                    to: PlayerId(0),
                    gold_per_turn: 5,
                    turns_left: 5,
                },
            ),
            (
                "zero amount",
                ActiveGptDeal {
                    from: PlayerId(0),
                    to: PlayerId(1),
                    gold_per_turn: 0,
                    turns_left: 5,
                },
            ),
            (
                "negative amount",
                ActiveGptDeal {
                    from: PlayerId(0),
                    to: PlayerId(1),
                    gold_per_turn: -5,
                    turns_left: 5,
                },
            ),
            (
                "amount above cap",
                ActiveGptDeal {
                    from: PlayerId(0),
                    to: PlayerId(1),
                    gold_per_turn: MAX_DEAL_GPT + 1,
                    turns_left: 5,
                },
            ),
            (
                "zero turns_left",
                ActiveGptDeal {
                    from: PlayerId(0),
                    to: PlayerId(1),
                    gold_per_turn: 5,
                    turns_left: 0,
                },
            ),
            (
                "turns_left above cap",
                ActiveGptDeal {
                    from: PlayerId(0),
                    to: PlayerId(1),
                    gold_per_turn: 5,
                    turns_left: GPT_DEAL_TURNS + 1,
                },
            ),
        ];
        for (name, deal) in bad_cases {
            let mut s = base.clone();
            s.diplomacy.as_mut().unwrap().gpt_deals.push(deal);
            let err = check_state(&s).expect_err(name);
            assert!(
                err.starts_with("The save is damaged: "),
                "{name}: unexpected error {err}"
            );
        }

        // A valid GPT deal passes check_state and resolves cleanly without panic.
        let mut valid = base;
        valid
            .diplomacy
            .as_mut()
            .unwrap()
            .gpt_deals
            .push(ActiveGptDeal {
                from: PlayerId(0),
                to: PlayerId(1),
                gold_per_turn: 5,
                turns_left: GPT_DEAL_TURNS,
            });
        check_state(&valid).expect("valid gpt_deal passes check_state");
        let (next, _) = crate::resolve_turn(&valid, &BTreeMap::new());
        check_state(&next).expect("resolved state with valid gpt_deal stays valid");
    }
}
