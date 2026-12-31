//! WASM API over the core and AI for the web UI. JSON strings in and out, so the UI owns its
//! TypeScript types. 64-bit seeds and hashes cross as decimal strings.
//!
//! The logic lives in plain-Rust functions (`Result<_, String>`) so it is testable natively;
//! the `#[wasm_bindgen]` methods only convert errors to `BindErr`.

mod campaigns;
#[cfg(feature = "browser")]
pub mod client;
pub mod history;
#[cfg(feature = "browser")]
pub mod host;
pub mod json;
pub mod rusher;
pub mod scenario;
pub mod session;
pub mod tape;

use legatum_core::concessions::Concession;
use legatum_core::{
    AlongsideAttack, AttackMode, CityId, CombinedAttackInput, Faction, GameSetup, Hex, Order,
    PendingPromotion, PlayerId, PlayerView, TeamId, UnitId, forecast_attack_mode,
    forecast_city_assault, forecast_combined_attack_with_departing, player_view,
    project_promotions_on_view, project_wars_on_view, validate_orders,
};
use serde::{Deserialize, Serialize};
use session::{BrainKind, OrderMap, Session};
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use wasm_bindgen::prelude::*;

/// Primitive UI what-if queries. Every answer delegates to the same core function used by
/// resolution or the full fogged forecast; the browser only formats the result.
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
enum CombatProjection {
    Damage {
        own: i32,
        other: i32,
        roll: i32,
    },
    UnitAttack {
        faction: Faction,
        kind: legatum_core::UnitKind,
        hp: i32,
        level: u8,
    },
    UnitDefense {
        faction: Faction,
        kind: legatum_core::UnitKind,
        hp: i32,
        level: u8,
        terrain: legatum_core::Terrain,
        fortify: i32,
    },
    UnitRanged {
        faction: Faction,
        kind: legatum_core::UnitKind,
        hp: i32,
        level: u8,
    },
    CityCanFire {
        walls: bool,
        hp: i32,
    },
    CityTileDefender {
        hp: i32,
        garrisoned: bool,
    },
    SiegeTier {
        techs: Vec<legatum_core::TechId>,
    },
    SiegeCover {
        kind: legatum_core::UnitKind,
        siege: bool,
        techs: Vec<legatum_core::TechId>,
    },
    WallDamagePercent {
        tier: u8,
        covered: u8,
        air: bool,
    },
    CityDefense {
        faction: Faction,
        population: i32,
        tier: u8,
        covered: u8,
        hp: i32,
        era: u8,
        /// The game's rule experiments; all off when left out.
        #[serde(default)]
        rules: Box<legatum_core::experiments::RuleExperiments>,
    },
    ExactOdds {
        atk: i32,
        def: i32,
        atk_hp: i32,
        def_hp: i32,
        ranged: bool,
        city_percent: i32,
    },
    UnitStats {
        faction: Faction,
        kind: legatum_core::UnitKind,
    },
    StandardUnitStats {
        faction: Faction,
        kind: legatum_core::UnitKind,
    },
    BuildingStats {
        faction: Faction,
        kind: legatum_core::BuildingKind,
    },
    StandardBuildingStats {
        faction: Faction,
        kind: legatum_core::BuildingKind,
    },
    ClassBonus {
        own: legatum_core::UnitKind,
        other: legatum_core::UnitKind,
        faction: Option<Faction>,
    },
    ClassBonusStrength {
        base: i32,
    },
    MountedCityPenalty {
        faction: Faction,
        kind: legatum_core::UnitKind,
        shot: bool,
    },
    FightBonus {
        own: legatum_core::UnitKind,
        other: legatum_core::UnitKind,
        attacker_side: bool,
        shot: bool,
        faction: Option<Faction>,
    },
    CityGap {
        faction: Faction,
    },
    TerrainYields {
        faction: Faction,
        terrain: legatum_core::Terrain,
    },
    OutriderBlocks {
        attacker: legatum_core::UnitKind,
        defender: legatum_core::UnitKind,
        distance: i32,
    },
    CityFireOutcome {
        forecast: Box<legatum_core::forecast::BattleForecast>,
        faction: Option<Faction>,
        kind: legatum_core::UnitKind,
    },
    SplitCounterattackLoss {
        defender: i32,
        attacker: i32,
        attacker_hp: i32,
        attackers: i32,
    },
}

fn check_i32_range(name: &str, value: i32, lo: i32, hi: i32) -> Result<(), String> {
    if (lo..=hi).contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "combat projection {name} out of range ({lo}..={hi}): {value}"
        ))
    }
}

fn combat_projection_json(query_json: &str) -> Result<String, String> {
    use legatum_core::{combat, data, forecast};
    json::check_json_size(query_json)?;
    let query: CombatProjection = serde_json::from_str(query_json).map_err(|e| e.to_string())?;
    let result = match query {
        CombatProjection::Damage { own, other, roll } => {
            check_i32_range("own", own, -100_000, 100_000)?;
            check_i32_range("other", other, -100_000, 100_000)?;
            check_i32_range("roll", roll, 0, 10_000)?;
            serde_json::json!(combat::damage(own, other, roll))
        }
        CombatProjection::UnitAttack {
            faction,
            kind,
            hp,
            level,
        } => {
            check_i32_range("hp", hp, -10_000, 10_000)?;
            serde_json::json!(combat::unit_attack_strength_for(faction, kind, hp, level))
        }
        CombatProjection::UnitDefense {
            faction,
            kind,
            hp,
            level,
            terrain,
            fortify,
        } => {
            check_i32_range("hp", hp, -10_000, 10_000)?;
            check_i32_range("fortify", fortify, -10_000, 10_000)?;
            serde_json::json!(combat::unit_defense_strength_for(
                faction, kind, hp, terrain, fortify, level
            ))
        }
        CombatProjection::UnitRanged {
            faction,
            kind,
            hp,
            level,
        } => {
            check_i32_range("hp", hp, -10_000, 10_000)?;
            serde_json::json!(combat::unit_ranged_strength_for(faction, kind, hp, level))
        }
        CombatProjection::CityCanFire { walls, hp } => {
            serde_json::json!(combat::city_can_fire(walls, hp))
        }
        CombatProjection::CityTileDefender { hp, garrisoned } => {
            serde_json::json!(combat::city_tile_defender(hp, garrisoned))
        }
        CombatProjection::SiegeTier { techs } => {
            serde_json::json!(data::siege_tier(&techs.into_iter().collect()))
        }
        CombatProjection::SiegeCover { kind, siege, techs } => {
            let known = techs.into_iter().collect();
            serde_json::json!(data::siege_cover(kind, siege.then_some(&known)))
        }
        CombatProjection::WallDamagePercent { tier, covered, air } => {
            serde_json::json!(combat::wall_damage_percent(tier, covered, air))
        }
        CombatProjection::CityDefense {
            faction,
            population,
            tier,
            covered,
            hp,
            era,
            rules,
        } => {
            check_i32_range("population", population, 0, 10_000)?;
            check_i32_range("hp", hp, -10_000, 10_000)?;
            if era > 20 {
                return Err(format!(
                    "combat projection era out of range (0..=20): {era}"
                ));
            }
            serde_json::json!(combat::city_defense_vs(
                *rules, faction, population, tier, covered, hp, era
            ))
        }
        CombatProjection::ExactOdds {
            atk,
            def,
            atk_hp,
            def_hp,
            ranged,
            city_percent,
        } => {
            check_i32_range("atk", atk, -100_000, 100_000)?;
            check_i32_range("def", def, -100_000, 100_000)?;
            check_i32_range("city_percent", city_percent, 0, 10_000)?;
            // `atk_hp` and `def_hp` are only compared/clamped in `primitive_odds` (never
            // arithmetic), and callers pass `i32::MAX` as an uncapped-damage sentinel.
            serde_json::json!(forecast::primitive_odds(
                atk,
                def,
                atk_hp,
                def_hp,
                !ranged,
                city_percent
            ))
        }
        CombatProjection::UnitStats { faction, kind } => {
            let s = data::unit_stats_for(faction, kind);
            serde_json::json!({"cost": s.cost, "moves": s.moves, "strength": s.strength,
                "ranged": s.ranged, "range": s.range, "military": s.military,
                "requires": s.requires, "upgradesTo": s.upgrades_to})
        }
        CombatProjection::StandardUnitStats { faction, kind } => {
            let s = data::standard_unit_stats_for(faction, kind);
            serde_json::json!({"cost": s.cost, "moves": s.moves, "strength": s.strength,
                "ranged": s.ranged, "range": s.range, "military": s.military,
                "requires": s.requires, "upgradesTo": s.upgrades_to})
        }
        CombatProjection::BuildingStats { faction, kind } => {
            let s = data::building_stats_for(faction, kind);
            serde_json::json!({"cost": s.cost, "yields": s.yields, "cityStrength": s.city_strength,
                "requires": s.requires, "warBuilding": s.war_building})
        }
        CombatProjection::StandardBuildingStats { faction, kind } => {
            let s = data::standard_building_stats_for(faction, kind);
            serde_json::json!({"cost": s.cost, "yields": s.yields, "cityStrength": s.city_strength,
                "requires": s.requires, "warBuilding": s.war_building})
        }
        CombatProjection::ClassBonus {
            own,
            other,
            faction,
        } => {
            let (label, bonus) = faction.map_or_else(
                || combat::class_bonus(own, other),
                |faction| combat::class_bonus_for(faction, own, other),
            );
            serde_json::json!({"label": label, "bonus": bonus})
        }
        CombatProjection::ClassBonusStrength { base } => {
            check_i32_range("base", base, -100_000, 100_000)?;
            serde_json::json!(combat::class_bonus_strength(base))
        }
        CombatProjection::MountedCityPenalty {
            faction,
            kind,
            shot,
        } => serde_json::json!(combat::mounted_city_penalty(faction, kind, shot)),
        CombatProjection::FightBonus {
            own,
            other,
            attacker_side,
            shot,
            faction,
        } => {
            let (label, bonus) = faction.map_or_else(
                || combat::fight_class_bonus(own, other, attacker_side, shot),
                |faction| combat::fight_class_bonus_for(faction, own, other, attacker_side, shot),
            );
            serde_json::json!({"label": label, "bonus": bonus})
        }
        CombatProjection::CityGap { faction } => serde_json::json!(data::min_city_gap(faction)),
        CombatProjection::TerrainYields { faction, terrain } => {
            serde_json::json!(data::terrain_yields(faction, terrain))
        }
        CombatProjection::OutriderBlocks {
            attacker,
            defender,
            distance,
        } => serde_json::json!(combat::outrider_blocks(attacker, defender, distance)),
        CombatProjection::CityFireOutcome {
            forecast,
            faction,
            kind,
        } => {
            check_i32_range("attacker_hp", forecast.attacker_hp, -10_000, 10_000)?;
            check_i32_range("defender_hp", forecast.defender_hp, -10_000, 10_000)?;
            check_i32_range(
                "attacker_strength",
                forecast.attacker_strength.total,
                -100_000,
                100_000,
            )?;
            check_i32_range(
                "defender_strength",
                forecast.defender_strength.total,
                -100_000,
                100_000,
            )?;
            if let Some(pct) = forecast.city_hp_percent {
                check_i32_range("city_hp_percent", pct, 0, 10_000)?;
            }
            if let Some(w) = &forecast.walls {
                check_i32_range("walls.hp", w.hp, 0, 100_000)?;
                check_i32_range("walls.percent", w.percent, 0, 10_000)?;
            }
            if let Some(cs) = &forecast.city_strike {
                check_i32_range("city_strength", cs.city_strength.total, -100_000, 100_000)?;
                check_i32_range(
                    "attacker_defense",
                    cs.attacker_defense.total,
                    -100_000,
                    100_000,
                )?;
            }
            serde_json::json!(forecast::city_fire_outcome(
                &forecast,
                faction.unwrap_or(Faction::India),
                kind
            ))
        }
        CombatProjection::SplitCounterattackLoss {
            defender,
            attacker,
            attacker_hp,
            attackers,
        } => {
            check_i32_range("defender", defender, -100_000, 100_000)?;
            check_i32_range("attacker", attacker, -100_000, 100_000)?;
            check_i32_range("attacker_hp", attacker_hp, -10_000, 10_000)?;
            check_i32_range("attackers", attackers, -10_000, 10_000)?;
            serde_json::json!(forecast::split_counterattack_loss(
                defender,
                attacker,
                attacker_hp,
                attackers
            ))
        }
    };
    to_json(&result)
}

/// Run `f`, turning a panic into an error message. On native targets this catches panics; on
/// wasm32-unknown-unknown panics abort (the call throws a `RuntimeError: unreachable` in JS),
/// so the panic hook below logs the real message to `console.error` first.
fn guard<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    install_panic_hook();
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => Err(format!("internal error: {}", panic_message(&*payload))),
    }
}

pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "panic".to_string()
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(msg: &str);
}

fn install_panic_hook() {
    #[cfg(target_arch = "wasm32")]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            std::panic::set_hook(Box::new(|info| console_error(&format!("legatum: {info}"))));
        });
    }
}

/// The error type of the exported methods: a JavaScript `Error` in the browser, and the message itself when the
/// engine is compiled natively (tests and the headless tools), so native callers keep the real reason.
#[cfg(target_arch = "wasm32")]
pub type BindErr = JsError;
#[cfg(not(target_arch = "wasm32"))]
pub type BindErr = String;

