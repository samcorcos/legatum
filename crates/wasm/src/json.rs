//! JSON helpers for the JavaScript boundary. 64-bit integers cross into JavaScript as decimal
//! strings (JS numbers lose precision above 2^53), so the setup seed is written as a string and
//! accepted as either a string or a number. Core types stay unchanged.

use legatum_core::stockpile;
use legatum_core::{GameSetup, GameState};
use serde_json::Value;

/// Maximum UTF-8 bytes in an engine save or setup before allocating a JSON tree.
/// Keep in sync with app/src/platform/saveLimits.ts for the outer save envelope.
pub const MAX_SAVE_BYTES: usize = 64 * 1024 * 1024;

pub(crate) fn check_json_size(json: &str) -> Result<(), String> {
    if json.len() > MAX_SAVE_BYTES {
        return Err(format!(
            "Save exceeds the {} MiB limit",
            MAX_SAVE_BYTES / 1024 / 1024
        ));
    }
    Ok(())
}

/// Rewrite `obj[key]` from a decimal string to a JSON number, if it is a string.
fn seed_from_string(obj: &mut Value, key: &str) -> Result<(), String> {
    if let Some(v) = obj.get_mut(key)
        && let Some(s) = v.as_str()
    {
        let n: u64 = s
            .trim()
            .parse()
            .map_err(|_| format!("{key} must be a decimal u64, got {s:?}"))?;
        *v = Value::from(n);
    }
    Ok(())
}

/// Rules 202 removed Blitz (#4223). Read as a standard game, an older Blitz recording would be a
/// different one, so every reader of a recorded setup refuses it.
fn refuse_blitz(setup: &Value) -> Result<(), String> {
    let on = |path: &str| setup.pointer(path) == Some(&Value::Bool(true));
    if on("/blitz") || on("/rule_experiments/score_victory") {
        return Err("a Blitz game: rules 202 removed Blitz".into());
    }
    Ok(())
}

/// Rewrite `obj[key]` from a JSON number to a decimal string.
fn seed_to_string(obj: &mut Value, key: &str) {
    if let Some(v) = obj.get_mut(key)
        && let Some(n) = v.as_u64()
    {
        *v = Value::from(n.to_string());
    }
}

/// Parse a `GameSetup` whose `seed` is a JSON number or a decimal string.
pub fn setup_from_value(mut v: Value) -> Result<GameSetup, String> {
    refuse_blitz(&v)?;
    seed_from_string(&mut v, "seed")?;
    let setup: GameSetup =
        serde_json::from_value(v).map_err(|e| format!("invalid GameSetup: {e}"))?;
    legatum_core::validation::check_setup(&setup)?;
    Ok(setup)
}

pub fn parse_setup(json: &str) -> Result<GameSetup, String> {
    check_json_size(json)?;
    let v: Value = serde_json::from_str(json).map_err(|e| format!("invalid JSON: {e}"))?;
    setup_from_value(v)
}

/// A `GameSetup` as JSON with the seed as a decimal string.
pub fn setup_to_value(setup: &GameSetup) -> Value {
    let mut v = serde_json::to_value(setup).expect("setup serializes");
    seed_to_string(&mut v, "seed");
    v
}

/// Full state JSON for saves, with the setup seed as a decimal string. Treat it as opaque in
/// JavaScript: other 64-bit words (explored-tile bitsets) are still JSON numbers.
pub fn state_to_json(state: &GameState) -> String {
    state_to_value(state).to_string()
}

/// `state_to_json` as a JSON tree, for callers that add fields to the save before writing it.
pub fn state_to_value(state: &GameState) -> Value {
    let mut v = serde_json::to_value(state).expect("state serializes");
    v["save_version"] = Value::from(legatum_core::RULES_VERSION);
    if let Some(setup) = v.get_mut("setup") {
        seed_to_string(setup, "seed");
    }
    v
}

/// Expand the top-level marker in a repository fixture only. Never called by player loaders.
pub fn fixture_state(json: &str) -> Result<String, String> {
    check_json_size(json)?;
    let mut value: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if value["save_version"] != "current" {
        return Err("expected a current fixture".into());
    }
    value["save_version"] = Value::from(legatum_core::RULES_VERSION);
    Ok(value.to_string())
}

pub fn parse_state(json: &str) -> Result<GameState, String> {
    parse_state_with_version(json, true)
}

/// Scenario re-encoding may read an older rules version to stamp it with the new one.
/// Gameplay and save loading always call `parse_state`, which keeps the version check.
pub fn parse_state_for_rehash(json: &str) -> Result<GameState, String> {
    parse_state_with_version(json, false)
}

fn parse_state_with_version(json: &str, check_version: bool) -> Result<GameState, String> {
    check_json_size(json)?;
    let v: Value = serde_json::from_str(json).map_err(|e| format!("invalid JSON: {e}"))?;
    state_from_value(v, check_version)
}

/// `parse_state` for a save already parsed into a JSON tree (the caller has checked its size).
/// Fields that are not part of the state, such as a session's archive, are ignored.
pub fn state_from_value(mut v: Value, check_version: bool) -> Result<GameState, String> {
    let version = v.get("save_version").and_then(Value::as_u64);
    if check_version && version != Some(u64::from(legatum_core::RULES_VERSION)) {
        return Err(format!(
            "incompatible rules version: saved {:?}, current {}",
            version,
            legatum_core::RULES_VERSION
        ));
    }
    if !check_version {
        forget_fission(&mut v);
    }
    // Tooling reads of an older state (upgrades, rehashes) convert the retired Castle and Star Fort.
    if !check_version && version.is_none_or(|n| n < u64::from(legatum_core::RULES_VERSION)) {
        migrate_legacy_walls(&mut v);
        adopt_missions(&mut v);
    }
    if let Some(setup) = v.get_mut("setup") {
        refuse_blitz(setup)?;
        seed_from_string(setup, "seed")?;
    }
    let mut state: GameState =
        serde_json::from_value(v).map_err(|e| format!("invalid saved game: {e}"))?;
    // Tooling reads of older states apply each historical split only below its introducing rules
    // version (rules 104 four-way card splits; rules 111 Currency -> Sailing embarkation).
    if !check_version {
        legatum_core::eras::grant_split_techs_for_version(&mut state, version);
        // A position from before stockpiles holds nothing; any played since then does.
        if version.is_some_and(|n| n < u64::from(legatum_core::RULES_VERSION))
            && state.players.iter().all(|p| p.stock.is_empty())
        {
            stockpile::open_older_state(&mut state);
        }
    }
    legatum_core::validation::check_state(&state)?;
    Ok(state)
}