#[cfg(target_arch = "wasm32")]
fn js<T>(r: Result<T, String>) -> Result<T, BindErr> {
    r.map_err(|e| JsError::new(&e))
}
#[cfg(not(target_arch = "wasm32"))]
fn js<T>(r: Result<T, String>) -> Result<T, BindErr> {
    r
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, String> {
    serde_json::to_string(v).map_err(|e| format!("serialize: {e}"))
}

/// `parse_view` for the advisor and the automation: they plan from a player's own view, without its charts and
/// without what no screen shows of an unmet empire.
fn parse_planning_view(view_json: &str) -> Result<PlayerView, String> {
    let mut view = parse_view(view_json)?;
    view.history = None;
    legatum_core::hide_unmet(&mut view);
    Ok(view)
}

/// Parse and structurally validate an untrusted `PlayerView` JSON before passing it into
/// core/AI helpers so mismatched dimensions, empty tiles, or unknown player IDs return `Err`
/// rather than panicking (which would abort WASM).
fn parse_view(view_json: &str) -> Result<PlayerView, String> {
    json::check_json_size(view_json)?;
    let view: PlayerView =
        serde_json::from_str(view_json).map_err(|e| format!("invalid view: {e}"))?;
    if !(1..=128).contains(&view.width)
        || !(1..=128).contains(&view.height)
        || view.tiles.len() != (view.width as usize) * (view.height as usize)
        || view.players.is_empty()
        || view.players.len() > 8
    {
        return Err("invalid view dimensions or players".into());
    }
    let known = |id: PlayerId| id.is_barbarian() || view.players.iter().any(|p| p.id == id);
    if !view.players.iter().any(|p| p.id == view.me)
        || view.units.iter().any(|u| !known(u.owner))
        || view.cities.iter().any(|c| !known(c.owner))
        || view
            .tiles
            .iter()
            .any(|t| t.owner.is_some_and(|o| !known(o)))
    {
        return Err("view references unknown player".into());
    }
    for u in &view.units {
        check_i32_range("unit.max_moves", u.max_moves, 0, 1_000)?;
        check_i32_range("unit.moves_left", u.moves_left, 0, 1_000)?;
        check_i32_range("unit.range", u.range, 0, 128)?;
        check_i32_range("unit.hp", u.hp, 0, 10_000)?;
        check_i32_range("unit.fortify", u.fortify, 0, 1_000)?;
        check_i32_range("unit.strength", u.strength, 0, 100_000)?;
        check_i32_range("unit.ranged", u.ranged, 0, 100_000)?;
    }
    for c in &view.cities {
        check_i32_range("city.population", c.population, 0, 100_000)?;
        check_i32_range("city.hp", c.hp, 0, 100_000)?;
        check_i32_range("city.max_hp", c.max_hp, 0, 100_000)?;
        check_i32_range("city.strength", c.strength, -100_000, 100_000)?;
        check_i32_range("city.walls_hp", c.walls_hp, 0, 100_000)?;
        check_i32_range("city.walls_max_hp", c.walls_max_hp, 0, 100_000)?;
    }
    Ok(view)
}

fn parse_faction(s: &str) -> Result<Faction, String> {
    Faction::ALL
        .into_iter()
        .find(|f| format!("{f:?}").eq_ignore_ascii_case(s.trim()))
        .ok_or_else(|| format!("unknown faction ID {s:?}"))
}

/// Every non-human player gets the scripted AI.
fn scripted(_: PlayerId) -> BrainKind {
    BrainKind::Scripted
}

// ---- plain-Rust implementation ----

pub fn standard_setup_json(
    seed: &str,
    faction1: &str,
    faction2: &str,
    name1: &str,
    name2: &str,
) -> Result<String, String> {
    let seed: u64 = seed
        .trim()
        .parse()
        .map_err(|_| format!("seed must be a decimal u64, got {seed:?}"))?;
    let mut setup = GameSetup::standard(seed, [parse_faction(faction1)?, parse_faction(faction2)?]);
    setup.players[0].name = name1.to_string();
    setup.players[1].name = name2.to_string();
    Ok(json::setup_to_value(&setup).to_string())
}

/// Replay and verify a sim tape, including the initial state and continuation after save/load;
/// return per-turn hashes as a JSON array of decimal strings.
pub fn replay_tape_json(tape_json: &str) -> Result<String, String> {
    let tape = tape::Tape::from_json(tape_json)?;
    let replay = tape::replay_checked(&tape)?;
    let hashes: Vec<String> = replay.hashes.iter().map(|h| h.to_string()).collect();
    to_json(&hashes)
}

impl Game {
    /// Opt-in override for the `SearchConfig` used by non-training `Hard` AI seats (for real-WASM
    /// challenger benchmarking). Parses `spec` with `SearchConfig::parse` and returns its canonical
    /// label on success; invalid specs leave the game unchanged. Not persisted by `save_json` /
    /// `from_save_json` (a reloaded save always runs `SearchConfig::live_hard()` — even if
    /// overridden to `fast_hard()` before saving — and safely refuses mismatched `adopt_planned`).
    pub fn set_hard_search_spec_inner(&mut self, spec: &str) -> Result<String, String> {
        self.session.set_hard_search_spec(spec)
    }

    fn invalidate_view(&mut self) {
        self.state_change = self.state_change.wrapping_add(1);
        self.view_cache.get_mut().take();
        self.forecast_view.get_mut().take();
    }

    /// The viewer's view for forecasts, built once per state.
    fn forecast_view(&self, p: PlayerId) -> Rc<PlayerView> {
        if let Some((player, change, view)) = self.forecast_view.borrow().as_ref()
            && *player == p
            && *change == self.state_change
        {
            return Rc::clone(view);
        }
        let view = Rc::new(player_view(&self.session.state, p));
        self.forecast_view
            .replace(Some((p, self.state_change, Rc::clone(&view))));
        view
    }

    fn check_player(&self, player: u8) -> Result<PlayerId, String> {
        if (player as usize) < self.session.state.players.len() {
            Ok(PlayerId(player))
        } else {
            Err(format!("no player {player}"))
        }
    }

    pub fn from_setup_json(setup_json: &str) -> Result<Game, String> {
        let setup = json::parse_setup(setup_json)?;
        Ok(Game {
            session: Session::try_new(&setup, scripted)?,

            state_change: 0,
            view_cache: RefCell::new(None),
            forecast_view: RefCell::new(None),
            anonymized: RefCell::new(None),
        })
    }

    pub fn from_save_json(save_json: &str) -> Result<Game, String> {
        json::check_json_size(save_json)?;
        Ok(Game {
            session: Session::from_save_json(save_json, scripted)?,

            state_change: 0,
            view_cache: RefCell::new(None),
            forecast_view: RefCell::new(None),
            anonymized: RefCell::new(None),
        })
    }

    /// The view `player` sees, as a struct (native callers such as the map renderer).
    pub fn player_view(&self, player: u8) -> Result<legatum_core::view::PlayerView, String> {
        Ok(player_view(&self.session.state, self.check_player(player)?))
    }

    /// The first human seat, if any.
    pub fn first_human(&self) -> Option<u8> {
        self.session
            .state
            .players
            .iter()
            .position(|p| p.is_human)
            .map(|i| i as u8)
    }

    pub fn view_json(&self, player: u8) -> Result<String, String> {
        let p = self.check_player(player)?;
        if let Some(cached) = self.view_cache.borrow().as_ref()
            && cached.player == p
            && cached.state_change == self.state_change
        {
            return Ok(cached.json.clone());
        }
        let json = to_json(&player_view(&self.session.state, p))?;
        self.view_cache.replace(Some(CachedView {
            player: p,
            state_change: self.state_change,
            json: json.clone(),
            city_fire: None,
        }));
        Ok(json)
    }

    pub fn observer_view_json(&self) -> Result<String, String> {
        to_json(&legatum_core::view::observer_view(&self.session.state))
    }

    pub fn observer_view_for_json(&self, player: u8) -> Result<String, String> {
        let p = self.check_player(player)?;
        to_json(&legatum_core::view::observer_view_for(
            &self.session.state,
            p,
        ))
    }

    pub fn validate_json(&self, player: u8, orders_json: &str) -> Result<String, String> {
        let p = self.check_player(player)?;
        json::check_json_size(orders_json)?;
        let orders: Vec<Order> =
            serde_json::from_str(orders_json).map_err(|e| format!("invalid orders: {e}"))?;
        to_json(&validate_orders(&self.session.state, p, &orders))
    }

    /// The forecast view with the viewer's queued promotions and this turn's War declarations
    /// (`pending_wars_json`: the teams they put at War at once, `[2, 3]`; #2099) projected on.
    fn forecast_view_with_promotions(
        &self,
        p: PlayerId,
        pending_promotions_json: Option<&str>,
        pending_wars_json: Option<&str>,
    ) -> Result<Rc<PlayerView>, String> {
        let view = self.forecast_view(p);
        let pending: Vec<PendingPromotion> = match pending_promotions_json {
            Some(raw) if !raw.trim().is_empty() => {
                serde_json::from_str(raw).map_err(|e| format!("invalid pending promotions: {e}"))?
            }
            _ => Vec::new(),
        };
        let wars: Vec<TeamId> = match pending_wars_json {
            Some(raw) if !raw.trim().is_empty() => {
                serde_json::from_str(raw).map_err(|e| format!("invalid pending wars: {e}"))?
            }
            _ => Vec::new(),
        };
        if pending.is_empty() && wars.is_empty() {
            return Ok(view);
        }
        let mut projected = (*view).clone();
        project_wars_on_view(&mut projected, &wars);
        project_promotions_on_view(&mut projected, &pending);
        Ok(Rc::new(projected))
    }

    pub fn forecast_json(
        &self,
        player: u8,
        unit: u32,
        q: i32,
        r: i32,
        mode: &str,
    ) -> Result<String, String> {
        self.forecast_json_with_promotions(player, unit, q, r, mode, None, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn forecast_json_with_promotions(
        &self,
        player: u8,
        unit: u32,
        q: i32,
        r: i32,
        mode: &str,
        pending_promotions_json: Option<&str>,
        pending_wars_json: Option<&str>,
    ) -> Result<String, String> {
        let p = self.check_player(player)?;
        let mode = match mode {
            "Melee" => AttackMode::Melee,
            "Ranged" => AttackMode::Ranged,
            _ => return Err(format!("unknown attack mode {mode:?} (Melee, Ranged)")),
        };
        let view =
            self.forecast_view_with_promotions(p, pending_promotions_json, pending_wars_json)?;
        to_json(&forecast_attack_mode(
            &view,
            UnitId(unit),
            Hex::new(q, r),
            mode,
        ))
    }

    /// The combined fight at an enemy city (`CityAssaultForecast`): `alongside_json` lists the
    /// viewer's other attacks queued on the same tile, `[{"unit":7,"mode":"Melee"}]`.
    #[allow(clippy::too_many_arguments)]
    pub fn assault_json_with_promotions(
        &self,
        player: u8,
        unit: u32,
        q: i32,
        r: i32,
        mode: &str,
        alongside_json: &str,
        pending_promotions_json: Option<&str>,
        pending_wars_json: Option<&str>,
    ) -> Result<String, String> {
        let p = self.check_player(player)?;
        let mode = match mode {
            "Melee" => AttackMode::Melee,
            "Ranged" => AttackMode::Ranged,
            _ => return Err(format!("unknown attack mode {mode:?} (Melee, Ranged)")),
        };
        let alongside: Vec<AlongsideAttack> = serde_json::from_str(alongside_json)
            .map_err(|e| format!("invalid alongside attacks: {e}"))?;
        let view =
            self.forecast_view_with_promotions(p, pending_promotions_json, pending_wars_json)?;
        to_json(&forecast_city_assault(
            &view,
            UnitId(unit),
            Hex::new(q, r),
            mode,
            &alongside,
        ))
    }

    /// Wave-based combined forecast (`CombinedUnitForecast`) against a visible hostile field unit.
    /// `attacks_json` lists the viewer's attacks targeting `(q, r)`, e.g. `[{"unit":7,"kind":"Ranged"}]`.
    #[allow(clippy::too_many_arguments)]
    pub fn combined_forecast_json_with_promotions(
        &self,
        player: u8,
        q: i32,
        r: i32,
        attacks_json: &str,
        departing_json: Option<&str>,
        pending_promotions_json: Option<&str>,
        pending_wars_json: Option<&str>,
    ) -> Result<String, String> {
        let p = self.check_player(player)?;
        let attacks: Vec<CombinedAttackInput> = serde_json::from_str(attacks_json)
            .map_err(|e| format!("invalid combined attacks: {e}"))?;
        let departing: Vec<UnitId> = match departing_json {
            Some(raw) if !raw.trim().is_empty() => {
                serde_json::from_str(raw).map_err(|e| format!("invalid departing units: {e}"))?
            }
            _ => Vec::new(),
        };
        let view =
            self.forecast_view_with_promotions(p, pending_promotions_json, pending_wars_json)?;
        to_json(&forecast_combined_attack_with_departing(
            &view,
            Hex::new(q, r),
            &attacks,
            &departing,
        ))
    }

    pub fn player_settlement_sites_json(
        &self,
        player: u8,
        unit: u32,
        reserved_json: &str,
    ) -> Result<String, String> {
        let p = self.check_player(player)?;
        let view = self.forecast_view(p);
        settlement_sites_for_view(&view, unit, reserved_json)
    }

    pub fn player_settlement_site_json(
        &self,
        player: u8,
        unit: u32,
        q: i32,
        r: i32,
        reserved_json: &str,
    ) -> Result<String, String> {
        let p = self.check_player(player)?;
        let view = self.forecast_view(p);
        settlement_site_for_view(&view, unit, q, r, reserved_json)
    }

    pub fn player_site_blocker_json(&self, player: u8, q: i32, r: i32) -> Result<String, String> {
        let p = self.check_player(player)?;
        let view = self.forecast_view(p);
        site_blocker_for_view(&view, q, r)
    }

    /// Build the finished game's post-game report directly from the live `GameState` without
    /// constructing or round-tripping a `PlayerView`.
    #[cfg(feature = "browser")]
    pub fn player_game_report_json(&self, player: u8, neutral: bool) -> Result<String, String> {
        let p = self.check_player(player)?;
        let report =
            legatum_client::postgame::game_report_from_state(&self.session.state, p, neutral);
        serde_json::to_string(&report).map_err(|e| e.to_string())
    }

    pub fn player_site_blockers_json(&self, player: u8) -> Result<String, String> {
        let p = self.check_player(player)?;
        let view = self.forecast_view(p);
        site_blockers_for_view(&view)
    }

    pub fn player_units_can_reach_json(
        &self,
        player: u8,
        units_json: &str,
        q: i32,
        r: i32,
    ) -> Result<String, String> {
        let p = self.check_player(player)?;
        let view = self.forecast_view(p);
        units_can_reach_for_view(&view, units_json, q, r)
    }

    /// Read only the turn result already cached for this seat. No new view construction.
    pub fn player_city_fire_snapshot_json(&self, player: u8) -> Result<String, String> {
        let p = self.check_player(player)?;
        Ok(self
            .view_cache
            .borrow()
            .as_ref()
            .filter(|v| v.player == p && v.state_change == self.state_change)
            .and_then(|v| v.city_fire.clone())
            .unwrap_or_else(|| "null".into()))
    }

    pub fn player_city_fire_on_unit_json(&self, player: u8, unit: u32) -> Result<String, String> {
        let p = self.check_player(player)?;
        let view = self.forecast_view(p);
        city_fire_on_unit_for_view(&view, unit)
    }

    fn player_raze_lost_aircraft_for(
        &self,
        player: PlayerId,
        city: CityId,
        orders: &[Order],
    ) -> Option<Vec<UnitId>> {
        #[cfg(feature = "browser")]
        if legatum_client::plan::orders_may_make_raze_uncertain(orders) {
            let view = self.forecast_view(player);
            if legatum_client::plan::prospective_raze_is_uncertain(&view, orders, city) {
                return None;
            }
        }
        #[cfg(not(feature = "browser"))]
        if orders.iter().any(|o| {
            matches!(
                o,
                Order::Action {
                    action: legatum_core::orders::Action::ChooseFreeTechs { .. }
                } | Order::Raze { razing: false, .. }
            )
        }) {
            return None;
        }
        Some(legatum_core::rules::cities::projected_raze_lost_aircraft(
            &self.session.state,
            player,
            city,
            orders,
        ))
    }

    pub fn player_raze_lost_aircraft_json(
        &self,
        player: u8,
        city: u32,
        orders_json: &str,
    ) -> Result<String, String> {
        let p = self.check_player(player)?;
        json::check_json_size(orders_json)?;
        let orders: Vec<Order> =
            serde_json::from_str(orders_json).map_err(|e| format!("invalid orders: {e}"))?;
        let lost = self.player_raze_lost_aircraft_for(p, CityId(city), &orders);
        to_json(&lost)
    }

    /// Resolve the turn. `human_orders_json` maps human player ids to their orders; missing
    /// humans submit nothing. AI players' orders are computed here.
    pub fn end_turn_json(&mut self, human_orders_json: &str) -> Result<String, String> {
        if self.session.state.finished {
            return Err("the game is finished".into());
        }
        json::check_json_size(human_orders_json)?;
        let human: OrderMap = if human_orders_json.trim().is_empty() {
            OrderMap::new()
        } else {
            serde_json::from_str(human_orders_json)
                .map_err(|e| format!("invalid orders map: {e}"))?
        };
        for p in human.keys() {
            self.check_player(p.0)?;
            if self.session.is_ai(*p) {
                return Err(format!("player {} is AI-controlled", p.0));
            }
        }
        let mut orders = self.session.take_ai_orders();
        orders.extend(human);
        let has_humans = self.session.state.players.iter().any(|p| p.is_human);
        let before: Vec<_> = self
            .session
            .state
            .players
            .iter()
            .filter(|p| p.is_human || !has_humans)
            .map(|p| {
                legatum_core::event_visibility::event_visibility_view(&self.session.state, p.id)
            })
            .collect();
        let resolved = self.session.state.turn;
        // Training mode: the human seats' battle positions with the orders they gave, logged
        // for offline labelling (never searched live).
        let mut outcome_lines: Vec<String> = Vec::new();
        if self.session.has_training() {
            for p in self
                .session
                .state
                .players
                .iter()
                .filter(|p| p.is_human && p.alive)
            {
                let given = orders.get(&p.id).map(Vec::as_slice).unwrap_or_default();
                let found =
                    legatum_ai::training::positions(&self.session.state, p.id, given, "app");
                self.session.outcomes.open_positions(&found);
                outcome_lines.extend(
                    found
                        .into_iter()
                        .map(|r| legatum_ai::training::LogLine::Position(Box::new(r)).json()),
                );
            }
        }
        let events = self.session.step(&orders);
        outcome_lines.extend(
            self.session
                .outcomes
                .close(&self.session.state)
                .into_iter()
                .map(|o| legatum_ai::training::LogLine::Outcome(o).json()),
        );
        self.invalidate_view();
        let s = &self.session.state;
        let events_by_player: std::collections::BTreeMap<_, _> = before
            .iter()
            .map(|view| -> Result<_, String> {
                let after = player_view(s, view.me);
                let visible = legatum_core::event_visibility::visible_events(&events, view, &after);
                let cache_empty = self.view_cache.borrow().is_none();
                if cache_empty {
                    self.view_cache.replace(Some(CachedView {
                        player: view.me,
                        state_change: self.state_change,
                        json: to_json(&after)?,
                        city_fire: Some(city_fire_snapshot(&after)?),
                    }));
                }
                Ok((view.me, visible))
            })
            .collect::<Result<_, _>>()?;
        let mut result = serde_json::json!({
            "turn": resolved,
            "events": events,
            "events_by_player": events_by_player,
            "hash": self.session.state_hash().to_string(),
            "finished": s.finished,
            "winner": s.winner,
        });
        // Training mode: realised outcomes of earlier searched engagements, as log lines.
        if !outcome_lines.is_empty() {
            result["training_lines"] = serde_json::json!(outcome_lines);
        }
        to_json(&result)
    }

    pub fn continue_after_victory_inner(&mut self) -> Result<(), String> {
        self.session.continue_after_victory()?;
        self.invalidate_view();
        Ok(())
    }

    pub fn end_early_inner(&mut self) -> Result<(), String> {
        self.session.end_early()?;
        self.invalidate_view();
        Ok(())
    }

    pub fn save_json(&self) -> String {
        self.session.save_json()
    }

    /// Training mode, at the start of a turn: compute the AI seats' orders now and start
    /// studying the training seats' battles. Returns the progress, or `null` when this game
    /// has no training seat. Idempotent within a turn.
    pub fn training_begin_json(&mut self, cap_ms: f64) -> Result<String, String> {
        to_json(&self.session.begin_training_run(cap_ms.max(0.0) as u64))
    }

    /// Run up to `max_rollouts` rollouts. `elapsed_ms` since the turn began.
    pub fn training_step_json(
        &mut self,
        max_rollouts: u32,
        elapsed_ms: f64,
    ) -> Result<String, String> {
        to_json(
            &self
                .session
                .step_training_run(max_rollouts as usize, elapsed_ms.max(0.0) as u64),
        )
    }

    /// Stop, play the best orders found and return the result (log lines
    /// as JSON strings in `lines`).
    pub fn training_finish_json(&mut self, elapsed_ms: f64) -> Result<String, String> {
        let Some(result) = self
            .session
            .finish_training_run(elapsed_ms.max(0.0) as u64)?
        else {
            return Ok("null".into());
        };
        let lines: Vec<String> = result
            .records
            .iter()
            .map(|r| legatum_ai::training::LogLine::Decision(Box::new(r.clone())).json())
            .collect();
        to_json(&serde_json::json!({
            "turn": result.turn,
            "progress": result.progress,
            "lines": lines,
        }))
    }

    /// Per-seat planning time of the last End Turn as `[[seat, ms, searched], ...]`
    /// (`seat-timing` builds; empty otherwise).
    pub fn seat_timings_json(&self) -> String {
        let rows: Vec<_> = self
            .session
            .last_seat_ms
            .iter()
            .map(|(id, ms, searched)| (id.0, *ms, *searched))
            .collect();
        to_json(&rows).unwrap_or_default()
    }

    /// Read-only valuation query: ask an AI seat `to` what Gold term makes an incoming treaty
    /// offer of `kind_str` from `from` acceptable, with `gold_per_turn` (signed like the Gold:
    /// positive, `from` pays) already in the offer. The AI prices the deal from its own view.
    pub fn suggest_deal_gold_json(
        &self,
        from: u8,
        to: u8,
        kind_str: &str,
        gold_per_turn: i32,
    ) -> Result<String, String> {
        self.suggest_trade_gold_json(from, to, kind_str, gold_per_turn, "[]", 0)
    }

    /// `settlement_answer` as JSON: `true`, `false` or `null`. `concession_json` is the payment, or
    /// `null`.
    pub fn settlement_answer_json(
        &self,
        from: u8,
        to: u8,
        cities_json: &str,
        concession_json: &str,
    ) -> Result<String, String> {
        let cities: Vec<legatum_core::CityId> =
            serde_json::from_str(cities_json).map_err(|e| format!("invalid cities JSON: {e}"))?;
        let concession: Option<Concession> = serde_json::from_str(concession_json)
            .map_err(|e| format!("invalid payment JSON: {e}"))?;
        to_json(&settlement_answer(
            &self.session,
            self.check_player(from)?,
            self.check_player(to)?,
            &cities,
            concession,
        ))
    }

    /// `settlement_fill` as JSON, for the `FillRequest` in `request_json`.
    pub fn settlement_fill_json(&self, from: u8, request_json: &str) -> Result<String, String> {
        let request: FillRequest = serde_json::from_str(request_json)
            .map_err(|e| format!("invalid payment request JSON: {e}"))?;
        self.check_player(request.payer.0)?;
        self.check_player(request.recipient.0)?;
        to_json(&settlement_fill(
            &self.session,
            self.check_player(from)?,
            &request,
        ))
    }

    /// Read-only valuation query with optional Food and strategic resource terms (JSON array of
    /// `{ resource, amount }`; positive = `from` gives, negative = `to` gives).
    pub fn suggest_trade_gold_json(
        &self,
        from: u8,
        to: u8,
        kind_str: &str,
        gold_per_turn: i32,
        resources_json: &str,
        food_per_turn: i32,
    ) -> Result<String, String> {
        let from_id = self.check_player(from)?;
        let to_id = self.check_player(to)?;
        let kind = parse_treaty_kind(kind_str)?;
        let resources: Vec<legatum_core::diplomacy::ResourceTerm> =
            if resources_json.trim().is_empty() {
                Vec::new()
            } else {
                serde_json::from_str(resources_json)
                    .map_err(|e| format!("invalid resources JSON: {e}"))?
            };
        to_json(&suggest_deal_with_resources(
            &self.session,
            from_id,
            to_id,
            kind,
            gold_per_turn,
            &resources,
            food_per_turn,
        ))
    }
}

/// Whether AI empire `to` would sign Peace with `from` on `cities` now.
/// `None` for a human, or terms that can't be offered.
fn settlement_answer(
    session: &Session,
    from: PlayerId,
    to: PlayerId,
    cities: &[legatum_core::CityId],
    concession: Option<Concession>,
) -> Option<bool> {
    let brain = session.brain(to)?;
    let to_team = session.state.team_of(to);
    legatum_core::limited_wars::check_settlement(&session.state, from, to_team, cities, concession)
        .ok()?;
    let (state, offer) =
        legatum_core::limited_wars::draft_offer(&session.state, from, to_team, cities, concession)?;
    brain.would_settle(&legatum_core::ai_view(&state, to), &offer)
}

/// "What else can I get in payment?": the terms on the table, and what the player locked.
#[derive(serde::Deserialize)]
struct FillRequest {
    cities: Vec<legatum_core::CityId>,
    payer: PlayerId,
    recipient: PlayerId,
    /// Nobody has to agree: only the limits of an imposed Peace count.
    #[serde(default)]
    impose: bool,
    #[serde(default)]
    locks: legatum_ai::payment::Locks,
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Fill {
    /// The payment to put on the table; none is the best there is.
    Filled {
        concession: Option<Concession>,
        /// More would have taken the player over the coalition's line.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        below_line: bool,
    },
    /// The payer refuses these cities whatever it pays.
    CitiesRefused,
    /// What is locked is too much on its own.
    TooMuch,
}

/// The payment worth most to `from`'s side that keeps what is locked and that the AI paying would
/// sign, by the judgement that answers a real offer (`settlement_answer`). It moves no city. `None`
/// for a human who would have to sign, and for terms that can't be offered or imposed: a city `from`
/// has never seen gets the same answer as one that does not exist.
fn settlement_fill(session: &Session, from: PlayerId, r: &FillRequest) -> Option<Fill> {
    let state = &session.state;
    let enemy = state.team_of(r.payer);
    if state.team_of(r.recipient) != state.team_of(from) {
        return None;
    }
    legatum_core::limited_wars::check_settlement(state, from, enemy, &r.cities, None).ok()?;
    if r.impose
        && legatum_core::limited_wars::impose_blocker(state, from, enemy, &r.cities).is_some()
    {
        return None;
    }
    let view = player_view(state, from);
    let limited = view.diplomacy.limited.as_ref()?;
    let front = limited.wars.iter().find(|w| w.enemy == enemy)?;
    let pair = [r.payer, r.recipient];
    let cities = r.cities.iter().copied().collect();
    let row = (front.payments.iter()).find(|p| [p.payer, p.recipient] == pair)?;
    let stock = view.diplomacy.spare_supply.get(&r.payer);
    let terms = legatum_ai::payment::choices(
        row,
        &front.cities,
        &cities,
        from,
        &stock.cloned().unwrap_or_default(),
        r.impose,
        &r.locks,
    );
    let limits = if r.impose {
        None
    } else {
        let (after, offer) =
            legatum_core::limited_wars::draft_offer(state, from, enemy, &r.cities, None)?;
        let ai_view = legatum_core::ai_view(&after, r.payer);
        let brain = session.brain(r.payer)?;
        let limits = brain.payment_limits(&ai_view, &offer, r.recipient, &terms)?;
        if limits.is_empty() {
            // Would it sign with nothing locked?
            let any = brain.payment_limits(&ai_view, &offer, r.recipient, &[None])?;
            return Some(if any.is_empty() {
                Fill::CitiesRefused
            } else {
                Fill::TooMuch
            });
        }
        Some(limits)
    };
    let own = session::advising_brain(state, from);
    let best = own.suggest_payment(&view, &cities, pair, terms, limits, &r.locks);
    let Some((concession, below_line)) = best else {
        return Some(Fill::TooMuch);
    };
    if let Some(c) = &concession {
        let cities = &r.cities;
        legatum_core::limited_wars::check_settlement(state, from, enemy, cities, Some(*c)).ok()?;
        legatum_core::diplomacy::check_payment(state, from, enemy, cities, c, r.impose).ok()?;
    }
    Some(Fill::Filled {
        concession,
        below_line,
    })
}

/// Ask AI player `to` what Gold term makes a treaty offer of `kind` from `from` acceptable,
/// given its recurring Gold, Food and the strategic resources handed over once (positive means `from` gives them).
/// Check each side's route and export capacity from its own view before AI valuation.
/// Shared by the local engine and the online host (`deal_quote`).
pub(crate) fn suggest_deal_with_resources(
    session: &Session,
    from_id: PlayerId,
    to_id: PlayerId,
    kind: legatum_core::diplomacy::TreatyKind,
    gold_per_turn: i32,
    resources: &[legatum_core::diplomacy::ResourceTerm],
    food_per_turn: i32,
) -> DealSuggestionJson {
    let Some(brain) = session.brain(to_id) else {
        return DealSuggestionJson::default();
    };
    let clamped_gpt = gold_per_turn.clamp(
        -legatum_core::diplomacy::MAX_DEAL_GPT,
        legatum_core::diplomacy::MAX_DEAL_GPT,
    );
    // Requester-side core legality: refuse if `from_id` cannot legally cover its outgoing GPT
    // (for standalone Trade or Alliance) or outgoing strategic resources under core rules.
    if matches!(
        kind,
        legatum_core::diplomacy::TreatyKind::Trade | legatum_core::diplomacy::TreatyKind::Alliance
    ) && clamped_gpt > 0
        && clamped_gpt > legatum_core::diplomacy::available_gpt(&session.state, from_id)
    {
        return DealSuggestionJson::default();
    }
    if !resources.is_empty() {
        let mut seen = std::collections::BTreeSet::new();
        for t in resources {
            if t.amount == 0
                || !(-legatum_core::diplomacy::MAX_DEAL_RESOURCE
                    ..=legatum_core::diplomacy::MAX_DEAL_RESOURCE)
                    .contains(&t.amount)
                || !seen.insert(t.resource)
                || !legatum_core::stockpile::knows(&session.state, from_id, t.resource)
            {
                return DealSuggestionJson::default();
            }
            if t.amount > 0
                && legatum_core::diplomacy::available_resource_for_new_deal(
                    &session.state,
                    from_id,
                    t.resource,
                ) < t.amount
            {
                return DealSuggestionJson::default();
            }
        }
    }
    // A counter-offer replaces the AI's own open offer: price it without that offer's claims.
    let state = legatum_core::diplomacy::as_countered(
        &session.state,
        session.state.team_of(from_id),
        session.state.team_of(to_id),
    );
    let ai_view = legatum_core::ai_view(&state, to_id);
    let requester_view = player_view(&session.state, from_id);
    // A quote is for this exact pair of players, even if their teammates have other
    // connections. Check only what each side can see about its own stock.
    let connected = requester_view
        .diplomacy
        .commercial_partners
        .contains(&to_id)
        && ai_view.diplomacy.commercial_partners.contains(&from_id);
    let exports = |view: &PlayerView, partner| {
        view.diplomacy
            .exportable_food
            .iter()
            .find(|(id, _)| *id == partner)
            .map_or(0, |(_, n)| *n)
    };
    let limit = legatum_core::diplomacy::MAX_DEAL_FOOD;
    if (!connected
        && legatum_core::diplomacy::requires_route(kind, 0, clamped_gpt, food_per_turn, resources))
        || !(-limit..=limit).contains(&food_per_turn)
        || food_per_turn > exports(&requester_view, to_id)
        || -food_per_turn > exports(&ai_view, from_id)
    {
        return DealSuggestionJson::default();
    }
    let to_team = ai_view.team;
    let from_team = ai_view.team_of(from_id);
    let off = session.state.setup.rule_experiments.faction_rules_off;
    let from_no_gold =
        legatum_core::data::no_gold_rules(off, session.state.player(from_id).faction);
    let to_team_no_gold =
        session.state.players.iter().any(|p| {
            p.team == to_team && p.alive && legatum_core::data::no_gold_rules(off, p.faction)
        });
    let no_gold_deal = from_no_gold
        || to_team_no_gold
        || (!connected && legatum_core::diplomacy::requires_route(kind, 1, 0, 0, &[]));
    if no_gold_deal
        && (clamped_gpt != 0
            || (kind == legatum_core::diplomacy::TreatyKind::Trade
                && resources.is_empty()
                && food_per_turn == 0))
    {
        return DealSuggestionJson::default();
    }
    let max_payer_gold = if no_gold_deal {
        0
    } else {
        ai_view
            .players
            .iter()
            .find(|p| p.id == from_id)
            .map_or(0, |p| p.gold)
            .max(0)
    };
    let max_receiver_gold = if no_gold_deal {
        0
    } else {
        ai_view.economy.gold.max(0)
    };
    match brain.suggest_deal_gold_with_food(
        &ai_view,
        from_team,
        kind,
        clamped_gpt,
        resources,
        food_per_turn,
        max_payer_gold,
        max_receiver_gold,
    ) {
        legatum_ai::DealSuggestion::Accepted { gold, affordable } => {
            if no_gold_deal && gold != 0 {
                DealSuggestionJson::default()
            } else {
                DealSuggestionJson {
                    acceptable: true,
                    gold,
                    affordable,
                    no_answer: false,
                    unavailable: false,
                    reason: None,
                }
            }
        }
        legatum_ai::DealSuggestion::Refused { reason } => DealSuggestionJson {
            acceptable: false,
            gold: 0,
            affordable: false,
            no_answer: false,
            unavailable: false,
            reason: reason
                .and_then(|r| r.text_for_requester(&requester_view, to_team))
                .map(str::to_owned),
        },
        legatum_ai::DealSuggestion::NoAnswer => DealSuggestionJson {
            acceptable: false,
            gold: 0,
            affordable: false,
            no_answer: true,
            unavailable: false,
            reason: None,
        },
        legatum_ai::DealSuggestion::Unavailable => DealSuggestionJson {
            acceptable: false,
            gold: 0,
            affordable: false,
            no_answer: false,
            unavailable: true,
            reason: None,
        },
    }
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct DealSuggestionJson {
    acceptable: bool,
    gold: i32,
    affordable: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    no_answer: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unavailable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

fn parse_treaty_kind(s: &str) -> Result<legatum_core::diplomacy::TreatyKind, String> {
    let trimmed = s.trim();
    if let Ok(kind) = serde_json::from_str::<legatum_core::diplomacy::TreatyKind>(trimmed) {
        return Ok(kind);
    }
    match trimmed {
        "Peace" => Ok(legatum_core::diplomacy::TreatyKind::Peace),
        "Alliance" => Ok(legatum_core::diplomacy::TreatyKind::Alliance),
        "OpenBorders" => Ok(legatum_core::diplomacy::TreatyKind::OpenBorders),
        "Trade" => Ok(legatum_core::diplomacy::TreatyKind::Trade),
        _ => Err(format!("unknown treaty kind {s:?}")),
    }
}

fn settlement_sites_for_view(
    view: &PlayerView,
    unit: u32,
    reserved_json: &str,
) -> Result<String, String> {
    let reserved: Vec<Hex> = serde_json::from_str(reserved_json).map_err(|e| e.to_string())?;
    let sites = view
        .units
        .iter()
        .find(|u| u.id == UnitId(unit))
        .map(|u| legatum_core::settlement::settlement_scores(view, u, &reserved))
        .unwrap_or_default();
    to_json(&sites)
}

fn settlement_site_for_view(
    view: &PlayerView,
    unit: u32,
    q: i32,
    r: i32,
    reserved_json: &str,
) -> Result<String, String> {
    let reserved: Vec<Hex> = serde_json::from_str(reserved_json).map_err(|e| e.to_string())?;
    let site = view
        .units
        .iter()
        .find(|u| u.id == UnitId(unit))
        .and_then(|u| {
            legatum_core::settlement::settlement_site(view, u, &reserved, Hex::new(q, r))
        });
    to_json(&site)
}

fn site_blocker_for_view(view: &PlayerView, q: i32, r: i32) -> Result<String, String> {
    to_json(&legatum_core::settlement::site_blocker(
        view,
        Hex::new(q, r),
    ))
}

fn site_blockers_for_view(view: &PlayerView) -> Result<String, String> {
    to_json(&legatum_core::settlement::site_blockers(view))
}

/// One pass over known cities. The core chooses the target and damage from this seat's view.
fn city_shots(
    view: &PlayerView,
    unit: Option<UnitId>,
) -> impl Iterator<Item = (UnitId, CityId, i32)> + '_ {
    use legatum_core::forecast::{city_strike_target, forecast_city_strike};
    view.cities.iter().filter_map(move |city| {
        let target = city_strike_target(view, city)?;
        if unit.is_some_and(|id| id != target) {
            return None;
        }
        let u = view.units.iter().find(|u| u.id == target)?;
        if unit.is_none() && u.owner != view.me {
            return None;
        }
        let f = forecast_city_strike(view, city, u, u.pos)?;
        Some((u.id, city.id, f.damage.min(u.hp.max(0))))
    })
}

fn city_fire_snapshot(view: &PlayerView) -> Result<String, String> {
    let shots: Vec<_> = city_shots(view, None)
        .map(|(unit, city, damage)| {
            serde_json::json!({"unit":unit.0, "city":city.0, "damage":damage})
        })
        .collect();
    to_json(&serde_json::json!({"player":view.me.0,"turn":view.turn,"shots":shots}))
}

fn city_fire_on_unit_for_view(view: &PlayerView, unit: u32) -> Result<String, String> {
    let shots: Vec<_> = city_shots(view, Some(UnitId(unit)))
        .map(|(_, city, damage)| serde_json::json!({ "city": city.0, "damage": damage }))
        .collect();
    to_json(&shots)
}

fn units_can_reach_for_view(
    view: &PlayerView,
    units_json: &str,
    q: i32,
    r: i32,
) -> Result<String, String> {
    let ids: Vec<u32> = serde_json::from_str(units_json).map_err(|e| e.to_string())?;
    let target = Hex::new(q, r);
    let mut alone = view.clone();
    let reach: Vec<u32> = ids
        .into_iter()
        .filter(|&id| {
            let Some(unit) = view.units.iter().find(|u| u.id == UnitId(id)) else {
                return false;
            };
            alone.units = vec![unit.clone()].into();
            legatum_core::settlement::melee_threat_at(&alone, unit, target)
        })
        .collect();
    to_json(&reach)
}

// ---- JavaScript surface ----

struct CachedView {
    city_fire: Option<String>,
    player: PlayerId,
    state_change: u64,
    json: String,
}

#[wasm_bindgen]
pub struct Game {
    session: Session,
    state_change: u64,
    view_cache: RefCell<Option<CachedView>>,
    /// The viewer's `PlayerView` for hover forecasts, kept until the state changes: hovering a fight asks for
    /// two or three forecasts per tile, and rebuilding the whole view for each made late-game hover lag.
    forecast_view: RefCell<Option<(PlayerId, u64, Rc<PlayerView>)>>,
    /// Where the last `public_archive` stopped, so the next upload replays only the turns since.
    anonymized: RefCell<Option<history::AnonymizedResume>>,
}

#[wasm_bindgen]
impl Game {
    /// Core-computed projection for combat card what-if values.
    pub fn combat_projection(query_json: &str) -> Result<String, BindErr> {
        js(guard(|| combat_projection_json(query_json)))
    }

    /// Start a game from GameSetup JSON (seed as a number or a decimal string).
    #[wasm_bindgen(constructor)]
    pub fn new(setup_json: &str) -> Result<Game, BindErr> {
        js(guard(|| Game::from_setup_json(setup_json)))
    }

    /// The standard two-humans-plus-six-AIs setup, as GameSetup JSON (seed as a string).
    pub fn standard_setup(
        seed: &str,
        faction1: &str,
        faction2: &str,
        name1: &str,
        name2: &str,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            standard_setup_json(seed, faction1, faction2, name1, name2)
        }))
    }

    /// UI hints accept only the already fogged view, never privileged state or an oracle.
    pub fn settlement_sites(
        view_json: &str,
        unit: u32,
        reserved_json: &str,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            let view = parse_view(view_json)?;
            settlement_sites_for_view(&view, unit, reserved_json)
        }))
    }

    /// Live-game counterpart to `settlement_sites` using the cached `PlayerView` (no >1 MB JSON round-trip).
    pub fn player_settlement_sites(
        &self,
        player: u8,
        unit: u32,
        reserved_json: &str,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.player_settlement_sites_json(player, unit, reserved_json)
        }))
    }

    /// Full explanation rows for inspection and fixture assertions; the live lens uses scores.
    pub fn settlement_sites_full(
        view_json: &str,
        unit: u32,
        reserved_json: &str,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            let view = parse_view(view_json)?;
            let reserved: Vec<Hex> =
                serde_json::from_str(reserved_json).map_err(|e| e.to_string())?;
            let sites = view
                .units
                .iter()
                .find(|u| u.id == UnitId(unit))
                .map(|u| legatum_core::settlement::settlement_sites(&view, u, &reserved))
                .unwrap_or_default();
            to_json(&sites)
        }))
    }

    /// Explain only the inspected hex, using the same fog-safe scoring as the map.
    pub fn settlement_site(
        view_json: &str,
        unit: u32,
        q: i32,
        r: i32,
        reserved_json: &str,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            let view = parse_view(view_json)?;
            settlement_site_for_view(&view, unit, q, r, reserved_json)
        }))
    }

    /// Live-game counterpart to `settlement_site` using the cached `PlayerView`.
    pub fn player_settlement_site(
        &self,
        player: u8,
        unit: u32,
        q: i32,
        r: i32,
        reserved_json: &str,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.player_settlement_site_json(player, unit, q, r, reserved_json)
        }))
    }

    /// Why a hex is not a legal city site for the viewer (`null` when it is one): the same rule
    /// as the map's Settle tint, from the view's explored map and anonymous city-gap mask.
    pub fn site_blocker(view_json: &str, q: i32, r: i32) -> Result<String, BindErr> {
        js(guard(|| {
            let view = parse_view(view_json)?;
            site_blocker_for_view(&view, q, r)
        }))
    }

    /// Live-game counterpart to `site_blocker` using the cached `PlayerView`.
    pub fn player_site_blocker(&self, player: u8, q: i32, r: i32) -> Result<String, BindErr> {
        js(guard(|| self.player_site_blocker_json(player, q, r)))
    }

    /// `site_blocker` for every tile, in tile-index order: one view parse answers every hover on that view.
    pub fn site_blockers(view_json: &str) -> Result<String, BindErr> {
        js(guard(|| {
            let view = parse_view(view_json)?;
            site_blockers_for_view(&view)
        }))
    }

    /// Live-game counterpart to `site_blockers` using the cached `PlayerView`.
    pub fn player_site_blockers(&self, player: u8) -> Result<String, BindErr> {
        js(guard(|| self.player_site_blockers_json(player)))
    }

    /// Threat tint from the fogged view, using the same reach calculation as settlement advice.
    pub fn known_threats(view_json: &str) -> Result<String, BindErr> {
        js(guard(|| {
            let view = parse_view(view_json)?;
            to_json(&legatum_core::settlement::known_threats(&view))
        }))
    }

    /// Which of these known enemies (`[id, ...]`) can reach a tile by moving next turn, as a JSON id list: the view is
    /// parsed once for all of them (aftermath text asked per enemy, and a late-game view is large).
    pub fn units_can_reach(
        view_json: &str,
        units_json: &str,
        q: i32,
        r: i32,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            let view = parse_view(view_json)?;
            units_can_reach_for_view(&view, units_json, q, r)
        }))
    }

    /// Live-game counterpart to `units_can_reach` using the cached `PlayerView`.
    pub fn player_units_can_reach(
        &self,
        player: u8,
        units_json: &str,
        q: i32,
        r: i32,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.player_units_can_reach_json(player, units_json, q, r)
        }))
    }

    /// Walled enemy cities that shoot `unit` this turn before it moves, as `[{city, damage}]` JSON.
    pub fn city_fire_on_unit(view_json: &str, unit: u32) -> Result<String, BindErr> {
        js(guard(|| {
            let view = parse_view(view_json)?;
            city_fire_on_unit_for_view(&view, unit)
        }))
    }

    /// Optional city fire preview for the worker's just-resolved, seat-filtered view.
    pub fn player_city_fire_snapshot(&self, player: u8) -> Result<String, BindErr> {
        js(guard(|| self.player_city_fire_snapshot_json(player)))
    }

    /// Live-game counterpart to `city_fire_on_unit` using the cached `PlayerView`.
    pub fn player_city_fire_on_unit(&self, player: u8, unit: u32) -> Result<String, BindErr> {
        js(guard(|| self.player_city_fire_on_unit_json(player, unit)))
    }

    /// Aircraft `player` would lose this turn by razing `city` with `orders_json`.
    pub fn player_raze_lost_aircraft(
        &self,
        player: u8,
        city: u32,
        orders_json: &str,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.player_raze_lost_aircraft_json(player, city, orders_json)
        }))
    }

    /// Production price from a real save, for fixtures that need to set up a nearly completed item.
    pub fn production_cost(save_json: &str, owner: u8, item_json: &str) -> Result<i32, BindErr> {
        js(guard(|| {
            let state = json::parse_state(save_json)?;
            let item: legatum_core::ProductionItem =
                serde_json::from_str(item_json).map_err(|e| e.to_string())?;
            if owner as usize >= state.players.len() {
                return Err(format!("no player {owner}"));
            }
            Ok(legatum_core::economy::production_cost(
                &state,
                PlayerId(owner),
                item,
            ))
        }))
    }

    /// PlayerView JSON for `player`.
    pub fn view(&self, player: u8) -> Result<String, BindErr> {
        js(guard(|| self.view_json(player)))
    }

    /// Omniscient PlayerView JSON for AI-vs-AI observer mode.
    pub fn observer_view(&self) -> Result<String, BindErr> {
        js(guard(|| self.observer_view_json()))
    }

    /// Omniscient PlayerView JSON anchored on `player` (preserves `view.me` / `view.team`).
    pub fn observer_view_for(&self, player: u8) -> Result<String, BindErr> {
        js(guard(|| self.observer_view_for_json(player)))
    }

    /// `Vec<OrderError>` JSON for a list of orders.
    pub fn validate(&self, player: u8, orders_json: &str) -> Result<String, BindErr> {
        js(guard(|| self.validate_json(player, orders_json)))
    }

    /// BattleForecast JSON for mode `Melee` or `Ranged`, or `null` when there is nothing to attack.
    #[allow(clippy::too_many_arguments)]
    pub fn forecast(
        &self,
        player: u8,
        unit: u32,
        q: i32,
        r: i32,
        mode: &str,
        pending_promotions_json: Option<String>,
        pending_wars_json: Option<String>,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.forecast_json_with_promotions(
                player,
                unit,
                q,
                r,
                mode,
                pending_promotions_json.as_deref(),
                pending_wars_json.as_deref(),
            )
        }))
    }

    /// `CityAssaultForecast` JSON, or `null` when the target is not an enemy city.
    #[allow(clippy::too_many_arguments)]
    pub fn assault(
        &self,
        player: u8,
        unit: u32,
        q: i32,
        r: i32,
        mode: &str,
        alongside_json: &str,
        pending_promotions_json: Option<String>,
        pending_wars_json: Option<String>,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.assault_json_with_promotions(
                player,
                unit,
                q,
                r,
                mode,
                alongside_json,
                pending_promotions_json.as_deref(),
                pending_wars_json.as_deref(),
            )
        }))
    }

    /// `CombinedUnitForecast` JSON, or `null` when the target is not a visible hostile field unit.
    #[allow(clippy::too_many_arguments)]
    pub fn combined_forecast(
        &self,
        player: u8,
        q: i32,
        r: i32,
        attacks_json: &str,
        departing_json: Option<String>,
        pending_promotions_json: Option<String>,
        pending_wars_json: Option<String>,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.combined_forecast_json_with_promotions(
                player,
                q,
                r,
                attacks_json,
                departing_json.as_deref(),
                pending_promotions_json.as_deref(),
                pending_wars_json.as_deref(),
            )
        }))
    }

    /// Input `{"0":[...],"1":[...]}`. Returns
    /// `{"turn":<resolved turn>,"events":[...],"events_by_player":{"0":[...],...},
    /// "hash":"<decimal>","finished":bool,"winner":team|null}`.
    /// UI reports and animations must use `events_by_player`; `events` is the complete log.
    pub fn end_turn(&mut self, human_orders_json: &str) -> Result<String, BindErr> {
        js(guard(|| self.end_turn_json(human_orders_json)))
    }

    /// Resume a won single-player game after victory ("One more turn").
    pub fn continue_after_victory(&mut self) -> Result<(), BindErr> {
        js(guard(|| self.continue_after_victory_inner()))
    }

    /// End the game now, at the player's request ("End game").
    pub fn end_early(&mut self) -> Result<(), BindErr> {
        js(guard(|| self.end_early_inner()))
    }

    /// Plan one more AI empire's orders for this turn while the human plans, and return how many
    /// are still to plan (see `Session::plan_ahead`). End Turn uses what is planned and plans
    /// the rest, so calling this any number of times, or never, plays the same game.
    pub fn plan_ahead(&mut self) -> Result<u32, BindErr> {
        js(guard(|| Ok(self.session.plan_ahead() as u32)))
    }

    /// Override the `SearchConfig` used by every non-training `Hard` AI seat (opt-in challenger
    /// benchmarking; returns canonical `SearchConfig::label()`). Invalid specs leave the game
    /// untouched. Not persisted by `save` / `from_save` (reloaded saves always run
    /// `SearchConfig::live_hard()` — even if the session was overridden to `fast_hard()` before
    /// saving — and safely refuse mismatched `adopt_planned`).
    pub fn set_hard_search_spec(&mut self, spec: &str) -> Result<String, BindErr> {
        js(guard(|| self.set_hard_search_spec_inner(spec)))
    }

    /// The id training log lines are filed under: the archive's game id.
    pub fn training_game_id(&self) -> String {
        self.session
            .history
            .as_ref()
            .map(|h| h.metadata.game_id.clone())
            .unwrap_or_else(|| format!("seed-{}", self.session.state.setup.seed))
    }

    /// Training mode: start this turn's battle search (see `training_begin_json`).
    pub fn training_begin(&mut self, cap_ms: f64) -> Result<String, BindErr> {
        js(guard(|| self.training_begin_json(cap_ms)))
    }

    pub fn training_step(&mut self, max_rollouts: u32, elapsed_ms: f64) -> Result<String, BindErr> {
        js(guard(|| self.training_step_json(max_rollouts, elapsed_ms)))
    }

    pub fn training_finish(&mut self, elapsed_ms: f64) -> Result<String, BindErr> {
        js(guard(|| self.training_finish_json(elapsed_ms)))
    }

    /// Read-only valuation query: ask an AI seat `to` what Gold term makes a treaty offer from
    /// `from` acceptable (`{ acceptable, gold, affordable }`), given the offer's 30-turn Gold a
    /// turn (`gold_per_turn`, signed like the Gold; omitted = none). The AI prices the deal from its own view.
    pub fn suggest_deal_gold(
        &self,
        from: u8,
        to: u8,
        kind: &str,
        gold_per_turn: Option<i32>,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.suggest_deal_gold_json(from, to, kind, gold_per_turn.unwrap_or(0))
        }))
    }

    /// `true`, `false` or `null` as JSON: whether AI empire `to` would sign
    /// Peace with `from` on the cities in `cities_json` now.
    pub fn settlement_answer(
        &self,
        from: u8,
        to: u8,
        cities_json: &str,
        concession_json: Option<String>,
    ) -> Result<String, BindErr> {
        let concession = concession_json.unwrap_or_else(|| "null".into());
        js(guard(|| {
            self.settlement_answer_json(from, to, cities_json, &concession)
        }))
    }

    /// What else the payer in `request_json` would give for the cities it gets back: `{ kind:
    /// "filled", concession }`, `cities_refused`, `too_much` or `null` as JSON.
    pub fn settlement_fill(&self, from: u8, request_json: &str) -> Result<String, BindErr> {
        js(guard(|| self.settlement_fill_json(from, request_json)))
    }

    /// Read-only valuation query with optional Food and strategic resource terms (JSON array of
    /// `{ resource, amount }`; positive = `from` gives, negative = `to` gives).
    pub fn suggest_trade_gold(
        &self,
        from: u8,
        to: u8,
        kind: &str,
        gold_per_turn: Option<i32>,
        resources_json: Option<String>,
        food_per_turn: Option<i32>,
    ) -> Result<String, BindErr> {
        js(guard(|| {
            self.suggest_trade_gold_json(
                from,
                to,
                kind,
                gold_per_turn.unwrap_or(0),
                resources_json.as_deref().unwrap_or("[]"),
                food_per_turn.unwrap_or(0),
            )
        }))
    }

    /// Per-seat planning time of the last End Turn (measurement builds, `seat-timing`).
    #[cfg(feature = "seat-timing")]
    pub fn seat_timings(&self) -> String {
        self.seat_timings_json()
    }

    /// Full state JSON. Opaque to JavaScript: pass it back to `load`.
    pub fn save(&self) -> Result<String, BindErr> {
        js(guard(|| Ok(self.save_json())))
    }

    /// Portable full-information archive for the owner. This never includes online seat tokens.
    pub fn archive(&self) -> Result<String, BindErr> {
        js(guard(|| {
            to_json(self.session.history.as_ref().ok_or("No recorded history")?)
        }))
    }

    /// The archive with every seat under its default name ("Player 1", "AI 2"), safe to upload.
    pub fn public_archive(&self) -> Result<String, BindErr> {
        js(guard(|| {
            let history = self.session.history.as_ref().ok_or("No recorded history")?;
            to_json(&history.anonymized_resuming(&mut self.anonymized.borrow_mut())?)
        }))
    }

    /// Attach nondeterministic client timing to a resolved archive turn, outside GameState.
    pub fn record_turn_time(
        &mut self,
        turn: u32,
        ended_at: &str,
        active_seconds: u32,
        era: u8,
        session_id: &str,
        workload_json: Option<String>,
    ) -> Result<(), BindErr> {
        self.invalidate_view();
        self.session.invalidate_state_hash();
        js(guard(|| {
            self.session
                .history
                .as_mut()
                .ok_or("No recorded history")?
                .record_turn_time(history::TurnPlayTime {
                    turn,
                    ended_at: ended_at.to_owned(),
                    active_seconds,
                    era,
                    session_id: session_id.to_owned(),
                    // A broken optional counter must not lose the turn's existing clock.
                    workload: workload_json
                        .as_deref()
                        .and_then(|json| serde_json::from_str(json).ok()),
                })
        }))
    }

    /// Attach a turn's browser frame and input timing (`TurnFrameTime` JSON) to the archive, outside GameState.
    pub fn record_frame_time(&mut self, time_json: &str) -> Result<(), BindErr> {
        self.invalidate_view();
        self.session.invalidate_state_hash();
        js(guard(|| {
            let time: history::TurnFrameTime =
                serde_json::from_str(time_json).map_err(|e| format!("invalid frame time: {e}"))?;
            self.session
                .history
                .as_mut()
                .ok_or("No recorded history")?
                .record_frame_time(time)
        }))
    }

    pub fn fork_archive(&mut self) {
        self.invalidate_view();
        self.session.invalidate_state_hash();
        if let Some(history) = &mut self.session.history {
            history.fork();
        }
    }

    pub fn load(json: &str) -> Result<Game, BindErr> {
        js(guard(|| Game::from_save_json(json)))
    }

    /// Current state hash, decimal.
    pub fn hash(&self) -> String {
        self.session.state_hash().to_string()
    }

    /// The turn now being planned.
    pub fn turn(&self) -> u32 {
        self.session.state.turn
    }

    /// Verify a sim order tape, including the initial state and save/load between turns.
    /// Returns the per-turn hashes as a JSON array of decimal strings, or an error on mismatch.
    pub fn replay_tape(tape_json: &str) -> Result<String, BindErr> {
        js(guard(|| replay_tape_json(tape_json)))
    }
}