/// Before rules 191 a game could be played without missions, for the Age cards' VP. Tooling reads
/// such a position as one where no empire has begun a mission yet, in the newest Age it had
/// reached. A game that did play missions keeps its own edition, which may be refused.
fn adopt_missions(v: &mut Value) {
    let empires = || {
        let players = v.get("players").and_then(Value::as_array);
        players.into_iter().flatten()
    };
    let map_len =
        |p: &Value, key: &str| p.get(key).and_then(Value::as_object).map_or(0, |m| m.len());
    let played = v.get("mission_edition").is_some()
        || v.pointer("/setup/rule_experiments/missions") == Some(&Value::Bool(true))
        || empires().any(|p| map_len(p, "missions") > 0);
    if played {
        return;
    }
    let age = empires()
        .filter_map(|p| p.get("eras")?.as_object())
        .flat_map(|eras| eras.keys().filter_map(|era| era.parse::<u8>().ok()))
        .max();
    // The old scoring's moments have no kind in the current chronicle.
    if let Some(told) = v
        .pointer_mut("/history/chronicle")
        .and_then(Value::as_array_mut)
    {
        told.retain(|m| {
            !matches!(
                m.get("kind").and_then(Value::as_str),
                Some("Objective" | "Goal")
            )
        });
    }
    let Some(state) = v.as_object_mut() else {
        return;
    };
    state.insert(
        "mission_edition".into(),
        Value::from(legatum_core::missions::EDITION),
    );
    if let Some(age) = age {
        state.insert("world_age".into(), Value::from(age.max(1)));
    }
}

/// Nuclear Fission left the tree with finite deposits (#4768). Standard empires all started with it,
/// so it leaves their known and queued technologies and gives nothing in return. Anything else that
/// names it, such as an old report, reads as Electronics (`TechId::from_name`).
fn forget_fission(v: &mut Value) {
    match v {
        Value::Array(items) => {
            items.retain(|item| item != "NuclearFission");
            items.iter_mut().for_each(forget_fission);
        }
        Value::Object(object) => object.values_mut().for_each(forget_fission),
        _ => {}
    }
}

/// Earlier rules stored Castles and Star Forts as buildings. Rules 58 stores a city's
/// completed Walls level and treats either old build order as Upgrade Walls.
fn migrate_legacy_walls(value: &mut Value) {
    match value {
        Value::Array(items) => {
            for item in items {
                migrate_legacy_walls(item);
            }
        }
        Value::Object(object) => {
            let is_city = object.contains_key("population");
            let has_walls_level = object.contains_key("walls_level");
            if let Some(Value::Array(buildings)) = object.get_mut("buildings") {
                let old_level = if buildings.iter().any(|b| b == "StarFort") {
                    3
                } else if buildings.iter().any(|b| b == "Castle" || b == "Citadel") {
                    2
                } else if buildings.iter().any(|b| b == "Walls") {
                    1
                } else {
                    0
                };
                if old_level > 0 && is_city && !has_walls_level {
                    buildings.retain(|b| b != "Castle" && b != "Citadel" && b != "StarFort");
                    if !buildings.iter().any(|b| b == "Walls") {
                        buildings.push(Value::from("Walls"));
                    }
                    object.insert("walls_level".into(), Value::from(old_level));
                }
            }
            if object.contains_key("walls") && object.contains_key("citadel") {
                let level = if object.get("star_fort") == Some(&Value::Bool(true)) {
                    3
                } else if object.get("citadel") == Some(&Value::Bool(true)) {
                    2
                } else if object.get("walls") == Some(&Value::Bool(true)) {
                    1
                } else {
                    0
                };
                object.insert("walls_level".into(), Value::from(level));
            }
            if let Some(Value::String(kind)) = object.get_mut("building")
                && (kind == "Castle" || kind == "Citadel" || kind == "StarFort")
            {
                *kind = "UpgradeWalls".into();
            }
            for nested in object.values_mut() {
                migrate_legacy_walls(nested);
            }
        }
        _ => {}
    }
}

pub const UPGRADABLE_RULES_VERSION: u32 = 49;

/// Read a saved state from rules 49 through the current version, for analysis that starts from
/// recorded positions which cannot be regenerated (hill-climb do-no-harm states). `json` is a save
/// or a bare state line with no `save_version` (`audit_states` output; a
/// line carrying `capitals_taken` is read as rules 49, any other as rules 50 or later). A state
/// of another edition of the mission trees, or on rules it does not name, is refused. See
/// `upgrade_value_from_49` and `upgrade_value_from_50` for what changes.
pub fn upgrade_from_49(json: &str) -> Result<GameState, String> {
    check_json_size(json)?;
    let v: Value = serde_json::from_str(json).map_err(|e| format!("invalid JSON: {e}"))?;
    match v.get("save_version").and_then(Value::as_u64) {
        None if carries_rules_49_fields(&v) => upgrade_value_from_49(v),
        None => upgrade_value_from_50(v),
        Some(n) if (50..u64::from(legatum_core::RULES_VERSION)).contains(&n) => {
            upgrade_value_from_50(v)
        }
        Some(49) => upgrade_value_from_49(v),
        Some(n) if n == u64::from(legatum_core::RULES_VERSION) => parse_state(json),
        Some(n) => Err(format!(
            "upgrade reads rules {UPGRADABLE_RULES_VERSION} to {}, got {n}",
            legatum_core::RULES_VERSION
        )),
    }
}

/// Whether a bare recorded state carries a field only a rules-49 engine wrote
/// (`Player::capitals_taken`).
pub fn carries_rules_49_fields(v: &Value) -> bool {
    v.get("players")
        .and_then(Value::as_array)
        .is_some_and(|ps| ps.iter().any(|p| p.get("capitals_taken").is_some()))
}