#[cfg(feature = "browser")]
#[wasm_bindgen]
impl Game {
    /// Live-game counterpart to `client_call` `game_report`: builds the post-game report directly
    /// from the engine's finished `GameState` with zero `PlayerView` serialization or round-trip.
    pub fn player_game_report(&self, player: u8, neutral: bool) -> Result<String, BindErr> {
        js(guard(|| self.player_game_report_json(player, neutral)))
    }

    /// Ask the shared client logic (`legatum-client`: reach, route previews, tap intents, units
    /// needing orders, pending decisions, founding, pickers) about a view: one request per call,
    /// as `{"m": "reach_all"}` and the like (`client.rs`).
    pub fn client_call(view_json: &str, request_json: &str) -> Result<String, BindErr> {
        js(guard(|| client::client_call(view_json, request_json)))
    }

    /// The game setup's rules (`legatum_client::lobby`, a port of `app/src/lobby.ts`): `{"m":"new"|"apply"|"setup"}`.
    pub fn lobby_call(request_json: &str) -> Result<String, BindErr> {
        js(guard(|| legatum_client::lobby::lobby_call(request_json)))
    }

    /// The music's next track (`legatum_client::music`, a port of the choice in `app/src/feel/sound.ts`).
    pub fn music_call(request_json: &str) -> Result<String, BindErr> {
        js(guard(|| legatum_client::music::music_call(request_json)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// The Settler's preview says what the engine will do, and Automate is off beside governors.
    #[test]
    fn provinces_preview_the_next_city_and_switch_automate_off() {
        let mut setup = GameSetup::all_ai(3);
        setup.players[0].is_human = true;
        let mut state = legatum_core::new_game(&setup);
        let at = state.map.hex_at(state.map.len() / 2);
        let (q, r) = (at.q, at.r);
        let json =
            |state: &legatum_core::GameState| to_json(&player_view(state, PlayerId(0))).unwrap();
        assert_eq!(province_joins_json(&json(&state), q, r).unwrap(), "null");
        state.setup.rule_experiments.provinces = true;
        for c in state.cities.values_mut() {
            c.build_automation = Some(legatum_core::CityBuildFocus::Economy);
        }
        let view = json(&state);
        assert_eq!(province_joins_json(&view, q, r).unwrap(), "\"HandRun\"");
        assert_eq!(
            city_automation_orders_json(&view, "[]").unwrap(),
            r#"{"orders":[],"unchosen_cities":[]}"#
        );
        state.player_mut(PlayerId(0)).provinces.hand_run = (900..905).map(CityId).collect();
        let joins = province_joins_json(&json(&state), q, r).unwrap();
        assert!(joins.starts_with(r#"{"NewProvince":{"name":""#), "{joins}");
    }

    /// The human (Rome) holds a town of an AI's in a War it has won. The AI has four Iron Mines at
    /// home, which both have seen, and a hundred Iron.
    pub(crate) fn won_war(difficulty: legatum_core::AiDifficulty) -> (Game, u64) {
        use legatum_core::diplomacy::{RelationState, pair};
        use legatum_core::game::{blank_game, spawn_unit};
        use legatum_core::limited_wars::WarToll;
        use legatum_core::rules::{battle::capture_city, cities::found_city};
        use legatum_core::{Terrain, UnitKind, state::Map};
        let mut setup = GameSetup::standard(7, [Faction::Rome, Faction::Athens]);
        (setup.width, setup.height, setup.barbarians) = (40, 24, false);
        setup.deals = true;
        setup.rule_experiments.start_met = true;
        setup.players.truncate(2);
        setup.players[1].team = TeamId(1);
        setup.players[1].is_human = false;
        setup.players[1].difficulty = difficulty;
        let mut state = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
        state.turn = 60;
        let (me, foe) = (PlayerId(0), PlayerId(1));
        let mut town = CityId(0);
        for (owner, x, y) in [(me, 6, 6), (foe, 24, 6), (foe, 12, 6)] {
            let at = Hex::from_offset(x, y);
            let settler = spawn_unit(&mut state, owner, UnitKind::Settler, at);
            town = found_city(&mut state, settler, &mut Vec::new()).unwrap();
            state.cities.get_mut(&town).unwrap().population = 6;
        }
        for p in &mut state.players {
            (0..state.map.tiles.len()).for_each(|i| p.explored.set(i));
            p.gold = 400;
            p.techs.insert(legatum_core::TechId::IronWorking);
        }
        for h in Hex::from_offset(24, 6).ring(1).into_iter().take(4) {
            let tile = state.map.get_mut(h).unwrap();
            tile.resource = Some(legatum_core::Resource::Iron);
            tile.improved = true;
            let (i, len) = (state.map.index(h).unwrap(), state.map.tiles.len());
            for p in &mut state.players {
                p.tile_memory.resize(len, None);
                p.tile_memory[i] = Some(legatum_core::state::TileMemory {
                    owner: Some(foe),
                    ruin: false,
                    improved: true,
                    terrain_improvement: None,
                    pillaged: false,
                    city: None,
                });
            }
        }
        let iron = legatum_core::industry::SupplyKind::Iron;
        state.player_mut(foe).stock = [(iron, 100)].into_iter().collect();
        for y in 0..10 {
            spawn_unit(&mut state, me, UnitKind::Horseman, Hex::from_offset(2, y));
        }
        let teams = pair(TeamId(0), TeamId(1));
        let d = state.diplomacy.as_mut().unwrap();
        d.relations[0].state = RelationState::War;
        d.limited.tolls.push(WarToll {
            a: teams.0,
            b: teams.1,
            since: 50,
            units_lost: [0; 2],
            cities_destroyed: [0; 2],
            countdown: None,
        });
        capture_city(&mut state, town, me, &mut Vec::new());
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        game.session.state = state;
        (game, town.0.into())
    }

    /// The answer to "What else can I get in payment?" is one the AI then says yes to.
    #[test]
    fn the_payment_filled_in_is_one_the_ai_signs() {
        use legatum_core::AiDifficulty;
        for level in [AiDifficulty::Normal, AiDifficulty::Hard] {
            let (game, town) = won_war(level);
            let ask = |cities: Value, locks: Value, impose: bool| -> Value {
                let request = serde_json::json!({
                    "cities": cities, "payer": 1, "recipient": 0, "locks": locks, "impose": impose,
                });
                let said = game.settlement_fill_json(0, &request.to_string()).unwrap();
                serde_json::from_str(&said).unwrap()
            };
            let any = ask(serde_json::json!([]), serde_json::json!({}), false);
            assert_eq!(any["kind"], "filled", "{level:?}: {any}");
            let pay = &any["concession"];
            assert!(pay["gold"].as_i64().unwrap() > 0, "{any}");
            let answer = |pay: &Value| game.settlement_answer_json(0, 1, "[]", &pay.to_string());
            assert_eq!(answer(pay).unwrap(), "true");
            let mut more = pay.clone();
            more["gold"] = 400.into();
            assert_eq!(answer(&more).unwrap(), "false");
            // Locks hold, or it says that they can't.
            let ten = ask(
                serde_json::json!([]),
                serde_json::json!({ "gold": 10, "resource": "none" }),
                false,
            );
            assert_eq!(ten["concession"]["gold"], 10);
            let lots = ask(
                serde_json::json!([]),
                serde_json::json!({ "gold": 400 }),
                false,
            );
            assert_eq!(lots["kind"], "too_much");
            // Nothing goes home, so nothing can be asked for.
            let kept = ask(serde_json::json!([town]), serde_json::json!({}), false);
            assert_eq!(
                kept,
                serde_json::json!({ "kind": "filled", "concession": null })
            );
        }
    }

    fn fill(game: &Game, request: Value) -> Value {
        let said = game.settlement_fill_json(0, &request.to_string()).unwrap();
        serde_json::from_str(&said).unwrap()
    }

    /// A city the player never saw is answered like one that is not there, and an imposed Peace is
    /// filled in only where it could be imposed.
    #[test]
    fn a_fill_tells_nothing_of_cities_never_seen_and_needs_the_right_to_impose() {
        let (mut game, town) = won_war(legatum_core::AiDifficulty::Hard);
        let ask = |game: &Game, cities: Value, impose: bool| {
            let request = serde_json::json!({
                "cities": cities, "payer": 1, "recipient": 0, "impose": impose,
            });
            fill(game, request)
        };
        // A free town of theirs, which can be asked for: their capital cannot.
        let state = &mut game.session.state;
        let pos = Hex::from_offset(30, 6);
        let settler = legatum_core::game::spawn_unit(
            state,
            PlayerId(1),
            legatum_core::UnitKind::Settler,
            pos,
        );
        let home = legatum_core::rules::cities::found_city(state, settler, &mut Vec::new());
        let (home, at) = (home.unwrap().0, state.map.index(pos).unwrap());
        assert_ne!(
            ask(&game, serde_json::json!([home]), false),
            Value::Null,
            "seen"
        );
        assert_eq!(ask(&game, serde_json::json!([]), true), Value::Null);
        let me = game.session.state.player_mut(PlayerId(0));
        me.explored = legatum_core::bitset::BitSet::new(me.tile_memory.len());
        (0..me.tile_memory.len()).for_each(|i| me.tile_memory[i] = None);
        let i = game
            .session
            .state
            .map
            .index(game.session.state.cities[&CityId(town as u32)].pos);
        game.session
            .state
            .player_mut(PlayerId(0))
            .explored
            .set(i.unwrap());
        assert!(!game.session.state.player(PlayerId(0)).explored.get(at));
        for cities in [serde_json::json!([home]), serde_json::json!([9999])] {
            for impose in [false, true] {
                assert_eq!(ask(&game, cities.clone(), impose), Value::Null, "{cities}");
            }
        }
        assert_eq!(ask(&game, serde_json::json!([]), false)["kind"], "filled");
    }

    /// The quote, the fill and what the payer really answers are one judgement, here for an empire that
    /// lost eight cities and gets all but one back: `turns` into the War, so its end may be near.
    #[test]
    fn the_quote_the_fill_and_the_real_answer_agree() {
        use legatum_ai::Brain;
        use legatum_core::UnitKind;
        use legatum_core::game::spawn_unit;
        use legatum_core::rules::{battle::capture_city, cities::found_city};
        for (turns, gold) in [(10, 340), (22, 900), (45, 340)] {
            let (mut game, town) = won_war(legatum_core::AiDifficulty::Hard);
            let state = &mut game.session.state;
            let (me, foe) = (PlayerId(0), PlayerId(1));
            for i in 0..7 {
                let at = Hex::from_offset(13 + 5 * (i / 3), 11 + 5 * (i % 3));
                let settler = spawn_unit(state, foe, UnitKind::Settler, at);
                let id = found_city(state, settler, &mut Vec::new()).unwrap();
                state.cities.get_mut(&id).unwrap().population = 6;
                capture_city(state, id, me, &mut Vec::new());
            }
            state.player_mut(foe).gold = gold;
            state.diplomacy.as_mut().unwrap().limited.tolls[0].since = state.turn - turns;
            let keeps = serde_json::json!([town]).to_string();
            let quote = |pay: &Value| {
                let said = game.settlement_answer_json(0, 1, &keeps, &pay.to_string());
                said.unwrap() == "true"
            };
            let ask = |locks: Value| {
                let request = serde_json::json!({
                    "cities": [town], "payer": 1, "recipient": 0, "locks": locks,
                });
                fill(&game, request)
            };
            let free = ask(serde_json::json!({}));
            assert!(!free["concession"].is_null(), "{turns} turns: {free}");
            let iron = |n: i32| serde_json::json!({ "resource": "Iron", "amount": n });
            let mut pays = vec![free["concession"].clone()];
            for (gold, goods) in [
                (50, None),
                (300, None),
                (999, None),
                (0, Some(4)),
                (200, Some(4)),
            ] {
                let mut pay = serde_json::json!({ "payer": 1, "recipient": 0, "gold": gold });
                if let Some(n) = goods {
                    pay["resource"] = iron(n);
                }
                pays.push(pay);
            }
            let mut said = Vec::new();
            for pay in pays {
                let quoted = quote(&pay);
                let goods = match pay["resource"]["amount"].as_i64() {
                    None => serde_json::json!("none"),
                    Some(_) => {
                        let mut term = pay["resource"].clone();
                        term["at_once"] = pay["at_once"].as_bool().unwrap_or(false).into();
                        serde_json::json!({ "term": term })
                    }
                };
                let gold = pay["gold"].as_i64().unwrap_or(0);
                let locked = ask(serde_json::json!({ "gold": gold, "resource": goods }));
                let filled = locked["kind"] == "filled" && !locked["concession"].is_null();
                assert_eq!(filled, quoted, "{turns} turns, {pay}: {locked}");
                // Send it, and see what the empire that pays does.
                let order = Order::ProposeSettlement {
                    to: TeamId(1),
                    cities: vec![CityId(town as u32)],
                    impose: false,
                    concession: Some(serde_json::from_value(pay.clone()).unwrap()),
                };
                let state = &game.session.state;
                if quoted
                    || legatum_core::validate_orders(state, me, std::slice::from_ref(&order))
                        .is_empty()
                {
                    let next = legatum_core::resolve_turn(state, &[(me, vec![order])].into()).0;
                    let id = next.diplomacy.as_ref().unwrap().proposals[0].id;
                    let state = &game.session.state;
                    let mut brain = legatum_ai::ScriptedBrain::with_difficulty(
                        state.player(foe).faction,
                        session::brain_seed(state.setup.seed, foe),
                        foe,
                        legatum_core::AiDifficulty::Hard,
                    );
                    let orders = brain.orders(&legatum_core::ai_view(&next, foe));
                    let yes = orders.iter().any(|o| {
                        matches!(o,
                        Order::RespondToProposal { proposal, accept: true, .. } if *proposal == id)
                    });
                    assert_eq!(yes, quoted, "{turns} turns, {pay}: the real answer");
                }
                said.push(quoted);
            }
            assert!(said[0], "{turns} turns: it would sign {free}");
            assert!(said.contains(&false), "{turns} turns");
        }
    }

    /// With the War's end announced, a payer still pays for what it would otherwise lose, though we
    /// have an offer open that gives the town back for nothing.
    #[test]
    fn a_fill_still_finds_a_payment_once_the_end_is_announced() {
        let (mut game, _) = won_war(legatum_core::AiDifficulty::Hard);
        let free = Order::ProposeSettlement {
            to: TeamId(1),
            cities: vec![],
            impose: false,
            concession: None,
        };
        let state = &mut game.session.state;
        let turn = state.turn;
        let toll = &mut state.diplomacy.as_mut().unwrap().limited.tolls[0];
        toll.since = turn - 45;
        *state = legatum_core::resolve_turn(state, &[(PlayerId(0), vec![free])].into()).0;
        let toll = &state.diplomacy.as_ref().unwrap().limited.tolls[0];
        assert!(toll.countdown.is_some(), "{toll:?}");
        let request = serde_json::json!({ "cities": [], "payer": 1, "recipient": 0 });
        let said = fill(&game, request);
        assert!(
            said["concession"]["gold"].as_i64().unwrap_or(0) > 0,
            "{said}"
        );
        let signs = game.settlement_answer_json(0, 1, "[]", &said["concession"].to_string());
        assert_eq!(signs.unwrap(), "true");
    }

    /// A human who would have to sign is not spoken for. One who has no say pays what the rules let
    /// an imposed Peace take.
    #[test]
    fn a_fill_from_a_human_payer_only_where_it_is_imposed() {
        let (mut game, town) = won_war(legatum_core::AiDifficulty::Hard);
        let mut state = game.session.state.clone();
        state.setup.players[1].is_human = true;
        state.player_mut(PlayerId(1)).is_human = true;
        let setup = json::setup_to_value(&state.setup).to_string();
        game = Game::from_setup_json(&setup).unwrap();
        game.session.state = state;
        let ask = |game: &Game, impose: bool| {
            let request = serde_json::json!({
                "cities": [], "payer": 1, "recipient": 0, "impose": impose,
            });
            fill(game, request)
        };
        assert_eq!(ask(&game, false), Value::Null);
        // Nothing of theirs is left free: every city is in our hands.
        let state = &mut game.session.state;
        let left: Vec<CityId> = (state.cities.values())
            .filter(|c| c.owner == PlayerId(1))
            .map(|c| c.id)
            .collect();
        for id in left {
            legatum_core::rules::battle::capture_city(state, id, PlayerId(0), &mut Vec::new());
        }
        assert!(state.cities.contains_key(&CityId(town as u32)));
        let said = ask(&game, true);
        assert_eq!(said["kind"], "filled", "{said}");
        let gold = said["concession"]["gold"].as_i64().unwrap();
        assert!((1..=200).contains(&gold), "{said}");
    }

    #[test]
    fn planning_views_drop_the_charts_a_player_sees() {
        let setup = GameSetup::standard(7, [Faction::Athens, Faction::Byzantium]);
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        game.session.step(&Default::default());
        let view = to_json(&player_view(&game.session.state, PlayerId(0))).unwrap();
        assert!(parse_view(&view).unwrap().history.is_some());
        assert!(parse_planning_view(&view).unwrap().history.is_none());
    }

    #[test]
    fn advisor_plans_turn_one_from_its_own_view() {
        let setup = GameSetup::standard(7, [Faction::Athens, Faction::Byzantium]);
        let game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        let view = game.view_json(0).unwrap();
        let orders: Vec<Order> =
            serde_json::from_str(&advisor_orders_json(&view).unwrap()).unwrap();
        assert!(!orders.is_empty());
        assert!(orders.iter().any(|o| matches!(
            o,
            Order::SetProduction { .. } | Order::SetProductionQueue { .. }
        )));
        assert!(orders.iter().any(|o| matches!(
            o,
            Order::SetResearch { .. } | Order::SetResearchQueue { .. }
        )));
        assert_eq!(
            advisor_orders_json(&view).unwrap(),
            advisor_orders_json(&view).unwrap()
        );
    }

    #[test]
    fn the_advisor_never_handicaps_the_person_it_advises() {
        use legatum_core::{AiDifficulty, handicap};
        let view_at = |level| {
            let mut setup = GameSetup::standard(7, [Faction::Athens, Faction::Byzantium]);
            setup.players[0].is_human = true;
            setup.players[0].difficulty = level;
            for rival in &mut setup.players[1..] {
                (rival.is_human, rival.difficulty) = (false, AiDifficulty::Easy);
            }
            let game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
            advisor_view(&game.view_json(0).unwrap()).unwrap().0
        };
        for level in [AiDifficulty::Easy, AiDifficulty::Normal, AiDifficulty::Hard] {
            let view = view_at(level);
            assert_eq!(
                handicap::in_view(&view, PlayerId(0)),
                handicap::Handicap::NONE
            );
            assert_eq!(
                handicap::in_view(&view, PlayerId(1)),
                handicap::Handicap::of(AiDifficulty::Easy)
            );
        }
    }

    #[test]
    fn suggest_deal_gold_json_queries_ai_fogged_view_and_rejects_humans() {
        let mut setup = GameSetup::standard(7, [Faction::Athens, Faction::Byzantium]);
        setup.deals = true;
        let game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        let before_hash = game.session.state_hash();

        // Target is human player 1 -> returns refused (not an AI).
        let human: Value =
            serde_json::from_str(&game.suggest_deal_gold_json(0, 1, "OpenBorders", 0).unwrap())
                .unwrap();
        assert_eq!(human["acceptable"], Value::Bool(false));
        assert_eq!(human["gold"], Value::from(0));
        assert_eq!(human["affordable"], Value::Bool(false));

        // Target is AI player 2 -> returns valid deterministic JSON for both plain and quoted kind.
        let ai_plain = game.suggest_deal_gold_json(0, 2, "OpenBorders", 0).unwrap();
        let ai_quoted = game
            .suggest_deal_gold_json(0, 2, "\"OpenBorders\"", 0)
            .unwrap();
        assert_eq!(ai_plain, ai_quoted);
        let parsed: Value = serde_json::from_str(&ai_plain).unwrap();
        assert!(parsed["acceptable"].is_boolean());
        assert!(parsed["gold"].is_i64());
        assert!(parsed["affordable"].is_boolean());

        // Read-only: state hash is unchanged.
        assert_eq!(game.session.state_hash(), before_hash);

        // Invalid inputs return Err.
        assert!(game.suggest_deal_gold_json(0, 2, "InvalidKind", 0).is_err());
        assert!(game.suggest_deal_gold_json(99, 2, "Peace", 0).is_err());
    }

    pub(super) fn connect_trade_partners(state: &mut legatum_core::GameState) {
        let hub = state.cities_of(PlayerId(2)).next().unwrap().pos;
        let towns = [0, 1].map(|id| state.cities_of(PlayerId(id)).next().unwrap().pos);
        legatum_core::roads::connect(&mut state.map, hub, &towns);
        for p in &mut state.players {
            for i in 0..p.explored.len() {
                if state.map.tiles[i].is_road() {
                    p.explored.set(i);
                }
            }
        }
    }

    #[test]
    fn food_quotes_require_a_road_and_the_exporters_own_surplus() {
        let mut setup = GameSetup::standard(7, [Faction::Athens, Faction::Byzantium]);
        setup.deals = true;
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        let ai = PlayerId(2);
        let team = game.session.state.player(ai).team;
        game.session
            .state
            .diplomacy
            .as_mut()
            .unwrap()
            .meet(TeamId(0), team);
        let quote = |game: &Game, food| {
            serde_json::from_str::<Value>(
                &game
                    .suggest_trade_gold_json(0, 2, "Trade", 0, "[]", food)
                    .unwrap(),
            )
            .unwrap()
        };
        assert_eq!(quote(&game, 1)["acceptable"], false);
        connect_trade_partners(&mut game.session.state);
        let before = game.session.state_hash();
        for amount in [999, -999, i32::MIN, i32::MAX] {
            assert_eq!(quote(&game, amount)["acceptable"], false);
        }
        assert_eq!(game.session.state_hash(), before);
    }

    #[test]
    fn hard_ai_quotes_deals_through_search_brain() {
        use legatum_core::{PlayerId, TeamId, diplomacy::TreatyKind};

        let mut setup = GameSetup::standard(7, [Faction::Athens, Faction::Byzantium]);
        setup.deals = true;
        // Exploring the road exposes both capitals. Keep the proposer on a solo
        // team so a stronger nearby army does not veto the Open Borders offer.
        setup.players[1].team = TeamId(6);
        setup.players[2].difficulty = legatum_core::AiDifficulty::Hard;
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        // Ensure team 0 and player 2's team have met and can afford an Open Borders deal.
        let ai_team = game.session.state.player(PlayerId(2)).team;
        game.session
            .state
            .diplomacy
            .as_mut()
            .unwrap()
            .meet(TeamId(0), ai_team);
        game.session.state.player_mut(PlayerId(0)).gold = 500;
        game.session.state.player_mut(PlayerId(2)).gold = 500;
        connect_trade_partners(&mut game.session.state);

        assert!(legatum_core::roads::commercial_connected(
            &game.session.state,
            PlayerId(0),
            PlayerId(2)
        ));
        let quote: Value =
            serde_json::from_str(&game.suggest_deal_gold_json(0, 2, "OpenBorders", 0).unwrap())
                .unwrap();
        assert_eq!(
            quote["acceptable"],
            Value::Bool(true),
            "promoted Hard (SearchBrain) must forward deal quotes to its inner Hard brain: {quote}"
        );
        // Its own open offer is no bar: a counter-offer replaces it, at the same price.
        let mut countered = game.session.state.clone();
        let offer = Order::ProposeTreaty {
            to: TeamId(0),
            kind: TreatyKind::OpenBorders,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        };
        let orders = [(PlayerId(2), vec![offer])].into_iter().collect();
        let made = legatum_core::resolve_turn(&game.session.state, &orders).0;
        countered.diplomacy.as_mut().unwrap().proposals = made.diplomacy.unwrap().proposals;
        assert_eq!(countered.diplomacy.as_ref().unwrap().proposals.len(), 1);
        let original = std::mem::replace(&mut game.session.state, countered);
        let counter: Value =
            serde_json::from_str(&game.suggest_deal_gold_json(0, 2, "OpenBorders", 0).unwrap())
                .unwrap();
        assert_eq!(counter, quote);
        game.session.state = original;
        // Verify the quote matches plain ScriptedBrain directly.
        let ai_view = legatum_core::player_view(&game.session.state, PlayerId(2));
        let plain = legatum_ai::ScriptedBrain::with_difficulty(
            game.session.state.player(PlayerId(2)).faction,
            session::brain_seed(setup.seed, PlayerId(2)),
            PlayerId(2),
            legatum_core::AiDifficulty::Hard,
        );
        let expected = legatum_ai::Brain::suggest_deal_gold(
            &plain,
            &ai_view,
            TeamId(0),
            TreatyKind::OpenBorders,
            0,
            500,
            500,
        );
        assert!(
            matches!(expected, legatum_ai::DealSuggestion::Accepted { gold, .. } if quote["gold"] == gold),
            "SearchBrain quote {quote} must match inner Hard quote {expected:?}"
        );
    }

    #[test]
    fn suggest_deal_gold_enforces_mixed_team_inca_direction() {
        use legatum_core::{PlayerId, TeamId};

        // Case 1: Mixed proposer team (P0 Rome + P1 Inca on Team 0) proposing Trade to non-Inca AI
        // (P2 Athens on Team 1).
        let mut setup = GameSetup::standard(11, [Faction::Rome, Faction::Inca]);
        setup.deals = true;
        setup.players[0].team = TeamId(0);
        setup.players[1].team = TeamId(0);
        setup.players[2].faction = Faction::Athens;
        setup.players[2].team = TeamId(1);
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        game.session
            .state
            .diplomacy
            .as_mut()
            .unwrap()
            .meet(TeamId(0), TeamId(1));
        game.session.state.player_mut(PlayerId(0)).gold = 500;
        game.session.state.player_mut(PlayerId(2)).gold = 500;
        connect_trade_partners(&mut game.session.state);

        // P0 (Rome) with an Inca teammate CAN legally quote a Gold/GPT Trade with non-Inca AI.
        let rome_trade: Value =
            serde_json::from_str(&game.suggest_deal_gold_json(0, 2, "Trade", 1).unwrap()).unwrap();
        assert_eq!(
            rome_trade["acceptable"],
            Value::Bool(true),
            "Rome proposer with an Inca teammate must retain legal Gold trade quote: {rome_trade}"
        );
        assert!(
            rome_trade["gold"].as_i64().unwrap() < 0,
            "Rome proposer offering 1 GPT should receive a non-zero lump-sum Gold quote: {rome_trade}"
        );

        // P1 (Inca) with a Rome teammate MUST NOT receive a Gold/GPT quote.
        let inca_trade: Value =
            serde_json::from_str(&game.suggest_deal_gold_json(1, 2, "Trade", 1).unwrap()).unwrap();
        assert_eq!(
            inca_trade["acceptable"],
            Value::Bool(false),
            "Inca proposer on a mixed team must be refused Gold/GPT Trade quote: {inca_trade}"
        );
        assert_eq!(inca_trade["gold"], Value::from(0));

        // Case 2: Non-Inca proposer (P0 Rome on Team 0) proposing to a mixed recipient team
        // (P2 Athens AI + P3 Inca AI on Team 1). Core forbids Gold when ANY living member of the
        // recipient team is Inca.
        let mut setup2 = GameSetup::standard(13, [Faction::Rome, Faction::Egypt]);
        setup2.deals = true;
        setup2.players[0].team = TeamId(0);
        setup2.players[2].faction = Faction::Athens;
        setup2.players[2].team = TeamId(1);
        setup2.players[3].faction = Faction::Inca;
        setup2.players[3].team = TeamId(1);
        let mut game2 = Game::from_setup_json(&json::setup_to_value(&setup2).to_string()).unwrap();
        game2
            .session
            .state
            .diplomacy
            .as_mut()
            .unwrap()
            .meet(TeamId(0), TeamId(1));
        game2.session.state.player_mut(PlayerId(0)).gold = 500;
        game2.session.state.player_mut(PlayerId(2)).gold = 500;
        connect_trade_partners(&mut game2.session.state);

        let to_mixed_trade: Value =
            serde_json::from_str(&game2.suggest_deal_gold_json(0, 2, "Trade", 1).unwrap()).unwrap();
        assert_eq!(
            to_mixed_trade["acceptable"],
            Value::Bool(false),
            "recipient team with a living Inca teammate must refuse Gold/GPT Trade quote: {to_mixed_trade}"
        );
        assert_eq!(to_mixed_trade["gold"], Value::from(0));
    }

    #[test]
    fn suggest_deal_gold_checks_alliance_gpt_capacity_and_upkeep_funding_rescue() {
        use legatum_core::{PlayerId, TeamId};

        let mut setup = GameSetup::standard(17, [Faction::Rome, Faction::Egypt]);
        setup.deals = true;
        setup.players[0].team = TeamId(0);
        setup.players[1].team = TeamId(1);
        setup.players[2].faction = Faction::Athens;
        setup.players[2].team = TeamId(2);
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        game.session.state.turn = 20;
        game.session
            .state
            .diplomacy
            .as_mut()
            .unwrap()
            .meet(TeamId(0), TeamId(2));
        game.session.state.player_mut(PlayerId(0)).gold = 500;
        connect_trade_partners(&mut game.session.state);

        // Positive Alliance GPT exceeding sender's available_gpt must be refused by WASM quote.
        let avail = legatum_core::diplomacy::available_gpt(&game.session.state, PlayerId(0));
        let over_gpt: Value = serde_json::from_str(
            &game
                .suggest_deal_gold_json(0, 2, "Alliance", avail + 5)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            over_gpt["acceptable"],
            Value::Bool(false),
            "Alliance quote with positive GPT above sender available_gpt ({avail}) must refuse: {over_gpt}"
        );

        // Make PlayerId(2) genuinely fail `treaty_cost.affordable` while staying baseline-solvent
        // (treasury=0, gpt==0, upkeep>=1): spawn Spearmen (1 GPT upkeep each) until P2's real core
        // GPT is 0, then explicitly assert the solvency and non-affordability preconditions.
        let spawn_free_spearman = |state: &mut legatum_core::GameState, owner: PlayerId| {
            let spot = (0..state.map.width)
                .flat_map(|x| {
                    (0..state.map.height).map(move |y| legatum_core::Hex::from_offset(x, y))
                })
                .find(|&h| {
                    state.map.get(h).is_some_and(|t| {
                        matches!(
                            t.terrain,
                            legatum_core::Terrain::Grassland | legatum_core::Terrain::Plains
                        )
                    }) && state.cities.values().all(|c| c.pos != h)
                        && state.units.values().all(|u| u.pos != h)
                })
                .expect("free land tile");
            legatum_core::game::spawn_unit(state, owner, legatum_core::UnitKind::Spearman, spot);
        };
        game.session.state.player_mut(PlayerId(2)).gold = 0;
        let mut guard = 0;
        while legatum_core::economy::player_income(&game.session.state, PlayerId(2))
            .gold
            .total
            > 0
        {
            guard += 1;
            assert!(guard < 64, "failed to bring P2 GPT to 0");
            spawn_free_spearman(&mut game.session.state, PlayerId(2));
        }
        let ai_view = legatum_core::ai_view(&game.session.state, PlayerId(2));
        let p2_cities = ai_view
            .cities
            .iter()
            .filter(|c| c.owner == PlayerId(2))
            .count();
        let upkeep = legatum_core::diplomacy::TreatyKind::Alliance.upkeep_for_cities(p2_cities);
        assert!(upkeep > 0, "P2 must have positive Alliance upkeep");
        assert!(
            ai_view
                .alliance_upkeep_waived_by(ai_view.team, TeamId(0))
                .is_none(),
            "P2 Alliance upkeep must not be waived"
        );
        assert_eq!(ai_view.economy.gold, 0);
        assert_eq!(ai_view.economy.gold_per_turn.total, 0);
        assert!(
            ai_view.economy.bankruptcy.is_none(),
            "P2 must be baseline-solvent and non-bankrupt"
        );
        assert!(
            ai_view.economy.gold + 20 * (ai_view.economy.gold_per_turn.total - upkeep).min(0) < 0,
            "P2 must fail ordinary 20-turn Alliance affordability so rescue path runs"
        );

        let connected_quote: Value =
            serde_json::from_str(&game.suggest_deal_gold_json(0, 2, "Alliance", 0).unwrap())
                .unwrap();
        assert_eq!(
            connected_quote["acceptable"],
            Value::Bool(true),
            "connected baseline-solvent AI must accept upfront upkeep rescue: {connected_quote}"
        );
        assert!(
            connected_quote["gold"].as_i64().unwrap() >= i64::from(20 * upkeep),
            "quoted upfront Gold must cover at least 20 * upkeep ({}): {connected_quote}",
            20 * upkeep
        );

        // Mixed-team paid Alliance: Rome + Inca on Team 0 proposing to cash-tight Athens (P2)
        // gives Rome the rescue quote and refuses Inca.
        let mut mixed_setup = GameSetup::standard(19, [Faction::Rome, Faction::Inca]);
        mixed_setup.deals = true;
        mixed_setup.players[0].team = TeamId(0);
        mixed_setup.players[1].team = TeamId(0);
        mixed_setup.players[2].faction = Faction::Athens;
        mixed_setup.players[2].team = TeamId(1);
        let mut mixed =
            Game::from_setup_json(&json::setup_to_value(&mixed_setup).to_string()).unwrap();
        mixed.session.state.turn = 20;
        mixed
            .session
            .state
            .diplomacy
            .as_mut()
            .unwrap()
            .meet(TeamId(0), TeamId(1));
        mixed.session.state.player_mut(PlayerId(0)).gold = 500;
        mixed.session.state.player_mut(PlayerId(2)).gold = 0;
        connect_trade_partners(&mut mixed.session.state);
        while legatum_core::economy::player_income(&mixed.session.state, PlayerId(2))
            .gold
            .total
            > 0
        {
            spawn_free_spearman(&mut mixed.session.state, PlayerId(2));
        }
        let mixed_ai_view = legatum_core::ai_view(&mixed.session.state, PlayerId(2));
        let mixed_upkeep = legatum_core::diplomacy::TreatyKind::Alliance.upkeep_for_cities(
            mixed_ai_view
                .cities
                .iter()
                .filter(|c| c.owner == PlayerId(2))
                .count(),
        );
        assert_eq!(mixed_ai_view.economy.gold, 0);
        assert_eq!(mixed_ai_view.economy.gold_per_turn.total, 0);
        assert!(mixed_ai_view.economy.gold + 20 * (-mixed_upkeep) < 0);
        let rome_ally: Value =
            serde_json::from_str(&mixed.suggest_deal_gold_json(0, 2, "Alliance", 0).unwrap())
                .unwrap();
        assert_eq!(
            rome_ally["acceptable"],
            Value::Bool(true),
            "Rome on a mixed team with Inca must still get paid Alliance rescue: {rome_ally}"
        );
        assert!(rome_ally["gold"].as_i64().unwrap() >= i64::from(20 * mixed_upkeep));
        let inca_ally: Value =
            serde_json::from_str(&mixed.suggest_deal_gold_json(1, 2, "Alliance", 0).unwrap())
                .unwrap();
        assert_eq!(
            inca_ally["acceptable"],
            Value::Bool(false),
            "Inca proposer on a mixed team must be refused paid Alliance rescue: {inca_ally}"
        );

        // Removing roads breaks the commercial route: paid Alliance rescue must now refuse.
        for tile in &mut game.session.state.map.tiles {
            tile.road = 0;
        }
        let disconnected_quote: Value =
            serde_json::from_str(&game.suggest_deal_gold_json(0, 2, "Alliance", 0).unwrap())
                .unwrap();
        assert_eq!(
            disconnected_quote["acceptable"],
            Value::Bool(false),
            "disconnected baseline-solvent AI must refuse paid Alliance rescue: {disconnected_quote}"
        );
    }

    #[test]
    fn legacy_plain_and_experimental_hard_saves_and_tapes_load_and_replay() {
        use std::collections::BTreeMap;
        // Setups from before #1022: plain Hard (no `experimental` key) and opt-in Hard
        // (`"experimental":true`). The pins change with the rules and the AI. Replay and save/load must agree on each hash.
        for (legacy_experimental, pinned_initial, pinned_turn3) in [
            (
                false,
                6_198_084_797_893_933_255u64,
                3_194_386_163_850_731_353u64,
            ),
            (
                true,
                18_361_335_800_755_505_883u64,
                13_737_451_225_492_581_653u64,
            ),
        ] {
            let mut setup = GameSetup::all_ai(7_100_010);
            setup.players.truncate(2);
            (setup.width, setup.height) = (40, 26);
            for p in &mut setup.players {
                p.difficulty = legatum_core::AiDifficulty::Hard;
                p.experimental = legacy_experimental;
            }
            let setup_json = serde_json::to_string(&setup).unwrap();
            assert_eq!(
                setup_json.contains("\"experimental\":true"),
                legacy_experimental
            );
            let parsed: GameSetup = serde_json::from_str(&setup_json).unwrap();
            assert_eq!(parsed, setup);

            // Record three turns with plain ScriptedBrain Hard for both setups.
            let mut legacy_state = legatum_core::new_game(&parsed);
            let initial_hash = legacy_state.hash();
            assert_eq!(
                initial_hash, pinned_initial,
                "initial_hash must match its pin (experimental={legacy_experimental})"
            );
            let mut legacy_brains: BTreeMap<_, Box<dyn legatum_ai::Brain>> = legacy_state
                .players
                .iter()
                .map(|p| {
                    let seed = session::brain_seed(parsed.seed, p.id);
                    let b: Box<dyn legatum_ai::Brain> =
                        Box::new(legatum_ai::ScriptedBrain::with_difficulty(
                            p.faction,
                            seed,
                            p.id,
                            legatum_core::AiDifficulty::Hard,
                        ));
                    (p.id, b)
                })
                .collect();
            let mut tape = crate::tape::Tape {
                version: crate::tape::TAPE_VERSION,
                setup: parsed.clone(),
                initial_hash,
                turns: Vec::new(),
            };
            for _ in 0..3 {
                let turn = legacy_state.turn;
                let orders: session::OrderMap = legacy_brains
                    .iter_mut()
                    .map(|(&pid, b)| {
                        let view = legatum_core::player_view(&legacy_state, pid);
                        (pid, b.orders(&view))
                    })
                    .collect();
                legacy_state = legatum_core::resolve_turn(&legacy_state, &orders).0;
                tape.turns.push(crate::tape::TapeTurn {
                    turn,
                    orders,
                    hash: legacy_state.hash().to_string(),
                });
            }
            assert_eq!(
                legacy_state.hash(),
                pinned_turn3,
                "turn-3 hash must match the current gameplay pin (experimental={legacy_experimental})"
            );

            // Recorded turns replay bit-identically with matching initial_hash.
            let tape_json = tape.to_json();
            let round_tripped = crate::tape::Tape::from_json(&tape_json).unwrap();
            let replayed = crate::tape::replay_checked(&round_tripped).unwrap();
            assert!(replayed.first_mismatch(&round_tripped).is_none());
            assert_eq!(replayed.initial_hash, pinned_initial);
            assert_eq!(replayed.hashes.last().copied(), Some(pinned_turn3));

            // Loading the turn-three save preserves its exact state hash and continues live play
            // under the promoted Hard AI.
            let saved = json::state_to_json(&legacy_state);
            let mut reloaded = Game::from_save_json(&saved).unwrap();
            assert_eq!(reloaded.session.state.hash(), pinned_turn3);
            let next_orders = reloaded.session.ai_orders();
            reloaded.session.step(&next_orders);
            assert_eq!(reloaded.session.state.turn, legacy_state.turn + 1);
        }
    }

    #[test]
    fn view_json_exposes_a_locked_building_predecessor() {
        use legatum_core::TechId;

        let setup = GameSetup::standard(7, [Faction::Switzerland, Faction::Byzantium]);
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        // Masonry lets the empire build Walls, so the upgrade is listed with Walls as its
        // missing predecessor (before Masonry it is not listed at all).
        game.session.state.players[0].techs.insert(TechId::Masonry);
        game.session.state.players[0].techs.insert(TechId::Chivalry);
        game.invalidate_view();

        let view: Value = serde_json::from_str(&game.view_json(0).unwrap()).unwrap();
        let unavailable = view["cities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|city| city["owner"] == 0 && !city["detail"].is_null())
            .unwrap()["detail"]["unavailable"]
            .as_array()
            .unwrap();
        let upgrade = unavailable
            .iter()
            .find(|entry| entry["item"]["building"] == "UpgradeWalls")
            .unwrap();
        assert_eq!(upgrade["prerequisite_building"], "Walls");
    }

    /// A missions game whose first human city has Automate on and a mission that has only its
    /// project left to run, begun last turn.
    fn automated_mission_city() -> (Game, legatum_core::CityId, Order, u32) {
        use legatum_core::missions::{Deed, Site, Slot};
        let (faction, slot, turns) = Faction::ALL
            .into_iter()
            .filter(|f| *f != Faction::Egypt)
            .flat_map(|f| Slot::all().map(move |s| (f, s)))
            .find_map(|(f, s)| {
                let deeds = s.mission(f).deeds;
                let turns = deeds.iter().find_map(|d| match d {
                    Deed::Work(_, n) => Some(*n),
                    _ => None,
                })?;
                // Everything but the buildings and the project happens without the city's work.
                let simple = s.mission(f).site.iter().all(|x| *x == Site::Capital)
                    && deeds.iter().all(|d| {
                        matches!(
                            d,
                            Deed::Build(_) | Deed::Work(..) | Deed::Grow(_) | Deed::Treasury(_)
                        )
                    });
                simple.then_some((f, s, turns))
            })
            .expect("a capital's mission with a project");
        let rival = Faction::ALL.into_iter().find(|f| *f != faction).unwrap();
        let setup = GameSetup::standard(7, [faction, rival]);
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        let state = &mut game.session.state;
        let me = legatum_core::PlayerId(0);
        if !state.cities.values().any(|c| c.owner == me) {
            let unit = state
                .units
                .values()
                .find(|u| u.owner == me && u.kind == legatum_core::UnitKind::Settler)
                .unwrap()
                .id;
            *state = legatum_core::resolve_turn(
                state,
                &std::collections::BTreeMap::from([(me, vec![Order::FoundCity { unit }])]),
            )
            .0;
        }
        let city = state.cities.values().find(|c| c.owner == me).unwrap().id;
        state.world_age = state.world_age.max(slot.age());
        state.players[0].techs.extend(
            legatum_core::TechId::ALL
                .into_iter()
                .filter(|t| legatum_core::data::era_index(*t) <= slot.age()),
        );
        state.players[0].gold = 500;
        for s in Slot::all().filter(|s| s.chapter < slot.chapter) {
            // An earlier mission done opens the later Age's.
            state.players[0].missions.insert(
                s.key(),
                serde_json::from_value(serde_json::json!({
                    "city": city, "city_name": "Home", "started": 0, "base_population": 1,
                    "done": 1, "scoring": true, "counts": [0, 0, 0, 0]
                }))
                .unwrap(),
            );
        }
        let c = state.cities.get_mut(&city).unwrap();
        c.population = 6;
        c.food_stored = 50;
        c.producing = None;
        c.production_queue.clear();
        c.build_automation = Some(legatum_core::CityBuildFocus::Economy);
        for deed in slot.mission(faction).deeds {
            if let Deed::Build(target) = deed {
                let mut next = Some(*target);
                while let Some(b) = next {
                    c.buildings.insert(b);
                    next = legatum_core::data::building_predecessor(b);
                }
            }
        }
        let begin = Order::PursueMission {
            chapter: slot.chapter,
            route: slot.route,
            city: Some(city),
        };
        game.invalidate_view();
        (game, city, begin, turns)
    }

    /// The orders Ready sends for the human: `orders`, then what Automate adds.
    fn ready(game: &mut Game, orders: &[Order]) -> Vec<Order> {
        game.invalidate_view();
        let view = game.view_json(0).unwrap();
        let plan: CityAutomationPlan = serde_json::from_str(
            &city_automation_orders_json(&view, &to_json(&orders).unwrap()).unwrap(),
        )
        .unwrap();
        let sent: Vec<Order> = orders.iter().cloned().chain(plan.orders.clone()).collect();
        game.session.state = legatum_core::resolve_turn(
            &game.session.state,
            &std::collections::BTreeMap::from([(legatum_core::PlayerId(0), sent)]),
        )
        .0;
        plan.orders
    }

    fn sets_production(orders: &[Order], city: legatum_core::CityId) -> bool {
        orders.iter().any(|o| {
            matches!(o, Order::SetProduction { city: id, .. }
                | Order::SetProductionQueue { city: id, .. } if *id == city)
        })
    }

    /// Automate used to replace a mission's project each Ready, so the mission never finished.
    #[test]
    fn a_mission_works_ahead_of_automate_and_gives_the_city_back() {
        use legatum_core::ProductionItem;
        let (mut game, city, begin, turns) = automated_mission_city();
        // From the turn it begins, in the same Ready.
        assert!(!sets_production(&ready(&mut game, &[begin]), city));
        let mut worked = 1;
        while matches!(
            game.session.state.cities[&city].producing,
            Some(ProductionItem::Project { .. })
        ) && worked <= turns + 1
        {
            assert!(!sets_production(&ready(&mut game, &[]), city));
            worked += 1;
        }
        assert_eq!(worked, turns, "the project ran for its turns and no longer");
        assert!(
            sets_production(&ready(&mut game, &[]), city),
            "Automate again"
        );
    }

    /// A project Automate chose gives way when the mission has work again; one the player picked
    /// runs until the player changes it.
    #[test]
    fn a_mission_takes_over_from_automates_project_and_not_from_the_players() {
        use legatum_core::{IndustryProject, ProductionItem};
        for by_hand in [false, true] {
            let (mut game, city, begin, _) = automated_mission_city();
            ready(&mut game, &[begin]);
            let work = game.session.state.cities[&city].producing;
            let gold = ProductionItem::Project {
                project: IndustryProject::Gold,
            };
            assert_ne!(work, Some(gold));
            let c = game.session.state.cities.get_mut(&city).unwrap();
            c.producing = Some(gold);
            c.last_auto_pick = (!by_hand).then_some(gold);
            let plan = ready(&mut game, &[]);
            assert_eq!(sets_production(&plan, city), !by_hand);
            assert_eq!(
                game.session.state.cities[&city].producing,
                if by_hand { Some(gold) } else { work }
            );
        }
    }

    /// Automate replaces only a project it chose itself (#4156).
    #[test]
    fn automate_leaves_a_project_the_player_picked() {
        use legatum_core::{IndustryProject, ProductionItem};
        for by_hand in [false, true] {
            let (mut game, city, _, _) = automated_mission_city();
            let gold = ProductionItem::Project {
                project: IndustryProject::Gold,
            };
            let c = game.session.state.cities.get_mut(&city).unwrap();
            c.producing = Some(gold);
            c.last_auto_pick = (!by_hand).then_some(gold);
            assert_eq!(sets_production(&ready(&mut game, &[]), city), !by_hand);
        }
        // Turning Automate on hands over whatever project is running.
        let (mut game, city, _, _) = automated_mission_city();
        let c = game.session.state.cities.get_mut(&city).unwrap();
        c.producing = Some(ProductionItem::Project {
            project: IndustryProject::Gold,
        });
        c.build_automation = None;
        let on = Order::SetCityAutomation {
            city,
            focus: Some(legatum_core::CityBuildFocus::Economy),
            picked: None,
        };
        assert!(sets_production(&ready(&mut game, &[on]), city));
    }

    #[test]
    fn delegated_city_automation_orders_respect_player_queue_and_save_round_trip() {
        use legatum_core::{CityBuildFocus, ProductionItem, UnitKind};
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let mut game = Game::from_setup_json(&setup).unwrap();
        let first: legatum_core::PlayerView =
            serde_json::from_str(&game.view_json(0).unwrap()).unwrap();
        let city = game
            .session
            .state
            .cities
            .values()
            .find(|c| c.owner == first.me)
            .unwrap()
            .id;
        let state_city = game.session.state.cities.get_mut(&city).unwrap();
        state_city.producing = None;
        state_city.production_queue.clear();
        state_city.build_automation = Some(CityBuildFocus::Economy);
        game.invalidate_view();
        let view = game.view_json(0).unwrap();
        let planned = city_automation_orders_json(&view, "[]").unwrap();
        let plan: CityAutomationPlan = serde_json::from_str(&planned).unwrap();
        let orders = &plan.orders;
        assert!(plan.unchosen_cities.is_empty());
        assert!(
            orders
                .iter()
                .any(|o| matches!(o, Order::SetProduction { city: id, .. } if *id == city))
        );
        assert!(!orders.iter().any(|o| matches!(o, Order::BuyItem { .. })));
        assert_eq!(planned, city_automation_orders_json(&view, "[]").unwrap());
        let rival_view: legatum_core::PlayerView =
            serde_json::from_str(&game.view_json(1).unwrap()).unwrap();
        assert!(
            rival_view
                .cities
                .iter()
                .all(|c| c.id != city || c.detail.is_none())
        );
        assert_eq!(
            city_automation_orders_json(&game.view_json(1).unwrap(), "[]").unwrap(),
            r#"{"orders":[],"unchosen_cities":[]}"#
        );
        let manual = vec![Order::SetProductionQueue {
            city,
            queue: vec![ProductionItem::Unit {
                unit: UnitKind::Scout,
            }],
        }];
        assert_eq!(
            city_automation_orders_json(&view, &to_json(&manual).unwrap()).unwrap(),
            r#"{"orders":[],"unchosen_cities":[]}"#
        );
        game.session
            .state
            .cities
            .get_mut(&city)
            .unwrap()
            .production_queue = vec![ProductionItem::Unit {
            unit: UnitKind::Scout,
        }];
        game.invalidate_view();
        assert_eq!(
            city_automation_orders_json(&game.view_json(0).unwrap(), "[]").unwrap(),
            r#"{"orders":[],"unchosen_cities":[]}"#
        );
        game.session
            .state
            .cities
            .get_mut(&city)
            .unwrap()
            .production_queue
            .clear();
        let current = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let cost = legatum_core::economy::city_production_cost(
            &game.session.state,
            &game.session.state.cities[&city],
            current,
        );
        let state_city = game.session.state.cities.get_mut(&city).unwrap();
        state_city.producing = Some(current);
        state_city.production_stored = cost - 1;
        game.invalidate_view();
        let finishing = game.view_json(0).unwrap();
        let finishing_plan: CityAutomationPlan =
            serde_json::from_str(&city_automation_orders_json(&finishing, "[]").unwrap()).unwrap();
        assert!(finishing_plan.orders.iter().any(|o| matches!(o, Order::SetProductionQueue { city: id, queue } if *id == city && queue.first() == Some(&current) && queue.len() == 2)));

        // Save through a real turn: direct test mutations above intentionally leave the
        // replay archive unchanged, and archived games correctly reject that mismatch.
        let mut saved_game = Game::from_setup_json(&setup).unwrap();
        let saved_city = saved_game
            .session
            .state
            .cities
            .values()
            .find(|c| c.owner == first.me)
            .unwrap()
            .id;
        saved_game
            .end_turn_json(&format!(
                r#"{{"0":[{{"type":"SetCityAutomation","city":{},"focus":"Balanced"}}]}}"#,
                saved_city.0
            ))
            .unwrap();
        let saved = saved_game.save_json();
        let reloaded = Game::from_save_json(&saved).unwrap();
        let reloaded_view: legatum_core::PlayerView =
            serde_json::from_str(&reloaded.view_json(0).unwrap()).unwrap();
        assert_eq!(
            reloaded_view
                .cities
                .iter()
                .find(|c| c.id == saved_city)
                .unwrap()
                .detail
                .as_ref()
                .unwrap()
                .build_automation,
            Some(CityBuildFocus::Economy)
        );
        // A missing field in an older city record is off by default.
        let mut old = serde_json::to_value(&reloaded.session.state.cities[&saved_city]).unwrap();
        old.as_object_mut().unwrap().remove("build_automation");
        let legacy: legatum_core::state::City = serde_json::from_value(old).unwrap();
        assert_eq!(legacy.build_automation, None);
    }

    #[test]
    fn saved_legacy_city_focuses_delegate_economics_without_training_units() {
        use legatum_core::{CityBuildFocus, ProductionItem};
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let game = Game::from_setup_json(&setup).unwrap();
        let mut view: legatum_core::PlayerView =
            serde_json::from_str(&game.view_json(0).unwrap()).unwrap();
        let id = view.cities.iter().find(|c| c.owner == view.me).unwrap().id;
        for focus in [
            CityBuildFocus::Military,
            CityBuildFocus::Gold,
            CityBuildFocus::Science,
            CityBuildFocus::Food,
        ] {
            let detail = view
                .cities
                .iter_mut()
                .find(|c| c.id == id)
                .unwrap()
                .detail
                .as_mut()
                .unwrap();
            detail.producing = None;
            detail.production_queue.clear();
            detail.build_automation = Some(focus);
            let plan: CityAutomationPlan = serde_json::from_str(
                &city_automation_orders_json(&to_json(&view).unwrap(), "[]").unwrap(),
            )
            .unwrap();
            assert!(plan.unchosen_cities.is_empty());
            assert!(plan.orders.iter().any(|o| matches!(
                o,
                Order::SetCityAutomation {
                    focus: Some(CityBuildFocus::Economy),
                    ..
                }
            )));
            assert!(!plan.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    item: ProductionItem::Unit { .. },
                    ..
                } | Order::BuyItem { .. }
            )));
        }
    }

    #[test]
    fn delegated_city_with_every_option_excluded_asks_for_a_manual_choice() {
        use legatum_core::{CityBuildFocus, UnitKind};
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let game = Game::from_setup_json(&setup).unwrap();
        let mut view: legatum_core::PlayerView =
            serde_json::from_str(&game.view_json(0).unwrap()).unwrap();
        let city = view.cities.iter_mut().find(|c| c.owner == view.me).unwrap();
        let id = city.id;
        let detail = city.detail.as_mut().unwrap();
        detail.producing = None;
        detail.production_queue.clear();
        detail.build_automation = Some(CityBuildFocus::Science);
        detail.options.retain(|o| {
            matches!(
                o.item,
                legatum_core::ProductionItem::Unit {
                    unit: UnitKind::Spearman
                }
            )
        });
        assert_eq!(detail.options.len(), 1); // Science excludes this build, but the player can choose it.
        let json = to_json(&view).unwrap();
        let plan: CityAutomationPlan =
            serde_json::from_str(&city_automation_orders_json(&json, "[]").unwrap()).unwrap();
        assert_eq!(plan.unchosen_cities, vec![id]);
        assert!(plan.orders.is_empty());
        let manual = vec![Order::SetProduction {
            city: id,
            item: legatum_core::ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        }];
        let manual_plan: CityAutomationPlan = serde_json::from_str(
            &city_automation_orders_json(&json, &to_json(&manual).unwrap()).unwrap(),
        )
        .unwrap();
        assert!(manual_plan.unchosen_cities.is_empty());
    }

    #[test]
    fn a_city_frozen_by_the_occupation_lock_is_never_an_unchosen_city() {
        use legatum_core::{CityBuildFocus, UnitKind};
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let game = Game::from_setup_json(&setup).unwrap();
        let mut view: legatum_core::PlayerView =
            serde_json::from_str(&game.view_json(0).unwrap()).unwrap();
        let city = view.cities.iter_mut().find(|c| c.owner == view.me).unwrap();
        let id = city.id;
        let detail = city.detail.as_mut().unwrap();
        detail.producing = None;
        detail.production_queue.clear();
        detail.build_automation = Some(CityBuildFocus::Science);
        detail.options.retain(|o| {
            matches!(
                o.item,
                legatum_core::ProductionItem::Unit {
                    unit: UnitKind::Spearman
                }
            )
        });
        let json = to_json(&view).unwrap();
        let plan: CityAutomationPlan =
            serde_json::from_str(&city_automation_orders_json(&json, "[]").unwrap()).unwrap();
        assert_eq!(plan.unchosen_cities, vec![id]);
        let city = view.cities.iter_mut().find(|c| c.id == id).unwrap();
        city.occupation_lock = Some(legatum_core::PlayerId(1));
        let frozen: CityAutomationPlan = serde_json::from_str(
            &city_automation_orders_json(&to_json(&view).unwrap(), "[]").unwrap(),
        )
        .unwrap();
        assert!(frozen.unchosen_cities.is_empty());
        assert!(frozen.orders.is_empty());
    }

    #[test]
    fn standard_setup_rejects_bad_input() {
        assert!(standard_setup_json("-1", "India", "India", "a", "b").is_err());
        assert!(standard_setup_json("1", "Elves", "India", "a", "b").is_err());
    }

    #[test]
    fn malformed_local_setups_return_errors() {
        let base: Value = serde_json::from_str(
            &standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap(),
        )
        .unwrap();
        for (name, mutate) in [
            (
                "negative width",
                Box::new(|v: &mut Value| v["width"] = (-1).into()) as Box<dyn Fn(&mut Value)>,
            ),
            (
                "huge width",
                Box::new(|v: &mut Value| v["width"] = i32::MAX.into()),
            ),
            (
                "no players",
                Box::new(|v: &mut Value| v["players"] = Value::Array(vec![])),
            ),
            (
                "too many players",
                Box::new(|v: &mut Value| {
                    let players = v["players"].as_array_mut().unwrap();
                    while players.len() <= 8 {
                        players.push(players[0].clone());
                    }
                }),
            ),
            (
                "reserved team",
                Box::new(|v: &mut Value| v["players"][0]["team"] = 255.into()),
            ),
            (
                "impossible starts",
                Box::new(|v: &mut Value| {
                    v["width"] = 8.into();
                    v["height"] = 8.into();
                }),
            ),
            (
                "exhausted turn limit",
                Box::new(|v: &mut Value| v["turn_limit"] = u32::MAX.into()),
            ),
        ] {
            let mut value = base.clone();
            mutate(&mut value);
            assert!(Game::from_setup_json(&value.to_string()).is_err(), "{name}");
        }
    }

    #[test]
    fn malformed_local_saves_return_errors_before_session_construction() {
        let state = legatum_core::new_game(&GameSetup::all_ai(7));
        let base: Value = serde_json::from_str(&json::state_to_json(&state)).unwrap();
        for (name, mutate) in [
            (
                "short map",
                Box::new(|v: &mut Value| {
                    v["map"]["tiles"].as_array_mut().unwrap().pop();
                }) as Box<dyn Fn(&mut Value)>,
            ),
            (
                "player id",
                Box::new(|v: &mut Value| v["players"][0]["id"] = 200.into()),
            ),
            (
                "explored storage",
                Box::new(|v: &mut Value| {
                    v["players"][0]["explored"]["words"]
                        .as_array_mut()
                        .unwrap()
                        .pop();
                }),
            ),
            (
                "unit owner",
                Box::new(|v: &mut Value| {
                    let units = v["units"].as_object_mut().unwrap();
                    units.values_mut().next().unwrap()["owner"] = 200.into();
                }),
            ),
            (
                "tile owner",
                Box::new(|v: &mut Value| v["map"]["tiles"][0]["owner"] = 200.into()),
            ),
            (
                "missing city",
                Box::new(|v: &mut Value| v["map"]["tiles"][0]["city"] = 123.into()),
            ),
            (
                "exhausted turn",
                Box::new(|v: &mut Value| v["turn"] = u32::MAX.into()),
            ),
            (
                "near exhausted turn",
                Box::new(|v: &mut Value| {
                    v["turn"] = (u32::MAX - legatum_core::validation::COUNTER_HEADROOM).into()
                }),
            ),
            (
                "exhausted unit ids",
                Box::new(|v: &mut Value| v["next_unit_id"] = u32::MAX.into()),
            ),
            (
                "exhausted city ids",
                Box::new(|v: &mut Value| v["next_city_id"] = u32::MAX.into()),
            ),
        ] {
            let mut value = base.clone();
            mutate(&mut value);
            assert!(Game::from_save_json(&value.to_string()).is_err(), "{name}");
        }
    }

    #[test]
    fn malformed_tape_setup_returns_error() {
        let mut setup: Value = serde_json::from_str(
            &standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap(),
        )
        .unwrap();
        setup["width"] = 8.into();
        setup["height"] = 8.into();
        let tape = serde_json::json!({
            "version": tape::TAPE_VERSION,
            "setup": setup,
            "initial_hash": "0",
            "turns": [],
        });
        assert!(replay_tape_json(&tape.to_string()).is_err());
    }

    #[test]
    fn guard_turns_panics_into_errors() {
        let r: Result<(), String> = guard(|| panic!("boom"));
        assert_eq!(r.unwrap_err(), "internal error: boom");
    }

    #[test]
    fn replay_rejects_garbage() {
        assert!(replay_tape_json("{}").is_err());
        assert!(replay_tape_json("not json").is_err());
    }

    #[test]
    fn cached_hash_matches_state_after_turn_save_load() {
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let mut game = Game::from_setup_json(&setup).unwrap();
        assert_eq!(game.hash(), game.session.state.hash().to_string());
        let report: Value = serde_json::from_str(&game.end_turn_json("{}").unwrap()).unwrap();
        assert_eq!(report["hash"], Value::String(game.hash()));
        assert_eq!(game.hash(), game.session.state.hash().to_string());
        let save = game.save_json();
        assert_eq!(game.hash(), game.session.state.hash().to_string());
        let loaded = Game::from_save_json(&save).unwrap();
        assert_eq!(loaded.hash(), loaded.session.state.hash().to_string());
    }

    #[test]
    fn cached_view_is_byte_identical_and_invalidated_by_mutation() {
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let mut game = Game::from_setup_json(&setup).unwrap();
        let fresh = |game: &Game| to_json(&player_view(&game.session.state, PlayerId(0))).unwrap();
        assert_eq!(game.view_json(0).unwrap(), fresh(&game));
        game.end_turn_json("{}").unwrap();
        assert_eq!(
            game.view_cache.borrow().as_ref().unwrap().player,
            PlayerId(0)
        );
        assert_eq!(game.view_json(0).unwrap(), fresh(&game));
        assert_eq!(game.view_json(0).unwrap(), fresh(&game));
        game.view_json(1).unwrap();
        assert_eq!(game.view_json(0).unwrap(), fresh(&game));
        game.fork_archive();
        assert!(game.view_cache.borrow().is_none());
        assert_eq!(game.view_json(0).unwrap(), fresh(&game));
    }

    #[test]
    fn city_fire_is_bound_to_the_resolved_seat_and_turn() {
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let mut game = Game::from_setup_json(&setup).unwrap();
        let snapshot = |g: &Game, p| {
            serde_json::from_str::<Value>(&g.player_city_fire_snapshot_json(p).unwrap()).unwrap()
        };
        game.view_json(0).unwrap();
        assert!(snapshot(&game, 0).is_null());
        game.end_turn_json("{}").unwrap();
        let hash = game.hash();
        let view = player_view(&game.session.state, PlayerId(0));
        assert_eq!(game.view_json(0).unwrap(), to_json(&view).unwrap());
        let batch = snapshot(&game, 0);
        assert_eq!(batch["player"], 0);
        assert_eq!(batch["turn"], view.turn);
        assert!(batch["shots"].is_array());
        assert!(snapshot(&game, 1).is_null());
        assert!(game.player_city_fire_snapshot_json(255).is_err());
        assert_eq!(game.hash(), hash);
        game.view_json(1).unwrap();
        assert!(snapshot(&game, 0).is_null());
        game.end_turn_json("{}").unwrap();
        assert_ne!(snapshot(&game, 0)["turn"], batch["turn"]);
        game.fork_archive();
        assert!(snapshot(&game, 0).is_null());
    }

    /// The answers sent with a turn are the ones the engine gives when it is asked about each unit.
    #[test]
    fn city_fire_sent_with_a_turn_is_what_the_engine_answers() {
        use legatum_core::{
            TeamId, Terrain, UnitKind, game::spawn_unit, rules::cities::found_city,
        };
        let mut setup = GameSetup::all_ai(700001);
        setup.players.truncate(2);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
            p.is_human = true;
        }
        let mut game = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
        let s = &mut game.session.state;
        s.units.clear();
        s.cities.clear();
        for t in &mut s.map.tiles {
            t.terrain = Terrain::Grassland;
            t.owner = None;
            t.city = None;
            t.ruin = false;
        }
        // An empire without a city is out of the game, so each has one.
        let [_, city] = [(0, 24), (1, 10)].map(|(player, c)| {
            let settler = spawn_unit(
                s,
                PlayerId(player),
                UnitKind::Settler,
                Hex::from_offset(c, 5),
            );
            found_city(s, settler, &mut Vec::new()).unwrap()
        });
        s.cities.get_mut(&city).unwrap().walls_level = 1;
        // Hurt, so the city picks it; whole and in range; out of range.
        let [hurt, near, far] = [8, 12, 15]
            .map(|c| spawn_unit(s, PlayerId(0), UnitKind::Spearman, Hex::from_offset(c, 5)));
        s.units.get_mut(&hurt).unwrap().hp = 80;
        let d = s.diplomacy.as_mut().unwrap();
        d.meet(TeamId(0), TeamId(1));
        let relation = d
            .relations
            .iter_mut()
            .find(|r| r.between(TeamId(0), TeamId(1)));
        relation.unwrap().state = legatum_core::diplomacy::RelationState::War;
        legatum_core::visibility::update_explored(s);
        game.invalidate_view();
        // The answers are made when a turn resolves.
        game.end_turn_json(r#"{"0": [], "1": []}"#).unwrap();
        let sent: Value =
            serde_json::from_str(&game.player_city_fire_snapshot_json(0).unwrap()).unwrap();
        let asked = |unit: UnitId| -> Vec<Value> {
            serde_json::from_str(&game.player_city_fire_on_unit_json(0, unit.0).unwrap()).unwrap()
        };
        for unit in [hurt, near, far] {
            let shots = sent["shots"].as_array().unwrap().iter();
            let of_unit: Vec<_> = shots
                .filter(|s| s["unit"] == unit.0)
                .map(|s| serde_json::json!({"city": s["city"], "damage": s["damage"]}))
                .collect();
            assert_eq!(of_unit, asked(unit), "{unit:?}");
        }
        let hit = asked(hurt);
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0]["city"], city.0);
        assert!(hit[0]["damage"].as_i64().unwrap() > 0);
        assert!(asked(near).is_empty() && asked(far).is_empty());
    }

    #[test]
    fn forecast_view_is_reused_until_the_state_changes() {
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let mut game = Game::from_setup_json(&setup).unwrap();
        let first = game.forecast_view(PlayerId(0));
        assert!(Rc::ptr_eq(&first, &game.forecast_view(PlayerId(0))));
        assert!(!Rc::ptr_eq(&first, &game.forecast_view(PlayerId(1))));
        game.end_turn_json("{}").unwrap();
        let after = game.forecast_view(PlayerId(0));
        assert_eq!(
            to_json(&*after).unwrap(),
            to_json(&player_view(&game.session.state, PlayerId(0))).unwrap()
        );
        assert_ne!(to_json(&*first).unwrap(), to_json(&*after).unwrap());
    }

    /// #2099: a War declared this turn opens the battle preview. The forecast projects the
    /// queued declaration (`pending_wars_json`), as resolution opens a surprise war first.
    #[test]
    fn a_war_declared_this_turn_is_forecast() {
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let mut game = Game::from_setup_json(&setup).unwrap();
        let state = &mut game.session.state;
        let mine = state
            .units
            .values()
            .find(|u| u.owner == PlayerId(0) && legatum_core::rules::is_military(u.kind))
            .unwrap()
            .clone();
        let rival = PlayerId(2);
        let their_team = state.player(rival).team;
        assert_ne!(their_team, state.player(PlayerId(0)).team);
        let next_to = mine.pos.neighbors()[0];
        legatum_core::game::spawn_unit(state, rival, legatum_core::UnitKind::Spearman, next_to);
        let my_team = state.player(PlayerId(0)).team;
        state.diplomacy.as_mut().unwrap().meet(my_team, their_team);
        legatum_core::visibility::update_explored(state);
        game.invalidate_view();
        let view = game.forecast_view(PlayerId(0));
        assert!(
            !view.at_war(PlayerId(0), rival),
            "the game starts at Peace with the rival"
        );
        let (q, r) = (next_to.q, next_to.r);
        let at_peace = game
            .forecast_json_with_promotions(0, mine.id.0, q, r, "Melee", None, None)
            .unwrap();
        assert_eq!(at_peace, "null", "no attack at Peace");
        let wars = format!("[{}]", their_team.0);
        let declared = game
            .forecast_json_with_promotions(0, mine.id.0, q, r, "Melee", None, Some(&wars))
            .unwrap();
        let f: Value = serde_json::from_str(&declared).unwrap();
        assert!(
            f["expected_damage_to_defender"].as_i64().unwrap() > 0,
            "{declared}"
        );
    }

    /// Lobby setups: solo on a small map with per-AI difficulty. Normal is omitted from JSON (old
    /// hashes unchanged), other difficulties survive save/load, and difficulty changes AI play.
    #[test]
    fn lobby_setup_with_difficulty() {
        let setup = |d: &str| {
            let mut v: Value = serde_json::from_str(
                &standard_setup_json("99", "India", "Byzantium", "A", "B").unwrap(),
            )
            .unwrap();
            v["width"] = Value::from(40);
            v["height"] = Value::from(26);
            let players = v["players"].as_array_mut().unwrap();
            players.truncate(4);
            players[1]["is_human"] = Value::from(false);
            players[1]["team"] = Value::from(7);
            for p in players.iter_mut().skip(1) {
                p["difficulty"] = Value::from(d);
            }
            v.to_string()
        };
        let normal = Game::from_setup_json(&setup("Normal")).unwrap();
        assert!(
            !json::state_to_json(&normal.session.state).contains("difficulty"),
            "Normal is not serialized in hashed state (archive metadata is explicit)"
        );
        let mut hashes = Vec::new();
        for d in ["Easy", "Normal", "Hard"] {
            let mut g = Game::from_setup_json(&setup(d)).unwrap();
            assert_eq!(g.session.state.players.len(), 4);
            let view: Value = serde_json::from_str(&g.view_json(0).unwrap()).unwrap();
            for player in view["players"].as_array().unwrap().iter().skip(1) {
                if d == "Normal" {
                    assert!(player.get("difficulty").is_none());
                } else {
                    assert_eq!(player["difficulty"], d);
                }
            }
            for _ in 0..30 {
                g.end_turn_json("{}").unwrap();
            }
            let saved = g.save_json();
            if d != "Normal" {
                assert!(saved.contains(&format!("\"difficulty\":\"{d}\"")));
            }
            let mut g2 = Game::from_save_json(&saved).unwrap();
            assert_eq!(
                g.end_turn_json("{}").unwrap(),
                g2.end_turn_json("{}").unwrap()
            );
            hashes.push(g.session.state.hash());
        }
        assert_ne!(hashes[0], hashes[1], "Easy plays differently from Normal");
        assert_ne!(hashes[2], hashes[1], "Hard plays differently from Normal");
    }

    #[test]
    fn research_queue_json_round_trips_and_advances_after_load() {
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let mut g = Game::from_setup_json(&setup).unwrap();
        g.session.state.players[0].science_stored = 1000;
        g.session.history = None;
        let queue = r#"[{"type":"SetResearchQueue","techs":["BronzeWorking","Writing"]}]"#;
        assert_eq!(g.validate_json(0, queue).unwrap(), "[]");
        assert_ne!(
            g.validate_json(
                0,
                r#"[{"type":"SetResearchQueue","techs":["Mathematics"]}]"#
            )
            .unwrap(),
            "[]"
        );
        g.end_turn_json(&format!(r#"{{"0":{queue}}}"#)).unwrap();
        let view: Value = serde_json::from_str(&g.view_json(0).unwrap()).unwrap();
        assert_eq!(view["research"]["queue"], serde_json::json!(["Writing"]));
        let mut loaded = Game::from_save_json(&g.save_json()).unwrap();
        assert_eq!(
            g.end_turn_json("{}").unwrap(),
            loaded.end_turn_json("{}").unwrap()
        );
        let view: Value = serde_json::from_str(&loaded.view_json(0).unwrap()).unwrap();
        assert_eq!(view["research"]["queue"], serde_json::json!([]));
        assert!(view["research"]["current"].is_null());
    }

    #[test]
    fn research_tree_is_exposed_and_old_charter_saves_still_load() {
        let setup = standard_setup_json("7", "India", "Byzantium", "A", "B").unwrap();
        let g = Game::from_setup_json(&setup).unwrap();
        let view: Value = serde_json::from_str(&g.view_json(0).unwrap()).unwrap();
        let catalog = view["research"]["catalog"].as_array().unwrap();
        assert_eq!(catalog.len(), legatum_core::TechId::ALL.len());
        for tech in legatum_core::TechId::ALL {
            let id = serde_json::json!(tech);
            assert!(
                catalog.iter().any(|entry| entry["tech"] == id),
                "missing {id}"
            );
        }
        assert_eq!(view["research"]["unlocks"].as_array().unwrap().len(), 55);
        let unlocks = view["research"]["unlocks"].as_array().unwrap();
        let core = unlocks
            .iter()
            .find(|u| u["item"]["building"] == "ResearchLab")
            .unwrap();
        assert_eq!(core["predecessor"], "University");
        assert_eq!(core["min_population"], 8);
        assert_eq!(core["cost"], 360);
        assert_eq!(core["yields"]["science"], 6);
        let armor = unlocks
            .iter()
            .find(|u| u["item"]["unit"] == "Musketman")
            .unwrap();
        assert_eq!(armor["upgrade_from"], "Pikeman");
        assert_eq!(armor["upgrade_cost"], 116);
        assert_eq!(armor["unit_strength"], 35);
        let university = unlocks
            .iter()
            .find(|u| u["item"]["building"] == "University")
            .unwrap();
        assert_eq!(university["predecessor"], "Library");
        assert_eq!(university["min_population"], 5);
        assert_eq!(university["cost"], 240);
        // The Military Engineer retired with the Siege upgrade: it is no unit unlock.
        assert!(
            unlocks
                .iter()
                .all(|u| u["item"]["unit"] != "MilitaryEngineer")
        );
        let archer_upgrade: Vec<Order> =
            serde_json::from_str(r#"[{"type":"UpgradeUnit","unit":1}]"#).unwrap();
        assert!(matches!(archer_upgrade[0], Order::UpgradeUnit { .. }));

        // Saves from before charters were removed carry a "doctrine" field; it is ignored.
        let mut save: Value = serde_json::from_str(&g.save_json()).unwrap();
        save["players"][0]["doctrine"] = Value::from("FrontierCharter");
        let loaded = Game::from_save_json(&save.to_string()).unwrap();
        assert_eq!(loaded.session.state.hash(), g.session.state.hash());
        assert!(!loaded.save_json().contains("doctrine"));

        // The old order is gone, so its JSON is rejected rather than silently applied.
        let order = r#"[{"type":"ChooseDoctrine","doctrine":"FrontierCharter"}]"#;
        assert!(g.validate_json(0, order).is_err());
    }

    #[test]
    fn local_turn_events_are_filtered_independently_for_each_human_team() {
        use legatum_core::{
            TeamId, Terrain, UnitKind,
            game::{blank_game, spawn_unit},
            state::Map,
        };
        let mut setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
        setup.players.truncate(3);
        setup.players[1].team = TeamId(1);
        setup.players[2].team = TeamId(0);
        setup.players[2].is_human = true;
        let mut state = blank_game(&setup, Map::new(48, 32, Terrain::Grassland));
        let mut orders = OrderMap::new();
        for (i, pos) in [Hex::new(3, 3), Hex::new(25, 20), Hex::new(25, 3)]
            .into_iter()
            .enumerate()
        {
            let id = PlayerId(i as u8);
            let settler = spawn_unit(&mut state, id, UnitKind::Settler, pos);
            orders.insert(id, vec![Order::FoundCity { unit: settler }]);
        }
        legatum_core::visibility::update_explored(&mut state);
        let mut game = Game {
            session: Session::from_state(state, scripted),

            state_change: 0,
            view_cache: RefCell::new(None),
            forecast_view: RefCell::new(None),
            anonymized: RefCell::new(None),
        };
        let result: Value =
            serde_json::from_str(&game.end_turn_json(&to_json(&orders).unwrap()).unwrap()).unwrap();
        let foundations = |events: &Value| -> Vec<u64> {
            events
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["type"] == "CityFounded")
                .map(|e| e["owner"].as_u64().unwrap())
                .collect()
        };
        assert_eq!(foundations(&result["events"]), vec![0, 1, 2]);
        assert_eq!(foundations(&result["events_by_player"]["0"]), vec![0, 2]);
        assert_eq!(foundations(&result["events_by_player"]["1"]), vec![1]);
        assert_eq!(
            result["events_by_player"]["0"],
            result["events_by_player"]["2"]
        );
        for id in [0, 2] {
            let view = player_view(&game.session.state, PlayerId(id));
            assert!(!view.tile(Hex::new(25, 20)).unwrap().explored);
        }
    }

    #[test]
    fn wounded_archer_forecasts_match_melee_and_ranged_resolution() {
        use legatum_core::{
            BattleForecast, Event, TeamId, Terrain, UnitKind, combat, game::spawn_unit,
        };

        for mode in ["Melee", "Ranged"] {
            let mut setup = GameSetup::standard(7, [Faction::India, Faction::Byzantium]);
            setup.players.truncate(2);
            setup.players[1].team = TeamId(1);
            let mut g = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
            g.end_turn_json(r#"{"0":[{"type":"DeclareWar","against":1}]}"#)
                .unwrap();
            let state = &mut g.session.state;
            state.units.clear();
            for tile in &mut state.map.tiles {
                tile.terrain = Terrain::Grassland;
                tile.ruin = false;
            }
            let target = Hex::new(6, 5);
            let attacker = spawn_unit(state, PlayerId(0), UnitKind::Archer, Hex::new(5, 5));
            spawn_unit(state, PlayerId(1), UnitKind::Spearman, target);
            state.units.get_mut(&attacker).unwrap().hp = 20;
            legatum_core::visibility::update_explored(state);

            let forecast: BattleForecast = serde_json::from_str(
                &g.forecast_json(0, attacker.0, target.q, target.r, mode)
                    .unwrap(),
            )
            .unwrap();
            assert!(
                g.forecast_json(0, attacker.0, target.q, target.r, "Auto")
                    .is_err()
            );
            let ranged = mode == "Ranged";
            assert_eq!(forecast.ranged, ranged);
            assert_eq!(forecast.loss_chance, if ranged { 0 } else { 100 });
            assert_eq!(
                forecast.expected_damage_to_attacker,
                if ranged { 0 } else { 20 }
            );

            let order = if ranged {
                Order::RangedAttack {
                    unit: attacker,
                    target,
                }
            } else {
                Order::MoveUnit {
                    unit: attacker,
                    to: target,
                }
            };
            let orders = serde_json::json!({"0": [order]}).to_string();
            let result: Value = serde_json::from_str(&g.end_turn_json(&orders).unwrap()).unwrap();
            let events: Vec<Event> = serde_json::from_value(result["events"].clone()).unwrap();
            let battle = events
                .iter()
                .find(|e| matches!(e, Event::Battle { .. }))
                .unwrap();
            let Event::Battle {
                attacker_strength,
                defender_strength,
                attacker_roll,
                defender_roll,
                damage_to_attacker,
                damage_to_defender,
                attacker_hp_after,
                ranged: actual_ranged,
                ..
            } = battle
            else {
                unreachable!()
            };
            assert_eq!(*actual_ranged, ranged);
            assert_eq!(attacker_strength, &forecast.attacker_strength);
            assert_eq!(defender_strength, &forecast.defender_strength);
            let a = attacker_strength.total;
            let d = defender_strength.total;
            assert_eq!(*damage_to_defender, combat::damage(a, d, *attacker_roll));
            assert_eq!(
                *damage_to_attacker,
                if ranged {
                    0
                } else {
                    combat::damage(d, a, *defender_roll)
                }
            );
            assert_eq!(*attacker_hp_after, if ranged { 20 } else { 0 });
            // The forecast shows the same damage, capped at the HP left to lose.
            assert_eq!(
                forecast.expected_damage_to_defender,
                combat::damage(a, d, combat::ROLL_MIN).min(forecast.defender_hp)
            );
            assert_eq!(
                forecast.expected_damage_to_attacker,
                if ranged {
                    0
                } else {
                    combat::damage(d, a, combat::ROLL_MIN).min(forecast.attacker_hp)
                }
            );
        }
    }

    #[test]
    fn full_api_round_trip() {
        let setup = standard_setup_json("7", "India", "Switzerland", "A", "B").unwrap();
        let mut g = Game::from_setup_json(&setup).unwrap();
        let v: Value = serde_json::from_str(&g.view_json(0).unwrap()).unwrap();
        assert_eq!(v["me"], Value::from(0));
        assert_eq!(g.validate_json(0, "[]").unwrap(), "[]");
        assert!(g.check_player(8).is_err());
        let r: Value =
            serde_json::from_str(&g.end_turn_json(r#"{"0":[],"1":[]}"#).unwrap()).unwrap();
        assert_eq!(r["turn"], Value::from(1));
        assert!(r["hash"].is_string());
        assert!(g.end_turn_json(r#"{"2":[]}"#).is_err(), "AI seat rejected");
        // Save/load keeps the hash, and both copies then play the same next turn.
        let saved = g.save_json();
        let mut g2 = Game::from_save_json(&saved).unwrap();
        assert_eq!(g2.session.state.hash(), g.session.state.hash());
        let a = g.end_turn_json("{}").unwrap();
        let b = g2.end_turn_json("{}").unwrap();
        assert_eq!(a, b);
    }
}

#[cfg(test)]
mod bicycle_two_tests {
    use super::*;
    use legatum_core::{
        BuildingKind, ProductionItem, TeamId, TechId, Terrain, UnitKind, data, game::spawn_unit,
        rules::cities::found_city,
    };
    #[test]
    fn all_great_work_orders_views_and_completion_credit_round_trip_through_json() {
        for building in data::GREAT_WORKS {
            let mut setup = GameSetup::all_ai(700001);
            setup.players.truncate(2);
            for (i, p) in setup.players.iter_mut().enumerate() {
                p.team = TeamId(i as u8);
                p.is_human = true;
                p.faction = Faction::Rome;
            }
            let mut g = Game::from_setup_json(&json::setup_to_value(&setup).to_string()).unwrap();
            let s = &mut g.session.state;
            s.units.clear();
            s.cities.clear();
            for t in &mut s.map.tiles {
                t.terrain = Terrain::Grassland;
                t.owner = None;
                t.city = None;
                t.ruin = false;
            }
            s.players[0].techs.extend(TechId::ALL);
            let mut ids = Vec::new();
            for pos in [Hex::from_offset(5, 5), Hex::from_offset(12, 5)] {
                let unit = spawn_unit(s, PlayerId(0), UnitKind::Settler, pos);
                let id = found_city(s, unit, &mut Vec::new()).unwrap();
                ids.push(id);
                let c = s.cities.get_mut(&id).unwrap();
                c.population = 8;
                c.buildings.insert(BuildingKind::Mill);
                if let Some((required, _)) = data::great_work_requirement(building) {
                    c.buildings.insert(required);
                }
            }
            s.cities.get_mut(&ids[0]).unwrap().production_stored =
                data::building_stats(building).cost - 1;
            assert!(legatum_core::missions::fixture::begin_wonder(
                s, ids[0], building
            ));
            let tile = Hex::from_offset(6, 5);
            let order = serde_json::json!([{"type":"SetProduction","city":ids[0].0,"item":{"kind":"Wonder","building":building,"tile":tile}}]);
            assert_eq!(g.validate_json(0, &order.to_string()).unwrap(), "[]");
            let result: serde_json::Value = serde_json::from_str(
                &g.end_turn_json(&serde_json::json!({"0":order,"1":[]}).to_string())
                    .unwrap(),
            )
            .unwrap();
            assert!(
                result["events"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| e["type"] == "ProductionCompleted"
                        && e["item"]["building"] == serde_json::json!(building))
            );
            let loaded = Game::from_save_json(&g.save_json()).unwrap();
            assert_eq!(g.hash(), loaded.hash());
            let view: legatum_core::PlayerView =
                serde_json::from_str(&loaded.view_json(0).unwrap()).unwrap();
            assert!(view.development.is_some());
            assert_eq!(view.great_works[0].completed, Some(building));
            assert_eq!(
                loaded
                    .session
                    .state
                    .map
                    .get(tile)
                    .unwrap()
                    .landmark
                    .unwrap()
                    .building,
                building
            );
            assert!(!view.cities.iter().filter_map(|c|c.detail.as_ref()).flat_map(|d|&d.options).any(|o|matches!(o.item,ProductionItem::Wonder{building:b,..} if data::is_great_work(b))));
        }
    }

    #[test]
    fn player_settlement_methods_match_static_view_json_queries() {
        let setup = standard_setup_json("42", "Athens", "Rome", "P1", "P2").unwrap();
        let mut g = Game::from_setup_json(&setup).unwrap();
        let start_pos = g.session.state.cities.values().next().unwrap().pos;
        let settler_id = spawn_unit(
            &mut g.session.state,
            PlayerId(0),
            UnitKind::Settler,
            start_pos,
        );
        g.invalidate_view();
        let view_json = g.view_json(0).unwrap();
        let view: legatum_core::PlayerView = serde_json::from_str(&view_json).unwrap();
        let unit_id = settler_id.0;
        let pos = start_pos;
        let reserved = "[]";
        assert_eq!(
            g.player_settlement_sites_json(0, unit_id, reserved)
                .unwrap(),
            settlement_sites_for_view(&view, unit_id, reserved).unwrap()
        );
        assert_eq!(
            g.player_settlement_site_json(0, unit_id, pos.q, pos.r, reserved)
                .unwrap(),
            settlement_site_for_view(&view, unit_id, pos.q, pos.r, reserved).unwrap()
        );
        assert_eq!(
            g.player_site_blocker_json(0, pos.q, pos.r).unwrap(),
            site_blocker_for_view(&view, pos.q, pos.r).unwrap()
        );
        assert_eq!(
            g.player_site_blockers_json(0).unwrap(),
            site_blockers_for_view(&view).unwrap()
        );
        let ids_json = to_json(&vec![unit_id]).unwrap();
        assert_eq!(
            g.player_units_can_reach_json(0, &ids_json, pos.q, pos.r)
                .unwrap(),
            units_can_reach_for_view(&view, &ids_json, pos.q, pos.r).unwrap()
        );
    }

    #[test]
    fn observer_mode_zero_human_views_and_rewind() {
        let mut setup: serde_json::Value = serde_json::from_str(
            &standard_setup_json("42", "Rome", "Egypt", "AI 1", "AI 2").unwrap(),
        )
        .unwrap();
        let players = setup["players"].as_array_mut().unwrap();
        let team_count = players
            .iter()
            .map(|p| p["team"].as_u64().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        for p in players {
            p["is_human"] = serde_json::Value::Bool(false);
        }
        let mut g = Game::from_setup_json(&setup.to_string()).unwrap();
        let snap1 = g.save_json();
        let hash1 = g.session.state_hash();

        // Omniscient God view sees every tile, all units, and marks all rivals as met.
        let god: PlayerView = serde_json::from_str(&g.observer_view_json().unwrap()).unwrap();
        assert!(god.tiles.iter().all(|t| t.explored && t.visible));
        assert_eq!(god.units.len(), g.session.state.units.len());
        assert_eq!(god.cities.len(), g.session.state.cities.len());
        assert!(god.cities.iter().all(|c| c.visible && c.detail.is_some()));
        assert_eq!(god.diplomacy.met.len(), team_count - 1);

        // Anchored observer view for a nonzero seat keeps its own me/team while revealing the map.
        let god1: PlayerView = serde_json::from_str(&g.observer_view_for_json(1).unwrap()).unwrap();
        assert_eq!(god1.me, PlayerId(1));
        assert_eq!(god1.team, g.session.state.team_of(PlayerId(1)));
        assert!(god1.tiles.iter().all(|t| t.explored && t.visible));
        assert_eq!(god1.units.len(), g.session.state.units.len());
        assert_eq!(god1.cities.len(), g.session.state.cities.len());
        assert!(god1.cities.iter().all(|c| c.visible && c.detail.is_some()));
        assert_eq!(god1.diplomacy.met.len(), team_count - 1);

        // Per-faction view for an AI seat is fogged and shows only that AI's own perspective.
        let p1: PlayerView = serde_json::from_str(&g.view_json(1).unwrap()).unwrap();
        assert_eq!(p1.me, PlayerId(1));
        assert!(p1.tiles.iter().any(|t| !t.explored));

        // Step forward 2 turns with empty human orders; AI seats resolve deterministically.
        let r1: serde_json::Value = serde_json::from_str(&g.end_turn_json("{}").unwrap()).unwrap();
        let snap2 = g.save_json();
        let hash2 = g.session.state_hash();
        assert_eq!(r1["turn"], 1);
        assert_eq!(g.session.state.turn, 2);

        let _r2 = g.end_turn_json("{}").unwrap();
        let hash3 = g.session.state_hash();
        assert_eq!(g.session.state.turn, 3);

        // Rewind to turn 1 snapshot and replay: identical state hashes.
        let mut rewound = Game::from_save_json(&snap1).unwrap();
        assert_eq!(rewound.session.state_hash(), hash1);
        let _ = rewound.end_turn_json("{}").unwrap();
        assert_eq!(rewound.session.state_hash(), hash2);
        let _ = rewound.end_turn_json("{}").unwrap();
        assert_eq!(rewound.session.state_hash(), hash3);

        // Rewind to turn 2 snapshot directly: exact match.
        let rewound2 = Game::from_save_json(&snap2).unwrap();
        assert_eq!(rewound2.session.state_hash(), hash2);
    }

    #[test]
    fn observer_end_turn_filters_events_per_faction() {
        let mut setup: serde_json::Value = serde_json::from_str(
            &standard_setup_json("42", "Rome", "Egypt", "AI 1", "AI 2").unwrap(),
        )
        .unwrap();
        let players = setup["players"].as_array_mut().unwrap();
        let player_count = players.len();
        for p in players {
            p["is_human"] = serde_json::Value::Bool(false);
        }
        let mut g = Game::from_setup_json(&setup.to_string()).unwrap();
        let r1: serde_json::Value = serde_json::from_str(&g.end_turn_json("{}").unwrap()).unwrap();

        let all_events = r1["events"].as_array().unwrap();
        let by_player = r1["events_by_player"].as_object().unwrap();

        // Zero-human games must populate visibility-filtered events for every seat.
        assert_eq!(by_player.len(), player_count);
        for pid in 0..player_count {
            assert!(
                by_player.contains_key(&pid.to_string()),
                "missing events_by_player entry for seat {pid}"
            );
        }

        let team0: std::collections::BTreeSet<u64> = setup["players"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(_, p)| p["team"].as_u64() == Some(0))
            .map(|(i, _)| i as u64)
            .collect();
        let enemy_seat = (0..player_count as u64)
            .find(|pid| !team0.contains(pid))
            .expect("standard setup should have an enemy team");

        // Each faction's filtered list must exclude fogged enemy-team events that appear in the
        // omniscient `events` array.
        let p0_events = by_player["0"].as_array().unwrap();
        let enemy_events = by_player[&enemy_seat.to_string()].as_array().unwrap();
        assert!(
            all_events.len() > p0_events.len(),
            "expected fogged rival events to be filtered out for seat 0 (all={}, p0={})",
            all_events.len(),
            p0_events.len()
        );
        assert!(
            all_events.len() > enemy_events.len(),
            "expected fogged rival events to be filtered out for enemy seat {enemy_seat} (all={}, enemy={})",
            all_events.len(),
            enemy_events.len()
        );
        // No enemy-team private event should leak into seat 0 on Turn 1 before contact.
        assert!(
            p0_events.iter().all(|e| e
                .get("owner")
                .and_then(|v| v.as_u64())
                .is_none_or(|o| team0.contains(&o))),
            "enemy-team private event leaked into seat 0's fogged events: {p0_events:?}"
        );
        assert!(
            enemy_events.iter().all(|e| e
                .get("owner")
                .and_then(|v| v.as_u64())
                .is_none_or(|o| !team0.contains(&o))),
            "team 0 private event leaked into enemy seat {enemy_seat}'s fogged events: {enemy_events:?}"
        );
    }

    #[test]
    fn game_set_hard_search_spec_validates_and_replays_deterministically() {
        let mid_war_save = crate::session::live_hard_battle().save_json();

        let mut g1 = Game::from_save_json(&mid_war_save).unwrap();
        let mut g2 = Game::from_save_json(&mid_war_save).unwrap();

        assert!(g1.set_hard_search_spec_inner("").is_err());
        assert!(g1.set_hard_search_spec_inner("bogus=1").is_err());
        assert!(g1.set_hard_search_spec_inner("omniscient").is_err());

        let spec = "fast";
        let label1 = g1.set_hard_search_spec_inner(spec).unwrap();
        let label2 = g2.set_hard_search_spec_inner(spec).unwrap();
        assert_eq!(label1, label2);
        assert_eq!(
            label1,
            legatum_ai::search::SearchConfig::fast_hard().label()
        );

        let live_label = g1.set_hard_search_spec_inner("live").unwrap();
        assert_eq!(
            live_label,
            legatum_ai::search::SearchConfig::live_hard().label()
        );
        assert!(live_label.contains("jtd3-jta"));
        g2.set_hard_search_spec_inner("live").unwrap();

        for turn in 0..4 {
            while g1.session.plan_ahead() > 0 {}
            let r1 = g1.end_turn_json("{}").unwrap();
            let r2 = g2.end_turn_json("{}").unwrap();
            assert_eq!(r1, r2, "turn {turn}");
        }

        let jt_events: usize = g1
            .session
            .state
            .players
            .iter()
            .filter_map(|p| g1.session.brain(p.id))
            .map(|b| {
                b.search_events()
                    .iter()
                    .filter(|e| e.trigger == "joint_tactics" && e.horizon == 4)
                    .count()
            })
            .sum();
        assert!(
            jt_events > 0,
            "Game::set_hard_search_spec live replay must exercise active jtd=3+jta joint_tactics theaters (got 0)"
        );
        eprintln!(
            "live_hard Game::set_hard_search_spec active jtd=3+jta joint_tactics events: {jt_events}"
        );
    }
}

/// Stateless planning for local and online clients. The only input is the seat's fogged view.
#[wasm_bindgen]
pub fn explore_step(view_json: &str, unit: u32) -> Result<String, BindErr> {
    js(guard(|| explore_step_json(view_json, unit)))
}

/// Every people's mission tree in words (`missions::text::tree`): names, history, rules.
#[wasm_bindgen]
pub fn mission_trees() -> String {
    let trees: Vec<_> = legatum_core::Faction::ALL
        .iter()
        .map(|f| legatum_core::missions::text::tree(*f))
        .collect();
    serde_json::to_string(&trees).expect("plain data")
}

/// The in-game advisor: what a Hard AI would order for this seat this turn, planned only from the
/// seat's own fogged view (no hidden information, pillar 6). The client explains each order in
/// plain words and never submits them itself.
#[wasm_bindgen]
pub fn advisor_orders(view_json: &str) -> Result<String, BindErr> {
    js(guard(|| advisor_orders_json(view_json)))
}

thread_local! {
    /// One advisor brain per seat and faction, kept across turns so its plans (openings, campaigns)
    /// carry on like a real Hard seat's, with this turn's answer kept so asking again is free.
    /// A new game, an earlier turn or another seat starts a new brain.
    static ADVISOR: RefCell<Option<AdvisorSeat>> = const { RefCell::new(None) };
}

struct AdvisorSeat {
    me: PlayerId,
    faction: Faction,
    turn: u32,
    input: String,
    brain: Box<dyn legatum_ai::Brain>,
    answer: String,
}

/// A new advisor brain for the seat `view` shows: the Hard AI that seat would have, so the advice is
/// what a Hard seat would do (`advisor_orders`).
pub fn advisor_brain(view: &PlayerView, faction: Faction) -> Box<dyn legatum_ai::Brain> {
    Box::new(legatum_ai::ScriptedBrain::with_difficulty(
        faction,
        0,
        view.me,
        legatum_core::AiDifficulty::Hard,
    ))
}

/// The view the advisor's brain plans from: the person's seat as the full AI would play it.
fn advisor_view(view_json: &str) -> Result<(PlayerView, Faction), String> {
    let mut view = parse_planning_view(view_json)?;
    let me = view.me;
    let seat = view
        .players
        .iter_mut()
        .find(|p| p.id == me)
        .ok_or("the view has no player for its seat")?;
    // The brain plays this seat, so it plans as an AI: a team's treaty offers come only from its
    // first AI seat (`plan_diplomacy`), and a human seat's plan would never hold one. The full
    // AI's level keeps the person's units at full strength (`handicap`).
    seat.is_human = false;
    seat.difficulty = legatum_core::AiDifficulty::Hard;
    let faction = seat.faction;
    Ok((view, faction))
}

pub fn advisor_orders_json(view_json: &str) -> Result<String, String> {
    let (view, faction) = advisor_view(view_json)?;
    ADVISOR.with(|cell| {
        let mut slot = cell.borrow_mut();
        let same_seat = slot
            .as_ref()
            .is_some_and(|a| a.me == view.me && a.faction == faction);
        if same_seat
            && let Some(a) = slot
                .as_ref()
                .filter(|a| a.turn == view.turn && a.input == view_json)
        {
            return Ok(a.answer.clone());
        }
        if !same_seat
            || slot
                .as_ref()
                .is_some_and(|a| a.turn > view.turn || a.turn == view.turn && a.input != view_json)
        {
            let brain = advisor_brain(&view, faction);
            *slot = Some(AdvisorSeat {
                me: view.me,
                faction,
                turn: view.turn,
                input: String::new(),
                brain,
                answer: String::new(),
            });
        }
        let seat = slot.as_mut().expect("advisor seat");
        seat.turn = view.turn;
        seat.input = view_json.to_owned();
        seat.answer = to_json(&seat.brain.orders(&view))?;
        Ok(seat.answer.clone())
    })
}

/// Filter a proposed event list with the core's privacy rules for one player view.
#[wasm_bindgen]
pub fn visible_events_json(
    events_json: &str,
    before_json: &str,
    after_json: &str,
) -> Result<String, BindErr> {
    js(guard(|| {
        json::check_json_size(events_json)?;
        let events: Vec<legatum_core::Event> =
            serde_json::from_str(events_json).map_err(|e| e.to_string())?;
        let before = parse_view(before_json)?;
        let after = parse_view(after_json)?;
        to_json(&legatum_core::event_visibility::visible_events(
            &events, &before, &after,
        ))
    }))
}

pub fn explore_step_json(view_json: &str, unit: u32) -> Result<String, String> {
    let view = parse_planning_view(view_json)?;
    to_json(&legatum_ai::explore_step(&view, UnitId(unit)))
}

/// What a city makes next for the mission it hosts, with this turn's orders laid over the view.
fn mission_work(
    view: &legatum_core::PlayerView,
    orders: &[Order],
    city: legatum_core::CityId,
) -> Option<legatum_core::ProductionItem> {
    use legatum_core::missions::Status;
    view.missions
        .iter()
        .filter(|m| m.player == view.me)
        .find_map(|m| {
            let ordered = orders.iter().rev().find_map(|o| match *o {
                Order::PursueMission {
                    chapter,
                    route,
                    city,
                } if chapter == m.chapter && route == m.route => Some(city),
                _ => None,
            });
            match ordered {
                Some(host) => (host == Some(city))
                    .then(|| m.cities.iter().find(|c| c.city == city)?.next)
                    .flatten(),
                None => (m.status == Status::Active && m.city == Some(city))
                    .then_some(m.next)
                    .flatten(),
            }
        })
}

/// Production orders for delegated human cities, from the exact fogged view supplied by
/// the client. `unchosen_cities` is the seam for the chooser's eventual per-city reason.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct CityAutomationPlan {
    orders: Vec<Order>,
    unchosen_cities: Vec<legatum_core::CityId>,
}

pub fn city_automation_orders_json(view_json: &str, orders_json: &str) -> Result<String, String> {
    let view = parse_planning_view(view_json)?;
    let orders: Vec<Order> =
        serde_json::from_str(orders_json).map_err(|e| format!("invalid orders: {e}"))?;
    let mut result = CityAutomationPlan {
        orders: Vec::new(),
        unchosen_cities: Vec::new(),
    };
    // Governors replace Automate.
    if view.rule_experiments.provinces {
        return to_json(&result);
    }
    for city in view.cities.iter().filter(|c| c.owner == view.me) {
        let Some(detail) = city.detail.as_ref() else {
            continue;
        };
        let focus = orders
            .iter()
            .rev()
            .find_map(|o| match o {
                Order::SetCityAutomation {
                    city: id, focus, ..
                } if *id == city.id => Some(*focus),
                _ => None,
            })
            .unwrap_or(detail.build_automation);
        let Some(_) = focus else { continue };
        // Older saved focuses are active automation too; the single control now delegates economics.
        let focus = legatum_core::CityBuildFocus::Economy;
        let changing = orders.iter().any(|o| matches!(o, Order::SetCityAutomation { city: id, focus: next, .. } if *id == city.id && *next != detail.build_automation));
        let replacing_automatic_tail = changing
            && detail.production_queue.len() == 1
            && detail.auto_queued == detail.production_queue.first().copied();
        // An occupied city and one frozen by the occupation lock can't build.
        if detail.occupied
            || detail.resistance > 0
            || city.occupation_lock.is_some()
            || (!detail.production_queue.is_empty() && !replacing_automatic_tail)
            || orders.iter().any(|o| matches!(o, Order::SetProduction { city: id, .. } | Order::SetProductionQueue { city: id, .. } if *id == city.id))
        { continue }
        // A mission's work goes before Automate. Only a project Automate itself chose gives way to
        // it here: a project never finishes, and one the player picked is theirs to change.
        if let Some(work) = mission_work(&view, &orders, city.id) {
            if matches!(
                detail.producing,
                Some(legatum_core::ProductionItem::Project { .. })
            ) && detail.producing != Some(work)
                && detail.producing == detail.last_auto_pick
            {
                result.orders.push(Order::SetProduction {
                    city: city.id,
                    item: work,
                });
                result.orders.push(Order::SetCityAutomation {
                    city: city.id,
                    focus: Some(focus),
                    picked: Some(work),
                });
            }
            continue;
        }
        let next = match detail.producing {
            None => true,
            // A project the player picked runs until they change it. Turning Automate on is such a
            // change: projects never finish, so the city would otherwise stay on it for good.
            Some(legatum_core::ProductionItem::Project { .. }) => {
                changing || detail.producing == detail.last_auto_pick
            }
            Some(_) => detail.turns_to_complete == Some(1),
        };
        if !next {
            continue;
        }
        let Some(item) = legatum_ai::city_automation_choice(&view, city.id) else {
            result.unchosen_cities.push(city.id);
            continue;
        };
        if let Some(current) = detail
            .producing
            .filter(|item| !matches!(item, legatum_core::ProductionItem::Project { .. }))
        {
            result.orders.push(Order::SetProductionQueue {
                city: city.id,
                queue: vec![current, item],
            });
        } else {
            result.orders.push(Order::SetProduction {
                city: city.id,
                item,
            });
        }
        result.orders.push(Order::SetCityAutomation {
            city: city.id,
            focus: Some(focus),
            picked: Some(item),
        });
    }
    to_json(&result)
}

#[wasm_bindgen]
pub fn city_automation_orders(view_json: &str, orders_json: &str) -> Result<String, BindErr> {
    js(guard(|| {
        city_automation_orders_json(view_json, orders_json)
    }))
}

#[wasm_bindgen]
pub fn campaign_preview(view_json: &str, orders_json: &str) -> Result<String, BindErr> {
    js(guard(|| {
        let view = parse_planning_view(view_json)?;
        let orders: Vec<Order> = serde_json::from_str(orders_json).map_err(|e| e.to_string())?;
        to_json(&campaigns::preview(&view, &orders))
    }))
}

/// Where a city the viewer founds at (`q`, `r`) would go (`provinces::joins`), for the Settler's
/// preview. JSON null when there is nothing to say.
pub fn province_joins_json(view_json: &str, q: i32, r: i32) -> Result<String, String> {
    let view = parse_planning_view(view_json)?;
    to_json(&legatum_core::provinces::joins(&view, Hex::new(q, r)))
}

#[wasm_bindgen]
pub fn province_joins(view_json: &str, q: i32, r: i32) -> Result<String, BindErr> {
    js(guard(|| province_joins_json(view_json, q, r)))
}