/// The rules-50 to rules-62 upgrade of a parsed state to rules 63: migrate old Walls buildings and orders to Walls levels (rules 58) (the rules-54
/// `Player` fields for the Colonia Victrix and the royal tomb take their defaults: no Colonia, no
/// work, no tomb; rules 56 only changes the order of city names; rules 57 shuts the Mongols' Walls
/// line for good, and Walls a Mongol city already has stay standing in an upgraded state; rules 59
/// turns Egypt's Archers into Chariot Archers and its Medjay into plain Spearmen, by rule, with no
/// field; rules 60 adds the optional research goal, rules 61 only adds the deals fields, which
/// take their defaults: deals off, no Open Borders, and rules 62 adds `City::walls_damage`,
/// absent meaning a full Walls bar; rules 63 adds city upkeep, a rule with no field; rules 65 changes India upkeep and Gold with no field, rules 66 adds `Player::city_offer`,
/// absent meaning no offer running; rules 81 retires the Heir: `Unit::heir_of` is ignored and a
/// saved Heir stays as a civilian that scores nothing). Rules 51
/// changes how peaceful units contest a tile, rules 52 renames identifiers (the old names still
/// parse through serde aliases) and rules 55 adds city
/// automation focuses and the Food project (the old `Balanced` focus parses as `Economy`). None
/// changes a field before the Walls migration, and a capture counted under the older rules stays counted.
/// Rules 101 adds the Celts' warband upkeep, a rule with no field.
/// Rules 102 (a pursuit fights a civilian's escort) and rules 103 (combat without dice) change
/// no field.
pub fn upgrade_value_from_50(v: Value) -> Result<GameState, String> {
    state_from_value(v, false)
}

/// The rules-49 to rules-60 upgrade of a parsed state (54 only adds defaulted fields):
/// - `Player::capitals_taken` (49: every original capital the empire ever captured, kept for good)
///   is gone. Rules 50+ derives a held capital's point from who holds it now, so a capital the
///   taker still holds keeps scoring and one it lost or razed stops.
/// - Removed fields (`objectives_deck`, retired `FightStats` counters, `Levels::techs`) are ignored.
pub fn upgrade_value_from_49(mut v: Value) -> Result<GameState, String> {
    migrate_legacy_walls(&mut v);
    adopt_missions(&mut v);
    if let Some(players) = v.get_mut("players").and_then(Value::as_array_mut) {
        for p in players {
            if let Some(o) = p.as_object_mut() {
                o.remove("capitals_taken");
            }
        }
    }
    if let Some(setup) = v.get_mut("setup") {
        refuse_blitz(setup)?;
        seed_from_string(setup, "seed")?;
    }
    let mut state: GameState =
        serde_json::from_value(v).map_err(|e| format!("invalid rules-49 state: {e}"))?;
    stockpile::open_older_state(&mut state);
    legatum_core::validation::check_state(&state)?;
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analysis_reader_accepts_every_supported_rules_version() {
        let state = legatum_core::new_game(&GameSetup::all_ai(2));
        let mut save = state_to_value(&state);
        for version in UPGRADABLE_RULES_VERSION..=legatum_core::RULES_VERSION {
            save["save_version"] = Value::from(version);
            upgrade_from_49(&save.to_string())
                .unwrap_or_else(|error| panic!("rules {version}: {error}"));
        }
    }

    #[test]
    fn old_states_upgrade_castle_and_star_fort_to_walls_levels_for_tooling() {
        let state = legatum_core::new_game(&GameSetup::all_ai(3));
        for version in 49..=57 {
            let mut save = state_to_value(&state);
            save["save_version"] = Value::from(version);
            let cities = save["cities"].as_object_mut().unwrap();
            let ids: Vec<_> = cities.keys().take(2).cloned().collect();
            for (i, id) in ids.iter().enumerate() {
                let city = cities.get_mut(id).unwrap();
                let castle_name = if version < 52 { "Citadel" } else { "Castle" };
                city["buildings"] = serde_json::json!(if i == 0 {
                    vec!["Walls", castle_name]
                } else {
                    vec!["Walls", castle_name, "StarFort"]
                });
                city.as_object_mut().unwrap().remove("walls_level");
            }
            // The app refuses the old save; analysis tooling upgrades it.
            assert!(parse_state(&save.to_string()).is_err(), "rules {version}");
            let loaded = upgrade_from_49(&save.to_string()).unwrap();
            for (i, id) in ids.iter().enumerate() {
                let city = &loaded.cities[&legatum_core::CityId(id.parse().unwrap())];
                assert_eq!(
                    city.walls_level,
                    if i == 0 { 2 } else { 3 },
                    "rules {version}"
                );
                assert!(!city.buildings.contains(&legatum_core::BuildingKind::Castle));
                assert!(
                    !city
                        .buildings
                        .contains(&legatum_core::BuildingKind::StarFort)
                );
            }
        }
    }

    /// Records name a mission and its deeds by place, so only this edition of the trees is read:
    /// by the app (`parse_state`) and by the tools that read older rules.
    #[test]
    fn a_game_of_other_mission_trees_is_refused() {
        let mut state = legatum_core::new_game(&GameSetup::all_ai(3));
        legatum_core::missions::fixture::score(&mut state, legatum_core::PlayerId(0), 1);
        let ours = state_to_value(&state);
        assert!(parse_state(&ours.to_string()).is_ok());
        for edition in [None, Some(legatum_core::missions::EDITION + 1)] {
            let mut old = ours.clone();
            match edition {
                Some(n) => old["mission_edition"] = Value::from(n),
                None => drop(old.as_object_mut().unwrap().remove("mission_edition")),
            }
            let refused = Err(legatum_core::missions::WRONG_EDITION.to_string());
            assert_eq!(parse_state(&old.to_string()).map(|_| ()), refused);
            for version in [Some(181), Some(150), None] {
                let mut old = old.clone();
                match version {
                    Some(n) => old["save_version"] = Value::from(n),
                    None => drop(old.as_object_mut().unwrap().remove("save_version")),
                }
                let old = old.to_string();
                assert_eq!(upgrade_from_49(&old).map(|_| ()), refused);
                assert_eq!(parse_state_for_rehash(&old).map(|_| ()), refused);
            }
        }
    }

    /// A recorded position of a game without missions is read by the tools as one where none has
    /// begun, in the newest Age it had reached. The app still refuses it.
    #[test]
    fn a_recorded_game_without_missions_opens_with_none_begun() {
        let mut state = legatum_core::new_game(&GameSetup::all_ai(3));
        state.world_age = 4;
        let mut old = state_to_value(&state);
        old["save_version"] = Value::from(184);
        for field in ["mission_edition", "world_age"] {
            old.as_object_mut().unwrap().remove(field);
        }
        old["players"][1]["eras"] = serde_json::json!({ "2": {}, "4": {} });
        let old = old.to_string();
        assert!(parse_state(&old).is_err());
        assert_eq!(upgrade_from_49(&old).unwrap(), state);
        assert_eq!(parse_state_for_rehash(&old).unwrap(), state);
    }

    #[test]
    fn oversized_save_is_rejected_before_json_parsing() {
        let oversized = " ".repeat(MAX_SAVE_BYTES + 1);
        assert!(
            parse_state(&oversized)
                .unwrap_err()
                .contains("64 MiB limit")
        );
        assert!(
            crate::Game::from_save_json(&oversized)
                .err()
                .unwrap()
                .contains("64 MiB limit")
        );
    }

    #[test]
    fn numeric_extremes_name_the_bad_field() {
        let state = legatum_core::new_game(&GameSetup::all_ai(3));
        let mut save: Value = serde_json::from_str(&state_to_json(&state)).unwrap();
        for (value, field) in [(i32::MAX, "Gold"), (-1, "Gold")] {
            save["players"][0]["gold"] = value.into();
            assert!(parse_state(&save.to_string()).unwrap_err().contains(field));
        }
        save["players"][0]["gold"] = 0.into();
        save["players"][0]["science_stored"] = (-1).into();
        assert!(
            parse_state(&save.to_string())
                .unwrap_err()
                .contains("stored Science")
        );
    }

    #[test]
    fn damaged_structure_names_what_is_wrong() {
        let state = legatum_core::new_game(&GameSetup::all_ai(3));
        let save: Value = serde_json::from_str(&state_to_json(&state)).unwrap();
        type Damage = fn(&mut Value);
        let cases: [(&str, Damage, &str); 3] = [
            (
                "turn",
                |v| v["turn"] = 0.into(),
                "turn number is out of range",
            ),
            (
                "tiles",
                |v| {
                    v["map"]["tiles"].as_array_mut().unwrap().pop();
                },
                "tiles but its size needs",
            ),
            (
                "players",
                |v| {
                    v["players"].as_array_mut().unwrap().pop();
                },
                "players but its setup lists",
            ),
        ];
        for (name, damage, expected) in cases {
            let mut damaged = save.clone();
            damage(&mut damaged);
            let error = parse_state(&damaged.to_string()).unwrap_err();
            assert!(
                error.starts_with("The save is damaged: ") && error.contains(expected),
                "{name}: {error}"
            );
        }
    }

    #[test]
    fn current_save_round_trips() {
        let state = legatum_core::new_game(&GameSetup::all_ai(3));
        let save = state_to_json(&state);
        assert!(save.contains(&format!("\"save_version\":{}", legatum_core::RULES_VERSION)));
        let restored = parse_state(&save).unwrap();
        assert!(!restored.setup.industry);
        assert!(!restored.setup.rule_experiments.industry);
        assert_eq!(restored, state);
    }

    #[test]
    fn current_saves_round_trip_and_the_previous_version_is_refused() {
        // Rules 47: held shots at fallen cities; 48: Egypt's Nile and its Grow project. The save
        // shape only gains the project value, so a city growing on the Nile round-trips at 48,
        // and a 47 save is refused rather than migrated. Rules 49: Egypt starts knowing the Bronze
        // Working it skips; the save shape is unchanged, and a 48 save is refused. Rules 50: a
        // rival capital's VP is held, so `Player::capitals_taken` is gone, and a 49 save is refused.
        // Rules 51: peaceful contests, a resolution change only. Rules 52: identifiers renamed.
        // Rules 53: who counts for Humble the mighty; the save shape is unchanged. Rules 54: Rome's
        // Colonia Victrix and Egypt's royal tomb add `Player` fields. Rules 55: city automation
        // focuses and the Food project; the save shape only gains values, the app refuses a 54 save.
        // Rules 56: city names in list order; the save shape is unchanged, and the app refuses a 55 save.
        // Rules 57: the Mongols never have Walls; the save shape is unchanged, and a 56 save is
        // refused. Rules 58: Walls levels replace Castle and Star Fort. Rules 59: Egypt's Chariot
        // Archer replaces its Archer; the save shape is unchanged, and a 58 save is refused. Rules 60:
        // the research goal adds an optional `Player` field; a 59 save is refused and upgrades.
        // Rules 61: deals, behind an optional switch; the app refuses a 60 save. Rules 62: breakable
        // Walls add the optional `City::walls_damage`; a 61 save is refused and upgrades. Rules 63:
        // city upkeep; the save shape is unchanged, and a 62 save is refused. Rules 64: an upgrade
        // stops at the most advanced form its supply allows; the save shape is unchanged. Rules 65:
        // Revenue Offices waive India's city upkeep and remit full Gold; save shape unchanged.
        // Rules 66: Byzantium's Buy a city adds the optional `Player::city_offer`.
        // Rules 67: research queues may span eras; the research gate and save shape are unchanged.
        // Rules 68: pillaging (`Tile::pillaged`, `Order::Pillage`, `Event::TilePillaged`) and
        // enemy-occupied tile yield & strategic-resource denial; optional `Tile::pillaged` field.
        // Rules 69: Egypt +50% Food; save shape unchanged.
        // Rules 70: Breach scoring records `walled` on `Event::CityCaptured` and tracks siege
        // breaches via optional `City::walls_breached_by`.
        // Rules 71: Balance batch (Sparta melee-only heal, Mongols Siege access and 33% pre-Modern
        // horse discount, Jet/Stealth Bomber range 16/20); save shape unchanged.
        // Rules 72: Core bug & balance batch (#519, #521, #570, #565, #586, #588, #591); save
        // shape unchanged.
        // Rules 73: Occupation lock (#593): forbid shooting/AutoFire by occupation-locked units;
        // save shape unchanged.
        // Rules 74: Egypt Growth queue advancement (#568); save shape unchanged.
        // Rules 75: Siege upgrade costs 0 Gold (#639, Iron supply only); save shape unchanged.
        // Rules 76: Single-player "One more turn" post-victory continuation (#649); optional
        // `GameState::continued_after_victory` field (omitted when false).
        // Rules 77: Harrying (#459): pre-Modern horse-mounted melee charges overtake fleeing
        // enemies; save shape unchanged.
        // Rules 78: 10-turn Gold per Turn diplomatic deals (#561): optional `gold_per_turn` on
        // proposals/orders and `DiplomacyState::gpt_deals`.
        // Rules 79: holding cards count totals held and scoring one Age resets no other; the
        // `EraRecord` holdings snapshot is gone.
        // Rules 80: barbarian units advance through the Modern era; save shape unchanged.
        // Rules 81: the Walls of Constantinople replace Byzantium's Heir (#487): the
        // `GoalRule::Heir` name parses as `Walls` and `Unit::heir_of` is no longer written.
        // Rules 82: Non-resource terrain improvements (#526): LumberMill and Aquaculture added to
        // `ImprovementKind`, plus optional `Tile::terrain_improvement` / `TileMemory::terrain_improvement`.
        // Rules 83: the world wonder roster approved in #499; a retired wonder's name loads as its
        // era's new wonder.
        // Rules 84: Tech prerequisite branches & rolling two-era foundation (#441); save shape
        // unchanged.
        // Rules 85: Byzantium Buy a city simplified to instant end-of-turn purchase with
        // progressive pricing (`Player::cities_bought`; retired `city_offer` escrow).
        // Rules 86: the game history records Production and Territory per empire; no rule change.
        // Rules 87: balance batch (#731) — Germany every-city Ruhr Foundries (min 4), Athens
        // capture free tech restricted to Athens's known techs (`Player::free_techs_pool`), flat +1
        // bare terrain improvements vs +2/+3 bonus resources, and city upkeep 5 free / 5 max.
        // Rules 88: the Lyceum gives +5 Science; Raise the Warbands waits 10 turns (optional
        // `Player::wild_called_turn`).
        // Rules 89: an attack never walks away from its target round the enemies in front of it;
        // save shape unchanged.
        // Rules 90 distinguishes hostile screens from neutral blockers. Save shape is unchanged.
        // Rules 91: a melee winner takes a retreating defender's tile; save shape unchanged.
        // Rules 92: a flat 20% military strength step per era. Save shape unchanged.
        // Rules 93: air-order claims are per player and aircraft, including same-turn raze evacuations.
        // Rules 94: an attack whose target a shot killed first moves onto the empty tile; save
        // shape unchanged.
        // Rules 95: a unit bought this turn backs up its garrisoned city; save shape unchanged.
        // Rules 96: India's non-capital cities send their Gold before a Revenue Office; save
        // shape unchanged.
        // Rules 97: the coalition pact (an optional diplomacy field; older states read unchanged).
        // Rules 98: following a friend sure to clear its tile (#892); save shape unchanged.
        // Rules 99: barbarian goals (optional camp plunder, looted cities and uprisings; older
        // states read unchanged).
        // Rules 100: World Age cards are prices paid by an order (#915); the new `Player` fields
        // are optional, so older states read unchanged.
        // Rules 101: the Celts feed the warbands (an upkeep line); save shape unchanged.
        // Rules 102: a pursuit fights the escort screening a fleeing civilian (#939); save shape
        // unchanged.
        // Rules 103: combat without dice and fewer hidden draws (fixed ruin rewards, tile-contest line of succession,
        // capture ties by strength); save shape unchanged.
        // Rules 104: four technologies split out of crowded cards (Horsemanship, Guilds, Steam
        // Power, Assembly Line); an upgraded older state is granted each one whose parent it knows.
        // Rules 105: passive repair for damaged standing regular Walls after 5 quiet turns and
        // Walls of Constantinople quiet wait raised to 5 (#863); save shape unchanged.
        // Rules 106: Coast-only unit embarkation unlocked by Ancient Currency (#967); save shape
        // unchanged.
        // Rules 107: 30-turn GPT & strategic resource supply leases, TreatyKind::Trade, public
        // spare supply, and GPT war-default betrayal (#1008); new fields default empty.
        // Rules 108: VP pacing & auto-scaling Walls (#1010): World Wonders worth 1 VP builder-only,
        // World Age cards 1 VP through Electronic Age and 2 VP from Modern Era, standing Walls auto-scale
        // with owner's era and UpgradeWalls adds +10% stackable fortification (up to +50%).
        // Rules 109: Post-game map replay records `GameHistory::owner_deltas` and
        // `GameHistory::city_events` (optional fields; no rule change).
        // Rules 110: coastal Fish bonus resource, turn-one Fishing Boats, and coastal site scoring (#932).
        // Rules 111: Ancient Sailing tech (#1031): adds TechId::Sailing (30 Science, no prerequisites)
        // and moves Coast-only unit embarkation from Currency to Sailing; save shape unchanged.
        // Rules 112: Tactical rivers & fresh-water city bonuses (#1013): hex-edge river generation,
        // fresh-water food bonuses, -20% melee river crossing penalty, and +1 unbridged move cost.
        // Rules 113: A/B Veteran Unit Promotions (#1014): 3-tier binary specializations for ground
        // combat units as a free action with +20 HP bonus heal and upgrade carry-over.
        // Rules 114: Modern Jet Engines prerequisite (#1035): TechId::JetEngines requires
        // [Flight, AirPower] instead of [Flight, Rocketry]; save shape unchanged.
        // Rules 115: Embarkation follow-up (#1078): embarked units on Coast cannot make ranged
        // attacks and gain +1 move when starting a turn on Coast; save shape unchanged.
        // Rules 116: Steepen late-game Science cost curve (#1061): ~1.40x per-tech step from
        // Machine Age onward (480-530, 680-760, 960-1060, 1350-1510); save shape unchanged.
        // Rules 117: Rome +50% combat strength bonus against Barbarians (#1092): Roman units gain
        // +50% base/ranged strength attacking or defending against Barbarians; save shape unchanged.
        // Rules 118: Level-3 Veteran Unit Naming (#1060): deterministic default name at tier 3
        // (`Unit::name`, `UnitView::name`), validated free-action `Order::RenameUnit`, and
        // `unit_name` on `Event::UnitDestroyed`.
        // Rules 119: Strengthen the Walls of Constantinople to 10x ordinary Walls HP (#1108):
        // `combat::CONSTANTINOPLE_WALLS_HP` = `[1000, 1500, ..., 5000]`; save shape unchanged.
        // Rules 120: nine technology cards gain a second line (#984); save shape unchanged.
        // Rules 121: complete G18 one-attack-per-order (#1170); save shape unchanged.
        // Rules 122: +20 HP promotion heal applies automatically on level-up in `grant_xp` (#1171); save shape unchanged.
        // Rules 123: Stock Exchange requires 1 Oil and Fusion Power waives it (#1193); save shape unchanged.
        // Rules 124: Mongols start with a Horseman and a Scout (#1204); save shape unchanged.
        // Rules 125: Russia joins (#1217): Mass Conscription, Cossack, Zemstvo, Scorched Earth (`Player::scorched_earth_used` defaults false).
        // Rules 126: Inca joins (#1218); save shape unchanged.
        // Rules 127: Inca Warak'aq replaces Archer instead of Composite Archer (#1300); save shape unchanged.
        // Rules 128: Triumph cards accept veteran aircraft (#1334); save shape unchanged.
        // Rules 129: owned aircraft can disband (#1338); save shape unchanged.
        // Rules 130: a unit's newer form keeps its build progress (#1342); save shape unchanged.
        // Rules 131: player campaigns (#1431): `Unit::campaign`, `Unit::prepared` and
        // `Player::campaigns` default empty and are omitted when empty.
        // Rules 132: a strike scouts its target like a Recon (#1477); save shape unchanged.
        // Rules 133: a plan can hold one Upgrade Walls per stack left, and buying one keeps the
        // other queued copies (#1473); save shape unchanged.
        // Rules 134: no city means elimination; the army turns barbarian rebel; save shape unchanged.
        // Rules 135: based aircraft heal in their hangar on a turn with no order (#1498); save
        // shape unchanged.
        // Rules 136: the Inca pay the Tribute in Food: `Player::food_tribute` defaults to none and
        // is omitted when none.
        // Rules 137: a campaign that hurts the garrison of a broken city is not stalled (#1476);
        // save shape unchanged.
        // Rules 138: a building the Inca can build gives its Gold as Food; save shape unchanged.
        // Rules 139: a no-Gold empire takes a Gold natural wonder's reward as Science (#1540);
        // save shape unchanged.
        // Rules 140: a technology whose unit or building uses a strategic resource requires the
        // technology that reveals it; save shape unchanged.
        // Rules 141: bombarding an empty fallen city kills population, and an empty camp can be
        // shot; save shape unchanged.
        // Rules 142: battle records and earned names (#1543): `Unit::record` defaults empty and is
        // omitted when empty.
        // Rules 143: a barbarian scout's report dies with it, so a replacement scout never
        // launches the dead scout's raid (#1667); save shape unchanged.
        // Rules 144: the Inca take a camp's or pillage's Gold reward as Food in their nearest city;
        // the new `food` event fields default to none.
        // Rules 145: a blocked auto-explore route keeps the unit on auto-explore; save shape
        // unchanged.
        // Rules 146: air promotions and nose-art names: `Aircraft::promotions`, `name` and
        // `record` default empty and are omitted when empty.
        // Rules 147: air strikes that outlast a fallen city's defenders kill population;
        // save shape unchanged.
        // Rules 148: a damaged unit on a Heal standing order wakes with `Event::HealStopped`
        // when it can no longer heal where it stands (e.g. closed foreign borders); save shape
        // unchanged.
        // Rules 149: Peace resolves before Alliance replies. Save shape unchanged.
        // Rules 150: Auto-fire uses faction-specific ranged strength. Save shape unchanged.
        // Rules 151: Gradual voluntary raze toggle (#1708): `City::razing`, `CityMemory::razing`,
        // `CityView::razing` (all omitted when false).
        // Rules 152: Each Call to Arms has its own reply. Save shape unchanged.
        // Rules 153: India city-network bonus reduced from +7% to +5% per nearby city (#1823). Save shape unchanged.
        // Rules 154: Rome Barbarian Frontier + global 50% Barbarian XP after Level 1 (#1849). Save shape unchanged.
        // Rules 155: Russia Mass Conscription -10% combat strength on land military units (#1863). Save shape unchanged.
        // Rules 156: Levy World Age cards also count hangared aircraft that use a levied strategic resource (#1869). Save shape unchanged.
        // Rules 157: Inca start with Warak'aq + Scout and all Inca units ignore Hills/Forest move penalties (#2000). Save shape unchanged.
        // Rules 158: upgrade lines follow the tech tree (six new prerequisite edges, #1996). Save shape unchanged.
        // Rules 159: Russia's starting capital begins at population 2 (#2080). Save shape unchanged.
        // Rules 160: Original capitals cannot be razed by any empire, including the Celts; permanent CapitalSacked VP / capitals_sacked removed (#2044).
        // Rules 161: Rome guaranteed first-wave frontier camp, +10 XP on camp clear (capped above L1), and 16 XP for Roman melee defeating a city (#2197). Save shape unchanged.
        // Rules 162: Rome Camp-to-City & plausible frontier camps; removed rules 161 XP bonuses (#2203). Save shape unchanged.
        // Rules 163: Mapgen faction start-location biases (India, Rome, Mongols) (#2212). Save shape unchanged.
        // Rules 164: Fighters guard as far as they strike; Bomber strike strength lowered, city bonus raised to match. Save shape unchanged.
        // Rules 165: Sparta no longer heals on unit kills (keeps city-capture heal for Spartan melee within 2 tiles, #2303). Save shape unchanged.
        // Rules 166: flat unit, city, technology and building storage (#2553). Save shape unchanged.
        // Rules 167: a Jet Fighter's strike is weaker, its duel is not (#2292). Save shape unchanged.
        // Rules 168: Mounted Tier 3 Pursuit raised from +15% to +25% attack against wounded units (#3242). Save shape unchanged.
        // Rules 169: a founded city or a Code of Laws claim takes over an unclaimed Station (#3231). Save shape unchanged.
        // Rules 170: Act III National Mobilization — Campaign "Maintain this force" replacement feeding (#3333).
        // Rules 171: Industry (Beta) opt-in mode (#3333). Standard saves omit `industry`.
        // Rules 172: Swiss Alpine Passes (#3353).
        // Rules 173: Industry (Beta) Slice 2 provinces, standing programmes, paid Pattern blueprint, and Annex/Occupy/Raze disposition (#3333).
        // Rules 174: Strategic Industry fertilizer and synthetic ammonia (#3375).
        // Rules 175: Air Superiority and AirHeal (#3355).
        // Rules 176: Food sharing and commercial roads (#3370, #3377).
        // Rules 177: mission trees, opt-in beta (#3430). Standard saves omit `missions`.
        // Rules 178: a new offer counters the other side's open one (#3450). Save shape unchanged.
        // Rules 179: a unit on a Mountain sees 4 tiles (#3565). Save shape unchanged.
        // Rules 180: `Order::RemoveSiege` (#3692). Save shape unchanged.
        // Rules 181: player campaigns removed (#3694). Their saved fields are ignored on load.
        // Rules 182: two missions for each Age, prizes and city automation (#3520). Save shape unchanged.
        // Rules 183: Industry (Beta) composable material chains — Forge Steel, Munitions Works, Factory Machines, Steam Power Iron supply (#3691).
        // Rules 184: Industry (Beta)'s own technology tree; every empire knows the technologies its tree leaves out (#3784).
        // Rules 185: Oil-crisis diplomacy, atomic lease renewal, 5-turn expiry warnings & Inca barter (#3691).
        // Rules 186: new Roadworks can bypass foreign territory between the owner's cities (#3941).
        // Rules 187: optional Colonies on a second continent (#4035).
        // Rules 188: aircraft upgrades keep empire Machines supply away from a Factory (#3988).
        // Rules 189: current-era Muster missions (#4020).
        // Rules 190: rival human starting positions (#3994).
        // Rules 191: Age cards, faction goals and wonder races stop scoring; missions and held rival capitals are the only VP (#3872).
        // Rules 192: Industry reveals Coal at Machinery and supplies gunpowder armies from Munitions Works (#3954).
        // Rules 193: Industry bombers also use Munitions (#3954).
        // Rules 194: Military Microchips, Chip Fab and Nuclear Fission (#3954).
        // Rules 195: Limited wars (Beta, #4041): new diplomacy fields, omitted when empty.
        // Rules 196: Mission prizes count for supply the turn they arrive; score history in Blitz (#4056, #2235).
        // Rules 197: No building over an idle tier; pact declarations replace junk diplomacy (#3967, #4088).
        // Rules 198: A slain occupation garrison can return a city. No new required fields.
        // Rules 199: New maps group late resources in fields. Save shape unchanged.
        // Rules 200: New Industry processors need spare inputs. No new required fields.
        // Rules 201: Imposed Peace (Limited wars beta, #4124): one flag, omitted when false.
        // Rules 202: Blitz and its score are removed (#4223).
        // Rules 203: Provinces (Beta, #4107) replaces Provinces & Outposts; the old beta's city fields are ignored on load.
        // Rules 204: Campaigns (Beta), with private rosters omitted when empty (#4171).
        // Rules 205: new mission trees, so `mission_edition` is 3 (#4022). New fields are omitted when empty.
        // Later changes are recorded in crates/core/rules-changes/.
        let mut setup = GameSetup::all_ai(3);
        setup.players[0].faction = legatum_core::Faction::Egypt;
        let mut state = legatum_core::new_game(&setup);
        let owner = legatum_core::PlayerId(0);
        let city = state
            .cities
            .values()
            .find(|c| c.owner == owner)
            .expect("an Egyptian capital")
            .id;
        let grow = legatum_core::ProductionItem::Project {
            project: legatum_core::IndustryProject::Grow,
        };
        let mut events = Vec::new();
        legatum_core::rules::cities::apply_city_orders(
            &mut state,
            owner,
            &[legatum_core::Order::SetProduction { city, item: grow }],
            &mut events,
        );
        assert_eq!(state.cities[&city].producing, Some(grow), "{events:?}");
        let save = state_to_json(&state);
        assert!(save.contains(&format!("\"save_version\":{}", legatum_core::RULES_VERSION)));
        assert!(!save.contains("capitals_taken"));
        assert!(
            state
                .player(owner)
                .techs
                .contains(&legatum_core::TechId::BronzeWorking)
        );
        assert!(save.contains("\"Grow\""));
        assert_eq!(parse_state(&save).unwrap(), state);
        let mut old: Value = serde_json::from_str(&save).unwrap();
        let previous = legatum_core::RULES_VERSION - 1;
        old["save_version"] = Value::from(previous);
        assert!(
            parse_state(&old.to_string())
                .unwrap_err()
                .contains(&format!(
                    "incompatible rules version: saved Some({previous}), current {}",
                    legatum_core::RULES_VERSION
                ))
        );
        let upgraded = upgrade_from_49(&old.to_string()).unwrap();
        assert_eq!(upgraded, state);
        assert!(upgraded.units.values().all(|u| u.name.is_none()));
        for unsupported in [48, legatum_core::RULES_VERSION + 1] {
            old["save_version"] = Value::from(unsupported);
            assert!(upgrade_from_49(&old.to_string()).is_err());
        }
        old["save_version"] = Value::from("current");
        assert!(parse_state(&old.to_string()).is_err());
    }

    #[test]
    fn different_rules_version_is_refused_before_decoding() {
        let state = legatum_core::new_game(&GameSetup::all_ai(3));
        let mut save: Value = serde_json::from_str(&state_to_json(&state)).unwrap();
        save["save_version"] = Value::from(legatum_core::RULES_VERSION - 1);
        save["players"] = Value::Null;
        assert!(
            parse_state(&save.to_string())
                .unwrap_err()
                .contains("incompatible rules version")
        );
        save.as_object_mut().unwrap().remove("save_version");
        assert!(
            parse_state(&save.to_string())
                .unwrap_err()
                .contains("incompatible rules version")
        );
    }

    #[test]
    fn upgrade_from_49_applies_split_techs_at_their_own_rules_boundaries() {
        let mut state = legatum_core::new_game(&GameSetup::all_ai(3));
        let owner = legatum_core::PlayerId(0);
        let p = state.player_mut(owner);
        p.techs.insert(legatum_core::TechId::BronzeWorking);
        p.techs.insert(legatum_core::TechId::Currency);
        p.techs.insert(legatum_core::TechId::IronWorking);
        p.research_queue = vec![legatum_core::TechId::Horsemanship];

        let base_save: Value = serde_json::from_str(&state_to_json(&state)).unwrap();

        // Rules 110 (104..=110): inherits Sailing from Currency, but must NOT grant Rules 104
        // splits (Horsemanship) or drop Horsemanship from the research queue.
        let mut r110 = base_save.clone();
        r110["save_version"] = Value::from(110);
        let up_110 = upgrade_from_49(&r110.to_string()).unwrap();
        assert!(
            up_110
                .player(owner)
                .techs
                .contains(&legatum_core::TechId::Sailing)
        );
        assert!(
            !up_110
                .player(owner)
                .techs
                .contains(&legatum_core::TechId::Horsemanship)
        );
        assert_eq!(
            up_110.player(owner).research_queue,
            vec![legatum_core::TechId::Horsemanship]
        );

        // Rules 103 (< 104): inherits both the Rules 104 split (Horsemanship) and Sailing,
        // and removes the now-known Horsemanship from the research queue.
        let mut r103 = base_save;
        r103["save_version"] = Value::from(103);
        let up_103 = upgrade_from_49(&r103.to_string()).unwrap();
        assert!(
            up_103
                .player(owner)
                .techs
                .contains(&legatum_core::TechId::Sailing)
        );
        assert!(
            up_103
                .player(owner)
                .techs
                .contains(&legatum_core::TechId::Horsemanship)
        );
        assert!(up_103.player(owner).research_queue.is_empty());
    }

    /// Rules 184 gave Industry (Beta) its own tree. An older Standard position learns only the
    /// technologies its tree leaves out: Chivalry, which the Aztecs skip but this older position
    /// still had to research, stays unlearned and queued.
    #[test]
    fn upgrade_from_49_leaves_in_tree_technologies_of_an_older_standard_position_alone() {
        use legatum_core::TechId;
        let owner = legatum_core::PlayerId(0);
        let mut state = legatum_core::new_game(&GameSetup::all_ai(3));
        let rules = state.setup.rule_experiments;
        let p = state.player_mut(owner);
        p.faction = legatum_core::Faction::Aztecs;
        p.techs = [TechId::BronzeWorking].into_iter().collect();
        p.research_queue = vec![TechId::Chivalry];
        let mut old: Value = serde_json::from_str(&state_to_json(&state)).unwrap();
        old["save_version"] = Value::from(183);
        let up = upgrade_from_49(&old.to_string()).unwrap();
        let p = up.player(owner);
        assert_eq!(p.research_queue, vec![TechId::Chivalry]);
        for tech in TechId::ALL {
            let known = tech == TechId::BronzeWorking || !legatum_core::eras::in_tree(rules, tech);
            assert_eq!(p.techs.contains(&tech), known, "{tech:?}");
        }
    }

    /// Standard empires started with Nuclear Fission, so losing it must not hand them Electronics.
    #[test]
    fn a_retired_technology_leaves_an_old_position_with_nothing_new() {
        use legatum_core::TechId;
        let owner = legatum_core::PlayerId(0);
        for researched in [false, true] {
            let mut state = legatum_core::new_game(&GameSetup::all_ai(3));
            let p = state.player_mut(owner);
            p.techs.remove(&TechId::Electronics);
            if researched {
                p.techs.insert(TechId::Electronics);
            }
            let known = p.techs.clone();
            let mut old: Value = serde_json::from_str(&state_to_json(&state)).unwrap();
            for list in ["techs", "research_queue"] {
                let list = old["players"][0][list].as_array_mut().unwrap();
                list.push("NuclearFission".into());
            }
            let read = parse_state_for_rehash(&old.to_string()).unwrap();
            assert_eq!(read.player(owner).techs, known);
            assert!(read.player(owner).research_queue.is_empty());
        }
    }

    /// Rules 203 deleted the Provinces & Outposts beta. A game played with it loads into the new
    /// rules: its city fields are dropped, and the next turn sorts the cities into provinces.
    #[test]
    fn a_save_of_the_retired_provinces_beta_upgrades() {
        let owner = legatum_core::PlayerId(0);
        let setup = GameSetup::all_ai(3);
        let state = legatum_core::new_game(&setup);
        let mut old: Value = serde_json::from_str(&state_to_json(&state)).unwrap();
        old["save_version"] = Value::from(198);
        for p in old["players"].as_array_mut().unwrap() {
            p.as_object_mut().unwrap().remove("provinces");
        }
        let cities = match &mut old["cities"] {
            Value::Object(m) => m.values_mut().collect::<Vec<_>>(),
            Value::Array(a) => a.iter_mut().collect(),
            other => panic!("cities: {other}"),
        };
        for c in cities {
            let c = if c.is_array() { &mut c[1] } else { c };
            c["province_seat"] = Value::from(true);
            c["province_programme"] = Value::from("Industrialize");
            c["province_pattern"] = serde_json::json!(["Granary"]);
            c["province_manual_override"] = Value::from(true);
            c["disposition"] = Value::from("Occupied");
        }
        let up = upgrade_from_49(&old.to_string()).unwrap();
        assert!(!state_to_json(&up).contains("province_seat"));
        let (next, _) = legatum_core::resolve_turn(&up, &Default::default());
        let own = &next.player(owner).provinces;
        assert_eq!(own.hand_run.len(), next.cities_of(owner).count());
        assert!(own.provinces.is_empty());
    }
}
