//! City decisions: what idle cities produce, occasional gold purchases.

use crate::analysis::{attack_power, defense_power};
use crate::composition;
use crate::purchase_defense::purchased_defender;
use crate::scripted::{Planner, tag};
use crate::settlement::Burnt;
use crate::supply_value::production_worth;
#[cfg(test)]
use legatum_core::CityId;
use legatum_core::capital_supply;
use legatum_core::data;
use legatum_core::view::{CityDetail, CityView, PlayerView, ProductionOption, UnitView};
use legatum_core::{
    AiDifficulty, BuildingKind, Faction, Hex, Order, ProductionItem, SupplyKind, UnitKind,
};

/// Diagnostics only (`ScriptedBrain::production_diagnosis`): what an idle city weighed and
/// chose. Recording never changes a decision.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ProductionTrace {
    pub city: legatum_core::CityId,
    pub chosen: Option<ProductionItem>,
    /// Every scored option: (item, value before the time discount, discounted score).
    pub options: Vec<(ProductionItem, i32, i32)>,
    pub settler: Option<SettlerGates>,
    pub gates: Vec<(ProductionItem, String)>,
    pub early_gate: Option<&'static str>,
}

/// Decision-view Gold quote for buying `tile` from `city`: prefers the engine's explicit
/// `buyable_tiles` quote when populated, falling back to `tile_base_price` + ring step when
/// the compact decision view omits `buyable_tiles`.
pub(crate) fn tile_buy_quote(view: &PlayerView, city: &CityView, tile: Hex) -> Option<i32> {
    let d = city.detail.as_ref()?;
    if let Some(q) = d.buyable_tiles.iter().find(|t| t.tile == tile) {
        return (q.price > 0).then_some(q.price);
    }
    let ring = city.pos.distance(tile);
    if d.tile_base_price <= 0 || !(1..=capital_supply::reach_in_view(view, city)).contains(&ring) {
        return None;
    }
    let price = d.tile_base_price * (100 + data::TILE_RING_STEP_PERCENT * (ring - 1)) / 100;
    (price > 0).then_some(price)
}

#[cfg(test)]
mod wonder_tile_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::CityId;
    use legatum_core::view::WonderPreview;

    #[test]
    fn chooses_lower_yield_and_safer_wonder_site() {
        let view = ViewBuilder::new(24, 24)
            .city(1, ME, off(6, 6), 4)
            .city(2, ENEMY, off(18, 18), 4)
            .build();
        let planner = Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        let mut option = view.cities[0].detail.as_ref().unwrap().options[0].clone();
        let safe = off(5, 6);
        option.item = ProductionItem::Wonder {
            building: BuildingKind::GreatLibrary,
            tile: safe,
        };
        option.wonder = Some(WonderPreview {
            tile: safe,
            lost: legatum_core::Yields::new(0, 1, 0, 0),
        });
        let cheap = planner.wonder_tile_penalty(&option);
        option.wonder.as_mut().unwrap().lost = legatum_core::Yields::new(0, 4, 0, 0);
        assert!(cheap < planner.wonder_tile_penalty(&option));
        option.wonder.as_mut().unwrap().lost = legatum_core::Yields::new(0, 1, 0, 0);
        option.wonder.as_mut().unwrap().tile = off(17, 18);
        assert!(cheap < planner.wonder_tile_penalty(&option));
    }

    /// A host with every wonder open on a costly tile with work and a free one without.
    fn two_sites() -> (PlayerView, Hex, Hex) {
        let (begun, free) = (off(5, 6), off(7, 6));
        let mut view = ViewBuilder::new(24, 24)
            .faction(Faction::Switzerland)
            .known_techs(&legatum_core::TechId::ALL)
            .city(1, ME, off(6, 6), 12)
            .build();
        crate::fixture::begin_wonder(&mut view, CityId(1));
        (view.turn, view.turn_limit) = (100, None);
        let detail = view.cities[0].detail.as_mut().unwrap();
        for b in [
            BuildingKind::Library,
            BuildingKind::Market,
            BuildingKind::Bank,
            BuildingKind::Workshop,
            BuildingKind::Forge,
            BuildingKind::Factory,
        ] {
            if !detail.buildings.contains(&b) {
                detail.buildings.push(b);
            }
        }
        let mut option = detail.options[0].clone();
        detail.options.clear();
        (option.cost, option.turns) = (400, 12);
        for building in data::GREAT_WORKS {
            for (tile, food, work) in [(free, 0, 0), (begun, 9, 20)] {
                option.item = ProductionItem::Wonder { building, tile };
                option.wonder = Some(WonderPreview {
                    tile,
                    lost: legatum_core::Yields::new(food, 0, 0, 0),
                });
                option.production_banked = work;
                option.production_stored = work + 30;
                detail.options.push(option.clone());
            }
        }
        detail.production_stored = 30;
        (view, begun, free)
    }

    #[test]
    fn routine_production_keeps_the_tile_with_work() {
        let (mut view, begun, free) = two_sites();
        let tally = Tally {
            army: 4,
            rangers: 2,
            scouts: 1,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        for expected in [begun, free] {
            let p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                7,
            );
            let chosen = p.choose_item(0, &view.cities[0], &tally);
            assert!(
                matches!(chosen, Some(ProductionItem::Wonder { tile, .. }) if tile == expected),
                "{chosen:?}"
            );
            // Without the work, the cheaper tile.
            for o in &mut view.cities[0].detail.as_mut().unwrap().options {
                (o.production_banked, o.production_stored) = (0, 30);
            }
        }
    }

    #[test]
    fn water_wonders_prefer_river_and_coast_sites_without_forbidding_inland() {
        let dry = off(5, 6);
        let river = off(7, 6);
        let coast_tile = off(6, 7);
        let sea = coast_tile.neighbor(0);
        let mut view = ViewBuilder::new(24, 24)
            .city(1, ME, off(6, 6), 4)
            .city(2, ENEMY, off(18, 18), 4)
            .terrain(sea, legatum_core::Terrain::Coast)
            .build();
        let idx = view.index(river).unwrap();
        view.tiles[idx].river = 1;

        let make_opt = |building: BuildingKind, tile: Hex, food_lost: i32, banked: i32| {
            let mut opt = view.cities[0].detail.as_ref().unwrap().options[0].clone();
            opt.item = ProductionItem::Wonder { building, tile };
            opt.wonder = Some(WonderPreview {
                tile,
                lost: legatum_core::Yields::new(food_lost, 0, 0, 0),
            });
            opt.production_banked = banked;
            opt.production_stored = banked;
            opt
        };

        // 1. Marib Dam & Grand Canal prefer a river or coast tile over a cheaper inland tile.
        for building in [BuildingKind::MaribDam, BuildingKind::GrandCanal] {
            let mut v = view.clone();
            let d = v.cities[0].detail.as_mut().unwrap();
            d.options = vec![
                make_opt(building, dry, 0, 0),
                make_opt(building, river, 3, 0),
            ];
            let p = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 7);
            let detail = v.cities[0].detail.as_ref().unwrap();
            assert!(!p.best_wonder_site(detail, &detail.options[0]));
            assert!(p.best_wonder_site(detail, &detail.options[1]));

            // Coast works just like a river.
            let mut v_coast = view.clone();
            let dc = v_coast.cities[0].detail.as_mut().unwrap();
            dc.options = vec![
                make_opt(building, dry, 0, 0),
                make_opt(building, coast_tile, 3, 0),
            ];
            let pc = Planner::new(
                &v_coast,
                Knobs::for_faction(Faction::India),
                Faction::India,
                7,
            );
            let dc_ref = v_coast.cities[0].detail.as_ref().unwrap();
            assert!(!pc.best_wonder_site(dc_ref, &dc_ref.options[0]));
            assert!(pc.best_wonder_site(dc_ref, &dc_ref.options[1]));

            // Banked progress on a dry tile still wins so work is never abandoned.
            let mut v_banked = view.clone();
            let db = v_banked.cities[0].detail.as_mut().unwrap();
            db.options = vec![
                make_opt(building, dry, 0, 40),
                make_opt(building, river, 0, 0),
            ];
            let pb = Planner::new(
                &v_banked,
                Knobs::for_faction(Faction::India),
                Faction::India,
                7,
            );
            let db_ref = v_banked.cities[0].detail.as_ref().unwrap();
            assert!(pb.best_wonder_site(db_ref, &db_ref.options[0]));
            assert!(!pb.best_wonder_site(db_ref, &db_ref.options[1]));

            // Inland fallback: when no site borders water, ordinary penalty chooses the cheaper dry tile.
            let mut v_dry = view.clone();
            let dry2 = off(5, 5);
            let dd = v_dry.cities[0].detail.as_mut().unwrap();
            dd.options = vec![
                make_opt(building, dry, 3, 0),
                make_opt(building, dry2, 0, 0),
            ];
            let pd = Planner::new(
                &v_dry,
                Knobs::for_faction(Faction::India),
                Faction::India,
                7,
            );
            let dd_ref = v_dry.cities[0].detail.as_ref().unwrap();
            assert!(!pd.best_wonder_site(dd_ref, &dd_ref.options[0]));
            assert!(pd.best_wonder_site(dd_ref, &dd_ref.options[1]));
        }

        // 2. Non-water wonders (e.g. Great Library) still prefer the cheaper dry tile.
        let mut v_lib = view.clone();
        let dl = v_lib.cities[0].detail.as_mut().unwrap();
        dl.options = vec![
            make_opt(BuildingKind::GreatLibrary, dry, 0, 0),
            make_opt(BuildingKind::GreatLibrary, river, 3, 0),
        ];
        let pl = Planner::new(
            &v_lib,
            Knobs::for_faction(Faction::India),
            Faction::India,
            7,
        );
        let dl_ref = v_lib.cities[0].detail.as_ref().unwrap();
        assert!(pl.best_wonder_site(dl_ref, &dl_ref.options[0]));
        assert!(!pl.best_wonder_site(dl_ref, &dl_ref.options[1]));
    }
}

#[cfg(test)]
mod purchase_scorer_tests {
    use super::*;
    use crate::{
        Knobs,
        fixture::{ENEMY, ME, ViewBuilder},
    };
    use legatum_core::{Order, TechId};

    fn planner(v: &PlayerView) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(v.faction_of(ME)), v.faction_of(ME), 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.buy_hold = 0;
        p
    }

    fn quoted(mut v: PlayerView, choices: &[UnitKind]) -> PlayerView {
        for city in v.cities.iter_mut().filter(|c| c.owner == ME) {
            let detail = city.detail.as_mut().unwrap();
            detail.options.retain(
                |o| matches!(o.item, ProductionItem::Unit { unit } if choices.contains(&unit)),
            );
            for option in &mut detail.options {
                option.buy_cost = Some(option.cost * 2);
            }
        }
        v
    }

    fn first_buy(p: &Planner<'_>) -> Option<UnitKind> {
        p.orders.iter().find_map(|order| match order {
            Order::BuyItem {
                item: ProductionItem::Unit { unit },
                ..
            } => Some(*unit),
            _ => None,
        })
    }

    #[test]
    fn generation_floor_uses_only_the_immediate_predecessor_for_missing_supply() {
        let mut v = quoted(
            ViewBuilder::new(24, 16)
                .known_techs(&TechId::ALL)
                .gold(800)
                .city(1, ME, Hex::new(6, 6), 4)
                .build(),
            &[
                UnitKind::Spearman,
                UnitKind::Phalangite,
                UnitKind::Pikeman,
                UnitKind::Musketman,
            ],
        );
        let options = &mut v.cities[0].detail.as_mut().unwrap().options;
        options
            .iter_mut()
            .find(|o| {
                o.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Musketman,
                    }
            })
            .unwrap()
            .buy_block = Some(legatum_core::economy::BuyBlock::Resource);
        let mut p = planner(&v);
        assert_eq!(
            p.purchase_generation(&v.cities[0], UnitKind::Spearman),
            Some(UnitKind::Pikeman)
        );
        p.gold_left = 800 - 2 * data::unit_stats(UnitKind::Spearman).cost;
        p.orders.push(Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        });
        p.enforce_purchase_generation();
        assert_eq!(first_buy(&p), Some(UnitKind::Pikeman));

        let options = &mut v.cities[0].detail.as_mut().unwrap().options;
        options
            .iter_mut()
            .find(|o| {
                o.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Pikeman,
                    }
            })
            .unwrap()
            .buy_block = Some(legatum_core::economy::BuyBlock::Resource);
        let mut p = planner(&v);
        p.gold_left = 800 - 2 * data::unit_stats(UnitKind::Spearman).cost;
        p.orders.push(Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        });
        p.enforce_purchase_generation();
        assert_eq!(first_buy(&p), None);
    }

    #[test]
    fn generation_floor_saves_gold_when_newest_is_trainable_but_unaffordable() {
        let v = quoted(
            ViewBuilder::new(24, 16)
                .known_techs(&TechId::ALL)
                .gold(200)
                .city(1, ME, Hex::new(6, 6), 4)
                .build(),
            &[UnitKind::Spearman, UnitKind::Pikeman, UnitKind::Musketman],
        );
        let mut p = planner(&v);
        p.gold_left = 200 - 2 * data::unit_stats(UnitKind::Spearman).cost;
        p.orders.push(Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Spearman,
            },
        });
        p.enforce_purchase_generation();
        assert_eq!(first_buy(&p), None);
        assert_eq!(p.gold_left, 200);
    }

    #[test]
    fn athens_t131_one_mobile_tank_beats_two_obsolete_bodies() {
        let v = quoted(
            ViewBuilder::new(24, 16)
                .known_techs(&TechId::ALL)
                .gold(10_000)
                .city(1, ME, Hex::new(6, 6), 4)
                .unit(2, ENEMY, UnitKind::Tank, Hex::new(12, 6))
                .build(),
            &[UnitKind::Tank, UnitKind::Musketman, UnitKind::Spearman],
        );
        let p = planner(&v);
        let quote = |unit| 2 * data::unit_stats(unit).cost;
        assert!(
            p.military_purchase_score(UnitKind::Tank, quote(UnitKind::Tank), v.cities[0].pos)
                > p.military_purchase_score(
                    UnitKind::Musketman,
                    quote(UnitKind::Musketman),
                    v.cities[0].pos
                )
        );
        assert!(
            p.military_purchase_score(UnitKind::Tank, quote(UnitKind::Tank), v.cities[0].pos)
                > p.military_purchase_score(
                    UnitKind::Spearman,
                    quote(UnitKind::Spearman),
                    v.cities[0].pos
                )
        );
    }

    #[test]
    fn a_price_that_gives_two_units_is_worth_twice_as_much() {
        let score = |conscript_on: bool| {
            let mut v = quoted(
                ViewBuilder::new(24, 16)
                    .known_techs(&TechId::ALL)
                    .gold(10_000)
                    .city(1, ME, Hex::new(6, 6), 4)
                    .build(),
                &[UnitKind::Musketman],
            );
            v.players.iter_mut().find(|p| p.id == ME).unwrap().faction = Faction::Russia;
            if !conscript_on {
                v.rule_experiments
                    .faction_rules_off
                    .insert(legatum_core::experiments::FactionRule::RussiaConscript);
            }
            // Plain strength, so the test reads the price alone.
            let mut p = planner(&v);
            p.difficulty = AiDifficulty::Easy;
            let strength = p.purchase_combat_strength(UnitKind::Musketman, v.cities[0].pos);
            let score = p.military_purchase_score(UnitKind::Musketman, 200, v.cities[0].pos);
            (strength, score)
        };
        let ((off, one), (on, two)) = (score(false), score(true));
        assert_eq!(one, off * 1000 / 200);
        assert_eq!(two, on * 1000 / 100);
    }

    #[test]
    fn athens_t131_keeps_gold_for_trainable_early_tank_instead_of_spearman() {
        let mut v = quoted(
            ViewBuilder::new(24, 16)
                .known_techs(&TechId::ALL)
                .gold(544)
                .city(1, ME, Hex::new(6, 6), 4)
                .unit(2, ENEMY, UnitKind::EarlyTank, Hex::new(12, 6))
                .build(),
            &[UnitKind::Spearman, UnitKind::Musketman, UnitKind::EarlyTank],
        );
        v.economy.gold_per_turn.total = 78;
        let city = &v.cities[0];
        let spearman_quote = city
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .find(|o| {
                o.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Spearman,
                    }
            })
            .unwrap()
            .buy_cost
            .unwrap();
        assert!(!planner(&v).military_purchase_viable(city, UnitKind::Spearman, spearman_quote));
    }

    #[test]
    fn strong_city_shield_lets_an_old_garrison_meet_an_imminent_front() {
        let mut v = quoted(
            ViewBuilder::new(24, 16)
                .known_techs(&TechId::ALL)
                .gold(189)
                .city(1, ME, Hex::new(6, 6), 4)
                .unit(50, ENEMY, UnitKind::Artillery, Hex::new(10, 6))
                .unit(51, ENEMY, UnitKind::Spearman, Hex::new(10, 5))
                .unit(52, ENEMY, UnitKind::Spearman, Hex::new(11, 6))
                .build(),
            &[UnitKind::Spearman, UnitKind::Rifleman],
        );
        v.economy.gold_per_turn.total = 77;
        v.cities[0].walls = true;
        v.cities[0].star_fort = true;
        v.cities[0].strength = 93;
        // The shield is still substantial, but no longer offsets the whole approaching force.
        v.cities[0].hp = v.cities[0].max_hp / 2;
        v.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .iter_mut()
            .find(|o| {
                o.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Rifleman,
                    }
            })
            .unwrap()
            .buy_cost = Some(522);
        let city = &v.cities[0];
        let spearman_quote = city
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .find(|o| {
                o.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Spearman,
                    }
            })
            .unwrap()
            .buy_cost
            .unwrap();
        let p = planner(&v);
        let rifle_quote = city
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .find(|o| {
                o.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Rifleman,
                    }
            })
            .unwrap()
            .buy_cost
            .unwrap();
        assert!(!p.defense_risk(city, None).falls);
        assert!(rifle_quote <= v.economy.gold_per_turn.total * 5 + p.gold_left);
        assert!(
            p.military_purchase_score(UnitKind::Rifleman, rifle_quote, city.pos)
                >= p.military_purchase_score(UnitKind::Spearman, spearman_quote, city.pos) * 2
        );
        assert!(
            p.door_fronts()
                .iter()
                .any(|f| f.city == city.id && f.arrival <= 1 && f.gap() > 0)
        );
        assert!(p.military_purchase_viable(city, UnitKind::Spearman, spearman_quote));

        // A weaker shield covers only an easier AI's weaker recruit.
        let mut thin = v.clone();
        thin.cities[0].strength = 70;
        let mut viable = |level| {
            let me = thin.players.iter_mut().find(|p| p.id == ME).unwrap();
            (me.is_human, me.difficulty) = (false, level);
            planner(&thin).military_purchase_viable(
                &thin.cities[0],
                UnitKind::Spearman,
                spearman_quote,
            )
        };
        assert!(!viable(AiDifficulty::Normal));
        assert!(viable(AiDifficulty::VeryEasy));
    }

    #[test]
    fn athens_t101_mounted_attack_favors_surviving_melee_and_due_upgrade_is_held() {
        let mut v = ViewBuilder::new(24, 16)
            .known_techs(&[TechId::Engineering, TechId::Gunpowder])
            .researching(TechId::Rifling)
            .gold(1000)
            .city(1, ME, Hex::new(6, 6), 4)
            .unit(1, ME, UnitKind::Musketman, Hex::new(6, 6))
            .unit(2, ENEMY, UnitKind::Cuirassier, Hex::new(10, 6))
            .build();
        v.research.turns_left = Some(2);
        let p = planner(&v);
        let quote = |unit| 2 * data::unit_stats(unit).cost;
        assert!(
            p.military_purchase_score(
                UnitKind::Musketman,
                quote(UnitKind::Musketman),
                v.cities[0].pos
            ) > p.military_purchase_score(
                UnitKind::CompositeArcher,
                quote(UnitKind::CompositeArcher),
                v.cities[0].pos
            )
        );
        assert!(p.military_upgrade_hold(&v.cities[0]));
    }

    #[test]
    fn celts_t115_era_defender_outscores_spearman_against_tank() {
        let v = quoted(
            ViewBuilder::new(24, 16)
                .faction(Faction::Celts)
                .known_techs(&TechId::ALL)
                .gold(10_000)
                .city(1, ME, Hex::new(6, 6), 4)
                .unit(2, ENEMY, UnitKind::Tank, Hex::new(9, 6))
                .build(),
            &[UnitKind::Tank, UnitKind::Spearman],
        );
        let p = planner(&v);
        let quote = |unit| 2 * data::unit_stats(unit).cost;
        assert!(
            p.military_purchase_score(UnitKind::Tank, quote(UnitKind::Tank), v.cities[0].pos)
                > p.military_purchase_score(
                    UnitKind::Spearman,
                    quote(UnitKind::Spearman),
                    v.cities[0].pos
                )
        );
    }

    #[test]
    fn celts_t115_door_saves_when_only_obsolete_unit_is_affordable() {
        let mut v = quoted(
            ViewBuilder::new(24, 16)
                .faction(Faction::Celts)
                .known_techs(&TechId::ALL)
                .gold(166)
                .city(1, ME, Hex::new(6, 6), 4)
                .unit(2, ENEMY, UnitKind::Rifleman, Hex::new(1, 5))
                .unit(3, ENEMY, UnitKind::Cavalry, Hex::new(2, 4))
                .unit(4, ENEMY, UnitKind::Cavalry, Hex::new(2, 5))
                .build(),
            &[UnitKind::Spearman, UnitKind::Pikeman],
        );
        v.economy.gold_per_turn.total = 36;
        let mut p = planner(&v);
        p.plan_door_defense();
        assert_eq!(first_buy(&p), None, "{:?}", p.orders);
    }
}

/// Diagnostics for production overrides, evaluated only when an order trace is requested.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ProductionDefenseTrace {
    pub city: legatum_core::CityId,
    pub threat: i32,
    pub local_defense: i32,
    pub falls: bool,
    pub exposure: u8,
    pub early_warning: i32,
}

/// Each condition the routine Settler valuation checks, and the resulting value.
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct SettlerGates {
    pub threatened: bool,
    pub pop_ok: bool,
    pub want: bool,
    pub time: bool,
    pub room: bool,
    pub developed: bool,
    pub army_ok: bool,
    pub sites_ok: bool,
    pub pipeline_ok: bool,
    pub value: i32,
}

/// Gene `aztecs_playbook` bits (see `params.rs`).
pub(crate) const AZTEC_WALLS: i32 = 1;
pub(crate) const AZTEC_LEAN_ARMY: i32 = 4;
/// Field units beyond one per city an Aztec war wants under `AZTEC_LEAN_ARMY` (the shared
/// `army_war_extra` is 1 since 2026-11-06, 5 before).
const AZTEC_WAR_EXTRA: i32 = 1;

/// Production value of a troop the garrison floor still misses (one per city, Normal plus one),
/// and under gene `swiss_playbook` of the Redoubt that replaces it.
const GARRISON_FLOOR_VALUE: i32 = 2200;
/// A capital a known rival unit can reach (`capital_pressed`): its garrison and Walls outrank
/// every other city's build, because its fall ends the capitals victory race for us.
const CAPITAL_PRESSED_VALUE: i32 = 4000;

/// Leave fortification during a siege to the defense plan, which checks the garrison.
fn is_walls_work(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Building { building }
        if data::building_family(building) == BuildingKind::Walls
            || matches!(building, BuildingKind::UpgradeWalls | BuildingKind::WallsOfConstantinople))
}

fn item_is_settler(item: Option<ProductionItem>) -> bool {
    item == Some(ProductionItem::Unit {
        unit: UnitKind::Settler,
    })
}

/// A city's base worth, in the AI's half Production points: what a Settler cost before the 2026-10-22
/// retune (150 listed, 75 here). The Settler's price fell to 70 so the opening holds; the worth of a
/// city the AI weighs against its units did not.
const CITY_KEEP_BASE: i32 = 75;

/// A city's worth when weighing what to risk for it, in Production: a Settler's base cost
/// plus its grown population, more for a capital.
/// `city_keep_value` of a city founded now with `population` (not a capital).
pub(crate) fn new_city_keep_value(population: i32) -> i32 {
    CITY_KEEP_BASE + 20 * population
}

pub(crate) fn city_keep_value(city: &CityView) -> i32 {
    CITY_KEEP_BASE + 20 * city.population + if city.is_capital { 40 } else { 0 }
}

/// Empire-wide counts, updated as idle cities pick items so later cities see earlier picks.
#[derive(Clone, Copy)]
struct Tally {
    army: i32,
    rangers: i32,
    scouts: i32,
    /// Settlers alive plus settlers being produced.
    settler_pipeline: i32,
    relay_started: bool,
    /// Distinct good sites available (capped).
    sites: i32,
}

impl Tally {
    fn add(&mut self, item: ProductionItem) {
        match item {
            ProductionItem::Unit {
                unit: UnitKind::Settler,
            } => self.settler_pipeline += 1,
            ProductionItem::Unit {
                unit: UnitKind::Scout,
            } => self.scouts += 1,
            ProductionItem::Unit { unit } if composition::is_ranged_line(unit) => {
                self.army += 1;
                self.rangers += 1;
            }
            item if is_military_unit(item) => self.army += 1,
            item if legatum_core::data::is_great_work_item(item) => self.relay_started = true,
            _ => {}
        }
    }
}

/// Most a class is worth for countering the enemy army we can see, in production value.
const MATCHUP_VALUE: i32 = 300;
/// Most a class gains for being under its share of our own army.
const BALANCE_VALUE: i32 = 100;
const RUSH_MOUNTED_VALUE: i32 = 100;
/// Very Easy and Easy's war army above the garrison: the shared `army_war_extra` before Normal went lean.
const EASIER_WAR_EXTRA: i32 = 5;

pub(crate) fn is_military_unit(item: ProductionItem) -> bool {
    matches!(item, ProductionItem::Unit { unit } if composition::is_combat(unit))
}

impl Planner<'_> {
    /// The legal generation for a class in this city's researched production list.
    /// A missing strategic resource permits exactly one step down the upgrade line.
    pub(crate) fn purchase_generation(&self, city: &CityView, kind: UnitKind) -> Option<UnitKind> {
        let ladder: &[UnitKind] = match composition::class(kind)? {
            legatum_core::UnitClass::Melee => &composition::MELEE_LADDER,
            legatum_core::UnitClass::Ranged => &composition::RANGED_LADDER,
            legatum_core::UnitClass::Mounted => &composition::MOUNTED_LADDER,
            legatum_core::UnitClass::Air => return Some(kind),
        };
        let options = &city.detail.as_ref()?.options;
        let (index, newest) = ladder.iter().enumerate().find_map(|(index, unit)| {
            options
                .iter()
                .find(|o| o.item == ProductionItem::Unit { unit: *unit })
                .map(|o| (index, o))
        })?;
        if newest.buy_block == Some(legatum_core::economy::BuyBlock::Resource) {
            ladder.get(index + 1).copied()
        } else {
            Some(ladder[index])
        }
    }

    /// The city has no body and falls this resolution turn without one. Only a
    /// recruit that keeps it standing through the forecast qualifies for the
    /// cheapest-body exception.
    pub(crate) fn purchase_rescue(
        &self,
        city: &CityView,
        available: i32,
    ) -> Option<(UnitKind, i32)> {
        let before = self.defense_risk(city, None);
        if self
            .ctx
            .own_units
            .iter()
            .any(|u| u.military && u.pos == city.pos)
            || before.turns_to_fall != Some(1)
        {
            return None;
        }
        city.detail
            .as_ref()?
            .options
            .iter()
            .filter_map(|o| {
                let ProductionItem::Unit { unit } = o.item else {
                    return None;
                };
                if !composition::is_combat(unit)
                    || !matches!(
                        o.buy_block,
                        None | Some(legatum_core::economy::BuyBlock::NotEnoughGold)
                    )
                {
                    return None;
                }
                let cost = o.buy_cost.filter(|cost| *cost <= available)?;
                (!self
                    .defense_risk(city, Some(purchased_defender(self.view(), city, unit)))
                    .falls)
                    .then_some((unit, cost))
            })
            .min_by_key(|(unit, cost)| (*cost, *unit))
    }

    /// All military Gold-buy passes run before this check. It also catches a pass
    /// whose own shortlist omitted the newest recruit because it was dearer.
    pub(crate) fn enforce_purchase_generation(&mut self) {
        if self.difficulty != AiDifficulty::Normal {
            return;
        }
        let mut gold = self.gold_left;
        let mut orders = self.orders.clone();
        let mut removed = std::collections::BTreeSet::new();
        for index in 0..orders.len() {
            let (city, old_unit) = match orders[index] {
                Order::BuyItem {
                    city,
                    item: ProductionItem::Unit { unit },
                } => (city, unit),
                _ => continue,
            };
            if !composition::is_combat(old_unit) {
                continue;
            }
            let Some(home) = self.ctx.own_cities.iter().copied().find(|c| c.id == city) else {
                continue;
            };
            let Some(detail) = home.detail.as_ref() else {
                continue;
            };
            let old_cost = detail
                .options
                .iter()
                .find(|o| o.item == ProductionItem::Unit { unit: old_unit })
                .and_then(|o| o.buy_cost)
                .unwrap_or(0);
            let available = gold.saturating_add(old_cost);
            let rescue = self.purchase_rescue(home, available);
            let replacement = rescue.or_else(|| {
                let wanted = self.purchase_generation(home, old_unit)?;
                let option = detail
                    .options
                    .iter()
                    .find(|o| o.item == ProductionItem::Unit { unit: wanted })?;
                if !matches!(
                    option.buy_block,
                    None | Some(legatum_core::economy::BuyBlock::NotEnoughGold)
                ) {
                    return None;
                }
                let cost = option.buy_cost.filter(|cost| *cost <= available)?;
                // A discretionary replacement must not take materials other orders or the Bombers
                // need; emergency rescues and Defend buys retain their exception.
                if !self.defend_buy_cities.contains(&city) {
                    let other_orders: Vec<Order> = orders
                        .iter()
                        .enumerate()
                        .filter(|&(j, _)| j != index && !removed.contains(&j))
                        .map(|(_, o)| o.clone())
                        .collect();
                    if self.materials_refuse(wanted, &other_orders) {
                        return None;
                    }
                }
                Some((wanted, cost))
            });
            if let Some((wanted, cost)) = replacement {
                if wanted != old_unit {
                    crate::buy_trace::replace_item(
                        self.view().me,
                        city,
                        ProductionItem::Unit { unit: old_unit },
                        ProductionItem::Unit { unit: wanted },
                    );
                }
                if rescue.is_some() {
                    crate::buy_trace::mark_floor_rescue(
                        self.view().me,
                        city,
                        ProductionItem::Unit { unit: wanted },
                    );
                }
                orders[index] = Order::BuyItem {
                    city,
                    item: ProductionItem::Unit { unit: wanted },
                };
                gold = available - cost;
            } else {
                removed.insert(index);
                gold = available;
            }
        }
        self.orders = orders
            .into_iter()
            .enumerate()
            .filter_map(|(i, o)| (!removed.contains(&i)).then_some(o))
            .collect();
        self.gold_left = gold;
    }

    /// Value of a fresh military purchase per Gold: on Normal by combat against the visible foes
    /// (aircraft, and every other level, by plain strength).
    pub(crate) fn military_purchase_score(&self, kind: UnitKind, cost: i32, pos: Hex) -> i32 {
        if self.difficulty == AiDifficulty::Normal
            && composition::is_combat(kind)
            && let Some(city) = self.ctx.own_cities.iter().copied().find(|c| c.pos == pos)
        {
            if let Some((rescue, _)) = self.purchase_rescue(city, self.gold_left.max(cost)) {
                return if kind == rescue {
                    1_000_000 - cost
                } else {
                    -1_000_000
                };
            }
            if self.purchase_generation(city, kind) != Some(kind) {
                return -1_000_000;
            }
        }
        // One price can give two units, so judge each by its share of it.
        let cost = cost
            / legatum_core::economy::units_made(
                &self.view().rule_experiments,
                self.faction,
                ProductionItem::Unit { unit: kind },
            );
        if self.difficulty != AiDifficulty::Normal || data::is_aircraft(kind) {
            return self.purchase_combat_strength(kind, pos).max(0) * 1000 / cost.max(1);
        }
        let v = self.view();
        let stats = v.rule_experiments.unit_stats_for(self.faction, kind);
        let strength = stats.strength.max(stats.ranged);
        let off = v.rule_experiments.faction_rules_off;
        let foes: Vec<_> = v
            .units
            .iter()
            .filter(|e| {
                e.military
                    && composition::is_combat(e.kind)
                    && !v.same_team(v.me, e.owner)
                    && !(e.owner.is_barbarian() && v.barbarians_spare_me())
                    && e.pos.distance(pos) <= 12
            })
            .collect();
        // A newly trained old unit still needs the whole researched refit chain. Its
        // purchase price alone understates what it costs to field in this war.
        let mut refit = 0;
        let mut next = kind;
        while let Some(to) = data::unit_stats(next).upgrades_to {
            if !data::unit_requires(v.rule_experiments, to)
                .is_none_or(|t| v.research.known.contains(&t))
            {
                break;
            }
            refit += legatum_core::rules::units::upgrade_cost_for(self.faction, next).unwrap_or(0);
            next = to;
        }
        let price = cost.saturating_add(refit).max(1);
        let mobility = 100 + (stats.moves - 2).max(0) * 18;
        if foes.is_empty() {
            return ((i64::from(strength) * i64::from(strength) * i64::from(mobility) * 10)
                / i64::from(price))
            .min(i64::from(i32::MAX)) as i32;
        }
        // Reuse the engine's exact damage forecast for a visible enemy this unit can
        // attack from its purchase tile. More distant and peaceful rivals are valued
        // with the same combat strength and damage functions until a legal fight exists.
        let projected = foes
            .iter()
            .any(|e| v.at_war(v.me, e.owner) && e.pos.distance(pos) <= 3)
            .then(|| {
                let mut projected = v.clone();
                let recruit = purchased_defender(
                    v,
                    self.ctx
                        .own_cities
                        .iter()
                        .copied()
                        .find(|c| c.pos == pos)
                        .expect("purchase city"),
                    kind,
                );
                let mut units = v.units.to_vec();
                units.push(recruit);
                projected.units = units.into();
                projected
            });
        let mut value = 0i64;
        let own_cut = self.own_strength_cut();
        let cut = legatum_core::handicap::cut_strength;
        for enemy in &foes {
            let own_bonus =
                legatum_core::combat::class_bonus_for_rules(off, self.faction, kind, enemy.kind).1;
            let enemy_bonus = legatum_core::combat::class_bonus_for_rules(
                off,
                v.faction_of(enemy.owner),
                enemy.kind,
                kind,
            )
            .1;
            let attack = if stats.ranged > 0 {
                stats.ranged
            } else {
                stats.strength
            };
            let mode = if stats.ranged > 0 && enemy.pos.distance(pos) <= stats.range {
                legatum_core::AttackMode::Ranged
            } else {
                legatum_core::AttackMode::Melee
            };
            let dealt = projected
                .as_ref()
                .filter(|_| enemy.pos.distance(pos) <= 3)
                .and_then(|projected| {
                    legatum_core::forecast_attack_mode_quiet(
                        projected,
                        legatum_core::UnitId(u32::MAX),
                        enemy.pos,
                        mode,
                    )
                })
                .map(|f| f.expected_damage_to_defender)
                .unwrap_or_else(|| {
                    legatum_core::combat::base_damage(
                        cut(own_cut, attack) + own_bonus,
                        cut(enemy.handicap, enemy.strength) + enemy_bonus,
                    )
                });
            let received = legatum_core::combat::base_damage(
                cut(enemy.handicap, enemy.strength.max(enemy.ranged)) + enemy_bonus,
                cut(own_cut, stats.strength) + own_bonus,
            );
            // A shooter can fire before the reply, but a unit that dies in its first
            // exchange has little value in a second fight. A city rescue is checked by
            // defense_risk at its call site and is never rejected by this estimate.
            let endurance = if received >= data::UNIT_HP {
                15
            } else if received * 2 >= data::UNIT_HP {
                55
            } else {
                100
            };
            value += i64::from(dealt.max(1)) * i64::from(endurance);
        }
        ((value * i64::from(mobility) / i64::try_from(foes.len()).unwrap_or(1) / i64::from(price))
            .min(i64::from(i32::MAX))) as i32
    }

    /// Keep Gold briefly when the only affordable troop is much worse per Gold
    /// than a trainable one. A purchase in a falling city must extend its survival
    /// clock; Gold and upgrade comparisons still decide whether the delay is worth it.
    pub(crate) fn military_purchase_viable(
        &self,
        city: &CityView,
        kind: UnitKind,
        cost: i32,
    ) -> bool {
        if self.difficulty != AiDifficulty::Normal {
            return true;
        }
        let before = self.defense_risk(city, None);
        if before.falls {
            let after = self.defense_risk(city, Some(purchased_defender(self.view(), city, kind)));
            return !after.falls;
        }
        // A strong city shields its garrison through the first exchanges. When a
        // front arrives next turn, an affordable old body can buy time there
        // even if a stronger recruit is several income turns away.
        let strength = legatum_core::handicap::cut_strength(
            self.own_strength_cut(),
            self.view()
                .rule_experiments
                .unit_stats_for(self.faction, kind)
                .strength,
        );
        if strength > 0
            && city.hp >= city.max_hp / 2
            && city.strength >= strength.saturating_mul(4)
            && self
                .door_fronts()
                .iter()
                .any(|front| front.city == city.id && front.arrival <= 1 && front.gap() > 0)
        {
            return true;
        }
        let Some(detail) = city.detail.as_ref() else {
            return true;
        };
        let income = self.view().economy.gold_per_turn.total.max(0);
        let horizon_gold = self.gold_left.saturating_add(income.saturating_mul(5));
        let score = self.military_purchase_score(kind, cost, city.pos);
        !detail.options.iter().any(|option| {
            let ProductionItem::Unit { unit } = option.item else {
                return false;
            };
            composition::is_combat(unit)
                && matches!(
                    option.buy_block,
                    None | Some(legatum_core::economy::BuyBlock::NotEnoughGold)
                )
                && option.buy_cost.is_some_and(|quote| {
                    quote > cost
                        && quote <= horizon_gold
                        && self.military_purchase_score(unit, quote, city.pos)
                            >= score.saturating_mul(2)
                })
        })
    }

    /// The researched upgrade of a unit already in the army is due shortly. Spend now only
    /// when the city is forecast to fall before that upgrade can arrive.
    pub(crate) fn military_upgrade_hold(&self, city: &CityView) -> bool {
        if self.difficulty != AiDifficulty::Normal {
            return false;
        }
        let v = self.view();
        let Some(tech) = v.research.current else {
            return false;
        };
        let Some(research_turns) = v.research.turns_left.filter(|n| *n <= 3) else {
            return false;
        };
        if self
            .defense_risk(city, None)
            .turns_to_fall
            .is_some_and(|fall| fall <= research_turns)
        {
            return false;
        }
        self.ctx.own_units.iter().any(|u| {
            composition::is_combat(u.kind)
                && data::unit_stats(u.kind).upgrades_to.is_some_and(|to| {
                    data::unit_requires(self.view().rule_experiments, to) == Some(tech)
                })
        })
    }

    pub(crate) fn production_defense_trace(&self) -> Vec<ProductionDefenseTrace> {
        self.ctx
            .own_cities
            .iter()
            .enumerate()
            .map(|(i, c)| ProductionDefenseTrace {
                city: c.id,
                threat: self.ctx.threat[i],
                local_defense: self.local_defense(c),
                falls: self.defense_risk(c, None).falls,
                exposure: self.threat_exposure(c),
                early_warning: 0,
            })
            .collect()
    }

    fn swiss_market_priority(&self) -> i32 {
        if self.difficulty == legatum_core::AiDifficulty::Normal
            && self.faction == Faction::Switzerland
            && self.goal_pending()
            && self.rule_on(legatum_core::experiments::FactionRule::SwissTolls)
        {
            self.decisions.swiss_market_priority
        } else {
            0
        }
    }

    /// A lone surviving city cannot spend its next build on a Settler while a
    /// wartime army was recently seen close to the gate. This also covers the
    /// turn after another city falls, when terrain sight hides its new owner.
    fn last_city_front(&self, city: &CityView) -> bool {
        self.ctx.own_cities.len() == 1
            && (self.ctx.enemy_units.iter().any(|enemy| {
                enemy.military
                    && !enemy.owner.is_barbarian()
                    && self.view().at_war(self.view().me, enemy.owner)
                    && enemy.pos.distance(city.pos) <= self.decisions.lone_city_radius
            }) || self.ctx.remembered_threats.iter().any(|enemy| {
                self.view().turn.saturating_sub(enemy.seen_turn) <= 5
                    && !enemy.owner.is_barbarian()
                    && self.view().at_war(self.view().me, enemy.owner)
                    && enemy.pos.distance(city.pos) <= self.decisions.lone_city_radius
            }))
    }

    /// What losing this unit would cost us, in Production: its Production value scaled by
    /// health, plus the stake it holds. The only defender standing in a city at risk
    /// carries that city (a newly captured city in resistance, a damaged one, or one with
    /// enemies in sight or recent memory), and a unit beside an enemy city we are at war
    /// with carries part of the siege.
    pub(crate) fn unit_keep_value(&self, u: &UnitView) -> i32 {
        let mut value = crate::tuned(
            self.view()
                .rule_experiments
                .unit_stats_for(self.faction, u.kind)
                .cost,
        ) * u.hp.max(1)
            / data::UNIT_HP;
        if let Some((i, city)) = self
            .ctx
            .own_cities
            .iter()
            .enumerate()
            .find(|(_, c)| c.pos == u.pos)
        {
            let resistance = city.detail.as_ref().is_some_and(|d| d.resistance > 0);
            let enemies_near = self
                .ctx
                .threat_units
                .iter()
                .any(|e| e.military && e.pos.distance(city.pos) <= 6)
                || self
                    .ctx
                    .remembered_threats
                    .iter()
                    .any(|o| o.pos.distance(city.pos) <= 6)
                || self
                    .ctx
                    .enemy_cities
                    .iter()
                    .any(|e| e.pos.distance(city.pos) <= 6);
            let at_risk =
                self.ctx.threat[i] > 0 || city.hp < city.max_hp || resistance || enemies_near;
            let stake = city_keep_value(city);
            value += if at_risk { stake } else { stake / 4 };
        }
        if self
            .ctx
            .enemy_cities
            .iter()
            .any(|c| c.pos.distance(u.pos) <= 2 && c.hp > 0)
        {
            value += value / 2;
        }
        value
    }

    /// Disband the units we value least until this turn's upkeep is payable. Leaving the
    /// shortfall to the engine is no bargain: a bankrupt treasury resets to zero and loses its
    /// costliest unit wherever it stands (`rules::cities::bankruptcy_victim`), and a
    /// structural deficit repeats that every turn (campaign funding audit, 2026-10-04: an
    /// AI that deferred to the engine lost 978 of its costliest units to bankruptcy in 100
    /// games, against 68 on master). Units far from the front go first, committed campaign
    /// units next-to-last, and `allocation.protected_units` / active operation roster units
    /// strictly as an absolute last resort when disbanding every non-protected unit is still
    /// insufficient to prevent engine bankruptcy (emitting a typed override trace row).
    /// Disbanded units leave `ctx.own_units` immediately so later upkeep and army counts
    /// this turn see the saving.
    fn settle_insolvency(&mut self, deficit: i32) {
        if deficit <= 0 {
            return;
        }
        // Least valuable first. At equal value the weaker fighter goes. Allocation-protected
        // units sort strictly last so they are disbanded only when bankruptcy forces it.
        let mut candidates: Vec<(bool, bool, bool, bool, i32, i32, legatum_core::UnitId)> = self
            .ctx
            .own_units
            .iter()
            .filter(|u| data::pays_upkeep(u.kind) && !self.has_acted(u.id))
            .map(|u| {
                (
                    self.unit_protected_by_allocation(u.id),
                    self.campaign_protects(u.id),
                    self.defending(u.pos),
                    self.at_front(u.pos),
                    self.unit_keep_value(u),
                    u.strength.max(u.ranged),
                    u.id,
                )
            })
            .collect();
        candidates.sort();
        let mut units = self.upkeep_unit_count() + self.planned_military_purchases();
        let (mut saved, mut chosen) = (0, Vec::new());
        for (alloc_protected, _, _, _, _, _, id) in candidates {
            if saved >= deficit {
                break;
            }
            let saving =
                self.engine_military_upkeep(units) - self.engine_military_upkeep(units - 1);
            if saving <= 0 {
                break;
            }
            units -= 1;
            saved += saving;
            chosen.push((id, alloc_protected));
        }
        if saved < deficit {
            // The engine disbands its victim anyway; extra disbands would only add losses.
            return;
        }
        for (id, alloc_protected) in chosen {
            if self.unit_order(id, Order::DisbandUnit { unit: id }) {
                self.remove_own_unit(id);
                if alloc_protected && let Some(trace) = &self.decision_trace {
                    let mut row = crate::DecisionOption::new(
                        "allocation",
                        format!("protected_unit={id:?}"),
                        "overridden",
                    );
                    row.gate = Some("bankruptcy_insolvency".into());
                    row.commitment = Some("bankruptcy_override".into());
                    row.displaced_by = Some(format!(
                        "bankruptcy deficit ({deficit}g) forced last-resort disband of protected unit {id:?}"
                    ));
                    trace.borrow_mut().push(row);
                }
            }
        }
    }

    /// The engine's own forecast already says this turn ends with the treasury negative
    /// unless something changes (`view.economy.bankruptcy`, current queues/positions held
    /// fixed, no new orders). Unit orders resolve before the economy phase
    /// (`unit_phases_before_cities` precedes `cities::process_cities`), so disbanding now
    /// keeps this turn's upkeep payable and preempts the engine's bankruptcy disband when
    /// that loses less. (rush-defense, user run 2026-10-04: the old rule disbanded three
    /// units in one turn to cover 3 Gold, including the only garrison of the city captured
    /// the turn before.)
    fn disband_insolvent_unit(&mut self) {
        if let Some(b) = &self.view().economy.bankruptcy {
            self.settle_insolvency(-b.gold.total - self.campaign_income_delta());
        }
    }

    pub(crate) fn campaign_income_delta(&self) -> i32 {
        crate::funding::production_income_delta(self.view(), &self.orders)
    }

    /// A campaign's treasury clock owns the production choice before bankruptcy reacts.
    /// Changing the active build changes automatic tile focus this turn; Gold projects or
    /// Markets add income, while interrupting a finishing nonessential troop avoids upkeep.
    pub(crate) fn fund_campaign_clock(&mut self) {
        // A siege that captures on the last payable turn still needs to hold through
        // resistance, when the new city yields no income. Extend the runway early
        // with a unit outside the committed force, before bankruptcy chooses a captor.
        if let Some(active) = &self.campaigns.active
            && let Some(deadline) = active.deadline
            && let Some(city) = self.view().cities.iter().find(|c| c.id == active.target)
            && let Some((capture_turns, _)) = self.campaign_siege_estimate(city, &active.committed)
        {
            let holding_turns = (data::CAPTURE_RESISTANCE_TURNS) + 1;
            if deadline
                <= self
                    .view()
                    .turn
                    .saturating_add(capture_turns.max(0) as u32 + holding_turns as u32)
            {
                let target = city.pos;
                let army = self.upkeep_unit_count();
                let candidate = self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| {
                        data::pays_upkeep(u.kind)
                            && !self.has_acted(u.id)
                            && !self.campaign_protects(u.id)
                    })
                    .filter(|_| {
                        self.engine_military_upkeep(army) > self.engine_military_upkeep(army - 1)
                    })
                    .min_by_key(|u| {
                        (
                            self.defending(u.pos),
                            u.pos.distance(target) <= 4,
                            self.unit_keep_value(u),
                            u.id,
                        )
                    })
                    .map(|u| u.id);
                if let Some(id) = candidate
                    && self.unit_order(id, Order::DisbandUnit { unit: id })
                {
                    self.remove_own_unit(id);
                }
            }
        }
        let deadline = self
            .campaigns
            .active
            .as_ref()
            .and_then(|c| c.deadline)
            .or_else(|| {
                self.campaigns
                    .held_capture
                    .as_ref()
                    .and_then(|_| self.campaign_deadline())
            });
        let Some(deadline) = deadline else { return };
        for c in &self.ctx.own_cities {
            let Some(d) = &c.detail else { continue };
            if d.resistance > 0 || self.defend_controls_production(c.id) {
                continue;
            }
            let finishing_troop = d.producing.is_some_and(is_military_unit)
                && d.turns_to_complete.is_some_and(|n| {
                    n >= 0 && n as u32 <= deadline.saturating_sub(self.view().turn)
                });
            let best = d
                .options
                .iter()
                .filter(|o| !matches!(o.item, ProductionItem::Unit { .. }))
                .filter(|o| self.gold_swap_allows(c, d, o) && self.best_wonder_site(d, o))
                .filter(|o| {
                    o.yields.total.gold > d.yields.total.gold
                        || finishing_troop
                        || d.producing.is_none()
                })
                .max_by_key(|o| {
                    (
                        o.yields.total.gold - d.yields.total.gold,
                        -o.turns,
                        std::cmp::Reverse(o.item),
                    )
                });
            if let Some(opt) = best
                && d.producing != Some(opt.item)
            {
                self.orders.push(Order::SetProduction {
                    city: c.id,
                    item: opt.item,
                });
            }
        }
    }

    /// The forecast above runs before this turn's own spending: an emergency purchase that
    /// saves a falling city can itself be what tips net gold negative this turn (a bought
    /// unit's upkeep is paid the same turn it completes). Re-check after every purchase
    /// this turn is decided, using existing units (never the one just bought).
    pub(crate) fn disband_if_this_turn_overspent(&mut self) {
        // Credit back start-of-turn upkeep so disbands and this turn's buys reflect live income.
        let original = self
            .view()
            .units
            .iter()
            .filter(|u| u.owner == self.ctx.me && legatum_core::data::pays_upkeep(u.kind))
            .count() as i32;
        let original_upkeep = self.military_upkeep_at(original);
        let current = self.upkeep_unit_count();
        let projected_upkeep = self.military_upkeep_at(current + self.planned_military_purchases());
        let projected = if self.difficulty == AiDifficulty::Normal {
            self.gold_left + self.planned_net_gold(0)
        } else {
            self.gold_left + self.view().economy.gold_per_turn.total + original_upkeep
                - projected_upkeep
                + self.campaign_income_delta()
        };
        self.settle_insolvency(-projected);
    }

    /// Budget upkeep at its actual next-unit boundary, including this turn's purchases.
    pub(crate) fn marginal_military_upkeep(&self) -> i32 {
        let units = self.upkeep_unit_count() + self.planned_military_purchases();
        self.military_upkeep_at(units + 1) - self.military_upkeep_at(units)
    }

    /// Own units that count toward unit upkeep: armed military, never Scouts or civilians.
    pub(crate) fn upkeep_unit_count(&self) -> i32 {
        self.ctx
            .own_units
            .iter()
            .filter(|u| legatum_core::data::pays_upkeep(u.kind))
            .count() as i32
    }

    pub(crate) fn planned_military_purchases(&self) -> i32 {
        self.orders
            .iter()
            .map(|order| match *order {
                Order::BuyItem {
                    item: item @ ProductionItem::Unit { unit },
                    ..
                } if legatum_core::data::pays_upkeep(unit) => legatum_core::economy::units_made(
                    &self.view().rule_experiments,
                    self.faction,
                    item,
                ),
                _ => 0,
            })
            .sum()
    }

    fn military_upkeep_at(&self, units: i32) -> i32 {
        if self.no_gold() {
            return 0;
        }
        if self.faction != Faction::Switzerland {
            return units * legatum_core::data::military_upkeep(self.faction);
        }
        self.engine_military_upkeep(units)
    }

    /// The engine's upkeep for this many military units: the free allowance, the faction
    /// rate and Strategic Logistics (`economy::upkeep_breakdown`). What a disband saves.
    pub(crate) fn engine_military_upkeep(&self, units: i32) -> i32 {
        crate::funding::engine_military_upkeep_for(self.view(), self.faction, units)
    }

    pub fn plan_cities(&mut self) {
        self.tag_buys("siege_or_hold");
        self.fund_campaign_clock();
        self.disband_insolvent_unit();
        if self.faction == Faction::Byzantium && self.difficulty == AiDifficulty::Normal {
            self.buy_byz_capital_defense();
            self.tag_buys("byz_capital_defense");
        }
        self.buy_emergency_defender();
        self.tag_buys("emergency");
        if self.normal_defense() {
            // Rescue every threatened front before optional faction/title spending.
            // Each iteration consumes one city purchase slot, bounding the loop.
            while self.buy_emergency_defender() {}
            self.tag_buys("hard_rescue");
            self.buy_ready_defenders();
            self.tag_buys("ready_defenders");
        }
        // Committed `OperationKind::Defend`: set urgent Walls or fast defender production first.
        self.pass("defend_production");
        self.defend_city_production();
        // Gene `door_defense`: close each visible front's gap before optional refits.
        self.pass("door");
        self.plan_door_defense();
        self.tag_buys("door");
        self.pass("modernization");
        self.plan_modernization();
        self.retire_obsolete();
        self.tag_buys("modernization");
        if !(self.faction == Faction::Byzantium && self.difficulty == AiDifficulty::Normal) {
            self.buy_byz_capital_defense();
            self.tag_buys("byz_capital_defense");
        }
        self.pass("emergency_production");
        self.plan_emergency_production();
        self.tag_buys("emergency_production");
        let mut defensive_buys = self.purchase_orders();
        self.pass("faction_goal");
        self.plan_faction_goal();
        self.tag_buys("faction_goal");
        self.pass("victory");
        self.plan_victory();
        self.tag_buys("victory");
        let ctx = &self.ctx;
        let mut tally = Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: -1,
        };
        for u in &ctx.own_units {
            tally.add(ProductionItem::Unit { unit: u.kind });
        }
        for c in &ctx.own_cities {
            let d = c.detail.as_ref().expect("own city detail");
            let producing = self
                .orders
                .iter()
                .find_map(|o| match o {
                    Order::SetProduction { city, item } if *city == c.id => Some(*item),
                    _ => None,
                })
                .or(d.producing);
            if let Some(item) = producing {
                tally.add(item);
            }
        }
        // Purchases are independent of the production queue. Count immediate units,
        // then choose one useful purchase before assigning the remaining construction.
        for order in &self.orders {
            if let Order::BuyItem { item, .. } = order {
                tally.add(*item);
            }
        }
        let before_threat = self.purchase_orders();
        self.pass("threat");
        self.plan_threat_defense();
        self.tag_buys("threat");
        defensive_buys.extend(
            self.purchase_orders()
                .into_iter()
                .filter(|o| !before_threat.contains(o)),
        );
        self.pass("air_guard");
        self.plan_air_guard();
        self.tag_buys("air_guard");
        self.pass("air_offense_buy");
        self.plan_air_offense_buys();
        self.tag_buys("air_offense_buy");
        self.pass("air_offense_prod");
        self.plan_air_offense_production();
        if self.plays_missions() {
            self.mission_buys();
        }
        self.plan_buy(&mut tally);
        self.tag_buys("routine");

        self.pass("routine_production");
        if self.plays_missions() {
            self.mission_production();
        }
        self.start_settler_on_growth(&mut tally);
        let mut cities: Vec<(usize, &CityView)> =
            self.ctx.own_cities.iter().copied().enumerate().collect();
        // Allocate scarce Oil to the highest-valued option across aircraft, ground, and Labs.
        let oil = legatum_core::resources::Resource::Oil;
        let spare_oil = self.stock_left().uses(SupplyKind::Oil);
        let can_assign = |c: &CityView| {
            c.detail.as_ref().is_some_and(|d| {
                crate::provinces::open_to_orders(c)
                    && d.resistance <= 0
                    && !self
                        .orders
                        .iter()
                        .any(|o| matches!(o, Order::SetProduction { city, .. } if *city == c.id))
            })
        };
        let oil_cities = cities
            .iter()
            .filter(|(_, c)| {
                can_assign(c)
                    && c.detail
                        .as_ref()
                        .is_some_and(|d| d.options.iter().any(|o| o.supply_need == Some(oil)))
            })
            .count() as i32;
        if spare_oil > 0 && oil_cities > spare_oil {
            cities.sort_by_key(|(ci, c)| {
                let bid = c.detail.as_ref().filter(|_| can_assign(c)).map_or(0, |d| {
                    d.options
                        .iter()
                        .filter(|o| o.supply_need == Some(oil))
                        .map(|o| {
                            let value = self.item_value(*ci, c, o, &tally)
                                * self.strategy.map_or(100, |s| s.production_weight(o.item))
                                / 100;
                            value.max(0) * 60 / (o.turns.clamp(0, 400) + 60)
                        })
                        .max()
                        .unwrap_or(0)
                });
                (-bid, c.id)
            });
        }
        for (ci, c) in cities {
            let d = c.detail.as_ref().expect("own city detail");
            if d.occupied {
                continue;
            }
            let defend_city = self.defend_controls_production(c.id);
            let abandon_wonder = !defend_city
                && d.producing.is_some_and(data::is_great_work_item)
                && !self.work_plan().is_some_and(|plan| {
                    plan.host == c.id && matches!(d.producing,
                        Some(ProductionItem::Building { building } | ProductionItem::Wonder { building, .. })
                        if building == plan.building)
                });
            let reconsider = !defend_city
                && self.decisions.modernization_value > 0
                && matches!(d.producing, Some(ProductionItem::Unit { unit }) if composition::is_combat(unit))
                && !self.door_cities.contains(&c.id);
            let mut city_tally = tally;
            if reconsider && let Some(ProductionItem::Unit { unit }) = d.producing {
                city_tally.army -= 1;
                city_tally.rangers -= i32::from(composition::is_ranged_line(unit));
            }
            let egypt_stalled = !defend_city
                && self.faction == Faction::Egypt
                && self.difficulty == AiDifficulty::Normal
                && self.decisions.egypt_food_buildings > 0
                && self.view().rule_experiments.egypt_construction()
                && matches!(d.producing, Some(ProductionItem::Building { .. }))
                && d.yields.total.food <= 2 * c.population;
            if (reconsider || abandon_wonder || egypt_stalled
                || crate::provinces::open_to_orders(c))
                && d.resistance <= 0
                && !self
                    .orders
                    .iter()
                    .any(|o| matches!(o, Order::SetProduction { city, .. } if *city == c.id))
                && let Some(item) = self.choose_item(ci, c, &city_tally)
                && d.producing != Some(item)
                && !(reconsider && self.keeps_unit_build(d, item))
                // A tile improvement bought this turn is done: it can't also be set as production.
                && !self.orders.iter().any(|o| {
                    matches!(o, Order::BuyItem { city, item: bought }
                        if *city == c.id && *bought == item && matches!(item, ProductionItem::Improvement { .. }))
                })
                && !self.runs_itself(c, item)
            {
                self.orders.push(Order::SetProduction { city: c.id, item });
                tally = city_tally;
                tally.add(item);
            }
            if egypt_stalled
                && !self.orders.iter().any(|o| {
                    matches!(o,
                    Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                        if *city == c.id)
                })
            {
                // With nothing useful to train, park the building's own progress and
                // let this city grow until Food can fund it again.
                self.orders.push(Order::SetProductionQueue {
                    city: c.id,
                    queue: Vec::new(),
                });
            }
        }
        self.keep_guard_builds();
        if self.difficulty == AiDifficulty::Normal {
            self.air_orders_claim_oil_first();
        }
        self.drop_set_production_blocked_by_buys();
        // The reserve ledger closes the turn: troops the runway can't pay for pause in
        // non-front cities, optional purchases that would leave it short are withdrawn, and
        // only then are far-from-front units cut (`funding.rs`).
        self.pass("fund_production_runway");
        self.fund_production_runway();
        self.veto_unfunded_purchases(&defensive_buys);
        self.veto_plan_reserve(&defensive_buys);
        self.trim_unfunded_army();
        self.disband_if_this_turn_overspent();
    }

    /// The population `item` takes from its city (Settler, or Russian Mass Conscription land
    /// military, 1 for each unit). Falls back to `UnitKind::Settler` when a synthetic test view
    /// omits `ProductionOption::consumes_population`.
    fn population_taken(detail: &CityDetail, item: ProductionItem) -> i32 {
        let taken = (detail.options.iter())
            .find(|o| o.item == item && o.consumes_population)
            .map_or(0, |o| o.units);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        taken.max(i32::from(item == settler))
    }

    /// Whether `Order::SetProduction { city: city_id, item }` is invalidated by surviving
    /// `Order::BuyItem` orders already in `self.orders` (mirroring
    /// `legatum_core::rules::cities::validate_city_orders` / `economy::production_blocker`).
    pub(crate) fn set_production_blocked_by_buys(
        &self,
        city_id: legatum_core::CityId,
        item: ProductionItem,
    ) -> bool {
        let Some(city) = self.ctx.own_cities.iter().find(|c| c.id == city_id) else {
            return false;
        };
        let Some(detail) = city.detail.as_ref() else {
            return false;
        };
        let mut pop_after_buys = city.population;
        let mut wall_upgrades_bought: u8 = 0;

        for order in &self.orders {
            let Order::BuyItem {
                city: buy_city,
                item: bought,
            } = *order
            else {
                continue;
            };
            // Cross-city unique / empire-wide buildings (Great Works, Yam Relay, Imperial Diwan).
            if let (
                ProductionItem::Building { building: b_bought }
                | ProductionItem::Wonder {
                    building: b_bought, ..
                },
                ProductionItem::Building { building: b_req }
                | ProductionItem::Wonder {
                    building: b_req, ..
                },
            ) = (bought, item)
                && b_bought == b_req
                && (data::is_great_work(b_req)
                    || matches!(
                        b_req,
                        BuildingKind::YamRelayStation | BuildingKind::ImperialDiwan
                    ))
            {
                return true;
            }
            if buy_city != city_id {
                continue;
            }
            pop_after_buys -= Self::population_taken(detail, bought);
            match bought {
                ProductionItem::Building {
                    building: BuildingKind::UpgradeWalls,
                } => {
                    wall_upgrades_bought = wall_upgrades_bought.saturating_add(1);
                }
                ProductionItem::Building {
                    building: BuildingKind::WallsOfConstantinople,
                } => {
                    if let ProductionItem::Building { building: b_req }
                    | ProductionItem::Wonder {
                        building: b_req, ..
                    } = item
                        && (data::is_walls_line(b_req)
                            || data::building_satisfies(BuildingKind::WallsOfConstantinople, b_req))
                    {
                        return true;
                    }
                }
                ProductionItem::Building { building: b_bought } => {
                    if let ProductionItem::Building { building: b_req }
                    | ProductionItem::Wonder {
                        building: b_req, ..
                    } = item
                        && data::building_satisfies(b_bought, b_req)
                    {
                        return true;
                    }
                }
                ProductionItem::Wonder {
                    building: b_bought,
                    tile: t_bought,
                } => {
                    if let ProductionItem::Building { building: b_req }
                    | ProductionItem::Wonder {
                        building: b_req, ..
                    } = item
                        && data::building_satisfies(b_bought, b_req)
                    {
                        return true;
                    }
                    if let ProductionItem::Improvement { tile: t_req, .. }
                    | ProductionItem::Wonder { tile: t_req, .. } = item
                        && t_bought == t_req
                    {
                        return true;
                    }
                }
                ProductionItem::Improvement { tile: t_bought, .. } => {
                    if let ProductionItem::Improvement { tile: t_req, .. }
                    | ProductionItem::Wonder { tile: t_req, .. } = item
                        && t_bought == t_req
                    {
                        return true;
                    }
                }
                _ => {}
            }
        }

        if wall_upgrades_bought > 0
            && item
                == (ProductionItem::Building {
                    building: BuildingKind::UpgradeWalls,
                })
            && city.walls_upgrades.saturating_add(wall_upgrades_bought) >= data::MAX_WALL_UPGRADES
        {
            return true;
        }
        let taken = Self::population_taken(detail, item);
        if taken > 0 && pop_after_buys <= taken {
            return true;
        }
        if let ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } =
            item
            && pop_after_buys
                < self
                    .view()
                    .rule_experiments
                    .building_min_population(building)
        {
            return true;
        }
        false
    }

    /// Drop any `SetProduction` order invalidated by a `BuyItem` already in `self.orders`
    /// (bought buildings/wonders/improvements, maxed wall upgrades, or population drops below
    /// Settler / building minimums).
    pub(crate) fn drop_set_production_blocked_by_buys(&mut self) {
        if !self
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { .. }))
        {
            return;
        }
        let blocked: Vec<bool> = self
            .orders
            .iter()
            .map(|o| match *o {
                Order::SetProduction { city, item } => {
                    self.set_production_blocked_by_buys(city, item)
                }
                _ => false,
            })
            .collect();
        let mut iter = blocked.into_iter();
        self.orders.retain(|_| !iter.next().unwrap_or(false));
    }

    /// Whether replacing `city_id`'s production with `required` fits the materials left
    /// after surviving `self.orders` (avoiding displacing a legal fallback with an order that
    /// `supply::within_budget` would later drop).
    fn materials_cover(&self, city_id: legatum_core::CityId, required: ProductionItem) -> bool {
        if crate::supply::starts_freely(self.view(), required) {
            return true;
        }
        let mut candidate: Vec<Order> = self
            .orders
            .iter()
            .filter(|o| {
                !matches!(
                    o,
                    Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                        if *city == city_id
                )
            })
            .cloned()
            .collect();
        let set_order = Order::SetProduction {
            city: city_id,
            item: required,
        };
        candidate.push(set_order.clone());
        crate::supply::within_budget(self.view(), candidate).contains(&set_order)
    }

    /// Enforce `self.allocation.reserved_production_cities` once after the last planner pass
    /// and **after** `enforce_gold_floor`, so reservations reconcile against surviving `BuyItem` orders:
    /// - If a surviving purchase makes the reserved item illegal (e.g., buying a Settler drops
    ///   population below `SETTLER_MIN_POP`, or buying the reserved building/wonder/improvement
    ///   completes it), keep any legal fallback production instead of re-emitting an invalid
    ///   `SetProduction`.
    /// - Conversely, if `enforce_gold_floor` cancelled a conflicting purchase, the reservation is
    ///   legal again and is enforced normally.
    ///
    /// No-op when no cities are reserved.
    pub(crate) fn enforce_reserved_production(&mut self) {
        if self.allocation.reserved_production_cities.is_empty() {
            return;
        }
        use crate::allocation::ProductionConstraint;
        let reservations: Vec<(legatum_core::CityId, ProductionConstraint)> = self
            .allocation
            .reserved_production_cities
            .iter()
            .map(|(&cid, &constraint)| (cid, constraint))
            .collect();
        for (city_id, constraint) in reservations {
            let Some(city) = self.ctx.own_cities.iter().find(|c| c.id == city_id) else {
                continue;
            };
            let Some(detail) = city.detail.as_ref().filter(|d| d.resistance <= 0) else {
                continue;
            };
            // Never leave a stale SetProduction on this city that collides with a surviving BuyItem.
            let stale: Vec<bool> = self
                .orders
                .iter()
                .map(|o| {
                    matches!(
                        *o,
                        Order::SetProduction { city, item }
                            if city == city_id && self.set_production_blocked_by_buys(city_id, item)
                    )
                })
                .collect();
            if stale.iter().any(|&b| b) {
                let mut iter = stale.into_iter();
                self.orders.retain(|_| !iter.next().unwrap_or(false));
            }
            let clear_city_prod = |orders: &mut Vec<Order>| {
                orders.retain(|o| {
                    !matches!(
                        o,
                        Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                            if *city == city_id
                    )
                });
            };
            match constraint {
                ProductionConstraint::Preserve => {
                    if let Some(prev) = detail.producing
                        && !self.set_production_blocked_by_buys(city_id, prev)
                    {
                        clear_city_prod(&mut self.orders);
                    }
                }
                ProductionConstraint::Item(required) => {
                    if self.set_production_blocked_by_buys(city_id, required) {
                        // A surviving purchase invalidated or completed `required`; keep any
                        // existing legal fallback production instead of re-emitting an invalid
                        // SetProduction order.
                        continue;
                    }
                    if detail.producing == Some(required) {
                        clear_city_prod(&mut self.orders);
                    } else if detail
                        .options
                        .iter()
                        .any(|o| o.item == required && o.resource_blocker.is_none())
                        && self.materials_cover(city_id, required)
                    {
                        clear_city_prod(&mut self.orders);
                        self.orders.push(Order::SetProduction {
                            city: city_id,
                            item: required,
                        });
                    }
                }
            }
        }
    }

    /// In `industry` mode, a working Factory city with spare Machines prefers fielding Armour
    /// over Iron foot troops when Armour share is still low, since non-Factory cities can build
    /// infantry and artillery.
    fn factory_armour_bonus(&self, c: &CityView, unit: UnitKind) -> i32 {
        if !self.view().rule_experiments.industry
            || !legatum_core::industry::unit_machines_need(unit)
            || self.stock_left().uses(SupplyKind::Machines) < 1
            || !self
                .view()
                .industry
                .as_ref()
                .is_some_and(|ind| ind.factory_cities.contains(&c.id))
        {
            return 0;
        }
        let armour = self
            .ctx
            .own_units
            .iter()
            .filter(|u| legatum_core::industry::unit_machines_need(u.kind))
            .count() as i32;
        let target = (self.stock_left().uses_soon(SupplyKind::Machines) / 2).max(1);
        if armour < target {
            350
        } else if armour < 2 {
            180
        } else {
            0
        }
    }

    /// The materials left after the orders already queued in `self.orders`.
    pub(crate) fn stock_left(&self) -> crate::supply::Stock {
        crate::supply::Stock::after(self.view(), &self.orders)
    }

    /// Whether `orders` leave too little for a discretionary purchase of `unit`: a material it
    /// needs is short, or a ground unit would take one the Bombers wait for.
    fn materials_refuse(&self, unit: UnitKind, orders: &[Order]) -> bool {
        let needs = crate::supply::item_needs(self.view(), ProductionItem::Unit { unit });
        !needs.is_empty()
            && (!crate::supply::Stock::after(self.view(), orders).covers(&needs)
                || (!data::is_aircraft(unit) && self.bombers_need(&needs, orders)))
    }

    /// Whether the uses of a material covered soon are kept for Bombers once Air Power is known
    /// or being researched: Oil, or in Industry the Machines that Armour and aircraft share.
    fn bombers_need(&self, needs: &[legatum_core::industry::Cost], orders: &[Order]) -> bool {
        let v = self.view();
        let kind = if v.rule_experiments.industry {
            SupplyKind::Machines
        } else {
            SupplyKind::Oil
        };
        if legatum_core::stockpile::amount_of(needs, kind) == 0
            || self.difficulty != AiDifficulty::Normal
            || (self.decisions.air_offense & 2) == 0
        {
            return false;
        }
        let want = crate::supply_value::bomber_reserve(v, orders);
        want > 0 && crate::supply::Stock::after(v, orders).uses_soon(kind) <= want
    }

    /// Shared check for ground unit upgrades (`modernization.rs`, `military.rs`, `defend_op.rs`),
    /// applied before spending Gold or marking the unit acted.
    pub(crate) fn bombers_block_upgrade(&self, u: &UnitView) -> bool {
        u.upgrade_to.is_some_and(|to| {
            let needs =
                legatum_core::industry::upgrade_costs(self.view().rule_experiments, u.kind, to);
            self.bombers_need(&needs, &self.orders)
        })
    }

    /// What `c` saves for when it does better to bank its Production than to train `unit`: the
    /// materials for a stronger unit of the same line come in before the bank is full.
    fn saves_for_better(
        &self,
        ci: usize,
        c: &CityView,
        unit: UnitKind,
    ) -> Option<Vec<legatum_core::industry::Cost>> {
        let v = self.view();
        let d = c.detail.as_ref().filter(|_| self.ctx.threat[ci] == 0)?;
        let room = (d.idle_production_cap - d.production_stored) / d.yields.total.production.max(1);
        let stock = self.stock_left();
        std::iter::successors(data::unit_stats(unit).upgrades_to, |u| {
            data::unit_stats(*u).upgrades_to
        })
        .take_while(|&u| {
            data::unit_requires(v.rule_experiments, u).is_none_or(|t| v.research.known.contains(&t))
        })
        .filter(|&u| {
            !legatum_core::industry::unit_machines_need(u)
                || v.industry
                    .as_ref()
                    .is_none_or(|ind| ind.factory_cities.contains(&c.id))
        })
        .map(|better| crate::supply::item_needs(v, ProductionItem::Unit { unit: better }))
        .find(|needs| stock.turns_until(needs).is_some_and(|t| t > 0 && t <= room))
    }

    /// `air_guard_fighters`: how many guard aircraft are still missing while enemy aircraft are
    /// known. Fighters, Biplanes (they upgrade) and those being built or bought this turn count.
    /// A Biplane doesn't once we can build a better guard but lack the materials to upgrade it: with
    /// Jet Engines and no Microchips it stays a Biplane, which guards a smaller area than a Fighter.
    /// Each Biplane is checked alone, so materials for one upgrade keep them all counted.
    pub(crate) fn guard_fighters_missing(&self) -> i32 {
        let want = self.decisions.air_guard_fighters;
        if want <= 0 || self.difficulty == AiDifficulty::VeryEasy || !self.air_front() {
            return 0;
        }
        let v = self.view();
        let builds_better = self
            .ctx
            .own_cities
            .iter()
            .filter_map(|c| c.detail.as_ref())
            .flat_map(|d| &d.options)
            .any(|o| matches!(o.item, ProductionItem::Unit { unit } if crate::air::front::is_guard(unit)));
        let stock = builds_better.then(|| crate::supply::Stock::of(v));
        let stuck = |a: &legatum_core::view::AircraftView| {
            a.kind == UnitKind::Biplane
                && stock
                    .as_ref()
                    .zip(a.upgrade_options.first())
                    .is_some_and(|(stock, o)| {
                        !stock.covers(&legatum_core::industry::upgrade_costs(
                            v.rule_experiments,
                            a.kind,
                            o.to,
                        ))
                    })
        };
        let based = v
            .aircraft
            .iter()
            .filter(|a| a.owner == v.me && data::is_fighter(a.kind) && !stuck(a))
            .count();
        let is_fighter_item = |item: &ProductionItem| matches!(item, ProductionItem::Unit { unit } if data::is_fighter(*unit));
        let building = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                self.orders
                    .iter()
                    .rev()
                    .find_map(|o| match o {
                        Order::SetProduction { city, item } if *city == c.id => Some(*item),
                        _ => None,
                    })
                    .or_else(|| c.detail.as_ref().and_then(|d| d.producing))
                    .is_some_and(|item| is_fighter_item(&item))
            })
            .count();
        let bought = self
            .orders
            .iter()
            .filter(|o| matches!(o, Order::BuyItem { item, .. } if is_fighter_item(item)))
            .count();
        (want - (based + building + bought) as i32).max(0)
    }

    /// `air_guard_fighters`: put the missing guard Fighters into production.
    /// One may be bought a turn, in the guard base nearest the threat with hangar room; the
    /// rest are set as production where a ground unit under way already holds the Oil (the
    /// swap frees it), then in the most productive cities, in at most a third of our cities.
    /// A city about to finish its work, building a Great Work or under threat keeps its build.
    pub(crate) fn plan_air_guard(&mut self) {
        let missing = self.guard_fighters_missing();
        if missing == 0 {
            return;
        }
        let v = self.view();
        // The newest guard aircraft a city can start now (a Biplane before Air Power).
        // (item, Gold price, why it cannot be bought)
        let guard_option = |c: &CityView| {
            c.detail.as_ref().and_then(|d| {
                d.options
                    .iter()
                    .filter(|o| {
                        matches!(o.item, ProductionItem::Unit { unit } if data::is_fighter(unit))
                    })
                    .max_by_key(|o| o.cost)
                    .map(|o| o.item)
            })
        };
        let has_order = |orders: &[Order], id: legatum_core::CityId| {
            orders.iter().any(|o| {
                matches!(o, Order::SetProduction { city, .. }
                    | Order::SetProductionQueue { city, .. }
                    | Order::BuyItem { city, .. } if *city == id)
            })
        };
        let holds = |i| crate::supply::needs_kind(v, i, SupplyKind::Oil);
        let building = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                c.detail.as_ref().is_some_and(|d| {
                    matches!(d.producing, Some(ProductionItem::Unit { unit }) if data::is_fighter(unit))
                })
            })
            .count();
        let room = (self.ctx.own_cities.len().div_ceil(3).max(1)).saturating_sub(building);
        let mut candidates: Vec<(bool, i32, legatum_core::CityId, ProductionItem)> = self
            .ctx
            .own_cities
            .iter()
            .enumerate()
            .filter_map(|(ci, c)| {
                let d = c.detail.as_ref()?;
                let item = guard_option(c)?;
                let busy = d.turns_to_complete.is_some_and(|t| t > 0 && t <= 2)
                    || d.producing.is_some_and(data::is_great_work_item)
                    || matches!(d.producing, Some(ProductionItem::Unit { unit }) if data::is_aircraft(unit));
                if busy
                    || d.resistance > 0
                    || self.ctx.threat[ci] > 0
                    || self.defend_controls_production(c.id)
                    || has_order(&self.orders, c.id)
                    || !crate::air::city_has_hangar_space(v, c)
                {
                    return None;
                }
                let holds_oil = d.producing.is_some_and(holds);
                Some((!holds_oil, -d.yields.total.production, c.id, item))
            })
            .collect();
        candidates.sort();
        for (_, _, city, item) in candidates
            .into_iter()
            .take(room.min(missing.max(0) as usize))
        {
            self.orders.push(Order::SetProduction { city, item });
        }
    }

    /// `air_guard_fighters`: a guard Fighter under way is finished while enemy aircraft are
    /// known. Every pass's order to build something else in its city this turn is dropped,
    /// unless an enemy army threatens that city.
    fn keep_guard_builds(&mut self) {
        if self.decisions.air_guard_fighters <= 0
            || self.difficulty == AiDifficulty::VeryEasy
            || !self.air_front()
        {
            return;
        }
        let kept: Vec<legatum_core::CityId> = self
            .ctx
            .own_cities
            .iter()
            .enumerate()
            .filter(|(ci, c)| {
                self.ctx.threat[*ci] <= 0
                    && !self.defend_controls_production(c.id)
                    && c.detail.as_ref().is_some_and(|d| {
                        matches!(d.producing, Some(ProductionItem::Unit { unit })
                            if data::is_fighter(unit)
                                || ((self.decisions.air_offense_v2 & 2) != 0 && data::is_bomber(unit)))
                    })
            })
            .map(|(_, c)| c.id)
            .collect();
        self.orders.retain(|o| {
            !matches!(o, Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                if kept.contains(city))
        });
    }

    /// Proactive Bomber Gold purchase (`air_offense` bit 4): buy up to 1 Bomber per turn in a
    /// front city with hangar room while below 4 Bombers, preserving the deficit reserve and any
    /// held Swiss hoard.
    pub(crate) fn plan_air_offense_buys(&mut self) {
        if self.difficulty != AiDifficulty::Normal || (self.decisions.air_offense & 4) == 0 {
            return;
        }
        // Let `decisive_buy` handle Swiss hoard-saving purchases while still saving; once the
        // 5,000-Gold hoard is held (only surplus above `ordinary_gold_reserve()` is spent), allow
        // proactive Bomber buys without touching the held 5,000-Gold reserve.
        if self.faction == Faction::Switzerland && self.saving_for_goal() && !self.hoard_held() {
            return;
        }
        let v = self.view();
        let own_bombers = v
            .aircraft
            .iter()
            .filter(|a| a.owner == v.me && data::is_bomber(a.kind))
            .count();
        if own_bombers >= 4 {
            return;
        }
        let any_war = v.players.iter().any(|p| {
            p.alive && !p.id.is_barbarian() && !v.same_team(v.me, p.id) && v.at_war(v.me, p.id)
        });
        if !any_war && own_bombers >= 2 {
            return;
        }
        let floor = 100.max(self.ordinary_gold_reserve());
        let cap = if v
            .research
            .known
            .contains(&legatum_core::TechId::StealthTechnology)
        {
            data::STEALTH_AIR_BASE_CAP
        } else {
            data::AIR_BASE_CAP
        };
        let mut best: Option<(i32, i32, legatum_core::CityId, ProductionItem)> = None;
        for c in &self.ctx.own_cities {
            let Some(detail) = c.detail.as_ref() else {
                continue;
            };
            if detail.resistance > 0 {
                continue;
            }
            let based = v
                .aircraft
                .iter()
                .filter(|a| a.owner == v.me && a.city == c.id)
                .count()
                + self
                    .orders
                    .iter()
                    .filter(|o| {
                        matches!(
                            o,
                            Order::BuyItem {
                                city,
                                item: ProductionItem::Unit { unit }
                            } if *city == c.id && data::is_aircraft(*unit)
                        )
                    })
                    .count();
            if based >= cap {
                continue;
            }
            for opt in &detail.options {
                let ProductionItem::Unit { unit } = opt.item else {
                    continue;
                };
                if !data::is_bomber(unit) || opt.buy_block.is_some() {
                    continue;
                }
                let Some(cost) = opt.buy_cost else {
                    continue;
                };
                if self.gold_left - cost < floor {
                    continue;
                }
                let unlimited = data::has_unlimited_air_range(unit);
                let reach = data::unit_stats(unit).range;
                let war_dist = v
                    .cities
                    .iter()
                    .filter(|e| v.at_war(v.me, e.owner))
                    .map(|e| c.pos.distance(e.pos))
                    .min();
                let rival_dist = war_dist.or_else(|| {
                    v.cities
                        .iter()
                        .filter(|e| {
                            !e.owner.is_barbarian()
                                && !v.same_team(v.me, e.owner)
                                && !v.allied(v.me, e.owner)
                        })
                        .map(|e| c.pos.distance(e.pos))
                        .min()
                });
                let Some(dist) = rival_dist else {
                    continue;
                };
                if !unlimited && dist > reach {
                    continue;
                }
                let score = data::unit_stats(unit).ranged * 10 - dist;
                if best.is_none_or(|(s, _, id, _)| {
                    (score, std::cmp::Reverse(c.id)) > (s, std::cmp::Reverse(id))
                }) {
                    best = Some((score, cost, c.id, opt.item));
                }
            }
        }
        if let Some((_, cost, city, item)) = best {
            self.gold_left -= cost;
            self.orders.push(Order::BuyItem { city, item });
        }
    }

    /// Count own Bombers already based, under construction, or bought this turn.
    fn own_bombers_in_flight_or_queue(&self) -> i32 {
        let v = self.view();
        let based = v
            .aircraft
            .iter()
            .filter(|a| a.owner == v.me && data::is_bomber(a.kind))
            .count();
        let is_bomber_item = |item: &ProductionItem| matches!(item, ProductionItem::Unit { unit } if data::is_bomber(*unit));
        let building = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                crate::supply_value::effective_city_producing(c, &self.orders)
                    .is_some_and(|item| is_bomber_item(&item))
            })
            .count();
        let bought = self
            .orders
            .iter()
            .filter(|o| matches!(o, Order::BuyItem { item, .. } if is_bomber_item(item)))
            .count();
        (based + building + bought) as i32
    }

    /// `air_offense_v2` bit 2 (#2237): proactively put missing Bombers into production
    /// once Air Power is known (mirroring `plan_air_guard`), without starving the Fighter guard.
    pub(crate) fn plan_air_offense_production(&mut self) {
        if self.difficulty != AiDifficulty::Normal || (self.decisions.air_offense_v2 & 2) == 0 {
            return;
        }
        let v = self.view();
        if !v.research.known.contains(&legatum_core::TechId::AirPower) {
            return;
        }
        let any_war = v.players.iter().any(|p| {
            p.alive && !p.id.is_barbarian() && !v.same_team(v.me, p.id) && v.at_war(v.me, p.id)
        });
        let target = if any_war { 4 } else { 3 };
        let missing = (target - self.own_bombers_in_flight_or_queue()).max(0);
        if missing == 0 {
            return;
        }
        let bomber_option = |c: &CityView| {
            c.detail.as_ref().and_then(|d| {
                d.options
                    .iter()
                    .filter(|o| {
                        matches!(o.item, ProductionItem::Unit { unit } if data::is_bomber(unit))
                            && o.resource_blocker.is_none()
                    })
                    .max_by_key(|o| o.cost)
                    .map(|o| o.item)
            })
        };
        let has_order = |orders: &[Order], id: legatum_core::CityId| {
            orders.iter().any(|o| {
                matches!(o, Order::SetProduction { city, .. }
                    | Order::SetProductionQueue { city, .. }
                    | Order::BuyItem { city, .. } if *city == id)
            })
        };
        let holds = |i| crate::supply::needs_kind(v, i, SupplyKind::Oil);
        let building = self
            .ctx
            .own_cities
            .iter()
            .filter(|c| {
                c.detail.as_ref().is_some_and(|d| {
                    matches!(d.producing, Some(ProductionItem::Unit { unit }) if data::is_bomber(unit))
                })
            })
            .count();
        let room = (self.ctx.own_cities.len().div_ceil(3).max(1)).saturating_sub(building);
        let mut spare_oil = self.stock_left().uses(SupplyKind::Oil);
        let mut candidates: Vec<(bool, i32, legatum_core::CityId, ProductionItem)> = self
            .ctx
            .own_cities
            .iter()
            .enumerate()
            .filter_map(|(ci, c)| {
                let d = c.detail.as_ref()?;
                let item = bomber_option(c)?;
                let busy = d.turns_to_complete.is_some_and(|t| t > 0 && t <= 2)
                    || d.producing.is_some_and(data::is_great_work_item)
                    || matches!(d.producing, Some(ProductionItem::Unit { unit }) if data::is_aircraft(unit));
                if busy
                    || d.resistance > 0
                    || self.ctx.threat[ci] > 0
                    || self.defend_controls_production(c.id)
                    || has_order(&self.orders, c.id)
                    || !crate::air::city_has_hangar_space(v, c)
                {
                    return None;
                }
                let holds_oil = d.producing.is_some_and(holds);
                Some((!holds_oil, -d.yields.total.production, c.id, item))
            })
            .collect();
        candidates.sort();
        let mut started = 0usize;
        for (no_oil_held, _, city, item) in candidates {
            if started >= room.min(missing as usize) {
                break;
            }
            let holds_oil = !no_oil_held;
            if !holds_oil {
                if spare_oil <= 0 {
                    continue;
                }
                spare_oil -= 1;
            }
            self.orders.push(Order::SetProduction { city, item });
            started += 1;
        }
    }

    /// Air Oil first: `supply::within_budget` gives materials to city orders in list
    /// order, so within each run of consecutive production orders the aircraft move ahead of the
    /// others (stable otherwise). Any other order (a purchase, an upgrade) is a boundary that
    /// nothing crosses, so a purchase keeps its claim on them ahead of later production.
    fn air_orders_claim_oil_first(&mut self) {
        let is_air = |o: &Order| {
            matches!(o, Order::SetProduction { item: ProductionItem::Unit { unit }, .. }
                if data::is_aircraft(*unit))
        };
        let mut start = 0;
        while start < self.orders.len() {
            if !matches!(self.orders[start], Order::SetProduction { .. }) {
                start += 1;
                continue;
            }
            let end = self.orders[start..]
                .iter()
                .position(|o| !matches!(o, Order::SetProduction { .. }))
                .map_or(self.orders.len(), |n| start + n);
            let (air, rest): (Vec<Order>, Vec<Order>) =
                self.orders.drain(start..end).partition(|o| is_air(o));
            self.orders
                .splice(start..start, air.into_iter().chain(rest));
            start = end;
        }
    }

    /// A bought Settler is built at once and takes a population: setting the same city to build
    /// another Settler in the same turn is rejected when that leaves it under the Settler
    /// minimum (turn 10, Mongols, seed 31: `era_research.rs` caught the pair of orders).
    #[cfg(test)]
    fn drop_settler_set_after_settler_buy(&mut self) {
        self.drop_set_production_blocked_by_buys();
    }

    /// Diagnostics (`buy_trace`): credit this turn's untagged purchases to `pass`.
    pub(crate) fn tag_buys(&self, pass: &'static str) {
        crate::buy_trace::note(self.view().me, &self.orders, pass);
    }

    fn purchase_orders(&self) -> Vec<Order> {
        self.orders
            .iter()
            .filter(|o| matches!(o, Order::BuyItem { .. }))
            .cloned()
            .collect()
    }

    /// Greedy count of good, non-overlapping settling sites near own cities, up to `cap`.
    pub fn count_good_sites(&self, cap: i32) -> i32 {
        if cap <= 0 {
            return 0;
        }
        if let Some(picked) = self.good_sites.get() {
            return (picked.len() as i32).min(cap);
        }
        if cap == 1 {
            let has = *self.has_good_site.get_or_init(|| {
                let ctx = &self.ctx;
                if ctx.own_cities.is_empty() {
                    return false;
                }
                let max_dist = self.expedition_range();
                let min_score = self.decisions.settler_min_site_score;
                let w = ctx.view.width;
                let h_dim = ctx.view.height;
                let mut found = false;
                let mut visited = vec![false; ctx.view.tiles.len()];
                for c in &ctx.own_cities {
                    if found {
                        break;
                    }
                    let Some(ci) = ctx.view.index(c.pos) else {
                        continue;
                    };
                    let c_region = ctx.move_region[ci];
                    if c_region == 0 {
                        continue;
                    }
                    legatum_core::settlement::for_each_within(w, h_dim, ci, max_dist, |i| {
                        if found || visited[i] || ctx.danger[i] || ctx.move_region[i] != c_region {
                            return;
                        }
                        visited[i] = true;
                        let h = ctx.hex_at(i);
                        if !self.active_raiding_camp_near(h)
                            && ctx.site_score.get(i).is_some_and(|s| s >= min_score)
                        {
                            found = true;
                        }
                    });
                }
                if !found {
                    let _ = self.good_sites.set(Vec::new());
                }
                found
            });
            return i32::from(has);
        }
        let picked = self.good_sites.get_or_init(|| {
            let ctx = &self.ctx;
            if ctx.own_cities.is_empty() {
                return Vec::new();
            }
            let max_dist = self.expedition_range();
            let min_score = self.decisions.settler_min_site_score;
            let min_gap = ctx
                .view
                .rule_experiments
                .min_city_gap(ctx.view.faction_of(ctx.me));
            let w = ctx.view.width;
            let h_dim = ctx.view.height;
            let mut visited = vec![false; ctx.view.tiles.len()];
            let mut sites: Vec<(i32, Hex)> = Vec::new();
            for c in &ctx.own_cities {
                let Some(ci) = ctx.view.index(c.pos) else {
                    continue;
                };
                let c_region = ctx.move_region[ci];
                if c_region == 0 {
                    continue;
                }
                legatum_core::settlement::for_each_within(w, h_dim, ci, max_dist, |i| {
                    if visited[i] || ctx.danger[i] || ctx.move_region[i] != c_region {
                        return;
                    }
                    visited[i] = true;
                    let h = ctx.hex_at(i);
                    if !self.active_raiding_camp_near(h)
                        && let Some(s) = ctx.site_score.get(i)
                        && s >= min_score
                    {
                        sites.push((s, h));
                    }
                });
            }
            sites.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            let mut picked: Vec<Hex> = Vec::new();
            for (_, h) in sites {
                if picked.iter().all(|p| p.distance(h) > min_gap) {
                    picked.push(h);
                }
            }
            let _ = self.has_good_site.set(!picked.is_empty());
            picked
        });
        (picked.len() as i32).min(cap)
    }

    /// Armed units this seat wants.
    pub(crate) fn desired_army(&self) -> i32 {
        let wanted = self.uncapped_army();
        let wanted = if self.faction == Faction::India && self.decisions.india_network_guard > 0 {
            let linked = self
                .ctx
                .own_cities
                .iter()
                .filter(|city| {
                    self.ctx
                        .own_cities
                        .iter()
                        .any(|other| other.id != city.id && other.pos.distance(city.pos) <= 5)
                })
                .count() as i32;
            wanted.max(self.ctx.own_cities.len() as i32 + (linked + 1) / 2)
        } else {
            wanted
        };
        wanted + self.wary_guard()
    }

    /// Gene `swiss_playbook` 1+: a Normal Swiss city's Alpine Redoubt is its garrison (the
    /// designer walled every new city first and kept 2 to 5 troops across 4 to 22 cities).
    /// Gene `walls_garrison`: the same rule for every faction's Walls.
    pub(crate) fn redoubt_garrison(&self) -> bool {
        (self.decisions.walls_garrison > 0
            || self.decisions.swiss_playbook >= 1
                && self.faction == Faction::Switzerland
                && self.rule_on(legatum_core::experiments::FactionRule::SwissRedoubt))
            && self.difficulty == legatum_core::AiDifficulty::Normal
    }

    /// The cities a troop must garrison: every city, or under `redoubt_garrison` only those
    /// with no Redoubt standing, under way or buildable (before Masonry, or a captured city
    /// that cannot build one yet).
    pub(crate) fn troop_garrison_cities(&self) -> i32 {
        if !self.redoubt_garrison() {
            return self.ctx.own_cities.len() as i32;
        }
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        self.ctx
            .own_cities
            .iter()
            .filter(|c| {
                !c.walls
                    && !c.detail.as_ref().is_some_and(|d| {
                        d.producing == Some(walls) || d.options.iter().any(|o| o.item == walls)
                    })
            })
            .count() as i32
    }

    pub(crate) fn uncapped_army(&self) -> i32 {
        let k = self.knobs;
        let cities = self.ctx.own_cities.len() as i32;
        if self.conquest_city().is_some() || self.contain_war().is_some() {
            // Home guards plus a field siege/containment force (playtest 8.4).
            let mut extra = if self.difficulty == legatum_core::AiDifficulty::Normal {
                self.decisions.army_war_extra
            } else {
                EASIER_WAR_EXTRA
            };
            if self.mongol_horde() {
                extra = extra.max(2);
            }
            // Gene `aztecs_playbook` `AZTEC_LEAN_ARMY`: small current-era field army.
            if self.faction == Faction::Aztecs
                && self.decisions.aztecs_playbook & AZTEC_LEAN_ARMY != 0
            {
                extra = extra.min(AZTEC_WAR_EXTRA);
            }
            return cities + extra;
        }
        if self.strategy == Some(crate::Strategy::Rush) {
            // One home defender per city plus a funded, mixed field force. The old
            // unbounded quota consumed the opening income before the attack arrived.
            return cities
                + self.decisions.army_rush_extra
                + i32::from(self.view().turn > self.decisions.rush_window_turn as u32);
        }
        // Against a public VP leader, the garrison budget alone concedes the race.
        let pressure = if self.has_reachable_enemy_city() {
            self.conquest_pressure()
        } else {
            0
        };
        if self.difficulty == legatum_core::AiDifficulty::Normal
            && !self.ctx.threat.iter().any(|t| *t > 0)
        {
            if self.decisions.army_banker > 0 {
                return self
                    .troop_garrison_cities()
                    .max(legatum_core::data::FREE_MILITARY_UNITS)
                    + i32::from(pressure >= 80);
            }
            let mongol_unwalled_extra = match (self.mongol_horde(), cities) {
                (true, 5..) => 3,
                (true, 3..=4) => 2,
                (true, 2) => 1,
                _ => 0,
            };
            return cities
                + self.decisions.army_hard_extra
                + mongol_unwalled_extra
                + if k.military >= 70 {
                    self.decisions.army_military_bonus
                } else {
                    0
                }
                + (cities + 2) * pressure / 100;
        }

        // Gene `swiss_playbook`: only the cities a troop must garrison scale it.
        1 + self
            .troop_garrison_cities()
            .max(legatum_core::data::FREE_MILITARY_UNITS)
            .min(cities)
            * (20 + k.military + k.aggression / 2)
            / 70
            + k.aggression / 25
            + (cities + 2) * pressure / 100
    }

    /// Remove a unit disbanded mid-turn from `ctx.own_units` and invalidate dependent caches.
    pub(crate) fn remove_own_unit(&mut self, id: legatum_core::UnitId) {
        self.ctx.own_units.retain(|u| u.id != id);
        self.local_defense_cache.borrow_mut().clear();
        self.modernization_cache.borrow_mut().clear();
    }

    /// Own military power standing within 2 of a city.
    pub(crate) fn local_defense(&self, c: &CityView) -> i32 {
        if let Some(&(_, power)) = self
            .local_defense_cache
            .borrow()
            .iter()
            .find(|(pos, _)| *pos == c.pos)
        {
            return power;
        }
        let power: i32 = self
            .ctx
            .own_units
            .iter()
            .filter(|u| u.military && u.kind != UnitKind::Scout && u.pos.distance(c.pos) <= 2)
            .map(|u| defense_power(self.view(), u).max(attack_power(self.view(), u)))
            .sum();
        self.local_defense_cache.borrow_mut().push((c.pos, power));
        power
    }

    /// Burn a captured city only when the visible counterattack outweighs the troops that can
    /// hold it. Compare the loot and denied recapture against its expected retained value.
    pub(crate) fn plan_raze(&mut self) {
        let mut raze_on = Vec::new();
        let mut raze_off = Vec::new();
        let mut active_raze_cities = Vec::new();
        let now = self.view().turn;
        // Occupied cities already burning: each is a conquest, a razed city of our own is not.
        let mut burning = Vec::new();
        for (i, city) in self.ctx.own_cities.iter().enumerate() {
            let Some(detail) = &city.detail else { continue };
            let occupied = detail.occupied;
            if !detail.captured || detail.raze_blocker.is_some() {
                if city.razing {
                    raze_off.push(city.id);
                }
                continue;
            }
            // Normal Rome cannot train Settlers, so burning conquered cities destroys
            // irreplaceable empire capacity (audit showed Normal Rome razing >50% of captures).
            // Only allow razing if the city is forecast to fall this exact turn.
            let want_raze = if occupied {
                !self.rome_finish_keeps(detail.former_owner)
                    && self.raze_occupied(i, city, &burning)
            } else if (self.faction == Faction::Rome
                && self.normal_defense()
                && !self.defense_risk(city, None).falls)
                || self.rome_finish_keeps(detail.former_owner)
            {
                false
            } else if self.faction == Faction::Germany
                && self.difficulty == legatum_core::AiDifficulty::Normal
                && city.population <= 1
                && !self.defense_risk(city, None).falls
                && self.forge_open()
                && self.goal_pending()
                && !city.original_capital
                && self.held_points(city) == 0
                && !data::has_building(&detail.buildings, BuildingKind::Forge)
                && self.titled_cities().count() as i32 > data::GERMANY_GOAL_CITIES
                && self.factories_missing() == 1
                && self.view().standings.iter().any(|s| {
                    let short = s.target.saturating_sub(s.vp);
                    s.team == self.view().team
                        && short > 0
                        && short <= crate::goal_actions::GREAT_DEED_WEIGHT
                })
            {
                // Normal Germany (#1351): raze a captured non-capital 0-VP Forge-less city on its
                // final tick if it is the sole blocker to immediately winning/holding via +2 live
                // VP Ruhr Foundries.
                true
            } else {
                self.raze_by_value(i, city)
            };
            if want_raze {
                burning.extend(Burnt::of(city, now).filter(|_| occupied));
                active_raze_cities.push((city.id, city.population <= 1));
                if !city.razing {
                    raze_on.push(city.id);
                }
            } else if city.razing {
                raze_off.push(city.id);
            }
        }
        for (city, final_turn) in active_raze_cities {
            self.orders.retain(|o| match o {
                Order::BuyItem { city: id, .. } if *id == city => false,
                Order::SetProduction { city: id, .. }
                | Order::SetProductionQueue { city: id, .. }
                    if *id == city && final_turn =>
                {
                    false
                }
                _ => true,
            });
        }
        for city in raze_on {
            self.orders.push(Order::Raze { city, razing: true });
        }
        for city in raze_off {
            self.orders.push(Order::Raze {
                city,
                razing: false,
            });
        }
    }

    /// The banked civilian is worth finishing while a visible force cannot take the city
    /// this turn. Both early threat preparation and emergency production use this price.
    pub(crate) fn keep_committed_settler(&self, c: &CityView) -> bool {
        let Some(d) = &c.detail else { return false };
        let mongol_unwalled_war = self.mongol_horde()
            && !c.walls
            && self.rule_on(legatum_core::experiments::FactionRule::MongolsNoWalls)
            && (self.ctx.threat_units.iter().any(|e| {
                e.military
                    && e.kind != UnitKind::Scout
                    && !e.owner.is_barbarian()
                    && self.view().at_war(self.view().me, e.owner)
                    && e.pos.distance(c.pos) <= 6
            }) || self
                .ctx
                .own_cities
                .iter()
                .position(|x| x.id == c.id)
                .is_some_and(|i| self.ctx.threat[i] > self.local_defense(c))
                || (self.view().players.iter().any(|p| {
                    p.alive
                        && !self.view().same_team(self.view().me, p.id)
                        && self.view().at_war(self.view().me, p.id)
                }) && (self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| u.military && u.kind != UnitKind::Scout)
                    .count() as i32)
                    < self.ctx.own_cities.len() as i32 + 2));
        self.normal_defense()
            && self.decisions.keep_settler > 0
            && !mongol_unwalled_war
            && d.producing
                == Some(ProductionItem::Unit {
                    unit: UnitKind::Settler,
                })
            && d.options.iter().any(|o| {
                o.item
                    == ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    }
                    && d.production_stored
                        .max(o.production_stored)
                        .max(o.production_banked)
                        * 100
                        >= o.cost * self.decisions.keep_settler
            })
            && !self.defense_risk(c, None).falls
            && !self
                .ctx
                .threat_units
                .iter()
                .any(|e| e.military && e.kind != UnitKind::Scout && e.pos.distance(c.pos) <= 2)
    }

    /// A nearby rival or a broad unscouted land perimeter warrants an opening defender.
    /// Normal can use its starting garrison while settling a known safe site; fog alone need
    /// not postpone that investment. Ruins alone are not a threat.
    fn opening_exposed(&self, c: &CityView) -> bool {
        if let Some(&(_, exposed)) = self
            .opening_exposed_cache
            .borrow()
            .iter()
            .find(|(pos, _)| *pos == c.pos)
        {
            return exposed;
        }
        let near = |h: Hex| c.pos.distance(h) <= 6 && self.ctx.reachable(c.pos, h);
        let exposed = self.ctx.enemy_cities.iter().any(|e| near(e.pos))
            || self.ctx.threat_units.iter().any(|e| near(e.pos))
            || (self
                .ctx
                .frontier
                .iter()
                .filter(|h| {
                    c.pos.distance(**h) <= 3
                        && self.ctx.reachable(c.pos, **h)
                        && h.neighbors()
                            .iter()
                            .any(|n| self.view().tile(*n).is_some_and(|t| !t.explored))
                })
                .take(11)
                .count()
                == 11
                && (self.difficulty != legatum_core::AiDifficulty::Normal
                    || self.count_good_sites(1) == 0));
        self.opening_exposed_cache
            .borrow_mut()
            .push((c.pos, exposed));
        exposed
    }

    /// Every colony is a whole city: a Production floor, Food, border growth, territory and a
    /// place to build, worth more than any single building. Under a turn limit it pays back
    /// only over the turns left after it is trained and founded, so its value fades (in
    /// percent) as the limit nears. Uncapped games have no deadline; the rising price and
    /// the remaining land decide when expansion stops.
    fn colony_payback_percent(&self, settler_turns: i32) -> i32 {
        let v = self.view();
        let Some(limit) = v.turn_limit else {
            return 100;
        };
        let payback = i64::from(100);
        let left =
            i64::from(limit) - i64::from(v.turn) - i64::from(settler_turns.max(0)) - i64::from(8);
        (100 * left.clamp(0, payback) / payback) as i32
    }

    /// Gene `colony_compound`: a colony priced like an improvement that yields a whole city.
    /// Its per-turn points (the improvement scale: 4 Food, 3 Production, 2 Gold) are the best
    /// site's potential as a young city works it over a 40-turn window (a little over a third
    /// of the radius-3 potential: ring one at founding, a claimed tile every few turns), less
    /// the citizen the Settler takes from home. A city also trains Settlers of its own, so the
    /// return compounds: one more city raises the empire's founding rate by a share of
    /// 1/cities. Returned on the Production it costs, as improvements are. Off while a
    /// conquest target is set (the army follows the intent) and at 0.
    fn colony_compound_value(
        &self,
        c: &CityView,
        opt: &ProductionOption,
        site: i32,
        cities: i32,
    ) -> i32 {
        let gene = self.decisions.colony_compound;
        if gene == 0
            || self.difficulty != legatum_core::AiDifficulty::Normal
            || self.conquest_city().is_some()
        {
            return 0;
        }
        let window = 40.min(self.turns_remaining() - opt.turns.max(0) - 8);
        if window <= 0 {
            return 0;
        }
        let citizen = c.detail.as_ref().map_or(8, |d| {
            legatum_core::economy::tile_score(d.yields.total, legatum_core::CityFocus::Balanced)
                / (c.population + 6).max(1)
        });
        let points = (site * 36 / 100 - citizen).max(0);
        let compound = 100 + 100 / cities.max(1);
        (i64::from(gene)
            * i64::from(50 + self.knobs.expansion)
            * i64::from(points)
            * i64::from(window)
            * i64::from(compound)
            / (2 * i64::from(opt.cost.max(1)) * 10_000)) as i32
    }

    /// The quoted cost includes the empire's trained-settler surcharge and the first-Settler
    /// discount. Reading it from our own options (or the greyed-out list of a population-1
    /// city) also works after a settler founds, dies or is captured, without AI memory.
    fn first_settler_pending(&self, c: &CityView) -> bool {
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let v = self.view();
        let full = v
            .rule_experiments
            .base_production_cost(self.faction, settler);
        let first = full * data::FIRST_SETTLER_PERCENT / 100;
        c.detail.as_ref().is_some_and(|d| {
            d.options
                .iter()
                .map(|o| (o.item, o.cost))
                .chain(d.unavailable.iter().map(|u| (u.item, u.cost)))
                .any(|(item, cost)| item == settler && cost == first)
        })
    }

    fn rush_opening_item(&self, c: &CityView, t: &Tally) -> Option<ProductionItem> {
        if self.strategy != Some(crate::Strategy::Rush)
            || self.view().turn > self.decisions.rush_window_turn as u32
        {
            return None;
        }
        let d = c.detail.as_ref()?;
        let available = |item| d.options.iter().any(|o| o.item == item);
        let built = |building| {
            legatum_core::data::has_building(&d.buildings, building)
                || self.orders.iter().any(|o| {
                    matches!(o, Order::BuyItem {
                city, item: ProductionItem::Building { building: b }
            } if *city == c.id && legatum_core::data::building_satisfies(*b, building))
                })
        };
        let ladder: &[UnitKind] = if self.mongol_horde() {
            &composition::MOUNTED_LADDER
        } else {
            &composition::MELEE_LADDER
        };
        let melee = ladder
            .iter()
            .copied()
            .map(|unit| ProductionItem::Unit { unit })
            .find(|i| available(*i));
        if t.army < 2 {
            return melee;
        }
        // The production and income base pays for four field troops plus the garrison.
        // This ordering also applies to purchases, so they cannot drain the army budget
        // on a settler or an unrelated building while the opening force is incomplete.
        for building in [BuildingKind::Workshop, BuildingKind::Market] {
            let item = ProductionItem::Building { building };
            if !built(building) && available(item) {
                return Some(item);
            }
        }
        let upkeep = if self.no_gold() {
            0
        } else {
            legatum_core::data::military_upkeep(self.faction)
        };
        let funded = if self.no_gold() {
            self.inca_net_food() > 0 || t.army < 2
        } else {
            self.view().economy.gold_per_turn.total >= upkeep || self.gold_left >= 60 * upkeep
        };
        if funded && t.army < self.desired_army() {
            if !self.mongol_horde() && t.rangers < 2 {
                if let Some(item) = composition::RANGED_LADDER
                    .into_iter()
                    .map(|unit| ProductionItem::Unit { unit })
                    .find(|i| available(*i))
                {
                    return Some(item);
                }
                if t.army >= 3 {
                    return None;
                }
            }
            return melee;
        }
        None
    }

    /// A pre-Settler Scout or Granary (`pre_settler_build`) waits, banked, once its city
    /// reaches population 2 and the planner would choose a Settler there: the Settler starts at
    /// once, and the Scout or Granary resumes from its banked progress afterwards. Switching
    /// costs nothing under per-item banking.
    fn start_settler_on_growth(&mut self, tally: &mut Tally) {
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let mut switches = Vec::new();
        for (ci, c) in self.ctx.own_cities.iter().enumerate() {
            let Some(d) = c.detail.as_ref() else {
                continue;
            };
            // A Spearman may be the city's defender; only Scout or food-building fillers wait.
            let filler = matches!(
                d.producing,
                Some(
                    ProductionItem::Unit {
                        unit: UnitKind::Scout
                    } | ProductionItem::Building {
                        building: BuildingKind::Granary | BuildingKind::RiceStorehouse
                    }
                )
            );
            if !filler
                || !d.turns_to_complete.is_some_and(|t| t > 1)
                || d.resistance > 0
                || self.defend_controls_production(c.id)
                || !d.options.iter().any(|o| o.item == settler)
                || self.ctx.threat[ci] > self.local_defense(c)
                || self.count_good_sites(1) == 0
                || self.choose_item(ci, c, tally) != Some(settler)
                || self.orders.iter().any(|o| {
                    matches!(o, Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                        if *city == c.id)
                })
            {
                continue;
            }
            switches.push(c.id);
        }
        for city in switches {
            self.orders.push(Order::SetProduction {
                city,
                item: settler,
            });
            tally.add(settler);
        }
    }

    /// A Settler needs population 2 to be chosen (as in Civ 6). A population-1 city that
    /// wants one builds something short first (a Granary or Rice Storehouse, a Scout if it has none, or a
    /// Spearman when exposed), so the Settler starts soon after the city grows.
    fn pre_settler_build(&self, c: &CityView, tally: &Tally) -> Option<ProductionItem> {
        let d = c.detail.as_ref()?;
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        if c.population >= 2
            || !d.unavailable.iter().any(|u| u.item == settler)
            || self.count_good_sites(1) == 0
        {
            return None;
        }
        let option = |item: ProductionItem| d.options.iter().find(|o| o.item == item);
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        if self.opening_exposed(c) && tally.army < 2 {
            return option(spearman).map(|o| o.item);
        }
        let scout = ProductionItem::Unit {
            unit: UnitKind::Scout,
        };
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let rice_storehouse = ProductionItem::Building {
            building: BuildingKind::RiceStorehouse,
        };
        // A Scout only when none is left (extra units cost upkeep: 3 Gold each for the
        // Switzerland); otherwise a food building (Food builds population, and a claimed tile
        // with it), which costs no upkeep.
        let cheapest = |candidates: &[(ProductionItem, bool)]| {
            candidates
                .iter()
                .filter(|(_, wanted)| *wanted)
                .filter_map(|(item, _)| option(*item))
                .filter(|o| o.turns > 0)
                .min_by_key(|o| o.turns)
                .map(|o| o.item)
        };
        // A food building first: it costs no upkeep and a Spearman is only the last resort.
        cheapest(&[
            (scout, tally.scouts == 0),
            (granary, true),
            (rice_storehouse, true),
        ])
        .or_else(|| cheapest(&[(spearman, true)]))
    }

    /// Egypt on the Nile builds with surplus Food, so a building city never grows. Choose Grow
    /// over an optional build when the next population pays for itself soon: the Food it costs
    /// (what is still missing from the threshold) against the extra surplus it brings, estimated
    /// as the city's doubled Food per worked tile less the 2 Food the citizen eats. Settlers and
    /// military units are never displaced (threat defense and expansion decide those), and an
    /// idle city grows.
    /// Normal Egypt grows instead of training a combat unit while the city is out of danger and
    /// the army already meets `egypt_peace_army`: a building Nile city does not grow, so every
    /// unit it trains in peace costs it population.
    fn egypt_grow_instead(&self, c: &CityView, unit: UnitKind) -> bool {
        if self.difficulty != AiDifficulty::Normal {
            return false;
        }
        let peace_army = self.decisions.egypt_peace_army;
        if !composition::is_combat(unit) || peace_army <= 0 {
            return false;
        }
        let view = self.view();
        let me = view.me;
        let danger = view.units.iter().any(|u| {
            if !u.military || u.owner == me {
                return false;
            }
            let reach = if u.owner.is_barbarian() {
                4
            } else if view.at_war(me, u.owner) {
                8
            } else {
                return false;
            };
            u.pos.distance(c.pos) <= reach
        });
        if danger {
            return false;
        }
        let cities = view.cities.iter().filter(|x| x.owner == me).count() as i64;
        let army = view
            .units
            .iter()
            .filter(|u| {
                u.owner == me
                    && u.military
                    && u.kind != UnitKind::Scout
                    && composition::is_combat(u.kind)
            })
            .count() as i64;
        let cap = (cities * i64::from(peace_army) / 100).max(1);
        army >= cap
    }

    fn egypt_nile_choice(
        &self,
        c: &CityView,
        chosen: Option<ProductionItem>,
    ) -> Option<ProductionItem> {
        let rules = self.view().rule_experiments;
        if self.faction != Faction::Egypt || !rules.egypt_nile() {
            return chosen;
        }
        let Some(d) = c.detail.as_ref() else {
            return chosen;
        };
        let grow = ProductionItem::Project {
            project: legatum_core::IndustryProject::Grow,
        };
        if !d.options.iter().any(|o| o.item == grow) {
            return chosen;
        }
        if let Some(ProductionItem::Unit { unit }) = chosen
            && self.egypt_grow_instead(c, unit)
        {
            return Some(grow);
        }
        if matches!(chosen, Some(ProductionItem::Unit { unit }) if unit == UnitKind::Settler
            || composition::is_combat(unit))
        {
            return chosen;
        }
        // In `industry` mode, let Egypt finish its stripped-yield industrial chain (Factory, or
        // Workshop/Forge once Industrialization is near) so it unlocks Steel, Machines, Tanks, and
        // Aircraft instead of deferring them to Grow indefinitely.
        if rules.industry
            && let Some(ProductionItem::Building { building }) = chosen
            && (matches!(
                building,
                BuildingKind::Factory
                    | BuildingKind::MunitionsWorks
                    | BuildingKind::ChipFab
                    | BuildingKind::FertilizerWorks
                    | BuildingKind::HaberBoschPlant
            ) || (matches!(building, BuildingKind::Workshop | BuildingKind::Forge)
                && c.population >= 3
                && self.view().era_of(self.view().me) >= 1
                && self
                    .view()
                    .industry
                    .as_ref()
                    .is_none_or(|ind| ind.forge_cities.len() < 3 || ind.factory_cities.len() < 3)))
        {
            return chosen;
        }
        if chosen.is_none() {
            return Some(grow);
        }
        let horizon = self.decisions.egypt_grow_payback;
        if horizon <= 0 {
            return chosen;
        }
        let view = self.view();
        let left = view.turn_limit.map_or(i64::from(horizon) * 3, |limit| {
            i64::from(limit.saturating_sub(view.turn))
        });
        let horizon = i64::from(horizon).min(left / 3);
        // Doubled Food in either mode: on a build it shows as Food eaten plus converted progress.
        let build_pct = i64::from(rules.egypt_nile_build_percent().max(1));
        let food = i64::from(d.yields.total.food)
            + i64::from(d.yields.total.production.max(0)) * 100 / build_pct;
        let tiles = d.yields.worked.len().max(1) as i64;
        let gain = (food / tiles - i64::from(legatum_core::data::FOOD_PER_POP)).max(1);
        let missing = i64::from((d.growth_threshold - d.food_stored).max(0));
        if missing <= gain * horizon {
            Some(grow)
        } else {
            chosen
        }
    }

    fn choose_item(&self, ci: usize, c: &CityView, tally: &Tally) -> Option<ProductionItem> {
        if let Some(trace) = &self.production_trace {
            trace.borrow_mut().push(ProductionTrace {
                city: c.id,
                chosen: None,
                options: Vec::new(),
                settler: None,
                gates: Vec::new(),
                early_gate: None,
            });
        }
        let door = if self.threat_aware()
            && self.decisions.army_door_production > 0
            && self.door_fronts().iter().any(|f| {
                f.city == c.id
                    && f.gap()
                        > self
                            .orders
                            .iter()
                            .filter_map(|order| match order {
                                Order::BuyItem {
                                    city,
                                    item: ProductionItem::Unit { unit },
                                } if *city == c.id => {
                                    Some(self.modernization_power(*unit, 0, data::UNIT_HP, c.pos))
                                }
                                _ => None,
                            })
                            .sum::<i32>()
                    && self.view().units.iter().any(|u| {
                        u.military
                            && self.view().at_war(self.view().me, u.owner)
                            && u.pos.distance(c.pos) <= 6
                    })
            }) {
            c.detail.as_ref().and_then(|d| {
                d.options
                    .iter()
                    .filter(|o| {
                        o.turns > 0
                            && o.resource_blocker.is_none()
                            && matches!(o.item, ProductionItem::Unit { unit }
                                if crate::composition::is_melee_line(unit)
                                    || crate::composition::is_ranged_line(unit))
                    })
                    .max_by_key(|o| {
                        let ProductionItem::Unit { unit } = o.item else {
                            unreachable!()
                        };
                        (
                            data::unit_stats(unit)
                                .requires
                                .map(legatum_core::eras::era_of_tech)
                                .unwrap_or(0),
                            self.modernization_power(unit, 0, data::UNIT_HP, c.pos),
                            -o.turns,
                        )
                    })
                    .map(|o| o.item)
            })
        } else {
            None
        };
        let chosen = door
            .or_else(|| {
                (!self.rome_sparta_capital_rush(c))
                    .then(|| self.rome_opening_build(c))
                    .flatten()
            })
            .or_else(|| self.choose_item_inner(ci, c, tally));
        let diwan = ProductionItem::Building {
            building: BuildingKind::ImperialDiwan,
        };
        let diwan_reserved = chosen == Some(diwan)
            && self.orders.iter().any(|order| {
                matches!(order,
                Order::SetProduction { item, .. } | Order::BuyItem { item, .. } if *item == diwan)
            });
        let unfunded_troop = matches!(chosen, Some(ProductionItem::Unit { unit })
            if self.faction == Faction::India && self.troop_unfunded(ci, c, unit));
        let chosen = if diwan_reserved || unfunded_troop {
            // Fallback: pick highest-Gold non-unit build (or idle project if none remains).
            let detail = c.detail.as_ref()?;
            detail
                .options
                .iter()
                .filter(|o| {
                    !matches!(o.item, ProductionItem::Unit { .. })
                        && o.item != diwan
                        && self.gold_swap_allows(c, detail, o)
                        && self.best_wonder_site(detail, o)
                })
                .max_by_key(|o| (o.yields.total.gold, -o.turns, std::cmp::Reverse(o.item)))
                .map(|o| o.item)
                .or_else(|| self.idle_project_when_full(detail))
        } else {
            chosen
        };
        // Opening and emergency overrides can bypass the scored-option loop. Apply the
        // same Food requirement to their final choice, using only this city's view.
        let chosen = if self.faction == Faction::Egypt
            && self.difficulty == AiDifficulty::Normal
            && self.decisions.egypt_food_buildings > 0
            && self.view().rule_experiments.egypt_construction()
            && chosen.is_some_and(|item| matches!(item, ProductionItem::Building { .. }))
            && c.detail
                .as_ref()
                .is_some_and(|d| d.yields.total.food <= 2 * c.population)
        {
            c.detail.as_ref().and_then(|d| {
                d.options
                    .iter()
                    .filter(|o| {
                        !matches!(o.item, ProductionItem::Building { .. })
                            && o.turns >= 0
                            && self.best_wonder_site(d, o)
                    })
                    .max_by_key(|o| (self.item_value(ci, c, o, tally), -o.turns))
                    .map(|o| o.item)
            })
        } else {
            chosen
        };
        let chosen = self.egypt_nile_choice(c, chosen);
        if let Some(trace) = &self.production_trace
            && let Some(last) = trace.borrow_mut().last_mut()
        {
            last.chosen = chosen;
        }
        if self.decision_trace.is_some() {
            let scored = self
                .production_trace
                .as_ref()
                .and_then(|trace| trace.borrow().last().cloned());
            if let Some(scored) = scored {
                let mut ranking: Vec<i64> = scored
                    .options
                    .iter()
                    .map(|(_, _, score)| i64::from(*score))
                    .collect();
                ranking.sort_unstable_by(|a, b| b.cmp(a));
                let winner = ranking.first().copied();
                let runner_up = ranking.get(1).copied();
                if let Some(detail) = &c.detail {
                    for opt in &detail.options {
                        let mut row = crate::DecisionOption::new(
                            "production",
                            format!("city={:?} item={:?}", c.id, opt.item),
                            if chosen == Some(opt.item) {
                                "selected"
                            } else if scored.options.iter().any(|(item, _, _)| *item == opt.item) {
                                "considered_rejected"
                            } else {
                                "gated_out"
                            },
                        );
                        row.score = scored
                            .options
                            .iter()
                            .find(|(item, _, _)| *item == opt.item)
                            .map(|(_, _, score)| i64::from(*score));
                        row.winner_score = winner;
                        row.runner_up_score = runner_up;
                        if row.outcome == "gated_out" {
                            row.gate = Some(
                                if let Some((_, gate)) =
                                    scored.gates.iter().find(|(item, _)| *item == opt.item)
                                {
                                    gate.clone()
                                } else if let Some(gate) = scored.early_gate {
                                    gate.to_owned()
                                } else if opt.item
                                    == (ProductionItem::Unit {
                                        unit: UnitKind::Settler,
                                    })
                                {
                                    scored.settler.map_or_else(
                                        || "prevaluation production override".to_owned(),
                                        |g| {
                                            [
                                                (!g.pop_ok, "population"),
                                                (!g.want, "settler demand"),
                                                (!g.time, "time"),
                                                (!g.room, "room"),
                                                (!g.developed, "development"),
                                                (!g.army_ok, "army"),
                                                (!g.sites_ok, "site score or distance"),
                                                (!g.pipeline_ok, "pipeline"),
                                            ]
                                            .into_iter()
                                            .find(|(blocked, _)| *blocked)
                                            .map_or(
                                                "prevaluation production override",
                                                |(_, reason)| reason,
                                            )
                                            .to_owned()
                                        },
                                    )
                                } else {
                                    "prevaluation production override or item-specific eligibility"
                                        .to_owned()
                                },
                            );
                        }
                        if row.outcome == "selected" {
                            row.selected_order = Some(Order::SetProduction {
                                city: c.id,
                                item: opt.item,
                            });
                        }
                        self.note_option(row);
                    }
                }
            }
        }
        chosen
    }

    /// Gene `troop_runway`: training this troop here would leave fewer than the gene's turns of
    /// Gold runway once its upkeep is paid. A city defending itself is
    /// never held back.
    pub(crate) fn troop_unfunded(&self, ci: usize, c: &CityView, unit: UnitKind) -> bool {
        if self.difficulty == AiDifficulty::Normal
            && legatum_core::data::pays_upkeep(unit)
            && self.planned_runway(1) == Some(0)
        {
            return true;
        }
        if self.faction == Faction::India
            && legatum_core::data::pays_upkeep(unit)
            && (self.difficulty != legatum_core::AiDifficulty::Normal || !self.funding_front(ci, c))
        {
            let net = self.planned_net_gold(1);
            if crate::funding::runway_of(self.gold_left, net).is_some_and(|r| r < 10) {
                return true;
            }
        }
        let turns = self.decisions.troop_runway;
        if turns <= 0
            || self.difficulty != legatum_core::AiDifficulty::Normal
            || !legatum_core::data::pays_upkeep(unit)
            || self.funding_front(ci, c)
        {
            return false;
        }
        let net = self.planned_net_gold(1);
        crate::funding::runway_of(self.gold_left, net).is_some_and(|r| r < turns.max(1) as u32)
    }

    /// Gene `aztecs_playbook` bit `AZTEC_WALLS`: an Aztec frontier city without Walls builds
    /// them first, before a rival at war finds it open. The frontier is public: an unallied
    /// rival empire's known city within `open_prize_radius` hexes over land we can reach. A
    /// Settler already under way keeps its slot.
    fn aztec_frontier_walls(&self, c: &CityView) -> Option<ProductionItem> {
        if !self.aztec_walls_playbook() || c.walls {
            return None;
        }
        let d = c.detail.as_ref()?;
        // During a siege the defense plan decides whether to build Walls.
        if d.walls_blocked || item_is_settler(d.producing) {
            return None;
        }
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        if !d.options.iter().any(|o| o.item == walls) {
            return None;
        }
        let v = self.view();
        let allied = |owner: legatum_core::PlayerId| {
            v.diplomacy.relations.iter().any(|r| {
                r.between(v.team, v.team_of(owner))
                    && r.state == legatum_core::diplomacy::RelationState::Alliance
            })
        };
        v.cities
            .iter()
            .any(|e| {
                !e.owner.is_barbarian()
                    && !v.same_team(v.me, e.owner)
                    && !allied(e.owner)
                    && e.pos.distance(c.pos) <= self.decisions.open_prize_radius
                    && self.ctx.reachable(c.pos, e.pos)
            })
            .then_some(walls)
    }

    /// Gene `aztecs_playbook` bit `AZTEC_WALLS` is on for this seat (Normal Aztecs).
    pub(crate) fn aztec_walls_playbook(&self) -> bool {
        self.faction == Faction::Aztecs
            && self.decisions.aztecs_playbook & AZTEC_WALLS != 0
            && self.difficulty == legatum_core::AiDifficulty::Normal
    }

    fn flower_wars_build_value(&self, city: &CityView, item: ProductionItem) -> i32 {
        if !self.rule_on(legatum_core::experiments::FactionRule::AztecsFlowerWars) {
            return 0;
        }
        let nearby = self.view().cities.iter().any(|c| {
            c.owner != self.view().me
                && !c.owner.is_barbarian()
                && self.view().team_of(c.owner) != self.view().team
                && c.pos.distance(city.pos) <= 12
        });
        let aztec_nearby = self.view().cities.iter().any(|c| {
            c.owner != self.view().me
                && self.view().team_of(c.owner) != self.view().team
                && self.view().faction_of(c.owner) == Faction::Aztecs
                && c.pos.distance(city.pos) <= 12
        });
        let earns = self.faction == Faction::Aztecs
            && nearby
            && matches!(item, ProductionItem::Unit { unit } if composition::is_melee_line(unit));
        let denies = aztec_nearby
            && (matches!(item, ProductionItem::Unit { unit } if composition::is_ranged_line(unit))
                || matches!(item, ProductionItem::Building { building } if data::building_family(building) == BuildingKind::Walls));
        if earns || denies {
            city.detail.as_ref().map_or(0, |d| d.growth_threshold)
                * self.decisions.flower_wars_value
                / 100
        } else {
            0
        }
    }

    fn record_option(&self, item: ProductionItem, value: i32, score: i32) {
        if let Some(trace) = &self.production_trace
            && let Some(last) = trace.borrow_mut().last_mut()
        {
            last.options.push((item, value, score));
        }
    }

    fn record_settler(&self, gates: SettlerGates) {
        if let Some(trace) = &self.production_trace
            && let Some(last) = trace.borrow_mut().last_mut()
        {
            last.settler = Some(gates);
        }
    }

    fn record_option_gate(&self, item: ProductionItem, gate: &'static str) {
        if let Some(trace) = &self.production_trace
            && let Some(last) = trace.borrow_mut().last_mut()
        {
            last.gates.push((item, gate.into()));
        }
    }

    /// Lowest era a routine or relief combat unit build may come from in `c` when unblocked
    /// higher-era combat units exist (`modern_army` gene).
    pub(crate) fn city_combat_floor(&self, c: &CityView) -> u8 {
        let Some(d) = c.detail.as_ref() else {
            return 0;
        };
        self.modern_floor(
            d.options
                .iter()
                .filter(|o| o.turns > 0 && o.resource_blocker.is_none())
                .filter_map(|o| match o.item {
                    ProductionItem::Unit { unit } if composition::is_combat(unit) => Some(unit),
                    _ => None,
                }),
        )
    }

    /// Whether `c` is already substantially into a combat unit that finishes before any
    /// forecast siege deadline, so emergency/threat passes finish it rather than thrashing
    /// across half-built banked units.
    pub(crate) fn keeps_committed_unit(&self, c: &CityView, fall_turn: Option<i32>) -> bool {
        if self.decisions.keep_unit_build == 0 || self.difficulty != AiDifficulty::Normal {
            return false;
        }
        let Some(d) = c.detail.as_ref() else {
            return false;
        };
        let Some(item @ ProductionItem::Unit { unit: now }) = d.producing else {
            return false;
        };
        if !composition::is_combat(now) {
            return false;
        }
        if let Some(fall) = fall_turn
            && !d
                .turns_to_complete
                .is_some_and(|turns| turns > 0 && turns < fall)
        {
            return false;
        }
        let nearly_done = d
            .turns_to_complete
            .is_some_and(|turns| turns > 0 && turns <= 2);
        let half_built = !self.obsolete(now)
            && d.options.iter().find(|o| o.item == item).is_some_and(|o| {
                o.cost > 0 && d.production_stored.max(o.production_stored) * 2 >= o.cost
            });
        nearly_done || half_built
    }

    /// Gene `keep_unit_build`: a combat unit under way is not swapped for a non-combat item,
    /// and once it holds Production only for a unit of a later era — and not at all if it is
    /// nearly finished or half-built and still current.
    fn keeps_unit_build(&self, d: &legatum_core::view::CityDetail, item: ProductionItem) -> bool {
        if self.decisions.keep_unit_build == 0 || self.difficulty != AiDifficulty::Normal {
            return false;
        }
        let Some(now_item @ ProductionItem::Unit { unit: now }) = d.producing else {
            return false;
        };
        let tier = |u: UnitKind| data::unit_era_tier(u);
        let nearly_done = d
            .turns_to_complete
            .is_some_and(|turns| turns > 0 && turns <= 2);
        let half_built = !self.obsolete(now)
            && d.options
                .iter()
                .find(|o| o.item == now_item)
                .is_some_and(|o| {
                    o.cost > 0 && d.production_stored.max(o.production_stored) * 2 >= o.cost
                });
        let oil = Some(legatum_core::resources::Resource::Oil);
        let rules = self.view().rule_experiments;
        if matches!(item, ProductionItem::Unit { unit } if data::is_aircraft(unit)
                && legatum_core::resources::unit_need_in(rules, unit) == oil)
            && !data::is_aircraft(now)
            && legatum_core::resources::unit_need_in(rules, now) == oil
            && !nearly_done
        {
            // Air Oil first: the aircraft takes the Oil this ground unit holds.
            return false;
        }
        match item {
            ProductionItem::Unit { unit } if composition::is_combat(unit) => {
                (d.production_stored > 0 && tier(unit) <= tier(now)) || nearly_done || half_built
            }
            // Level 2: Walls may still replace it unless it finishes next turn.
            ProductionItem::Building { building }
                if self.decisions.keep_unit_build >= 2
                    && data::building_family(building) == BuildingKind::Walls =>
            {
                d.turns_to_complete == Some(1)
            }
            _ => true,
        }
    }

    fn early_choice(&self, item: ProductionItem, gate: &'static str) -> Option<ProductionItem> {
        if let Some(trace) = &self.production_trace
            && let Some(last) = trace.borrow_mut().last_mut()
        {
            last.early_gate = Some(gate);
        }
        Some(item)
    }

    /// Normal Rome's unwalled 1-city capital has a visible non-ally Spartan military unit within
    /// 6 hexes: yield the opening melee stream so anticipatory defense can build a Castrum
    /// (`Walls`) or shooter before Sparta's early Hoplite rush lands.
    fn rome_sparta_capital_rush(&self, c: &CityView) -> bool {
        let v = self.view();
        self.faction == Faction::Rome
            && self.normal_defense()
            && c.is_capital
            && !c.walls
            && self.ctx.own_cities.len() == 1
            && v.turn <= 30
            && self
                .ctx
                .threat_units
                .iter()
                .chain(self.ctx.peace_armies.iter())
                .any(|e| {
                    e.military
                        && !e.owner.is_barbarian()
                        && !v.same_team(v.me, e.owner)
                        && !v.allied(v.me, e.owner)
                        && v.faction_of(e.owner) == Faction::Sparta
                        && e.pos.distance(c.pos) <= 6
                })
    }

    fn choose_item_inner(&self, ci: usize, c: &CityView, tally: &Tally) -> Option<ProductionItem> {
        // Anticipatory defense precedes Settler quotas; Normal Rome keeps its capital melee stream.
        let rome_capital_melee_stream = self.faction == Faction::Rome
            && self.normal_defense()
            && c.is_capital
            && self.ctx.own_cities.len() == 1
            && self.view().turn <= 30
            && tally.army < 5
            && !self.rome_sparta_capital_rush(c)
            && !self.ctx.threat_units.iter().any(|e| {
                e.military
                    && !e.owner.is_barbarian()
                    && self.view().at_war(self.view().me, e.owner)
                    && e.pos.distance(c.pos) <= 4
            });
        // Normal Mongols T1-35 opening: build 3 Horsemen first to survive unwalled early rushes.
        if self.mongol_horde()
            && c.is_capital
            && self.ctx.own_cities.len() == 1
            && self.view().turn <= 35
            && tally.army < 4
        {
            let horse = ProductionItem::Unit {
                unit: UnitKind::Horseman,
            };
            if c.detail.as_ref().is_some_and(|d| {
                d.options
                    .iter()
                    .any(|o| o.item == horse && o.turns > 0 && o.resource_blocker.is_none())
            }) {
                return self.early_choice(horse, "mongol opening: early Horseman guard");
            }
        }
        let alarm = self.conqueror_alarm(c);
        if !rome_capital_melee_stream
            && (self.assessed_border_threat(c.pos)
                || self.threat_exposure(c) >= 2
                || alarm > self.local_defense(c))
            && (!c.walls || alarm > self.local_defense(c))
        {
            if c.walls {
                let stake = city_keep_value(c) * alarm / 100;
                let candidates: Vec<_> = c
                    .detail
                    .as_ref()?
                    .options
                    .iter()
                    .filter_map(|o| {
                        let ProductionItem::Unit { unit } = o.item else {
                            return None;
                        };
                        (composition::is_melee_line(unit) || composition::is_ranged_line(unit))
                            .then_some((o, unit))
                    })
                    .collect();
                let floor = self.modern_floor(candidates.iter().map(|(_, unit)| *unit));
                let chosen = candidates
                    .into_iter()
                    .filter(|(o, unit)| {
                        data::unit_era_tier(*unit) >= floor
                            || self.obsolete_defender_saves_city(c, *unit, o.turns)
                    })
                    .max_by_key(|(o, unit)| {
                        let after = self.defense_risk(
                            c,
                            Some(crate::purchase_defense::purchased_defender(
                                self.view(),
                                c,
                                *unit,
                            )),
                        );
                        let strength = if self.decisions.modern_army > 0 {
                            self.modernization_power(*unit, 0, data::UNIT_HP, c.pos)
                        } else {
                            let stats = self
                                .view()
                                .rule_experiments
                                .unit_stats_for(self.faction, *unit);
                            stats.strength.max(stats.ranged)
                        };
                        ((if after.falls { 0 } else { stake }) + 2 * strength) * 100
                            / o.turns.max(1)
                            - o.cost
                    })
                    .map(|(o, _)| o.item);
                if let Some(item) = chosen {
                    return self.early_choice(item, "anticipatory defense: walled city at risk");
                }
                if self.difficulty != AiDifficulty::Normal {
                    return None;
                }
            }
            // A garrisoned shooter first (it fires every turn without retaliation and the
            // city shields it), then Walls, which end the rush era. On Normal, Walls already
            // under way are finished and a shooter two hexes out counts.
            let walls_kept = self.normal_defense();
            // Leave siege construction to the defense plan.
            let walls_blocked = c.detail.as_ref().is_some_and(|d| d.walls_blocked);
            if walls_kept
                && !walls_blocked
                && let Some(item @ ProductionItem::Building { building }) =
                    c.detail.as_ref().and_then(|d| d.producing)
                && data::building_family(building) == BuildingKind::Walls
            {
                return self.early_choice(item, "anticipatory defense: finish Walls under way");
            }
            let reach = if walls_kept { 2 } else { 1 };
            let shooter_here = self
                .ctx
                .own_units
                .iter()
                .any(|u| u.ranged > 0 && u.pos.distance(c.pos) <= reach);
            let walls = ProductionItem::Building {
                building: BuildingKind::Walls,
            };
            // Gene `swiss_playbook`: the Redoubt first; Gold buys the shooter if an attack
            // actually comes (`buy_emergency_defender`, door defense).
            let first = if shooter_here
                || (!walls_blocked && self.walls_beat_arrival(c))
                || self.redoubt_garrison()
            {
                None
            } else {
                composition::RANGED_LADDER
                    .into_iter()
                    .map(|unit| ProductionItem::Unit { unit })
                    .find(|i| {
                        c.detail
                            .as_ref()
                            .is_some_and(|d| d.options.iter().any(|o| o.item == *i))
                    })
            };
            if let Some(item) = first.or_else(|| {
                c.detail
                    .as_ref()
                    .is_some_and(|d| !d.walls_blocked && d.options.iter().any(|o| o.item == walls))
                    .then_some(walls)
            }) {
                return self.early_choice(item, "anticipatory defense: shooter or Walls");
            }
            if self.faction == Faction::Mongols
                && shooter_here
                && (!self.mongol_horde()
                    || ((self.ctx.threat[ci] > 0 || self.threat_exposure(c) >= 2)
                        && tally.army < self.desired_army()))
                && self
                    .ctx
                    .own_units
                    .iter()
                    .filter(|u| {
                        u.military
                            && u.pos.distance(c.pos) <= if self.mongol_horde() { 2 } else { 1 }
                    })
                    .count()
                    < 2
                && let Some(item) = {
                    let pick = |ladder: &[UnitKind]| {
                        ladder
                            .iter()
                            .copied()
                            .filter(|unit| !self.troop_unfunded(ci, c, *unit))
                            .map(|unit| ProductionItem::Unit { unit })
                            .find(|item| {
                                c.detail.as_ref().is_some_and(|d| {
                                    d.options.iter().any(|o| {
                                        o.item == *item
                                            && o.turns > 0
                                            && o.resource_blocker.is_none()
                                    })
                                })
                            })
                    };
                    if self.mongol_horde() {
                        pick(&composition::MOUNTED_LADDER)
                            .or_else(|| pick(&composition::MELEE_LADDER))
                    } else {
                        composition::MELEE_LADDER
                            .into_iter()
                            .map(|unit| ProductionItem::Unit { unit })
                            .find(|item| {
                                c.detail
                                    .as_ref()
                                    .is_some_and(|d| d.options.iter().any(|o| o.item == *item))
                            })
                    }
                }
            {
                return self.early_choice(item, "anticipatory defense: Mongol second defender");
            }
            // Prioritize a defender when a conqueror's alarm exceeds local defence.
            if alarm > self.local_defense(c)
                && (!self.mongol_horde() || tally.army < self.desired_army())
                && let Some(item) = c
                    .detail
                    .as_ref()
                    .and_then(|d| {
                        let candidates: Vec<_> = d
                            .options
                            .iter()
                            .filter(|o| o.turns > 0 && o.resource_blocker.is_none())
                            .filter_map(|o| match o.item {
                                ProductionItem::Unit { unit }
                                    if (!self.mongol_horde()
                                        || !self.troop_unfunded(ci, c, unit))
                                        && (composition::is_melee_line(unit)
                                            || composition::is_ranged_line(unit)
                                            || (self.mongol_horde()
                                                && composition::is_mounted(unit))) =>
                                {
                                    Some((o, unit))
                                }
                                _ => None,
                            })
                            .collect();
                        let floor = self.modern_floor(candidates.iter().map(|(_, unit)| *unit));
                        candidates
                            .into_iter()
                            .filter(|(_, unit)| data::unit_era_tier(*unit) >= floor)
                            .max_by_key(|(o, unit)| {
                                let strength = if self.decisions.modern_army > 0 {
                                    self.modernization_power(*unit, 0, data::UNIT_HP, c.pos)
                                } else {
                                    let stats = self
                                        .view()
                                        .rule_experiments
                                        .unit_stats_for(self.faction, *unit);
                                    stats.strength.max(stats.ranged)
                                };
                                (strength * 100 / o.turns.max(1), std::cmp::Reverse(o.cost))
                            })
                    })
                    .map(|(o, _)| o.item)
            {
                return self.early_choice(item, "conqueror alarm: defender");
            }
        }
        if let Some(walls) = self.aztec_frontier_walls(c) {
            return self.early_choice(walls, "Aztec frontier Walls");
        }
        // A safe provincial city starts its Revenue Office (+3 Gold, a step
        // toward the Imperial Diwan) while the opening still has time to use it. The ordinary
        // opening queue would otherwise postpone the first Office for many turns after Currency.
        if self.faction == Faction::India
            && self.difficulty == legatum_core::AiDifficulty::Normal
            && self.view().turn <= 100
            && !c.is_capital
            && !self.funding_front(ci, c)
            && !self.assessed_border_threat(c.pos)
            && self.threat_exposure(c) == 0
            && let Some(d) = c.detail.as_ref()
            && !data::has_building(&d.buildings, BuildingKind::Market)
            && let Some(office) = d.options.iter().find(|o| {
                o.item
                    == ProductionItem::Building {
                        building: BuildingKind::Market,
                    }
                    && (o.yields.total.gold
                        + data::building_stats(BuildingKind::Market).yields.gold)
                        .max(0)
                        / 2
                        >= self.decisions.india_early_office_min_gold
            })
        {
            return self.early_choice(office.item, "India early Revenue Office");
        }
        // An exposed India city can repay a local opening army before Walls finish.
        // Otherwise send the first Settler before the ordinary field-army muster.
        // Gene `value_first_target`: the valued nomination replaces the faction-named prizes.
        let valued_prize = self.decisions.early_prize_opening > 0
            && self.value_first_target()
            && self.conquest_city().is_some_and(|enemy| {
                !enemy.walls
                    && self.ctx.own_cities.iter().any(|home| {
                        home.pos.distance(enemy.pos) <= self.decisions.open_prize_radius
                    })
            });
        let early_byzantium_prize = self.decisions.early_prize_opening > 0
            && !self.value_first_target()
            && self.view().cities.iter().any(|enemy| {
                !self.view().same_team(self.view().me, enemy.owner)
                    && self.view().faction_of(enemy.owner) == Faction::Byzantium
                    && !enemy.walls
                    && self.ctx.own_cities.iter().any(|home| {
                        home.pos.distance(enemy.pos) <= self.decisions.lone_city_strike_radius
                    })
            });
        let early_conquest_prize = self.decisions.early_prize_opening > 0
            && self.decisions.sparta_conquest_bundle > 0
            && self.view().cities.iter().any(|enemy| {
                !enemy.owner.is_barbarian()
                    && !self.view().same_team(self.view().me, enemy.owner)
                    && !enemy.walls
                    && self.ctx.own_cities.iter().any(|home| {
                        home.pos.distance(enemy.pos) <= self.decisions.open_prize_radius
                    })
            });
        let early_sparta_prize = early_byzantium_prize
            || early_conquest_prize
            || valued_prize
            || self.decisions.early_prize_opening > 0
                && !self.value_first_target()
                && self.view().cities.iter().any(|enemy| {
                    !self.view().same_team(self.view().me, enemy.owner)
                        && self.view().faction_of(enemy.owner) == Faction::India
                        && !enemy.walls
                        && self.ctx.own_cities.iter().any(|home| {
                            home.pos.distance(enemy.pos) <= self.decisions.open_prize_radius
                        })
                });
        // After the first capital falls, let the captured city make the first
        // Settler while the original capital replaces losses and fills the next
        // assault wing. Two simultaneous Settler queues strand the veterans.
        if self.decisions.early_prize_opening > 0
            && self.ctx.own_cities.len() == 2
            && self.ctx.own_cities[0].id == c.id
            && early_sparta_prize
            && tally.army < 8
            && self.view().turn <= self.decisions.early_prize_turn as u32
            && let Some(item) = composition::melee_first()
                .into_iter()
                .map(|unit| ProductionItem::Unit { unit })
                .find(|item| {
                    c.detail
                        .as_ref()
                        .is_some_and(|d| d.options.iter().any(|o| o.item == *item))
                })
        {
            return self.early_choice(item, "early prize: capital trains assault wing");
        }
        if self.decisions.early_prize_opening > 0
            && self.view().turn <= legatum_core::data::FIRST_THIRD_TURNS
            && (!early_sparta_prize
                || self.ctx.own_cities.len() == 1
                || self.ctx.own_cities[0].id == c.id)
            && (!self.first_settler_pending(c) || early_sparta_prize)
            && tally.army
                < self.ctx.own_cities.len() as i32 + if early_sparta_prize { 4 } else { 2 }
            && let Some(item) = (if early_byzantium_prize || early_conquest_prize || valued_prize {
                composition::melee_first()
            } else if tally.rangers == 0 && tally.army >= 2 {
                composition::ranged_first()
            } else {
                composition::melee_first()
            })
            .into_iter()
            .filter(|unit| !self.troop_unfunded(ci, c, *unit))
            .map(|unit| ProductionItem::Unit { unit })
            .find(|item| {
                c.detail
                    .as_ref()
                    .is_some_and(|d| d.options.iter().any(|o| o.item == *item))
            })
        {
            return self.early_choice(item, "early prize: train assault wing");
        }
        if self.faction == Faction::Rome
            && self.normal_defense()
            && (c.is_capital || c.population >= 3)
            && self.ctx.own_cities.len() < 5
            && self.view().turn <= 65
            && tally.army
                < if c.is_capital && self.view().turn <= 40 {
                    (self.ctx.own_cities.len() as i32 + 3).clamp(4, 6)
                } else {
                    (self.ctx.own_cities.len() as i32 + 2).min(6)
                }
            && let Some(item) = c
                .detail
                .as_ref()?
                .options
                .iter()
                .filter(|o| {
                    o.turns > 0
                        && o.resource_blocker.is_none()
                        && matches!(o.item, ProductionItem::Unit { unit }
                            if legatum_core::data::unit_class(unit) == Some(legatum_core::UnitClass::Melee)
                                && (!self.troop_unfunded(ci, c, unit)
                                    || (self.ctx.own_cities.len() < 4
                                        && self.view().turn <= 70
                                        && self.planned_net_gold(1) >= -4
                                        && self.planned_runway(1) != Some(0))))
                })
                .max_by_key(|o| {
                    let ProductionItem::Unit { unit } = o.item else {
                        unreachable!()
                    };
                    let strength = legatum_core::data::unit_stats_for(Faction::Rome, unit).strength;
                    // The Legionary survives better and founds at population two.
                    strength * 10 + (if unit == UnitKind::Phalangite { 50 } else { 0 })
                        - o.turns * 4
                })
                .map(|o| o.item)
        {
            return self.early_choice(item, "Roman city value: train replacement founder");
        }
        if let Some(item) = self.pre_settler_build(c, tally) {
            return self.early_choice(item, "pre-Settler prerequisite");
        }
        let d = c.detail.as_ref()?;
        let combat_floor = self.city_combat_floor(c);
        let mut best: Option<(i32, ProductionItem)> = None;
        for opt in &d.options {
            // Core normally removes faction locked items from this list. Keep the same
            // availability guard here so stale or synthetic views cannot score one through
            // the production jitter when its strategic value is zero.
            if !self.view().rule_experiments.available_to_player(
                self.faction,
                self.view().era_of(self.view().me),
                opt.item,
            ) {
                self.record_option_gate(opt.item, "faction or era availability");
                continue;
            }
            if matches!(opt.item, ProductionItem::Project { .. }) {
                self.record_option_gate(opt.item, "routine production skips Projects");
                continue;
            }
            if d.walls_blocked && is_walls_work(opt.item) {
                self.record_option_gate(opt.item, "siege construction belongs to the defense plan");
                continue;
            }
            if let ProductionItem::Unit { unit } = opt.item
                && composition::is_combat(unit)
                && data::unit_era_tier(unit) < combat_floor
            {
                self.record_option_gate(opt.item, "obsolete unit generation");
                continue;
            }
            if let ProductionItem::Unit { unit } = opt.item
                && self.troop_unfunded(ci, c, unit)
            {
                self.record_option_gate(opt.item, "troop unfunded");
                continue;
            }
            if d.producing != Some(opt.item) && !self.materials_cover(c.id, opt.item) {
                self.record_option_gate(opt.item, "materials planned for another city");
                continue;
            }
            if let ProductionItem::Unit { unit } = opt.item
                && composition::is_combat(unit)
                && self.saves_for_better(ci, c, unit).is_some()
            {
                self.record_option_gate(opt.item, "saving for a better unit");
                continue;
            }
            if self.defer_slow_duplicate_unit(c, opt) {
                self.record_option_gate(opt.item, "faster city can finish this unit first");
                continue;
            }
            let base_value = self.item_value(ci, c, opt, tally);
            // Flower Wars biases unit and Walls selection, but must never bypass an item's
            // own production gates (`base_value <= 0` — army quota, insolvency, obsolete
            // units, or undamaged unthreatened UpgradeWalls).
            let flower_wars = if base_value > 0 {
                self.flower_wars_build_value(c, opt.item)
            } else {
                0
            };
            let value = (base_value + flower_wars - self.wonder_tile_penalty(opt))
                * self.strategy.map_or(100, |s| s.production_weight(opt.item))
                / 100;
            if value <= 0 {
                self.record_option_gate(opt.item, "nonpositive item value before time discount");
                continue;
            }
            if !self.best_wonder_site(d, opt) {
                self.record_option_gate(opt.item, "another tile is better for this wonder");
                continue;
            }
            let horizon = 60;
            let item_key = match opt.item {
                ProductionItem::Unit { unit } => unit as u64,
                ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
                    128 + building as u64
                }
                ProductionItem::Improvement { improvement, .. } => 192 + improvement as u64,
                ProductionItem::Project { .. } => unreachable!(),
            };
            // Finish what was started: stored progress (the build under way's own, or a bank) is
            // only worth anything to this item, so a nearly done build outranks an equal fresh
            // one (up to +50%). The view zeroes `production_banked` for the build under way.
            let banked = value.max(0) * opt.production_stored.clamp(0, opt.cost.max(1))
                / opt.cost.max(1)
                / 2;
            // Rank the first Settler at its full price: its discount only offsets the build
            // a population-1 capital makes first, so it must not crowd out an exposed
            // capital's defender or other priorities tuned before the discount.
            let turns = if opt.item
                == (ProductionItem::Unit {
                    unit: UnitKind::Settler,
                })
                && self.first_settler_pending(c)
                && opt.turns > 0
            {
                let full = opt.cost * 100 / data::FIRST_SETTLER_PERCENT;
                let rate = opt.yields.total.production.max(1);
                ((full - opt.production_stored).max(1) + rate - 1) / rate
            } else {
                opt.turns
            };
            let score = value.max(0) * horizon / (turns.clamp(0, 400) + horizon)
                + banked
                + self.jitter(tag::PRODUCTION, (c.id.0 as u64) << 8 | item_key, 15);
            self.record_option(opt.item, value, score);
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, opt.item));
            }
        }
        best.map(|(_, item)| item)
            .or_else(|| self.idle_project_when_full(d))
    }

    /// An idle city banks Production for its next build up to the idle cap, and a project
    /// banks nothing, so run one only once idling would waste Production (or one runs already).
    /// Egypt on the Nile grows when idle (`egypt_nile_choice` picks Grow), which beats a project.
    fn idle_project_when_full(&self, d: &legatum_core::view::CityDetail) -> Option<ProductionItem> {
        let nile = self.faction == Faction::Egypt && self.view().rule_experiments.egypt_nile();
        let store_full = !nile
            && (d.production_stored + d.yields.total.production.max(0) > d.idle_production_cap
                || matches!(d.producing, Some(ProductionItem::Project { .. })));
        store_full.then(|| self.idle_project(d, None)).flatten()
    }

    /// Whether a Gold-seeking swap (a campaign's Gold clock, a paused troop) may pick `o`. A
    /// swapped-out build keeps its banked Production but a project banks nothing, so only
    /// Germany's projects (twice everyone's rate) are worth it; every other empire runs a
    /// project only when nothing is worth building (`idle_project`). Egypt's Grow is not a Gold
    /// or Science project and stays a choice, as before projects opened to everyone (excluding it
    /// cut AI Egypt's win rate from 27% to 6% in the all-Normal sims).
    ///
    /// Intact Walls (`c.walls && c.walls_hp >= c.walls_max_hp`) stay offered for reinforcement
    /// (`cost == 1`, `turns == 1`), which core `work_on_walls` clears immediately to
    /// `producing = None` when no damage lands. Exclude intact Walls, blocked walls work,
    /// resource-blocked or unplaceable items, and unfinishable non-project options (core
    /// `turns_needed` returns `>= 1` or `-1` when an item cannot finish; `turns <= 0` rejects
    /// `-1` unfinishable builds).
    pub(crate) fn gold_swap_allows(
        &self,
        c: &CityView,
        d: &legatum_core::view::CityDetail,
        o: &ProductionOption,
    ) -> bool {
        if matches!(o.item, ProductionItem::Project { project } if project != legatum_core::IndustryProject::Grow)
            && self.faction != Faction::Germany
        {
            return false;
        }
        if matches!(
            o.item,
            ProductionItem::Building {
                building: BuildingKind::Walls
            }
        ) && c.walls
            && c.walls_hp >= c.walls_max_hp
        {
            return false;
        }
        if (d.walls_blocked && is_walls_work(o.item))
            || o.resource_blocker.is_some()
            || o.no_room
            || (!matches!(o.item, ProductionItem::Project { .. }) && o.turns <= 0)
        {
            return false;
        }
        true
    }

    /// What a city with nothing worth building runs instead (Sam, 2026-11-22: never junk such as
    /// a late Scout): a Gold project when losing Gold, research is done, or Normal Germany is under
    /// 1,200 Gold, else Science. `want` (human Gold/Science focus) overrides the choice.
    pub(crate) fn idle_project(
        &self,
        d: &legatum_core::view::CityDetail,
        want: Option<legatum_core::IndustryProject>,
    ) -> Option<ProductionItem> {
        use legatum_core::IndustryProject::{Gold, Science};
        let project = want.unwrap_or_else(|| {
            let research_done = self.view().research.known.len() >= legatum_core::TechId::ALL.len();
            if self.no_gold() {
                Science
            } else if self.view().economy.gold_per_turn.total <= 0
                || research_done
                || (self.faction == Faction::Germany
                    && self.difficulty == AiDifficulty::Normal
                    && self.view().economy.gold < 1200)
            {
                Gold
            } else {
                Science
            }
        });
        let item = ProductionItem::Project { project };
        d.options.iter().any(|o| o.item == item).then_some(item)
    }

    fn defer_slow_duplicate_unit(&self, c: &CityView, opt: &ProductionOption) -> bool {
        let ProductionItem::Unit { unit } = opt.item else {
            return false;
        };
        let window = self.decisions.unit_concentration_turns;
        if self.difficulty != AiDifficulty::Normal
            || window == 0
            || !composition::is_combat(unit)
            || opt.turns <= window
            || c.detail
                .as_ref()
                .is_some_and(|d| d.producing == Some(opt.item))
        {
            return false;
        }
        self.ctx.own_cities.iter().any(|other| {
            if other.id == c.id {
                return false;
            }
            let Some(d) = &other.detail else {
                return false;
            };
            if d.resistance > 0
                || !(crate::provinces::open_to_orders(other)
                    || d.producing == Some(opt.item)
                    || self.orders.iter().any(|order| {
                        matches!(order, Order::SetProduction { city, item }
                            if *city == other.id && *item == opt.item)
                    }))
            {
                return false;
            }
            d.options.iter().any(|candidate| {
                candidate.item == opt.item && (0..opt.turns).contains(&candidate.turns)
            })
        })
    }

    /// Production already in this item itself, without the city's unassigned Production.
    pub(crate) fn own_progress(d: &CityDetail, opt: &ProductionOption) -> i32 {
        if d.producing == Some(opt.item) {
            opt.production_stored
        } else {
            opt.production_banked
        }
    }

    /// Water wonders whose placement prefers a legal tile beside a river or the sea first.
    /// Does not forbid inland placement when no water-adjacent site is available.
    pub(crate) fn wonder_prefers_water(building: BuildingKind) -> bool {
        matches!(building, BuildingKind::MaribDam | BuildingKind::GrandCanal)
    }

    /// Whether `tile` borders a river edge or an adjacent Coast/Ocean hex in the player's view.
    pub(crate) fn tile_borders_water(&self, tile: Hex) -> bool {
        let view = self.view();
        if view.tile(tile).is_some_and(|t| t.river != 0) {
            return true;
        }
        tile.neighbors().into_iter().any(|h| {
            view.tile(h).is_some_and(|t| {
                matches!(
                    t.terrain,
                    Some(legatum_core::Terrain::Coast | legatum_core::Terrain::Ocean)
                )
            })
        })
    }

    /// Ordering key for choosing among legal sites for a wonder: water-adjacent tiles first for
    /// water wonders, then the lowest `wonder_tile_penalty`.
    pub(crate) fn wonder_site_rank(&self, opt: &ProductionOption) -> (bool, i32) {
        let away_from_water = match opt.item {
            ProductionItem::Wonder { building, tile } if Self::wonder_prefers_water(building) => {
                !self.tile_borders_water(tile)
            }
            _ => false,
        };
        (away_from_water, self.wonder_tile_penalty(opt))
    }

    /// Whether this is the tile to use for its wonder in this city: the legal tile with the most
    /// Production already there (the one being built wins a tie), then a water-adjacent tile first
    /// for water wonders (`MaribDam`, `GrandCanal`), then the lowest `wonder_tile_penalty`.
    /// Progress does not move between tiles. True for anything but a wonder.
    pub(crate) fn best_wonder_site(&self, d: &CityDetail, opt: &ProductionOption) -> bool {
        let ProductionItem::Wonder { building, .. } = opt.item else {
            return true;
        };
        d.options
            .iter()
            .filter(
                |o| matches!(o.item, ProductionItem::Wonder { building: b, .. } if b == building),
            )
            .min_by_key(|o| {
                let progress = Self::own_progress(d, o);
                (
                    std::cmp::Reverse(progress),
                    progress == 0 || d.producing != Some(o.item),
                    self.wonder_site_rank(o),
                )
            })
            .is_some_and(|o| o.item == opt.item)
    }

    /// Site selection is a real production trade: preserve valuable worked land and keep the
    /// visible, transferable points away from an exposed border.
    pub(crate) fn wonder_tile_penalty(&self, opt: &ProductionOption) -> i32 {
        let Some(site) = opt.wonder.as_ref() else {
            return 0;
        };
        let lost = site.lost;
        let edges = site
            .tile
            .neighbors()
            .into_iter()
            .filter(|h| {
                self.view()
                    .tile(*h)
                    .is_none_or(|t| t.owner != Some(self.ctx.me))
            })
            .count() as i32;
        let rival = self
            .ctx
            .enemy_cities
            .iter()
            .map(|c| c.pos.distance(site.tile))
            .chain(
                self.ctx
                    .enemy_units
                    .iter()
                    .filter(|u| u.military)
                    .map(|u| u.pos.distance(site.tile)),
            )
            .min()
            .unwrap_or(12);
        lost.food * 30
            + lost.production * 40
            + lost.gold * 20
            + lost.science * 40
            + edges * 12
            + (8 - rival).max(0) * 10
    }

    /// Opportunity cost in combat points per 1,000 Gold. The old macro military
    /// score of 2,400 corresponds to the strength-20 reference's 20 combat points.
    pub(crate) fn modernization_alternative(&self) -> i64 {
        let mut tally = Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: -1,
        };
        for u in &self.ctx.own_units {
            tally.add(ProductionItem::Unit { unit: u.kind });
        }
        let sparta_level = u8::from(self.faction == Faction::Sparta);
        let mut best = 0_i64;
        for (ci, c) in self.ctx.own_cities.iter().enumerate() {
            let Some(d) = c.detail.as_ref() else {
                continue;
            };
            let mut city_foes: Option<Vec<&legatum_core::view::UnitView>> = None;
            for o in &d.options {
                let Some(cost) = o.buy_cost.filter(|cost| *cost > 0) else {
                    continue;
                };
                if o.buy_block.is_some() || o.resource_blocker.is_some() {
                    continue;
                }
                let value = match o.item {
                    ProductionItem::Unit { unit } if composition::is_combat(unit) => {
                        let foes = city_foes.get_or_insert_with(|| self.modernization_foes(c.pos));
                        self.modernization_power_with_foes(
                            unit,
                            sparta_level,
                            data::UNIT_HP,
                            c.pos,
                            foes,
                        )
                    }
                    _ => self.item_value(ci, c, o, &tally).max(0) / 120,
                };
                let ratio = i64::from(value) * 1000 / i64::from(cost);
                if ratio > best {
                    best = ratio;
                }
            }
        }
        best
    }

    fn modernization_tally_delta(&self, pos: Hex) -> (i32, i32) {
        if let Some(&delta) = self.modernization_tally_deltas.borrow().get(&pos) {
            return delta;
        }
        let mut army_delta = 0;
        let mut rangers_delta = 0;
        let mut army_hundredths = 0;
        let mut ranged_hundredths = 0;
        for u in &self.ctx.own_units {
            if composition::is_combat(u.kind) {
                let percent = self.modernization_percent(u.kind, pos).min(100);
                army_hundredths += percent;
                army_delta -= 1;
                if composition::is_ranged_line(u.kind) {
                    rangers_delta -= 1;
                    ranged_hundredths += percent;
                }
            }
        }
        army_delta += (army_hundredths + 99) / 100;
        rangers_delta += (ranged_hundredths + 99) / 100;
        let delta = (army_delta, rangers_delta);
        self.modernization_tally_deltas
            .borrow_mut()
            .insert(pos, delta);
        delta
    }

    fn item_value(&self, ci: usize, c: &CityView, opt: &ProductionOption, t: &Tally) -> i32 {
        if self.faction == Faction::Egypt
            && self.difficulty == AiDifficulty::Normal
            && self.decisions.egypt_food_buildings > 0
            && self.view().rule_experiments.egypt_construction()
            && matches!(opt.item, ProductionItem::Building { .. })
        {
            let detail = c.detail.as_ref().expect("own city detail");
            let surplus = opt.yields.total.food - 2 * c.population;
            if surplus <= 0 {
                return 0;
            }
            // After the first Granary, let a small city train or expand while it grows
            // toward the next population gate. The option's turns already use Food.
            if c.population < 3
                && data::has_building(&detail.buildings, BuildingKind::Granary)
                && opt.item
                    != (ProductionItem::Building {
                        building: BuildingKind::Walls,
                    })
            {
                return 0;
            }
        }
        let weight = match opt.item {
            ProductionItem::Unit {
                unit: UnitKind::Settler,
            } => self.decisions.production_settler_percent,
            ProductionItem::Unit { unit }
                if self
                    .view()
                    .rule_experiments
                    .unit_stats_for(self.faction, unit)
                    .military =>
            {
                self.decisions.production_military_percent
            }
            ProductionItem::Building { .. } | ProductionItem::Wonder { .. } => {
                self.decisions.production_building_percent
            }
            ProductionItem::Project { .. } => 0,
            _ => 100,
        };
        let combat_percent = match opt.item {
            ProductionItem::Unit { unit }
                if composition::is_combat(unit) && self.decisions.modernization_value > 0 =>
            {
                (100 + (self.modernization_percent(unit, c.pos) - 100)
                    * self.decisions.modernization_value
                    / 100)
                    .max(0)
            }
            _ => 100,
        };
        let mut modern_tally = *t;
        if self.decisions.modernization_value > 0 {
            // A full head-count of obsolete troops must not close the replacement budget.
            // Keep queued units in the tally; only discount the existing field army.
            let (army_delta, rangers_delta) = self.modernization_tally_delta(c.pos);
            modern_tally.army += army_delta;
            modern_tally.rangers += rangers_delta;
        }
        let value = self.item_base_value(ci, c, opt, &modern_tally) * combat_percent / 100 * weight
            / 100
            - self.german_industry_food_cost(c, opt);
        // Apply shared shooter need after modernization so routine and emergency agree.
        let value = match opt.item {
            ProductionItem::Unit { unit }
                if self.difficulty == AiDifficulty::Normal
                    && self.decisions.production_threat_agreement > 0
                    && composition::is_ranged_line(unit)
                    && data::unit_era_tier(unit) >= self.city_combat_floor(c)
                    && self.ranged_relief_needed(c).1 =>
            {
                value.max(4200 + composition::quality(unit))
            }
            _ => value,
        };
        // Another use of Iron can crowd out the remaining Foundry chain.
        // Price its opportunity cost; a valuable defender can still outbid it.
        let supply_cost = if c
            .detail
            .as_ref()
            .is_some_and(|d| d.producing != Some(opt.item))
            && opt.item
                != (ProductionItem::Building {
                    building: BuildingKind::Forge,
                })
            && crate::supply::needs_kind(self.view(), opt.item, SupplyKind::Iron)
        {
            self.factory_goal_supply_value(legatum_core::Resource::Iron)
        } else {
            0
        };
        (value - supply_cost).max(0)
    }

    fn german_industry_food_cost(&self, c: &CityView, opt: &ProductionOption) -> i32 {
        let (ProductionItem::Building { building } | ProductionItem::Wonder { building, .. }) =
            opt.item
        else {
            return 0;
        };
        if self.faction != Faction::Germany {
            return 0;
        }
        if self
            .view()
            .rule_experiments
            .faction_rules_off
            .contains(legatum_core::experiments::FactionRule::GermanyIndustryFood)
        {
            return 0;
        }
        if self.difficulty != AiDifficulty::Normal {
            return 0;
        }
        if !data::is_production_building(building) {
            return 0;
        }
        let surplus = opt.yields.total.food - 2 * c.population;
        if c.population <= 3 && surplus <= 1 {
            return 10_000;
        }
        let scarcity = if surplus <= 0 {
            4
        } else if surplus <= 2 {
            2
        } else {
            1
        };
        scarcity * (100 + self.knobs.expansion.min(15) * 2)
    }

    fn legacy_foundry_food_cost(&self, building: BuildingKind) -> i32 {
        if self.faction == Faction::Germany
            && building == BuildingKind::Forge
            && !self
                .view()
                .rule_experiments
                .faction_rules_off
                .contains(legatum_core::experiments::FactionRule::GermanyIndustryFood)
            && self.difficulty != AiDifficulty::Normal
        {
            // Very Easy/Easy keep the old Foundry price at its old point in item_base_value,
            // before the item_value multipliers. The new rule itself still applies in play.
            2 * (100 + self.knobs.expansion * 2)
        } else {
            0
        }
    }

    /// Count own cities that already have `building` (or a building satisfying it), plus other
    /// own cities (`city.id != except`) currently producing or buying it this turn.
    fn count_buildings_or_pending(
        &self,
        except: legatum_core::CityId,
        building: BuildingKind,
    ) -> usize {
        let item = ProductionItem::Building { building };
        self.ctx
            .own_cities
            .iter()
            .filter(|city| {
                city.detail.as_ref().is_some_and(|cd| {
                    cd.buildings
                        .iter()
                        .any(|b| data::building_satisfies(*b, building))
                }) || (city.id != except
                    && (crate::supply_value::effective_city_producing(city, &self.orders)
                        == Some(item)
                        || self.orders.iter().any(|o| {
                            matches!(
                                o,
                                Order::BuyItem { city: oid, item: bought }
                                    if *oid == city.id && *bought == item
                            )
                        })))
            })
            .count()
    }

    /// True in Industry mode when building another Forge would waste Iron/Coal while Steel is
    /// already abundant (`> 80`) or stranded for `AztecsNoHorses` without a Factory.
    ///
    /// Exempts Germany's pending Ruhr Foundries goal and any Forge needed as the missing
    /// prerequisite for a wanted first/second Factory (`factories_total < 2`, Industrialization
    /// known or near, city able to reach pop 6).
    fn redundant_forge(&self, c: &CityView, factories_total: usize) -> bool {
        let v = self.view();
        if !v.rule_experiments.industry {
            return false;
        }
        if self.faction == Faction::Germany
            && self.goal_pending()
            && self.factory_goal_stage_value(c, BuildingKind::Forge, 1) > 0
        {
            return false;
        }
        let forges_total = self.count_buildings_or_pending(c.id, BuildingKind::Forge);
        if forges_total == 0 {
            return false;
        }
        // Exempt a Forge that is the missing prerequisite for a wanted Factory (< 2 Factories)
        // when Industrialization is known or near and this city can reach Factory pop (6).
        let ind_tech = legatum_core::TechId::Industrialization;
        let industrial_near = v.research.known.contains(&ind_tech)
            || v.research.current == Some(ind_tech)
            || v.research.queue.contains(&ind_tech)
            || v.era_of(v.me) + 1 >= legatum_core::eras::era_of_tech(ind_tech);
        let factory_pop = v
            .rule_experiments
            .building_min_population(BuildingKind::Factory);
        if factories_total < 2 && industrial_near && c.population >= factory_pop - 1 {
            let capable_forges_without_factory = self
                .ctx
                .own_cities
                .iter()
                .filter(|other| {
                    other.id != c.id && other.population >= factory_pop - 1 && {
                        let has_forge = other.detail.as_ref().is_some_and(|cd| {
                            cd.buildings
                                .iter()
                                .any(|b| data::building_satisfies(*b, BuildingKind::Forge))
                        }) || crate::supply_value::effective_city_producing(
                            other,
                            &self.orders,
                        ) == Some(ProductionItem::Building {
                            building: BuildingKind::Forge,
                        });
                        let has_factory = other.detail.as_ref().is_some_and(|cd| {
                            cd.buildings
                                .iter()
                                .any(|b| data::building_satisfies(*b, BuildingKind::Factory))
                        }) || crate::supply_value::effective_city_producing(
                            other,
                            &self.orders,
                        ) == Some(ProductionItem::Building {
                            building: BuildingKind::Factory,
                        });
                        has_forge && !has_factory
                    }
                })
                .count();
            if (factories_total >= 1 || capable_forges_without_factory == 0)
                && capable_forges_without_factory < 2 - factories_total
            {
                return false;
            }
        }
        let steel_free = self.stock_left().free(SupplyKind::Steel);
        let aztec_no_horses = self.faction == Faction::Aztecs
            && self.rule_on(legatum_core::experiments::FactionRule::AztecsNoHorses);
        steel_free > 80 || (aztec_no_horses && factories_total == 0)
    }

    /// Start one works before its first units unlock. Another pays only while the goods in stock run
    /// short.
    fn converter_value(
        &self,
        c: &CityView,
        threatened: bool,
        undefended: bool,
        building: BuildingKind,
    ) -> i32 {
        use legatum_core::industry;
        let v = self.view();
        let Some(ind) = &v.industry else {
            return 0;
        };
        let item = ProductionItem::Building { building };
        let pending = self.ctx.own_cities.iter().filter(|other| {
            other.id != c.id
                && (crate::supply_value::effective_city_producing(other, &self.orders) == Some(item)
                    || self.orders.iter().any(|o| matches!(o, Order::BuyItem { city, item: bought } if *city == other.id && *bought == item)))
        }).count();
        let (standing, good) = if building == BuildingKind::ChipFab {
            (ind.chip_fab_cities.len(), SupplyKind::Microchips)
        } else {
            (ind.munitions_cities.len(), SupplyKind::Munitions)
        };
        let stock = self.stock_left();
        let works = standing + pending;
        // Works under way answer a shortage as well as the ones that stand.
        let recipe = industry::recipe(good);
        let coming = pending as i32 * recipe.makes * crate::supply::PLAN_TURNS;
        // Another works only shares the materials the others already use up.
        let fed = (recipe.uses.iter())
            .all(|cost| stock.free_soon(cost.kind) >= cost.amount * crate::supply::PLAN_TURNS);
        let cities = self.ctx.own_cities.len() as i32;
        let k = self.knobs;
        let munitions_urgent = good == SupplyKind::Munitions
            && (stock.free_soon(SupplyKind::Munitions) < 20
                || crate::supply_value::has_era_lag_munitions_upgrades(v));
        let unlock_boost = if works == 0 && munitions_urgent {
            500
        } else if works == 1 && munitions_urgent && fed {
            350
        } else {
            0
        };
        if works > 0 && (!fed || stock.uses_with(good, coming) >= cities) {
            0
        } else if threatened && undefended {
            320 + k.military * 2
        } else if threatened {
            if works == 0 {
                1000 + k.military * 4 + unlock_boost
            } else {
                450 + k.military * 2 + unlock_boost / 2
            }
        } else if works == 0 {
            1600 + k.military * 4 + k.economy * 2 + unlock_boost
        } else {
            700 + k.military * 3 + k.economy * 2 + unlock_boost
        }
    }

    /// What India's Revenue Office is worth to `c` beyond a Market, at the rate at which `market`
    /// prices a Market's Gold: the corruption it halves, from the engine's own yields with it
    /// built. 0 in a city without corruption.
    fn halved_corruption_value(&self, c: &CityView, office: ProductionItem, market: i32) -> i32 {
        let ProductionItem::Building { building } = office else {
            return 0;
        };
        if self.faction != Faction::India {
            return 0;
        }
        let after = self
            .view()
            .research
            .unlocks
            .iter()
            .find(|u| u.item == office)
            .and_then(|u| u.cities.iter().find(|u| u.city == c.id));
        let now = c.detail.as_ref().and_then(|d| d.idle_yields.as_ref());
        let (Some(after), Some(now)) = (after, now) else {
            return 0;
        };
        let plain = production_worth(
            self.view()
                .rule_experiments
                .building_stats_for(self.faction, building)
                .yields,
        );
        // Without corruption, a Market's 3 Gold and Printing Press's 4 Gold have the same production
        // worth. Easier-level yield cuts can only lower it.
        let gain = production_worth(after.yields_after.total - now.total);
        market * (gain - plain).max(0) / plain
    }

    fn item_base_value(&self, ci: usize, c: &CityView, opt: &ProductionOption, t: &Tally) -> i32 {
        let k = self.knobs;
        let ctx = &self.ctx;
        let d = c.detail.as_ref().expect("own city detail");
        // `plan_emergency_production` answers a raid. Counting it here too made almost no
        // difference (#4548).
        let threat = ctx.threat[ci] - ctx.barbarian_threat[ci];
        let threatened = threat > 0;
        let undefended = threat > self.local_defense(c);
        let cities = ctx.own_cities.len() as i32;
        let solvent = if self.no_gold() {
            t.army < 2 || self.inca_net_food() > 0
        } else {
            self.view().economy.gold_per_turn.total > 0 || t.army < 2
        };
        let has = |b: BuildingKind| {
            legatum_core::data::has_building(&d.buildings, b)
                || self.orders.iter().any(|o| {
                    matches!(o,
                    Order::BuyItem { city, item: ProductionItem::Building { building } }
                        if *city == c.id && legatum_core::data::building_satisfies(*building, b))
                })
        };
        let early = self.view().turn < self.decisions.opening_chain_turn as u32;
        let peaceful_opening_chain = self.difficulty == legatum_core::AiDifficulty::Normal
            && c.is_capital
            && cities < 4
            && has(BuildingKind::Granary)
            && !threatened
            && !self.last_city_front(c)
            && !self.ctx.threat.iter().any(|threat| *threat > 0);
        if self.strategy == Some(crate::Strategy::Rush)
            && self.view().turn <= self.decisions.rush_window_turn as u32
        {
            if opt.item
                == (ProductionItem::Unit {
                    unit: UnitKind::Settler,
                })
            {
                return 0;
            }
            if !threatened && let Some(item) = self.rush_opening_item(c, t) {
                return if opt.item == item { 10000 } else { 0 };
            }
        }
        match opt.item {
            ProductionItem::Project { .. } => 0,
            ProductionItem::Improvement { .. } => {
                if threatened {
                    0
                } else {
                    let food_support = (peaceful_opening_chain
                        && c.population < 2
                        && opt.improvement.as_ref().is_some_and(|i| i.gain.food > 0))
                        || (self.faction == Faction::Russia
                            && c.population
                                < if self.difficulty == AiDifficulty::Normal {
                                    2
                                } else {
                                    3
                                }
                            && opt.improvement.as_ref().is_some_and(|i| i.gain.food > 0));
                    let oil_well_push = if self.difficulty == AiDifficulty::Normal
                        && (self.decisions.air_offense & 2) != 0
                        && opt.improvement.as_ref().and_then(|i| i.resource)
                            == Some(legatum_core::Resource::Oil)
                    {
                        1200
                    } else {
                        0
                    };
                    let inca_mita_imp = if self.difficulty == AiDifficulty::Normal
                        && self.faction == Faction::Inca
                        && self.view().rule_experiments.inca_mita()
                        && opt.turns > 0
                        && opt.turns <= 3
                        && self.view().turn <= 60
                    {
                        450
                    } else {
                        0
                    };
                    let base = self.improvement_value(opt);
                    if base > 0 {
                        base + oil_well_push
                            + inca_mita_imp
                            + if food_support {
                                self.decisions.settler_chain_priority * 3
                            } else {
                                0
                            }
                    } else {
                        0
                    }
                }
            }
            ProductionItem::Unit { unit } => match unit {
                UnitKind::Settler => {
                    // A nearby war over an exposed city has first claim on production.
                    // Founding can resume once the local siege is resolved.
                    let local_siege = self.last_city_front(c)
                        // The threat pass already interrupts a civilian for a
                        // visible approach. Do not resume it in routine
                        // scoring while that same exposure still holds.
                        || self.visible_threat_approach(c)
                        || self.ctx.enemy_cities.iter().any(|enemy| {
                            self.view().at_war(self.view().me, enemy.owner)
                                && enemy.visible
                                && enemy.hp < enemy.max_hp
                                && c.pos.distance(enemy.pos) <= 8
                                && self
                                    .ctx
                                    .own_units
                                    .iter()
                                    .any(|u| u.military && u.pos.distance(enemy.pos) <= 4)
                        })
                        || self.ctx.own_cities.iter().any(|front| {
                            front.id != c.id
                                && front.hp * 2 <= front.max_hp
                                && c.pos.distance(front.pos) <= 8
                                && (front.detail.as_ref().is_some_and(|d| d.resistance > 0)
                                    || self.ctx.enemy_units.iter().any(|enemy| {
                                        enemy.military
                                            && !enemy.owner.is_barbarian()
                                            && enemy.pos.distance(front.pos) <= 6
                                    }))
                        });
                    let pop_ok =
                        c.population >= 2 || d.turns_to_grow.is_some_and(|g| g <= opt.turns);
                    // How many cities to want is a value question, not a quota: land (room,
                    // sites), time left and the rising price decide when expansion stops.
                    // Opt-in strategy personalities and timid Very Easy keep their city targets.
                    let want = match self.strategy {
                        Some(s) => cities + t.settler_pipeline < s.target_cities(),
                        None if self.difficulty == legatum_core::AiDifficulty::VeryEasy => {
                            cities + t.settler_pipeline < k.target_cities()
                        }
                        None => {
                            !(self.mongol_horde()
                                && cities + t.settler_pipeline >= 6
                                && self.view().turn < 150)
                        }
                    };
                    // Production, a short journey, founding, then a few turns to contribute.
                    // Do not consume population on a settler that cannot repay it this game.
                    let time = opt.turns >= 0 && opt.turns + 24 < self.turns_remaining();
                    // Grow, invest, then export one citizen. The first colony is urgent;
                    // later settlers come from developed cities instead of resetting every
                    // new settlement to population one. Count the full pipeline.
                    let has_prod_building = has(BuildingKind::Workshop)
                        || (self.faction == Faction::Egypt
                            && self.difficulty == AiDifficulty::Normal
                            && self.view().rule_experiments.egypt_nile()
                            && has(BuildingKind::Granary));
                    let developed = if self.mongol_horde() && cities >= 4 {
                        let needs_workshop = !has(BuildingKind::Workshop)
                            && d.options.iter().any(|o| {
                                o.item
                                    == ProductionItem::Building {
                                        building: BuildingKind::Workshop,
                                    }
                            });
                        let needs_library = !has(BuildingKind::Library)
                            && d.options.iter().any(|o| {
                                o.item
                                    == ProductionItem::Building {
                                        building: BuildingKind::Library,
                                    }
                            });
                        !needs_workshop && !needs_library && c.population >= 3
                    } else {
                        self.first_settler_pending(c)
                            || (has_prod_building
                                && (c.population >= 3 || has(BuildingKind::Granary)))
                            // A grown city exports a citizen without waiting for a Workshop.
                            || c.population >= 4
                            || (!has(BuildingKind::Granary)
                                && !has(BuildingKind::Workshop)
                                && d.options.iter().all(|o| {
                                    !matches!(
                                        o.item,
                                        ProductionItem::Building {
                                            building: BuildingKind::Granary | BuildingKind::Workshop
                                        }
                                    )
                                }))
                    };
                    // Normal claims its first four sites before developing each colony;
                    // defended garrisons keep those young cities from feeding a rusher.
                    let normal = self.difficulty == legatum_core::AiDifficulty::Normal;
                    let pipeline_limit = if normal {
                        self.decisions.settler_pipeline
                    } else if cities < 4 {
                        1
                    } else {
                        2
                    };
                    let developed = developed
                        || (normal
                            && cities + t.settler_pipeline < self.decisions.settler_open_cities);
                    // With the colony priced (gene `colony_compound`), one defender is the
                    // floor and a second troop has to outbid the Settler on value.
                    let at_war_rival = self.view().players.iter().any(|p| {
                        p.alive
                            && !self.view().same_team(self.view().me, p.id)
                            && self.view().at_war(self.view().me, p.id)
                    });
                    let mongol_unwalled = self.mongol_horde()
                        && !c.walls
                        && self.rule_on(legatum_core::experiments::FactionRule::MongolsNoWalls);
                    let army_floor = if mongol_unwalled {
                        (cities + t.settler_pipeline).clamp(1, 3)
                    } else if normal && self.decisions.colony_compound > 0 {
                        1
                    } else {
                        2
                    };
                    let army_ok = (!early || t.army >= army_floor || self.first_settler_pending(c))
                        && !(mongol_unwalled && at_war_rival && t.army < cities + 2);
                    let pipeline_ok = t.settler_pipeline < pipeline_limit;
                    // When production tracing is off, skip expensive full-map settlement scoring
                    // (`LazySites` + `count_good_sites`) if any cheap Settler gate already fails.
                    if self.production_trace.is_none()
                        && (threatened
                            || local_siege
                            || !pop_ok
                            || !want
                            || !time
                            || !developed
                            || !army_ok
                            || !pipeline_ok)
                    {
                        return 0;
                    }
                    // Any good site in the empire's reach counts, not only this city's
                    // surroundings: the core city trains the Settler for the frontier.
                    let mut best_site: Option<i32> = None;
                    let mut mission_site = 0;
                    if let Some(ci_self) = self.ctx.view.index(c.pos)
                        && self.ctx.move_region[ci_self] != 0
                    {
                        let c_region = self.ctx.move_region[ci_self];
                        let w = self.ctx.view.width;
                        let h_dim = self.ctx.view.height;
                        let max_dist = self.expedition_range();
                        let min_score = self.decisions.settler_min_site_score;
                        let mut visited = vec![false; self.ctx.view.tiles.len()];
                        for home in &self.ctx.own_cities {
                            let Some(hi) = self.ctx.view.index(home.pos) else {
                                continue;
                            };
                            legatum_core::settlement::for_each_within(
                                w,
                                h_dim,
                                hi,
                                max_dist,
                                |i| {
                                    if visited[i]
                                        || self.ctx.danger[i]
                                        || self.ctx.move_region[i] != c_region
                                    {
                                        return;
                                    }
                                    visited[i] = true;
                                    let h = self.ctx.hex_at(i);
                                    if !self.active_raiding_camp_near(h)
                                        && let Some(raw) = self.ctx.site_score.get(i)
                                    {
                                        let val = self.india_site_value(h, raw);
                                        if val >= min_score {
                                            best_site = Some(best_site.map_or(val, |b| b.max(val)));
                                            if self.plays_missions() {
                                                mission_site =
                                                    mission_site.max(self.mission_site(h));
                                            }
                                        }
                                    }
                                },
                            );
                        }
                    }
                    let sites = if t.sites < 0 {
                        self.count_good_sites(4)
                    } else {
                        t.sites
                    };
                    // Verify at least one reachable valid founding site actually exists for a
                    // Settler starting from this city (avoiding war tiles, remembered borders,
                    // active raiding camps, and unreachable pockets behind closed borders).
                    let reachable_sites = if best_site.is_some()
                        && sites > t.settler_pipeline
                        && !threatened
                        && !local_siege
                        && pop_ok
                        && want
                        && time
                        && developed
                        && army_ok
                        && pipeline_ok
                    {
                        self.reachable_valid_settler_sites(c.pos, t.settler_pipeline + 1)
                    } else {
                        0
                    };
                    let room = best_site.is_some() && reachable_sites > t.settler_pipeline;
                    let mut gates = SettlerGates {
                        threatened,
                        pop_ok,
                        want,
                        time,
                        room,
                        developed,
                        army_ok,
                        sites_ok: sites > t.settler_pipeline
                            && reachable_sites > t.settler_pipeline,
                        pipeline_ok,
                        value: 0,
                    };
                    let value = if !threatened
                        && !local_siege
                        && pop_ok
                        && want
                        && time
                        && room
                        && developed
                        && army_ok
                        && gates.sites_ok
                        && gates.pipeline_ok
                    {
                        // The rising settler cost is already in opt.turns; also discount it.
                        let base = 650 + k.expansion * 6 - (opt.cost / 2 - 80) + 10 * mission_site;
                        if self.first_settler_pending(c) {
                            base + if self.difficulty == legatum_core::AiDifficulty::Normal
                                && !self.opening_exposed(c)
                            {
                                1100
                            } else {
                                400
                            }
                        } else {
                            (base + 1400 + k.expansion * 10)
                                * self.colony_payback_percent(opt.turns)
                                / 100
                        }
                    } else {
                        0
                    };
                    // Normal lifts a routine Settler over the army and building quotas it would
                    // otherwise tie with (gene `settler_priority`); the first Settler already
                    // outranks them.
                    let at_peace = !self.view().players.iter().any(|p| {
                        p.alive
                            && !self.view().same_team(self.view().me, p.id)
                            && self.view().at_war(self.view().me, p.id)
                    });
                    let value = if value > 0 && normal && at_peace && !self.first_settler_pending(c)
                    {
                        value + self.decisions.settler_priority
                    } else {
                        value
                    };
                    // Quiet opening: keep capital's Settler queue ahead of routine quotas.
                    let quiet_chain = peaceful_opening_chain
                        && t.settler_pipeline < self.decisions.settler_pipeline
                        && !local_siege;
                    let value = if value > 0 && quiet_chain {
                        value + self.decisions.settler_chain_priority
                    } else {
                        value
                    };
                    let value = if value > 0 {
                        value + self.colony_compound_value(c, opt, best_site.unwrap_or(0), cities)
                    } else {
                        value
                    };
                    // Before 4 cities, expansion helps Germany reach its Foundry goal minimum.
                    // The negative cost adds a bounded value to a Settler that already passed
                    // its gates; it never revives one the gates refused (no sites, full pipeline).
                    let value = if value > 0 {
                        value - self.factory_goal_expansion_cost()
                    } else {
                        value
                    };
                    // Protect an active Normal Germany Victory Hold from a newly trained Settler
                    // dropping Ruhr Foundries (+2 live VP), without throttling mid-game expansion.
                    let ruhr_held = self.view().players.iter().any(|p| {
                        p.id == self.ctx.me
                            && p.faction_goal_done
                            && p.rule() == legatum_core::goals::GoalRule::Factories
                            && crate::missions::goal_on(self.view(), p.rule())
                    });
                    let value = if value > 0
                        && self.faction == Faction::Germany
                        && self.difficulty == legatum_core::AiDifficulty::Normal
                        && ruhr_held
                        && self.view().standings.iter().any(|s| {
                            s.team == self.view().team
                                && (s.victory_hold.is_some() || s.target.saturating_sub(s.vp) <= 2)
                        }) {
                        0
                    } else {
                        value
                    };
                    // Normal India: price Revenue Office / Diwan delay smoothly on 6+ city cores.
                    let value = if value > 0
                        && self.faction == Faction::India
                        && self.difficulty == legatum_core::AiDifficulty::Normal
                    {
                        let diwan_delay =
                            if self.goal_pending() && cities >= 4 && self.view().turn >= 60 {
                                let missing = self
                                    .ctx
                                    .own_cities
                                    .iter()
                                    .filter(|city| {
                                        city.detail.as_ref().is_some_and(|d| {
                                            !data::has_building(&d.buildings, BuildingKind::Market)
                                        })
                                    })
                                    .count();
                                match missing {
                                    0 => 1800,
                                    1 => 1200,
                                    2 => 800,
                                    _ => 0,
                                }
                            } else {
                                0
                            };
                        let late_office_drag = if self.view().turn >= 100 && cities >= 6 {
                            (cities - 5) * 400
                        } else {
                            0
                        };
                        (value - diwan_delay - late_office_drag).max(0)
                    } else {
                        value
                    };
                    gates.value = value;
                    self.record_settler(gates);
                    value
                }
                UnitKind::Scout => {
                    let explore = ctx.frontier.iter().any(|h| ctx.reachable(c.pos, *h))
                        || ctx
                            .enemy_cities
                            .iter()
                            .any(|e| !e.visible && ctx.reachable(c.pos, e.pos));
                    if t.scouts == 0 && explore && !threatened {
                        200 + self.decisions.scout_priority_bonus
                            + if ctx.view.can_cross_ocean(ctx.me)
                                && !ctx
                                    .own_cities
                                    .iter()
                                    .any(|c| c.detail.as_ref().is_some_and(|d| d.colony))
                            {
                                600
                            } else {
                                0
                            }
                    } else {
                        0
                    }
                }
                unit if data::is_aircraft(unit)
                    && self.difficulty != legatum_core::AiDifficulty::VeryEasy =>
                {
                    if threatened && undefended {
                        0
                    } else {
                        let air_value = crate::air::production_value_with_offense(
                            self.view(),
                            c,
                            unit,
                            self.decisions.air_defense,
                            &self.orders,
                            self.difficulty == legatum_core::AiDifficulty::Normal,
                            (self.decisions.air_offense & 2) != 0
                                && self.difficulty == legatum_core::AiDifficulty::Normal,
                        );
                        let oil_alternative = if (self.decisions.air_offense & 2) != 0
                            && self.difficulty == legatum_core::AiDifficulty::Normal
                            && data::is_bomber(unit)
                        {
                            0
                        } else {
                            crate::supply_value::aircraft_oil_opportunity(
                                self.view(),
                                self.decisions.supply_war_percent,
                            )
                        };
                        let byz_fighter_guard = if self.faction == Faction::Byzantium
                            && self.difficulty == legatum_core::AiDifficulty::Normal
                            && c.is_capital
                            && crate::air::city_has_hangar_space(self.view(), c)
                            && matches!(
                                unit,
                                UnitKind::Fighter | UnitKind::JetFighter | UnitKind::StealthFighter
                            ) {
                            let v_air = self.view();
                            let flight_era =
                                legatum_core::eras::era_of_tech(legatum_core::TechId::Flight);
                            let rival_air = v_air.players.iter().any(|p| {
                                p.alive
                                    && !p.id.is_barbarian()
                                    && !v_air.same_team(v_air.me, p.id)
                                    && v_air.era_of(p.id) >= flight_era
                            });
                            let has_cap_fighter = v_air.aircraft.iter().any(|a| {
                                a.owner == v_air.me
                                    && a.city == c.id
                                    && matches!(
                                        a.kind,
                                        UnitKind::Fighter
                                            | UnitKind::JetFighter
                                            | UnitKind::StealthFighter
                                    )
                            });
                            if rival_air && !has_cap_fighter {
                                500
                            } else {
                                0
                            }
                        } else {
                            0
                        };
                        let byz_bomber_push = if self.faction == Faction::Byzantium
                            && self.difficulty == legatum_core::AiDifficulty::Normal
                            && air_value > 0
                            && matches!(
                                unit,
                                UnitKind::Bomber | UnitKind::JetBomber | UnitKind::StealthBomber
                            ) {
                            250
                        } else {
                            0
                        };
                        (air_value + byz_fighter_guard + byz_bomber_push
                            - self.decisions.industry_priority * oil_alternative)
                            .max(0)
                    }
                }
                unit if composition::is_combat(unit) => {
                    // Keep Oil (or Machines) for Bombers, unless this city is under immediate threat.
                    if !threatened
                        && self.bombers_need(
                            &crate::supply::item_needs(self.view(), opt.item),
                            &self.orders,
                        )
                    {
                        return 0;
                    }
                    // Russia Mass Conscription: avoid draining small unimproved cities when safe.
                    let russia_conscript_hold = self.faction == Faction::Russia
                        && opt.consumes_population
                        && !threatened
                        && self.ctx.threat[ci] == 0
                        && ((c.population <= 1 + opt.units
                            && !data::has_building(&d.buildings, BuildingKind::Granary)
                            && t.army >= cities)
                            || (self.difficulty == AiDifficulty::Normal
                                && t.army >= cities + 2
                                && c.population <= 4 + opt.units
                                && d.options.iter().any(|o| {
                                    matches!(
                                        o.item,
                                        ProductionItem::Building {
                                            building: BuildingKind::Granary
                                                | BuildingKind::Mill
                                                | BuildingKind::Library
                                                | BuildingKind::Market
                                                | BuildingKind::University
                                                | BuildingKind::Bank
                                                | BuildingKind::ResearchLab
                                        }
                                    )
                                })));
                    if russia_conscript_hold {
                        return 0;
                    }
                    // A Pikeman takes the Iron a Forge-ready city is waiting for unless its
                    // strength is worth more than the Production the Forge would add.
                    if let Some(iron) =
                        legatum_core::resources::unit_need_in(self.view().rule_experiments, unit)
                        && let Some(from) = composition::MELEE_LADDER
                            .into_iter()
                            .find(|f| data::unit_stats(*f).upgrades_to == Some(unit))
                        && !crate::supply_value::unit_outbids_industry(
                            self.view(),
                            from,
                            unit,
                            iron,
                            self.decisions.supply_war_percent,
                        )
                    {
                        return 0;
                    }
                    let guarded = self.ctx.own_cities.len() as i32;
                    if self.campaigns.plan.posture == Some(crate::plan::Posture::Build)
                        && self.ctx.threat[ci] == 0
                        && t.army >= guarded
                    {
                        return 0;
                    }
                    if self.decisions.modernization_value == 0
                        && composition::obsolete(self.view().rule_experiments, unit, |t| {
                            self.view().research.known.contains(&t)
                        })
                    {
                        return 0;
                    }
                    let mounted = self.mongol_horde()
                        && composition::is_mounted(unit)
                        && self.best_mounted_option(c) == Some(unit);
                    if (self.conquest_city().is_some() || self.contain_war().is_some())
                        && solvent
                        && t.army < self.desired_army()
                    {
                        let current = self.upkeep_unit_count();
                        let extra_upkeep =
                            self.military_upkeep_at(if self.decisions.modernization_value > 0 {
                                current + 1
                            } else {
                                t.army + 1
                            }) - self.military_upkeep_at(current);
                        let deficit =
                            (extra_upkeep - self.view().economy.gold_per_turn.total).max(0);
                        if t.army >= cities
                            && deficit * 30 > (self.gold_left - self.gold_reserve()).max(0)
                        {
                            return 0;
                        }
                        let ranged = composition::is_ranged_line(unit);
                        let need_ranged = t.rangers < 3 && t.army - t.rangers > cities;
                        let city_needs_core_infra = self.mongol_horde()
                            && !threatened
                            && t.army > cities
                            && d.options.iter().any(|o| {
                                matches!(
                                    o.item,
                                    ProductionItem::Building {
                                        building: BuildingKind::Workshop
                                            | BuildingKind::Library
                                            | BuildingKind::University
                                            | BuildingKind::Forge
                                            | BuildingKind::Factory
                                            | BuildingKind::Market
                                            | BuildingKind::Bank
                                    }
                                )
                            });
                        if mounted && !city_needs_core_infra {
                            return 2500 + composition::quality(unit);
                        }
                        if (!self.mongol_horde() || (ranged && need_ranged))
                            && ranged == need_ranged
                        {
                            // The class triangle picks between melee and mounted here too.
                            return 2400
                                + composition::quality(unit)
                                + self.composition_bonus(unit)
                                + self.factory_armour_bonus(c, unit);
                        }
                    }
                    if self.strategy == Some(crate::Strategy::Rush)
                        && !threatened
                        && t.army >= cities + 2
                        && t.rangers * 3 < t.army
                        && !composition::is_ranged_line(unit)
                        && d.options.iter().any(|o| {
                            matches!(
                                o.item,
                                ProductionItem::Unit { unit } if composition::is_ranged_line(unit)
                            )
                        })
                    {
                        // Leave room in the affordable quota for ranged support; a
                        // third cheap melee unit must not crowd it out indefinitely.
                        return 0;
                    }
                    // A searched build-ratio posture moves the ranged share (a third by default).
                    let ranged_divisor =
                        crate::plan::Posture::ranged_divisor(self.campaigns.plan.posture);
                    let kind_bonus = self.unique_unit_bonus(unit)
                        + self.agoge_training_bonus(c, unit)
                        + self.composition_bonus(unit)
                        + self.factory_armour_bonus(c, unit)
                        + match unit {
                            UnitKind::Pikeman => 150,
                            UnitKind::Musketman => 380,
                            UnitKind::Rifleman => 510,
                            UnitKind::TrenchInfantry => 575,
                            UnitKind::Infantry => 640,
                            UnitKind::MechanisedInfantry => 700,
                            UnitKind::HunterKiller => 770,
                            UnitKind::EarlyTank
                                if self.difficulty == legatum_core::AiDifficulty::Normal =>
                            {
                                575
                            }
                            UnitKind::Tank
                                if self.difficulty == legatum_core::AiDifficulty::Normal =>
                            {
                                680
                            }
                            UnitKind::MainBattleTank
                                if self.difficulty == legatum_core::AiDifficulty::Normal =>
                            {
                                740
                            }
                            UnitKind::AutonomousArmour
                                if self.difficulty == legatum_core::AiDifficulty::Normal =>
                            {
                                810
                            }
                            // The advanced shooters: a share of the army.
                            ranged
                                if composition::is_ranged_line(ranged)
                                    && ranged != UnitKind::Archer
                                    && t.rangers * ranged_divisor < t.army + 1 =>
                            {
                                350 + k.military
                            }
                            ranged
                                if composition::is_ranged_line(ranged)
                                    && ranged != UnitKind::Archer =>
                            {
                                if threatened {
                                    160
                                } else {
                                    -40
                                }
                            }
                            // Archers defend: favored under threat and as a third of the army.
                            UnitKind::Archer if threatened => 100,
                            UnitKind::Archer if t.rangers * ranged_divisor < t.army + 1 => 180,
                            UnitKind::Archer => -40,
                            _ => 0,
                        };
                    // Keep ranged garrisons (incl. Normal Mongols post-Keshig) against bombardment.
                    let mongol_keshig_window = self.mongol_horde()
                        && self.rule_on(legatum_core::experiments::FactionRule::MongolsKeshig)
                        && d.options.iter().any(|o| {
                            o.item
                                == ProductionItem::Unit {
                                    unit: data::KESHIG_KIND,
                                }
                                && o.resource_blocker.is_none()
                        });
                    let ranged_target = if self.mongol_horde() {
                        (guarded / 2).clamp(2, 4)
                    } else {
                        ((guarded + 1) / 2).min(2)
                    };
                    if !mongol_keshig_window
                        && self.difficulty == legatum_core::AiDifficulty::Normal
                        && t.army > t.rangers
                        && t.rangers < ranged_target
                        && (cities >= 2
                            || !self.first_settler_pending(c)
                            || self.opening_exposed(c))
                        && solvent
                        && composition::is_ranged_line(unit)
                    {
                        return 3300 + kind_bonus;
                    }
                    // Fund missing garrison minimums before optional infrastructure (`swiss_playbook`: walled cities skip troops).
                    let minimum = if self.redoubt_garrison() {
                        self.troop_garrison_cities().max(data::FREE_MILITARY_UNITS)
                    } else {
                        guarded
                            + i32::from(
                                self.difficulty == legatum_core::AiDifficulty::Normal
                                    && cities >= 3,
                            )
                    };
                    if k.military > 0
                        && (t.army < minimum
                            || self.hall_unguarded(c)
                            || self.goal_city_unguarded(c)
                            || ((self.held_points(c) > 0 || self.own_original_capital(c))
                                && !self
                                    .ctx
                                    .own_units
                                    .iter()
                                    .any(|u| u.military && u.pos == c.pos)))
                        && solvent
                    {
                        // The capitals victory: a pressed, empty capital outranks every
                        // other city's build.
                        if self.capital_pressed(c)
                            && !self
                                .ctx
                                .own_units
                                .iter()
                                .any(|u| u.military && u.pos == c.pos)
                        {
                            return CAPITAL_PRESSED_VALUE + kind_bonus;
                        }
                        return GARRISON_FLOOR_VALUE + kind_bonus;
                    }
                    // The fall of Constantinople (gene `byz_capital_guard`): the capital's
                    // guards grow with the cities riding on it. Rivals of Byzantium (gene
                    // `byz_border_guard`): a defender raises a touching city's price.
                    let byz_cap_guard = self.byz_capital_garrison_value(c);
                    let guard = if byz_cap_guard > 0
                        && self.faction == Faction::Byzantium
                        && self.difficulty == legatum_core::AiDifficulty::Normal
                    {
                        // Never let peaceful neighbors walking within 6 hexes hijack Constantinople
                        // out of Libraries/Markets/WallsOfConstantinople once it already has a guard.
                        let v_g = self.view();
                        let war_near = v_g.units.iter().any(|u| {
                            u.military
                                && u.kind != UnitKind::Scout
                                && !u.owner.is_barbarian()
                                && v_g.at_war(v_g.me, u.owner)
                                && u.pos.distance(c.pos) <= 8
                                && self.ctx.reachable(u.pos, c.pos)
                        });
                        let has_guard = self.ctx.own_units.iter().any(|u| {
                            legatum_core::rules::is_military(u.kind)
                                && u.kind != UnitKind::Scout
                                && u.pos.distance(c.pos) <= 1
                        });
                        if !war_near && has_guard {
                            0
                        } else {
                            // Prioritize modern defenders (4x) for threatened Constantinople without biasing build turns.
                            let ref_val = self.byz_capital_reference_unit_value(c).max(1);
                            let unit_val = legatum_core::army::fresh_value(self.faction, unit, 0);
                            if unit_val * 100 >= ref_val * 70 {
                                byz_cap_guard * 4
                            } else {
                                0
                            }
                        }
                    } else {
                        byz_cap_guard
                    }
                    .max(self.byz_border_guard_value(c));
                    if guard > 0 && k.military > 0 && solvent && unit != UnitKind::Scout {
                        return guard + kind_bonus;
                    }
                    if !mongol_keshig_window
                        && self.difficulty == legatum_core::AiDifficulty::Normal
                        && cities >= 2
                        && t.rangers == 0
                        && solvent
                        && self
                            .ctx
                            .own_cities
                            .iter()
                            .any(|city| self.exposed_city(city))
                        && composition::is_ranged_line(unit)
                    {
                        return 1900 + kind_bonus;
                    }
                    if self.faction == Faction::Rome
                        && self.normal_defense()
                        && cities <= 2
                        && self.view().turn <= 120
                        && composition::is_mounted(unit)
                    {
                        return 0;
                    }
                    let early_floor = if self.mongol_horde()
                        && (self.opening_exposed(c) || self.assessed_border_threat(c.pos))
                    {
                        3
                    } else {
                        2
                    };
                    let early_defender = if self.mongol_horde() {
                        matches!(unit, UnitKind::Horseman | UnitKind::Archer)
                    } else {
                        unit == UnitKind::Spearman
                    };
                    if early
                        && t.army < early_floor
                        && early_defender
                        && (self.opening_exposed(c)
                            || (self.mongol_horde() && self.assessed_border_threat(c.pos))
                            || !self.first_settler_pending(c))
                    {
                        let base = if self.mongol_horde() && self.opening_exposed(c) {
                            k.opening_defense_value().max(1600)
                        } else {
                            k.opening_defense_value()
                        };
                        base.max(if undefended { 1000 } else { 0 }) + kind_bonus
                    } else if undefended {
                        1000 + kind_bonus
                    } else if early
                        && self.strategy != Some(crate::Strategy::Rush)
                        && self.first_settler_pending(c)
                        && (t.army >= early_floor || !self.opening_exposed(c))
                    {
                        // The starting garrison plus one trained Spearman protect expansion.
                        0
                    } else if t.army < self.desired_army() && solvent {
                        200 + k.military * 5 + kind_bonus + self.decisions.army_item_bonus
                    } else {
                        0
                    }
                }
                _ => 0,
            },
            ProductionItem::Building { building } | ProductionItem::Wonder { building, .. } => {
                if has(building) {
                    return 0;
                }
                if matches!(opt.item, ProductionItem::Wonder { .. })
                    && self.faction == Faction::Rome
                    && self.normal_defense()
                    && cities <= 2
                    && self.view().turn < 100
                {
                    return 0;
                }
                use BuildingKind as B;
                let normal = self.difficulty == AiDifficulty::Normal;
                let rome_normal = self.faction == Faction::Rome && self.normal_defense();
                let rome_castrum_guard = i32::from(
                    rome_normal
                        && cities >= 2
                        && !c.is_capital
                        && !c.walls
                        && (c.population >= 2 || threatened)
                        && self.view().turn <= 110
                        && building == B::Walls,
                ) * 260;
                let core_factions = self.mongol_horde()
                    || (normal
                        && matches!(
                            self.faction,
                            Faction::Aztecs
                                | Faction::Sparta
                                | Faction::Byzantium
                                | Faction::Switzerland
                                | Faction::Russia
                                | Faction::Germany
                        ))
                    || (rome_normal && cities >= 2);
                let factories_total = if matches!(building, B::Forge | B::Factory) {
                    self.count_buildings_or_pending(c.id, B::Factory)
                } else {
                    0
                };
                if building == B::Forge && self.redundant_forge(c, factories_total) {
                    return 0;
                }
                let want_core = match building {
                    B::Workshop
                    | B::Forge
                    | B::Factory
                    | B::Library
                    | B::University
                    | B::ResearchLab => core_factions || (normal && self.faction == Faction::Inca),
                    B::Market | B::Bank => core_factions,
                    B::Granary | B::Mill | B::Supermarket => {
                        normal
                            && matches!(
                                self.faction,
                                Faction::Inca
                                    | Faction::Sparta
                                    | Faction::Aztecs
                                    | Faction::Switzerland
                                    | Faction::Russia
                                    | Faction::Germany
                            )
                    }
                    B::Roadworks => normal && self.faction == Faction::Inca,
                    _ => false,
                };
                let hard_core_infra = i32::from(!threatened && t.army >= cities && want_core) * 250;
                let rome_market_pivot = i32::from(
                    (rome_normal
                        || (normal && matches!(self.faction, Faction::Sparta | Faction::Russia)))
                        && cities >= 3
                        && !threatened
                        && matches!(building, B::Market | B::Bank)
                        && self.view().economy.gold_per_turn.total <= 2,
                ) * 350;
                let byz_cap_fortress = self.byz_capital_fortress_bonus(c, building);
                self.infrastructure_bonus(ci, c, building)
                    + hard_core_infra
                    + rome_market_pivot
                    + rome_castrum_guard
                    + byz_cap_fortress
                    + self.goal_building_bonus(c, building, opt.turns)
                    + if !threatened {
                        self.work_bonus(c.id, building)
                    } else {
                        0
                    }
                    + match building {
                        B::HaberBoschPlant => {
                            return if threatened {
                                0
                            } else {
                                crate::supply_value::plant_value(self.view(), &self.orders)
                            };
                        }
                        B::FertilizerWorks => {
                            opt.fertilizer_food.unwrap_or_default()
                                * if threatened { 30 } else { 90 }
                        }
                        B::MunitionsWorks | B::ChipFab => {
                            self.converter_value(c, threatened, undefended, building)
                        }
                        BuildingKind::Mill | BuildingKind::Supermarket => {
                            let inca_granaries = self.no_gold()
                                && (self.goal_pending()
                                    || self.inca_net_food()
                                        < legatum_core::goals::INCA_GRANARIES_NET_FOOD + 15);
                            if self.faction == Faction::Russia
                                && building == BuildingKind::Mill
                                && self
                                    .rule_on(legatum_core::experiments::FactionRule::RussiaZemstvo)
                            {
                                // Zemstvo gives +4 Food and +1 Production, fueling Mass Conscription.
                                if self.difficulty == legatum_core::AiDifficulty::Normal {
                                    320 + k.economy * 3 + k.expansion
                                } else if d.yields.total.food - 2 * c.population < 5 {
                                    240 + k.economy * 3 + k.expansion
                                } else {
                                    140 + k.economy * 2
                                }
                            } else if d.yields.total.food - 2 * c.population < 4 || inca_granaries {
                                180 + k.economy * 3 + k.expansion
                            } else {
                                50 + k.economy
                            }
                        }
                        BuildingKind::Forge | BuildingKind::Factory => {
                            // Price industry over the 30-turn horizon using quoted marginal yield.
                            let gain = self
                                .view()
                                .research
                                .unlocks
                                .iter()
                                .find(|u| u.item == opt.item)
                                .and_then(|u| u.cities.iter().find(|u| u.city == c.id))
                                .map_or_else(
                                    || {
                                        self.view()
                                            .rule_experiments
                                            .building_stats_for(self.faction, building)
                                            .yields
                                            .production
                                    },
                                    |u| {
                                        (u.yields_after.total.production
                                            - opt.yields.total.production)
                                            .max(0)
                                    },
                                );
                            let era = self.view().era_of(self.view().me);
                            let industrial_unlock = self
                                .view()
                                .research
                                .known
                                .contains(&legatum_core::TechId::Industrialization)
                                || self
                                    .view()
                                    .research
                                    .known
                                    .contains(&legatum_core::TechId::Combustion)
                                || era >= 4;
                            let factory_unlock_needed =
                                building == BuildingKind::Factory && factories_total < 2;
                            // Valued by Production gained unless city growth has stalled; never
                            // zero the first 1-2 Factories on food surplus when unlocking
                            // Industrial/Machine-Age units and Machines.
                            let supply = if (threatened
                                && !(factory_unlock_needed && factories_total == 0 && !undefended))
                                || (!factory_unlock_needed
                                    && d.yields.total.food - 2 * c.population < 4)
                            {
                                0
                            } else {
                                self.decisions.industry_priority * gain
                            };
                            let mut score = (180 + k.economy * 4 + k.military) * gain * 60
                                / opt.cost.max(1)
                                + supply
                                - self.legacy_foundry_food_cost(building);
                            if self.view().rule_experiments.industry {
                                let factories = self
                                    .view()
                                    .industry
                                    .as_ref()
                                    .map_or(factories_total, |ind| ind.factory_cities.len())
                                    .max(factories_total);
                                let stock = self.stock_left();
                                let machines_tight = stock.uses_soon(SupplyKind::Machines) <= 1;
                                let zero_yield_boost = if gain == 0 { 450 } else { 0 };
                                let machine_age_boost = if self
                                    .view()
                                    .research
                                    .known
                                    .contains(&legatum_core::TechId::Combustion)
                                    || self
                                        .view()
                                        .research
                                        .known
                                        .contains(&legatum_core::TechId::Flight)
                                {
                                    400
                                } else {
                                    0
                                };
                                match building {
                                    BuildingKind::Factory => {
                                        // Factories unlock Steel, Machines, Armour & Aircraft
                                        // (including for Egypt whose Production yield is 0).
                                        let unlock = if factories == 0 {
                                            if !threatened {
                                                1800 + k.economy * 4
                                                    + k.military * 4
                                                    + zero_yield_boost
                                                    + machine_age_boost
                                            } else if !undefended {
                                                1200 + k.economy * 3
                                                    + k.military * 4
                                                    + zero_yield_boost
                                                    + machine_age_boost / 2
                                            } else {
                                                600 + k.economy * 2 + k.military * 3
                                            }
                                        } else if factories == 1 {
                                            if !threatened {
                                                1200 + k.economy * 4
                                                    + k.military * 3
                                                    + zero_yield_boost
                                                    + machine_age_boost / 2
                                            } else if !undefended {
                                                700 + k.economy * 3 + k.military * 3
                                            } else {
                                                400 + k.economy * 2 + k.military * 2
                                            }
                                        } else if !threatened && (factories < 3 || machines_tight) {
                                            900 + k.economy * 4 + k.military * 3 + zero_yield_boost
                                        } else if factories < 3 || machines_tight {
                                            520 + k.economy * 4 + k.military * 3
                                        } else {
                                            260 + k.economy * 2 + k.military * 2
                                        };
                                        score += unlock;
                                    }
                                    BuildingKind::Forge => {
                                        // Forges make Steel from Iron Working (Classical) on,
                                        // unlocking Siege, Crossbowmen, mounted units and
                                        // later Factories. Redundant Forges already returned 0.
                                        let forges_total = self
                                            .count_buildings_or_pending(c.id, BuildingKind::Forge);
                                        let steel_tight = stock.uses_soon(SupplyKind::Steel) <= 1;
                                        let prep = if !threatened && forges_total == 0 {
                                            820 + k.economy * 3 + k.military * 3 + zero_yield_boost
                                        } else if !threatened && (forges_total < 3 || steel_tight) {
                                            550 + k.economy * 3 + k.military * 2 + zero_yield_boost
                                        } else if factories < 3 && era >= 3 {
                                            if self.faction == Faction::Egypt {
                                                360 + k.economy * 3 + k.military * 2
                                            } else {
                                                180 + k.military * 2
                                            }
                                        } else {
                                            80
                                        };
                                        score += prep;
                                    }
                                    _ => {}
                                }
                            } else if factory_unlock_needed && industrial_unlock && !undefended {
                                let unlock = if factories_total == 0 {
                                    800 + k.economy * 3 + k.military * 3
                                } else {
                                    400 + k.economy * 2 + k.military * 2
                                };
                                score += if threatened { unlock / 2 } else { unlock };
                            }
                            score
                        }
                        BuildingKind::University => 140 + k.science * 5,
                        BuildingKind::ResearchLab => {
                            let window = 40;
                            if opt.turns >= 0 && opt.turns + window <= self.turns_remaining() {
                                200 + k.science * 6
                            } else {
                                0
                            }
                        }
                        BuildingKind::Bank | BuildingKind::StockExchange => {
                            120 + k.economy * 4 + if !solvent { 300 } else { 0 }
                        }
                        BuildingKind::Agoge => {
                            (if self.decisions.war_shrine_drive > 0
                                && self.desired_army()
                                    > ctx.own_units.iter().filter(|u| u.military).count() as i32
                            {
                                240 + k.military * 3
                            } else {
                                40
                            }) + self.agoge_value(c)
                        }
                        // The fall of Constantinople: Walls for a capital that carries the empire.
                        BuildingKind::Walls if self.byz_capital_walls_value(c) > 0 => {
                            self.byz_capital_walls_value(c) + k.military * 2
                        }
                        BuildingKind::UpgradeWalls
                            if self.byz_capital_walls_value(c) > 0
                                && (self.difficulty != legatum_core::AiDifficulty::Normal
                                    || c.walls_hp * 4 < c.walls_max_hp * 3) =>
                        {
                            self.byz_capital_walls_value(c) + k.military * 2
                        }
                        BuildingKind::UpgradeWalls => {
                            // Walls auto-scale with era; UpgradeWalls adds +10% HP (up to +50%)
                            // and repairs damaged Walls. Repair damaged walls and fortify
                            // threatened frontier cities without spamming upgrades in safe cities.
                            let missing = (c.walls_max_hp - c.walls_hp).max(0);
                            if threatened {
                                if missing > 0 {
                                    500 + k.military + missing
                                } else if c.walls_upgrades < 2 {
                                    380 + k.military - i32::from(c.walls_upgrades) * 80
                                } else {
                                    120 + k.military / 2
                                }
                            } else if missing > 0 {
                                150 + 2 * missing
                            } else {
                                0
                            }
                        }
                        // The Rice Storehouse stays with Japan when it becomes playable again.
                        BuildingKind::RiceStorehouse => 0,
                        // Air Defence intercepts air strikes on its city (`rules::air`).
                        BuildingKind::AirDefence => self.air_defence_value(c),
                        BuildingKind::Granary => {
                            let base = if self.faction == Faction::Egypt
                                && self.difficulty == AiDifficulty::Normal
                                && self.view().rule_experiments.egypt_nile()
                            {
                                // Royal Granary gives +3 base Food (+4.5 with Nile), acting as
                                // both Granary and Workshop for Normal Egypt.
                                160 + k.economy * 2 + k.expansion
                            } else if self.faction == Faction::Russia
                                && self.rule_on(
                                    legatum_core::experiments::FactionRule::RussiaConscription,
                                )
                            {
                                // Russia needs Food to stay >= pop 2 and sustain Mass Conscription.
                                180 + k.economy * 2 + k.expansion
                            } else if self.faction == Faction::Inca
                                && self.view().rule_experiments.inca_mita()
                            {
                                // Inca feeds its army and pursues Imperial Granaries (+100 net Food).
                                150 + k.economy * 2 + k.expansion
                            } else {
                                100 + k.economy * 2 + k.expansion
                            };
                            let early_cap = i32::from(
                                self.difficulty == AiDifficulty::Normal
                                    && !threatened
                                    && !self.capital_pressed(c)
                                    && !self.opening_exposed(c)
                                    && !self.assessed_border_threat(c.pos)
                                    && !self.funding_front(ci, c)
                                    && !self.hall_unguarded(c)
                                    && (c.is_capital || cities < 4),
                            ) * 2200;
                            base + early_cap
                        }
                        BuildingKind::Workshop => {
                            let rules = self.view().rule_experiments;
                            let egypt_stripped = rules.industry
                                && self.faction == Faction::Egypt
                                && rules.egypt_nile();
                            if egypt_stripped {
                                // Stripped 0-Production Workshop: skip early Ancient rush, then
                                // build Workshops from Renaissance+ in up to 3 pop>=4 cities to
                                // unlock Forge -> Factory -> Steel/Machines without spamming
                                // 0-yield Workshops empire-wide.
                                let era = self.view().era_of(self.view().me);
                                let factories = self
                                    .view()
                                    .industry
                                    .as_ref()
                                    .map_or(0, |ind| ind.factory_cities.len());
                                let staging_cities = self
                                    .ctx
                                    .own_cities
                                    .iter()
                                    .filter(|city| {
                                        city.id != c.id
                                            && (city.detail.as_ref().is_some_and(|cd| {
                                                cd.buildings.iter().any(|b| {
                                                    data::building_satisfies(
                                                        *b,
                                                        BuildingKind::Workshop,
                                                    )
                                                })
                                            }) || crate::supply_value::effective_city_producing(
                                                city,
                                                &self.orders,
                                            ) == Some(ProductionItem::Building {
                                                building: BuildingKind::Workshop,
                                            }) || self.orders.iter().any(|o| {
                                                matches!(
                                                    o,
                                                    Order::BuyItem {
                                                        city: oid,
                                                        item: ProductionItem::Building {
                                                            building: BuildingKind::Workshop
                                                        }
                                                    } if *oid == city.id
                                                )
                                            }))
                                    })
                                    .count();
                                if !threatened
                                    && ((era >= 1
                                        && self
                                            .view()
                                            .research
                                            .known
                                            .contains(&legatum_core::TechId::IronWorking)
                                        && c.population >= 3)
                                        || (era >= 3 && c.population >= 4))
                                    && factories < 3
                                    && staging_cities < 3
                                {
                                    520 + k.economy * 3 + k.military * 2
                                } else {
                                    0
                                }
                            } else {
                                let mita_bonus =
                                    if self.faction == Faction::Inca && rules.inca_mita() {
                                        35
                                    } else {
                                        0
                                    };
                                let early_cap = i32::from(
                                    self.difficulty == AiDifficulty::Normal
                                        && !threatened
                                        && !self.capital_pressed(c)
                                        && !self.opening_exposed(c)
                                        && !self.assessed_border_threat(c.pos)
                                        && !self.funding_front(ci, c)
                                        && !self.hall_unguarded(c)
                                        && (c.is_capital || cities < 4),
                                ) * 1800;
                                100 + k.economy * 2 + k.military + mita_bonus + early_cap
                            }
                        }
                        BuildingKind::Market => {
                            let no_tolls = self.faction == Faction::Switzerland
                                && !self
                                    .rule_on(legatum_core::experiments::FactionRule::SwissTolls);
                            let toll = if no_tolls {
                                0
                            } else {
                                self.decisions.toll_market_bonus
                            };
                            let goal = if self.faction == Faction::India
                                && self.difficulty == AiDifficulty::Normal
                                && self.goal_pending()
                                && self.view().turn
                                    >= self.decisions.india_diwan_defer_turn.max(60) as u32
                            {
                                let missing = self
                                    .ctx
                                    .own_cities
                                    .iter()
                                    .filter(|city| {
                                        city.detail.as_ref().is_some_and(|d| {
                                            !data::has_building(&d.buildings, BuildingKind::Market)
                                        })
                                    })
                                    .count() as i32;
                                self.decisions.india_office_goal_value
                                    + if (1..=2).contains(&missing) {
                                        self.decisions.india_last_office_value / missing
                                    } else {
                                        0
                                    }
                            } else {
                                0
                            };
                            let mut base = 80 + k.economy * 3;
                            if self.faction == Faction::Athens
                                && self.difficulty == AiDifficulty::Normal
                                && self.rule_on(
                                    legatum_core::experiments::FactionRule::AthensWeakMarkets,
                                )
                            {
                                base /= 3;
                            }
                            base + toll
                                + self.swiss_market_priority()
                                + goal
                                + self.halved_corruption_value(c, opt.item, base)
                        }
                        BuildingKind::Library => 80 + k.science * 4,
                        BuildingKind::YamRelayStation => self.hall_value(c, opt.turns),
                        BuildingKind::ImperialDiwan => {
                            let defer = self.difficulty == AiDifficulty::Normal
                                && self.decisions.india_diwan_defer_turn > 0
                                && opt.turns > 14
                                && self.view().turn
                                    < self.decisions.india_diwan_defer_turn as u32 + 30;
                            if self.faction == Faction::India && self.goal_pending() && !defer {
                                1200 + k.economy * 4
                            } else {
                                0
                            }
                        }
                        BuildingKind::Roadworks => self.roadworks_value(c),
                        BuildingKind::WallsOfConstantinople => {
                            let v = self.constantinople_walls_value(c, opt.turns);
                            if self.faction == Faction::Byzantium
                                && self.difficulty == legatum_core::AiDifficulty::Normal
                                && v == 0
                            {
                                0
                            } else {
                                v + k.military * 2
                            }
                        }
                        BuildingKind::Walls if self.capital_pressed(c) => {
                            CAPITAL_PRESSED_VALUE + k.military * 2
                        }
                        // Gene `swiss_playbook`: a founded city's Redoubt is its garrison,
                        // worth what the garrison floor pays a missing troop.
                        BuildingKind::Walls if self.redoubt_garrison() && !c.is_capital => {
                            GARRISON_FLOOR_VALUE + k.military * 2
                        }
                        BuildingKind::Walls => {
                            let border =
                                ctx.enemy_cities.iter().any(|e| e.pos.distance(c.pos) <= 8);
                            if self.hall_guard_city(c)
                                || self.diwan_guard_city(c)
                                || self.goal_city_guard(c)
                                || self.held_points(c) > 0
                                || self.own_original_capital(c)
                                || (self.is_named_by_rival(c.id) && border)
                            {
                                // A goal's city keeps its points behind walls, and so does the
                                // Station's city.
                                900 + k.military * 2
                            } else if threatened
                                || self.assessed_border_threat(c.pos)
                                || self.threat_exposure(c) >= 2
                            {
                                800 + k.military * 2
                            } else if self.aggressive_neighbour(c) {
                                // Only walled cities fire back: the rush counter.
                                300 + k.military * 2
                            } else if border {
                                100 + k.military * 2
                            } else {
                                20
                            }
                        }
                        BuildingKind::GreatLibrary
                        | BuildingKind::MaribDam
                        | BuildingKind::GrandCanal
                        | BuildingKind::HighlandParkFordPlant
                        | BuildingKind::Fab18
                        | BuildingKind::SuezCanal
                        | BuildingKind::VenetianArsenal
                        | BuildingKind::BletchleyPark
                        | BuildingKind::KennedySpaceCenter => {
                            if !t.relay_started
                                && !threatened
                                && !(self.mongol_horde() && !c.walls && cities < 2 && t.army < 3)
                                && !(self.difficulty == AiDifficulty::Normal
                                    && cities < 5
                                    && self.view().turn < 80)
                                && crate::missions::commission(self.view()).is_some()
                                && self
                                    .work_plan()
                                    .is_some_and(|p| p.host == c.id && p.building == building)
                            {
                                900 + k.science * 4
                            } else {
                                return 0;
                            }
                        }
                        BuildingKind::Castle | BuildingKind::StarFort => return 0,
                    }
            }
        }
    }

    /// Score `BuildingKind::AirDefence` (Modern era, intercepts air strikes on its city)
    /// using only public rival era/sighting/contact information.
    fn air_defence_value(&self, c: &CityView) -> i32 {
        let v = self.view();
        let k = &self.knobs;
        let flight_era = legatum_core::eras::era_of_tech(legatum_core::TechId::Flight);
        let air_power_era = legatum_core::eras::era_of_tech(legatum_core::TechId::AirPower);
        let jet_era = legatum_core::eras::era_of_tech(legatum_core::TechId::JetEngines);
        let modern_era = legatum_core::eras::era_of_tech(legatum_core::TechId::GuidedMissiles);
        let bomber_range = |owner: legatum_core::PlayerId| {
            let era = v.era_of(owner);
            if era >= legatum_core::eras::LAST_ERA
                || v.air_sightings
                    .iter()
                    .any(|a| a.owner == owner && a.kind == UnitKind::StealthBomber)
            {
                data::unit_stats(UnitKind::StealthBomber).range
            } else if era >= jet_era {
                data::JET_BOMBER_RANGE
            } else if era >= air_power_era {
                data::BOMBER_RANGE
            } else {
                data::BIPLANE_STRIKE_RANGE
            }
        };
        let rival_has_air = |owner: legatum_core::PlayerId| {
            !owner.is_barbarian()
                && !v.same_team(v.me, owner)
                && !v.allied(v.me, owner)
                && (v.era_of(owner) >= flight_era
                    || v.air_sightings.iter().any(|a| a.owner == owner)
                    || v.air_contacts.iter().any(|a| a.owner == owner))
        };
        let mut war_in_range = false;
        let mut rival_in_range = false;
        for base in &v.cities {
            if !rival_has_air(base.owner) {
                continue;
            }
            if base.pos.distance(c.pos) <= bomber_range(base.owner) {
                if v.at_war(v.me, base.owner) {
                    war_in_range = true;
                    break;
                }
                rival_in_range = true;
            }
        }
        let any_rival_air = war_in_range
            || rival_in_range
            || v.players.iter().any(|p| p.alive && rival_has_air(p.id));
        let key_city = c.is_capital
            || self.own_original_capital(c)
            || self.held_points(c) > 0
            || self.goal_city_guard(c);
        let unwalled_air_bonus = if self.mongol_horde() && (war_in_range || rival_in_range) {
            250
        } else {
            0
        };
        let byz_cap_air_bonus = if self.faction == Faction::Byzantium
            && self.difficulty == legatum_core::AiDifficulty::Normal
            && c.is_capital
        {
            if war_in_range {
                600
            } else if rival_in_range {
                400
            } else if any_rival_air {
                250
            } else {
                0
            }
        } else {
            0
        };
        // Rules 147: a city at 0 HP loses population to every enemy strike that outlasts its
        // garrison, so an Air Defence there now saves people, not only the garrison.
        let fallen_air_bonus = if war_in_range && c.hp <= 0 {
            // Strikes never kill the last population.
            FALLEN_AIR_DEFENCE_BONUS + (c.population - 1).max(0) * 20
        } else {
            0
        };
        unwalled_air_bonus
            + byz_cap_air_bonus
            + fallen_air_bonus
            + if war_in_range {
                if key_city {
                    500 + k.military * 2
                } else {
                    280 + k.military * 2
                }
            } else if rival_in_range {
                if key_city {
                    300 + k.military * 2
                } else {
                    140 + k.military
                }
            } else if any_rival_air {
                if key_city {
                    160 + k.military
                } else {
                    60 + k.military / 2
                }
            } else if v.era_of(v.me) >= modern_era
                || v.research
                    .known
                    .contains(&legatum_core::TechId::GuidedMissiles)
            {
                if key_city { 40 } else { 20 }
            } else {
                0
            }
    }

    /// Roads give a campaign direct value when this city can link the chosen target.
    /// Warlike factions invest more in that mobility even before a target is committed.
    fn roadworks_value(&self, c: &CityView) -> i32 {
        let off = self.view().rule_experiments.faction_rules_off;
        let has_railways = self
            .view()
            .research
            .known
            .contains(&legatum_core::TechId::Railways);
        let range = data::roadworks_range_rules(off, self.faction, has_railways);
        let near = |p: legatum_core::Hex| p != c.pos && p.distance(c.pos) <= range;
        let enemies = self.ctx.enemy_cities.iter().filter(|e| near(e.pos)).count() as i32;
        let others = self
            .view()
            .cities
            .iter()
            .filter(|o| o.id != c.id && near(o.pos))
            .count() as i32;
        // Sparta's non-war buildings cost 50% more, so it gets more headroom to make this
        // logistics investment compete with its production premium.
        let warlike_value = self.decisions.roadworks_war_base
            + self.decisions.roadworks_war_per_enemy * enemies.min(4);
        let campaign_target_in_range = self.campaigns.active.as_ref().is_some_and(|campaign| {
            self.ctx
                .enemy_cities
                .iter()
                .any(|target| target.id == campaign.target && near(target.pos))
        });
        let tambos_bonus = if data::is_tambos_rules(off, self.faction, BuildingKind::Roadworks) {
            110
        } else {
            0
        };
        // The Silk Road: Gold for each Mongol city these roads would newly join to another.
        let silk_road = if self.faction == Faction::Mongols
            && !off.contains(legatum_core::experiments::FactionRule::MongolsSilkRoad)
        {
            let me = self.view().me;
            // An occupied city neither earns it nor counts as the other city (`roads::joined_to_own_city`).
            let own = |o: &CityView| o.owner == me && o.occupied_from.is_none() && near(o.pos);
            let unpaid = |o: &CityView| o.detail.as_ref().is_some_and(|d| !d.silk_road);
            let cities = &self.view().cities;
            let joined = cities.iter().filter(|o| own(o) && unpaid(o)).count() as i32;
            let here = i32::from(unpaid(c) && cities.iter().any(own));
            30 * data::SILK_ROAD_GOLD * (joined + here)
        } else {
            0
        };
        30 + 10 * others.min(6)
            + silk_road
            + self.knobs.military
            + warlike_value
            + tambos_bonus
            + if campaign_target_in_range { 300 } else { 0 }
    }

    /// An improvement is worth the yield it adds over the planning horizon against its cost,
    /// priced like the tile score (Food 4, Production 3, Gold 2, Science 3) and scaled by the
    /// empire's economic bent. The automatic upgrade counts for half, since it waits on research.
    /// It competes with Settlers and units in `choose_item`'s time-discounted ranking.
    fn improvement_value(&self, opt: &ProductionOption) -> i32 {
        if let ProductionItem::Improvement { tile, .. } = opt.item
            && self.view().tile(tile).is_some_and(|t| t.blocked)
        {
            return 0;
        }
        let Some(preview) = &opt.improvement else {
            return 0;
        };
        let nile = self.faction == Faction::Egypt
            && self.difficulty == AiDifficulty::Normal
            && self.view().rule_experiments.egypt_nile();
        let nile_pct = self.view().rule_experiments.egypt_nile_food_percent();
        let mita = self.no_gold();
        let points = |y: legatum_core::Yields| {
            if nile {
                // On the Nile, Production is converted to 0 while Food gets `egypt_nile_food_percent`.
                4 * (y.food * nile_pct / 100) + 2 * y.gold + 3 * y.science
            } else if mita {
                // Inca uses no Gold, gains +25% Production, and needs Food for army upkeep and
                // Imperial Granaries (+50 net Food).
                5 * y.food + 3 * (y.production * 125 / 100) + 3 * y.science
            } else {
                4 * y.food + 3 * y.production + 2 * y.gold + 3 * y.science
            }
        };
        // A Mine on Iron or Coal adds income: what it would pay for.
        let strategic = preview
            .resource
            .filter(|r| legatum_core::resources::is_strategic(*r));
        let supply = if let Some(resource) = strategic {
            let techs: legatum_core::kind_set::KindSet<_> =
                self.view().research.known.iter().copied().collect();
            3 * crate::supply_value::own_gain_cached(
                self.view(),
                &self.supply_demand,
                resource,
                legatum_core::resources::mine_supply_gain_for(
                    self.view().rule_experiments,
                    self.faction,
                    &techs,
                    resource,
                ),
            ) * self.decisions.supply_value_percent
                / 100
        } else {
            0
        };
        let goal_supply = preview
            .resource
            .map_or(0, |r| self.factory_goal_supply_value(r));
        let gain = points(preview.gain)
            + preview.upgrade.as_ref().map_or(0, |u| points(u.gain) / 2)
            + supply;
        let window = 40;
        if (gain <= 0 && goal_supply == 0)
            || opt.turns < 0
            || opt.turns + if goal_supply > 0 { 10 } else { window } > self.turns_remaining()
        {
            return 0;
        }
        // The Forge or Factory its income pays for is worth its priority (the Mine is
        // half the way there), so a Mine on the deposit that caps an industry beats lesser work.
        let unlock = if let Some(resource) = strategic {
            let techs: legatum_core::kind_set::KindSet<_> =
                self.view().research.known.iter().copied().collect();
            self.decisions.industry_priority
                * crate::supply_value::own_gain_cached(
                    self.view(),
                    &self.supply_demand,
                    resource,
                    legatum_core::resources::mine_supply_gain_for(
                        self.view().rule_experiments,
                        self.faction,
                        &techs,
                        resource,
                    ),
                )
                * self.decisions.supply_value_percent
                / 200
        } else {
            0
        };
        // A deposit whose resource pays for few uses soon is mined first.
        let uses_soon = strategic
            .and_then(SupplyKind::from_resource)
            .map_or(i32::MAX, |kind| self.stock_left().uses_soon(kind));
        let strategic_mine_bonus = if self.mongol_horde()
            && strategic == Some(legatum_core::resources::Resource::Iron)
            && uses_soon < 4
        {
            1200
        } else if self.difficulty == legatum_core::AiDifficulty::Normal
            && let Some(res) = strategic
            && matches!(
                res,
                legatum_core::resources::Resource::Iron
                    | legatum_core::resources::Resource::Niter
                    | legatum_core::resources::Resource::Coal
            )
            && uses_soon < 3
        {
            1200
        } else {
            0
        };
        (50 + self.knobs.economy) * gain * 60 / (2 * opt.cost.max(1))
            + unlock
            + goal_supply
            + strategic_mine_bonus
    }

    /// What one more `unit` is worth next to the armies we can see, by the class triangle: the
    /// melee line beats mounted, ranged beats melee, mounted beats ranged. A score like any other
    /// production term (not a rule): the more of the enemy force a class counters, and the less of
    /// it counters that class, the more it is worth, so the mix follows what we face. With no
    /// enemy army in sight the value only keeps our own mix balanced (about half melee, a quarter
    /// each ranged and mounted), so no class is skipped for ever.
    pub(crate) fn composition_bonus(&self, unit: UnitKind) -> i32 {
        use legatum_core::UnitClass::{Melee, Mounted, Ranged};
        let Some(class) =
            composition::class(unit).filter(|c| matches!(c, Melee | Ranged | Mounted))
        else {
            return 0;
        };
        let v = self.view();
        let slot = |c: legatum_core::UnitClass| match c {
            Melee => Some(0),
            Ranged => Some(1),
            Mounted => Some(2),
            _ => None,
        };
        let mut seen = [0i32; 3];
        let note = |kind: UnitKind, seen: &mut [i32; 3]| {
            if let Some(i) = composition::class(kind).and_then(slot) {
                seen[i] += 1;
            }
        };
        for e in &self.ctx.enemy_units {
            note(e.kind, &mut seen);
        }
        for o in &self.ctx.remembered_threats {
            note(o.kind, &mut seen);
        }
        // Neighbours at peace are the army a war would meet.
        for u in &v.units {
            if u.military
                && !u.owner.is_barbarian()
                && !v.same_team(v.me, u.owner)
                && !v.at_war(v.me, u.owner)
                && self
                    .ctx
                    .own_cities
                    .iter()
                    .any(|c| c.pos.distance(u.pos) <= 8)
            {
                note(u.kind, &mut seen);
            }
        }
        let faced: i32 = seen.iter().sum();
        // A mounted unit with a bow (the Keshig) still rides down ranged units, and its arrows
        // answer a melee line as a ranged unit's do (no spear bonus against a shot), which
        // cancels the melee line's counter to it.
        let bow = composition::dual(
            unit,
            self.view()
                .rule_experiments
                .unit_stats_for(self.faction, unit)
                .ranged,
        );
        let post_triangle = self.difficulty == legatum_core::AiDifficulty::Normal
            && legatum_core::data::unit_era_tier(unit)
                >= legatum_core::combat::TRIANGLE_END_ERA_TIER;
        let counter = |s: &[i32; 3]| match class {
            Melee if post_triangle => -s[1],
            Melee => s[2] - s[1],
            Ranged => s[0] - s[2],
            _ if bow => s[1],
            // Past the triangle (Electronic Age onward), armour is no longer countered by infantry
            // and outclasses it directly; do not penalize Tank+ builds against enemy melee.
            _ if post_triangle => s[1] + s[0] / 2,
            // A horse can ride away from a distant spear, while a stationary horse is
            // still vulnerable. A spear beside it after a charge gets the full answer.
            _ if legatum_core::data::unit_era_tier(unit)
                < legatum_core::combat::TRIANGLE_END_ERA_TIER =>
            {
                s[1] - s[0] / 2
            }
            _ => s[1] - s[0],
        };
        // A class is worth more the more of the enemy army it counters; one that is itself
        // countered is worth nothing extra (never a penalty against buildings and Settlers).
        let matchup = if faced >= 2 {
            (MATCHUP_VALUE * counter(&seen) / faced).max(0)
        } else {
            0
        };
        let mut own = [0i32; 3];
        for u in &self.ctx.own_units {
            note(u.kind, &mut own);
        }
        let own_total: i32 = own.iter().sum();
        let target = [5, 3, 2];
        let me = slot(class).unwrap_or(0);
        let balance = (BALANCE_VALUE * (target[me] * own_total - 10 * own[me])
            / (10 * (own_total + 1)))
            .clamp(0, BALANCE_VALUE);
        let fast = if class == Mounted && self.strategy == Some(crate::Strategy::Rush) {
            RUSH_MOUNTED_VALUE
        } else {
            0
        };
        let captor = if composition::charges(unit) && self.captor_missing() {
            MATCHUP_VALUE
        } else {
            0
        };
        matchup + balance + fast + captor + self.walled_quota_value(class, &own)
    }

    /// A fallen enemy city stands under our guns or aircraft and no unit of ours that can take it
    /// is near or in production. Ranged fire can't finish a city (`rules::bombard`), so such a
    /// siege needs a unit that walks in.
    fn captor_missing(&self) -> bool {
        let v = self.view();
        let building = self.ctx.own_cities.iter().any(|c| {
            c.detail.as_ref().is_some_and(|d| {
                matches!(d.producing, Some(ProductionItem::Unit { unit }) if unit != UnitKind::Scout && composition::charges(unit))
            })
        });
        !building
            && self.ctx.enemy_cities.iter().any(|c| {
                let own = |near: &dyn Fn(&UnitView) -> bool| {
                    self.ctx.own_units.iter().any(|u| u.military && near(u))
                };
                c.visible
                    && c.hp <= 0
                    && !c.owner.is_barbarian()
                    && v.at_war(v.me, c.owner)
                    && (own(&|u| u.ranged > 0 && u.pos.distance(c.pos) <= u.range + 1)
                        || v.aircraft.iter().any(|a| {
                            a.owner == v.me
                                && data::is_bomber(a.kind)
                                && self.ctx.own_cities.iter().any(|base| {
                                    base.id == a.city
                                        && (data::has_unlimited_air_range(a.kind)
                                            || base.pos.distance(c.pos)
                                                <= data::unit_stats(a.kind).range)
                                })
                        }))
                    && !own(&|u| {
                        u.kind != UnitKind::Scout
                            && composition::charges(u.kind)
                            && u.pos.distance(c.pos) <= self.decisions.open_city_radius.max(4)
                            && self.ctx.reachable(u.pos, c.pos)
                    })
            })
    }

    /// Gene `walled_quota`: the war our plan fights marches on a walled city, so shooters are
    /// worth as much as countering the army we face until the gene's count stand in our army,
    /// plus a melee escort of two to take the city once its garrison is shot dead (playtest
    /// 8.9.2: the Mongols took walled Aarau with four or five shooters a tier ahead of the walls
    /// and the melee held back; every other AI at war in that position took nothing).
    fn walled_quota_value(&self, class: legatum_core::UnitClass, own: &[i32; 3]) -> i32 {
        use legatum_core::UnitClass::{Melee, Ranged};
        let quota = self.decisions.walled_quota;
        if quota <= 0 || !self.normal_defense() {
            return 0;
        }
        let v = self.view();
        let Some(t) = self.routed_plan().and_then(|p| p.kind.war_target()) else {
            return 0;
        };
        if !v.teams_at_war(v.team, t) {
            return 0;
        }
        let walled = self
            .ctx
            .enemy_cities
            .iter()
            .filter(|c| v.team_of(c.owner) == t)
            .min_by_key(|c| {
                self.ctx
                    .own_units
                    .iter()
                    .filter(|u| u.military)
                    .map(|u| u.pos.distance(c.pos))
                    .min()
                    .unwrap_or(99)
            })
            .is_some_and(|c| c.walls);
        if !walled {
            return 0;
        }
        match class {
            Ranged if own[1] < quota => MATCHUP_VALUE,
            Melee if own[0] < 2 => BALANCE_VALUE,
            _ => 0,
        }
    }

    fn unique_unit_bonus(&self, unit: UnitKind) -> i32 {
        let d = &self.decisions;
        let class = |is: bool, bonus: i32| if is { bonus } else { 0 };
        class(data::is_veteran_infantry(unit), d.veteran_infantry_bonus)
            + class(data::is_infantry(unit), d.infantry_bonus)
            + class(self.mongol_horde() && data::is_horse_mounted(unit), 150)
            + class(
                self.mongol_horde()
                    && unit == data::KESHIG_KIND
                    && self.rule_on(legatum_core::experiments::FactionRule::MongolsKeshig),
                200,
            )
            + class(self.chariot_archer(unit), d.chariot_archer_bonus)
            + class(
                self.faction == Faction::Russia
                    && self.difficulty == AiDifficulty::Normal
                    && data::is_aircraft(unit),
                160,
            )
    }

    /// Whether `unit` is our Chariot Archer (Egypt's Archer with its rule on).
    fn chariot_archer(&self, unit: UnitKind) -> bool {
        data::is_chariot_archer_rules(
            self.view().rule_experiments.faction_rules_off,
            self.faction,
            unit,
        )
    }

    pub(crate) fn mongol_horde(&self) -> bool {
        self.faction == Faction::Mongols
            && self.difficulty == legatum_core::AiDifficulty::Normal
            && self.decisions.mongol_horde > 0
    }

    fn best_mounted_option(&self, city: &CityView) -> Option<UnitKind> {
        composition::MOUNTED_LADDER.into_iter().find(|kind| {
            city.detail.as_ref().is_some_and(|d| {
                d.options
                    .iter()
                    .any(|o| o.item == ProductionItem::Unit { unit: *kind })
            })
        })
    }

    pub(crate) fn goal_building_bonus(&self, c: &CityView, b: BuildingKind, turns: i32) -> i32 {
        let done = self
            .view()
            .players
            .iter()
            .find(|p| p.id == self.ctx.me)
            .is_some_and(|p| p.faction_goal_done);
        (match (self.faction, b) {
            (Faction::Germany, _) => self.factory_goal_stage_value(c, b, turns),
            (Faction::Athens, BuildingKind::Library) => {
                // Completing the third lab is a concrete goal investment, not another
                // interchangeable science building. The earlier labs keep their usual value.
                let labs = self
                    .ctx
                    .own_cities
                    .iter()
                    .filter(|city| {
                        city.detail.as_ref().is_some_and(|d| {
                            d.resistance <= 0
                                && legatum_core::data::has_building(
                                    &d.buildings,
                                    BuildingKind::Library,
                                )
                        })
                    })
                    .count();
                if !done
                    && labs == 2
                    && (self
                        .view()
                        .research
                        .known
                        .contains(&legatum_core::TechId::Philosophy)
                        || self.view().research.current == Some(legatum_core::TechId::Philosophy))
                {
                    1800
                } else {
                    300
                }
            }
            // The lab network and Relay need production behind their science investment.
            (Faction::Athens, BuildingKind::Workshop) => 500,
            _ => 0,
        }) + if b == BuildingKind::Walls
            && self
                .ctx
                .enemy_cities
                .iter()
                .any(|e| e.pos.distance(c.pos) <= 8)
        {
            self.decisions.walls_near_enemy_bonus
        } else {
            0
        }
    }

    /// Current rules have permanent war. Count successful purchases in the owner view,
    /// not brain memory, so loading a save never resets this budget.
    pub(crate) fn military_purchase_available(&self) -> bool {
        // Bound optional purchases but renew +1 per 50 Standard turns in long wars.
        let base = if self.knobs.military >= 70 { 6 } else { 4 };
        let cap = base + self.view().turn / 50;
        let pending = self
            .orders
            .iter()
            .filter(|o| {
                matches!(o,
            Order::BuyItem { item: ProductionItem::Unit { unit }, .. }
                if self.view().rule_experiments.unit_stats_for(self.faction, *unit).military)
            })
            .count() as u32;
        self.view()
            .economy
            .military_purchases
            .saturating_add(pending)
            < cap
    }

    /// The threat pass's exposure becomes a production concern when a rival
    /// army is also visible close enough to arrive before a long build finishes.
    fn visible_threat_approach(&self, c: &CityView) -> bool {
        self.difficulty == AiDifficulty::Normal
            && self.decisions.production_threat_agreement > 0
            && self.threat_exposure(c) > 0
            && self.view().units.iter().any(|u| {
                u.military
                    && !u.owner.is_barbarian()
                    && !self.view().same_team(self.view().me, u.owner)
                    && u.pos.distance(c.pos) <= 4
            })
    }

    /// The shooter need used by both production passes. The first value is an
    /// approaching bombardment; the second covers a nearby hostile at a
    /// garrisoned city. Under the agreement gene, it also reads the threat
    /// pass's exposure when a visible rival army approaches within four hexes.
    fn ranged_relief_needed(&self, c: &CityView) -> (bool, bool) {
        let bombardment = self
            .ctx
            .threat_units
            .iter()
            .any(|u| u.ranged > 0 && u.pos.distance(c.pos) <= u.range + 1);
        let shooter_here = self
            .ctx
            .own_units
            .iter()
            .any(|u| u.ranged > 0 && u.pos.distance(c.pos) <= 1);
        let garrison_here = self
            .ctx
            .own_units
            .iter()
            .any(|u| u.military && u.pos == c.pos);
        let exposed_approach = self.visible_threat_approach(c);
        let needs_ranged = (bombardment
            && !self.ctx.own_units.iter().any(|u| {
                u.ranged > 0
                    && self.ctx.threat_units.iter().any(|e| {
                        e.ranged > 0
                            && e.pos.distance(c.pos) <= e.range + 1
                            && u.pos.distance(e.pos) <= u.range
                    })
            }))
            || (!shooter_here
                && ((self
                    .ctx
                    .threat_units
                    .iter()
                    .any(|u| u.military && u.pos.distance(c.pos) <= 3)
                    && garrison_here)
                    || (exposed_approach && (garrison_here || c.walls))));
        (bombardment, needs_ranged)
    }

    fn plan_emergency_production(&mut self) {
        let military = self.upkeep_unit_count();
        let purchased = self.planned_military_purchases();
        let upkeep = |units: i32| {
            let cost = legatum_core::data::paid_military_upkeep_rules(
                self.view().rule_experiments.faction_rules_off,
                self.faction,
                (units - legatum_core::data::FREE_MILITARY_UNITS).max(0),
            );
            if self
                .view()
                .research
                .known
                .contains(&data::upgrade_discount_tech(self.view().rule_experiments))
            {
                (cost * 3 + 3) / 4
            } else {
                cost
            }
        };
        let added_upkeep = upkeep(military + purchased + 1) - upkeep(military);
        for (ci, c) in self.ctx.own_cities.iter().enumerate() {
            let d = c.detail.as_ref().expect("own city");
            let exposed_capture = self.last_city_front(c)
                || self.ctx.own_cities.iter().any(|front| {
                    front.id != c.id
                        && front.hp * 2 <= front.max_hp
                        && c.pos.distance(front.pos) <= 8
                        // Resistance alone is not an army threatening neighboring cities.
                        && (front.detail.as_ref().is_some_and(|d| d.resistance > 0)
                            || self.ctx.enemy_units.iter().any(|enemy| {
                                enemy.military
                                    && !enemy.owner.is_barbarian()
                                    && enemy.pos.distance(front.pos) <= 6
                            }))
                });
            if d.resistance > 0
                || self.defend_controls_production(c.id)
                || self.orders.iter().any(|o| {
                    matches!(o,
                Order::BuyItem { city, item } if *city == c.id && is_military_unit(*item))
                })
            {
                continue;
            }
            let (bombardment, needs_ranged) = self.ranged_relief_needed(c);
            let shooter_here = self
                .ctx
                .own_units
                .iter()
                .any(|u| u.ranged > 0 && u.pos.distance(c.pos) <= 1);
            let threat = self.ctx.threat[ci];
            if !needs_ranged && threat <= self.local_defense(c) && !exposed_capture {
                continue;
            }
            // The routine pass now prices this same shooter need. Leave a
            // shooter-only choice to its scored comparison with work in progress.
            if self.difficulty == AiDifficulty::Normal
                && self.decisions.production_threat_agreement > 0
                && threat <= self.local_defense(c)
                && !exposed_capture
            {
                continue;
            }
            // Finish Walls under way instead of swapping for a unit (gene `keep_walls`).
            if self.normal_defense()
                && let Some(ProductionItem::Building { building }) = d.producing
                && data::building_family(building) == BuildingKind::Walls
            {
                continue;
            }
            // Preserve an adequate defender under construction, a troop due next turn (#1262), and
            // a city investment finishing now unless the city is forecast to fall this turn.
            let falls = self.defense_risk(c, None).falls;
            // Finish a committed Settler unless the city falls or a foe is within two hexes (`keep_settler`).
            if self.keep_committed_settler(c) {
                continue;
            }
            // A screened shooter gives an unwalled city time to build Walls. Do not
            // replace that durable answer with a second melee unit just because a
            // rival has been sighted at the border.
            if !falls
                && shooter_here
                && !bombardment
                && !c.walls
                && d.options.iter().any(|o| {
                    o.item
                        == (ProductionItem::Building {
                            building: BuildingKind::Walls,
                        })
                })
            {
                continue;
            }
            if d.producing.is_some_and(|item| {
                is_military_unit(item)
                    && (!needs_ranged
                        || matches!(item, ProductionItem::Unit { unit }
                    if self.view().rule_experiments.unit_stats_for(self.faction, unit).ranged > 0))
            }) || (d.turns_to_complete == Some(1) && d.producing.is_some_and(is_military_unit))
                || (!falls
                    && (d.turns_to_complete == Some(1) || self.keeps_committed_unit(c, None)))
            {
                continue;
            }
            let candidates: Vec<_> = d
                .options
                .iter()
                .filter(|o| is_military_unit(o.item) && o.turns > 0)
                .filter(|o| {
                    !needs_ranged
                        || matches!(o.item, ProductionItem::Unit { unit }
                    if self.view().rule_experiments.unit_stats_for(self.faction, unit).ranged > 0)
                })
                .filter(|o| {
                    // Do not interrupt the route out of bankruptcy for a unit that will
                    // disband on completion. Include the quoted tile-focus change, the
                    // free allowance and the owner's researched upkeep discount.
                    if exposed_capture
                        && d.producing
                            == Some(ProductionItem::Unit {
                                unit: UnitKind::Settler,
                            })
                    {
                        // The current civilian costs population and cannot defend the
                        // captured front. Even an upkeep-limited replacement troop has
                        // more immediate value than finishing that civilian.
                        return true;
                    }
                    let income = self.view().economy.gold_per_turn.total + o.yields.total.gold
                        - d.yields.total.gold;
                    let reserve = (added_upkeep - income).max(0) * 10;
                    self.gold_left + income * o.turns >= reserve
                })
                .collect();
            let floor = self.modern_floor(candidates.iter().filter_map(|o| match o.item {
                ProductionItem::Unit { unit } => Some(unit),
                _ => None,
            }));
            let best = candidates
                .into_iter()
                .filter(|o| match o.item {
                    ProductionItem::Unit { unit } => {
                        data::unit_era_tier(unit) >= floor
                            || self.obsolete_defender_saves_city(c, unit, o.turns)
                    }
                    _ => true,
                })
                .max_by_key(|o| {
                    let ProductionItem::Unit { unit } = o.item else {
                        unreachable!()
                    };
                    let stats = self
                        .view()
                        .rule_experiments
                        .unit_stats_for(self.faction, unit);
                    (
                        (self.matchup_strength(unit, c.pos)
                            + if needs_ranged && stats.ranged > 0 {
                                20
                            } else {
                                0
                            })
                            * 1000
                            / (o.turns + 2),
                        std::cmp::Reverse(o.cost),
                        std::cmp::Reverse(o.item),
                    )
                });
            // Keep a troop under way with banked Production that finishes no later than the replacement (#1262).
            let keep_current = best.is_some_and(|opt| {
                d.producing.is_some_and(is_military_unit)
                    && d.production_stored > 0
                    && d.turns_to_complete.is_some_and(|t| t <= opt.turns)
            });
            if keep_current {
                continue;
            }
            if let Some(opt) = best {
                self.orders
                    .retain(|o| !matches!(o, Order::SetProduction { city, .. } if *city == c.id));
                self.orders.push(Order::SetProduction {
                    city: c.id,
                    item: opt.item,
                });
            } else if exposed_capture
                && d.producing
                    == Some(ProductionItem::Unit {
                        unit: UnitKind::Settler,
                    })
                && let Some(opt) = d
                    .options
                    .iter()
                    .filter(|o| self.gold_swap_allows(c, d, o) && self.best_wonder_site(d, o))
                    .filter(|o| {
                        !matches!(
                            o.item,
                            ProductionItem::Unit {
                                unit: UnitKind::Settler
                            }
                        ) && (matches!(
                            o.item,
                            ProductionItem::Building {
                                building: BuildingKind::Market
                            }
                        ) || o.yields.total.gold > d.yields.total.gold)
                    })
                    .min_by_key(|o| (o.turns, o.cost))
            {
                // When another troop would immediately disband, rebuild income instead
                // of finishing a civilian while the new city is exposed.
                self.orders.push(Order::SetProduction {
                    city: c.id,
                    item: opt.item,
                });
            }
        }
    }

    /// Gold a held, live treasury goal (the Swiss hoard) keeps when its points are what
    /// hold the team at its VP target. Readiness and frontline purchases stay above it
    /// (goals-3 stall: a Swiss at 10 VP bought two defenders the turn after reaching its
    /// hoard, fell to 8, and flickered between 10 and 8 for 1,000 turns); a city about to fall
    /// (`buy_emergency_defender`) still may spend it.
    pub(crate) fn live_goal_floor(&self) -> i32 {
        if !self.hoard_held() {
            return 0;
        }
        let v = self.view();
        let at_target = v
            .standings
            .iter()
            .find(|s| s.team == v.team)
            .is_some_and(|s| s.vp + 2 >= s.target);
        if !at_target {
            return 0;
        }
        legatum_core::goals::SWISS_HOARD_GOLD + (-v.economy.gold_per_turn.total).max(0)
    }

    fn buy_emergency_defender(&mut self) -> bool {
        let mut cities = self.ctx.own_cities.clone();
        cities.sort_by_key(|c| (c.hp, c.id));
        for c in cities {
            let d = c.detail.as_ref().expect("own city");
            if d.resistance > 0
                || self
                    .orders
                    .iter()
                    .any(|o| matches!(o, Order::BuyItem { city, .. } if *city == c.id))
            {
                continue;
            }
            let risk = self.defense_risk(c, None);
            let bombardment = self
                .ctx
                .threat_units
                .iter()
                .any(|u| u.ranged > 0 && u.pos.distance(c.pos) <= u.range);
            if !risk.threatened && !bombardment {
                continue;
            }
            if !risk.falls && self.military_upgrade_hold(c) {
                continue;
            }
            // Save a concrete winning cash goal through sustainable harassment, but
            // never let a lifetime purchase allowance veto saving a falling city.
            if self.saving_for_goal() && !risk.falls {
                continue;
            }
            let occupied = self
                .view()
                .units
                .iter()
                .any(|u| u.military && u.pos == c.pos);
            // A garrison cannot spare a city with HP its damage (Civ 6); relief is a unit
            // that can arrive, survive, and extend the city's survival clock.
            let relief = self.ctx.own_units.iter().any(|u| {
                u.military && self.arrives(u, c.pos) && {
                    let after = self.defense_risk(c, Some((*u).clone()));
                    (after.holds_longer_than(risk) || !after.falls) && !after.garrison_lost
                }
            });
            if !occupied && !relief {
                let upkeep = self.marginal_military_upkeep();
                let keep = (upkeep - self.view().economy.gold_per_turn.total).max(0);
                let normal_byz_era = (self.faction == Faction::Byzantium
                    && self.difficulty == AiDifficulty::Normal
                    && c.hp * 3 > data::CITY_HP)
                    .then(|| self.view().era_of(self.ctx.me));
                let mut choices: Vec<_> = d
                    .options
                    .iter()
                    .filter_map(|o| {
                        let ProductionItem::Unit { unit } = o.item else {
                            return None;
                        };
                        if !(composition::is_melee_line(unit)
                            || composition::is_ranged_line(unit)
                            || composition::is_mounted(unit))
                            || o.buy_block.is_some()
                            || normal_byz_era.is_some_and(|era| data::unit_era_tier(unit) + 1 < era)
                        {
                            return None;
                        }
                        let cost = o.buy_cost?;
                        (cost > 0 && self.gold_left - cost >= keep).then_some((cost, unit, o.item))
                    })
                    .collect();
                choices.sort();
                // Buy a garrison that survives projected attacks (or extends hold), preferring a shooter.
                let mut best = None;
                for (cost, unit, item) in choices {
                    let after =
                        self.defense_risk(c, Some(purchased_defender(self.view(), c, unit)));
                    if (after.falls && !after.holds_longer_than(risk))
                        || (after.garrison_lost && !risk.falls)
                    {
                        continue;
                    }
                    // A shooter only while the city is healthy: a badly damaged city may
                    // fall soon, and then its garrison must survive melee.
                    // A unit with both (the Keshig) is the right role either way.
                    let ranged = self
                        .view()
                        .rule_experiments
                        .unit_stats_for(self.faction, unit)
                        .ranged;
                    let legacy_key = (
                        0,
                        after.garrison_lost,
                        !composition::dual(unit, ranged)
                            && (ranged == 0) == (c.hp * 2 > data::CITY_HP),
                        cost,
                    );
                    let score = self.military_purchase_score(unit, cost, c.pos);
                    let key = if self.difficulty == AiDifficulty::Normal {
                        (0, after.garrison_lost, false, -score)
                    } else {
                        legacy_key
                    };
                    if best.is_none_or(|(k, _, _)| key < k) {
                        best = Some((key, cost, item));
                    }
                }
                if let Some((_, cost, item)) = best {
                    self.orders.push(Order::BuyItem { city: c.id, item });
                    self.gold_left -= cost;
                    if self
                        .active_defend_operation()
                        .is_some_and(|(cid, _, _)| cid == c.id)
                    {
                        self.defend_buy_cities.insert(c.id);
                    }
                    return true;
                }
            }
            // Buy ranged relief into a free spawn tile when local shooters cannot match bombardment.
            let shot = |u: &UnitView| {
                legatum_core::handicap::cut_strength(u.handicap, u.ranged) * u.hp / 100
            };
            let ranged_pressure: i32 = self
                .ctx
                .threat_units
                .iter()
                .filter(|u| u.ranged > 0 && u.pos.distance(c.pos) <= u.range + 1)
                .map(|u| shot(u))
                .sum();
            let ranged_cover: i32 = self
                .ctx
                .own_units
                .iter()
                .filter(|u| {
                    u.ranged > 0
                        && self.ctx.threat_units.iter().any(|e| {
                            e.ranged > 0
                                && e.pos.distance(c.pos) <= e.range + 1
                                && u.pos.distance(e.pos) <= u.range
                        })
                })
                .map(|u| shot(u))
                .sum();
            if ranged_pressure > ranged_cover {
                let keep = (self.marginal_military_upkeep()
                    - self.view().economy.gold_per_turn.total)
                    .max(0)
                    * 10;
                let keep = keep.max(self.live_goal_floor());
                let normal_byz_era = (self.faction == Faction::Byzantium
                    && self.difficulty == AiDifficulty::Normal)
                    .then(|| self.view().era_of(self.ctx.me));
                let shooter = d
                    .options
                    .iter()
                    .filter_map(|o| {
                        let ProductionItem::Unit { unit } = o.item else {
                            return None;
                        };
                        if !composition::is_ranged_line(unit)
                            || normal_byz_era.is_some_and(|era| data::unit_era_tier(unit) + 1 < era)
                        {
                            return None;
                        }
                        let cost = o.buy_cost?;
                        (o.buy_block.is_none() && cost > 0 && self.gold_left - cost >= keep)
                            .then_some((
                                self.military_purchase_score(unit, cost, c.pos),
                                std::cmp::Reverse(cost),
                                o.item,
                            ))
                    })
                    .max();
                if let Some((_, std::cmp::Reverse(cost), item)) = shooter {
                    self.orders.push(Order::BuyItem { city: c.id, item });
                    self.gold_left -= cost;
                    if self
                        .active_defend_operation()
                        .is_some_and(|(cid, _, _)| cid == c.id)
                    {
                        self.defend_buy_cities.insert(c.id);
                    }
                    return true;
                }
            }
        }
        false
    }

    fn buy_ready_defenders(&mut self) {
        // A forecast rescue has already had priority. Optional readiness must
        // wait until the Swiss treasury award is actually banked.
        if self.faction == Faction::Switzerland && self.goal_pending() {
            return;
        }
        let mut cities: Vec<_> = self
            .ctx
            .own_cities
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let ctx = &self.ctx;
                let threat = ctx.threat[i] - ctx.barbarian_threat[i] + ctx.raid_threat(c);
                (threat, *c)
            })
            .collect();
        cities
            .sort_by_key(|(threat, c)| (std::cmp::Reverse(*threat - self.local_defense(c)), c.id));
        for (threat, c) in cities {
            let needs_defender = threat > 0 && self.local_defense(c) < threat * 5 / 4;
            if !needs_defender
                || self
                    .orders
                    .iter()
                    .any(|o| matches!(o,Order::BuyItem {city,..} if *city==c.id))
            {
                continue;
            }
            let d = c.detail.as_ref().expect("own city");
            if d.resistance > 0 {
                continue;
            }
            if self.military_upgrade_hold(c) {
                continue;
            }
            let units = self.upkeep_unit_count();
            let planned = self.planned_military_purchases();
            let planned_upkeep =
                self.military_upkeep_at(units + planned) - self.military_upkeep_at(units);
            let keep = (self.marginal_military_upkeep() + planned_upkeep
                - self.view().economy.gold_per_turn.total)
                .max(0)
                * 10;
            let keep = keep.max(self.live_goal_floor());
            // Gene `buy_hold` 2: readiness leaves the held Gold unless an attack can arrive now.
            let keep = if self.decisions.buy_hold >= 2 && !self.defense_risk(c, None).threatened {
                keep.max(self.gold_reserve() + self.held_gold())
            } else {
                keep
            };
            let melee = self.ctx.own_units.iter().any(|u| {
                u.military
                    && u.kind != UnitKind::Scout
                    && composition::charges(u.kind)
                    && u.pos.distance(c.pos) <= 1
            });
            let shooter = self
                .ctx
                .own_units
                .iter()
                .any(|u| u.ranged > 0 && u.pos.distance(c.pos) <= 2);
            // The visible attackers determine the marginal value of a class counter.
            // Keep the ordinary strength per Gold and role scores as tie breakers.
            let counter_value = |unit| {
                self.ctx
                    .threat_units
                    .iter()
                    .filter(|e| e.military && !e.owner.is_barbarian() && e.pos.distance(c.pos) <= 3)
                    .map(|e| {
                        let bonus = legatum_core::combat::class_bonus_for_rules(
                            self.view().rule_experiments.faction_rules_off,
                            self.faction,
                            unit,
                            e.kind,
                        )
                        .1;
                        bonus * e.hp * (4 - e.pos.distance(c.pos)) / 100
                    })
                    .sum::<i32>()
            };
            let best = d
                .options
                .iter()
                .filter_map(|o| {
                    let ProductionItem::Unit { unit } = o.item else {
                        return None;
                    };
                    if !is_military_unit(o.item) || o.buy_block.is_some() {
                        return None;
                    }
                    let cost = o
                        .buy_cost
                        .filter(|cost| *cost > 0 && self.gold_left - *cost >= keep)?;
                    let stats = self
                        .view()
                        .rule_experiments
                        .unit_stats_for(self.faction, unit);
                    let role = if !melee {
                        composition::charges(unit)
                    } else {
                        !shooter && stats.ranged > 0
                    };
                    let score = self.military_purchase_score(unit, cost, c.pos);
                    let counter = counter_value(unit);
                    let (first, second, third) = if self.difficulty == AiDifficulty::Normal {
                        (score, role, counter)
                    } else {
                        (counter, role, score)
                    };
                    Some((first, second, third, std::cmp::Reverse(cost), o.item))
                })
                .max();
            if let Some((_, _, _, std::cmp::Reverse(cost), item)) = best {
                self.orders.push(Order::BuyItem { city: c.id, item });
                self.gold_left -= cost;
            }
        }
    }

    /// Normal AI: buy adjacent explored unowned strategic-resource tiles (Iron, Niter, Coal, Oil)
    /// within work radius so cities can improve them immediately instead of waiting for natural
    /// border growth. Runs inside `plan_buy` using the shared economic purchase reserve and
    /// decision-view tile quote.
    fn buy_strategic_tiles(&mut self, reserve: i32) {
        use legatum_core::resources::Resource;
        if self.no_gold() {
            return;
        }
        let v = self.view();
        let all_normal = self.difficulty == legatum_core::AiDifficulty::Normal;
        let is_normal_byz = self.faction == Faction::Byzantium
            && self.difficulty == legatum_core::AiDifficulty::Normal;
        let is_legacy_iron_buyer = self.mongol_horde()
            || is_normal_byz
            || (self.faction == Faction::Rome && self.normal_defense());
        let wanted_uses = |res: Resource| -> i32 {
            match res {
                Resource::Iron => {
                    if is_legacy_iron_buyer {
                        4
                    } else {
                        3
                    }
                }
                Resource::Niter if is_normal_byz => 4,
                Resource::Niter if all_normal => 3,
                Resource::Coal | Resource::Oil => 3,
                _ => 0,
            }
        };
        let stock = self.stock_left();
        let wants = |res: Resource| -> bool {
            SupplyKind::from_resource(res).is_some_and(|kind| {
                v.stockpiles.iter().any(|s| s.kind == kind && s.revealed)
                    && stock.uses_soon(kind) < wanted_uses(res)
            })
        };
        let want_iron = wants(Resource::Iron);
        let want_niter = (is_normal_byz || all_normal) && wants(Resource::Niter);
        let want_coal = wants(Resource::Coal);
        let want_oil = wants(Resource::Oil);
        if !want_iron && !want_niter && !want_coal && !want_oil {
            return;
        }
        let mut bought_tiles = std::collections::BTreeSet::new();
        let mut candidates: Vec<(i32, i32, legatum_core::CityId, legatum_core::Hex)> = Vec::new();
        for c in &self.ctx.own_cities {
            let d = c.detail.as_ref().expect("own city detail");
            if c.occupation_lock.is_some()
                || d.resistance > 0
                || self.military_upgrade_hold(c)
                || self.orders.iter().any(|o| {
                    matches!(
                        o,
                        Order::BuyItem { city, .. } | Order::BuyTile { city, .. } if *city == c.id
                    )
                })
            {
                continue;
            }
            for ring in 1..=capital_supply::reach_in_view(v, c) {
                for tile in c.pos.ring(ring) {
                    let Some(price) = tile_buy_quote(v, c, tile) else {
                        continue;
                    };
                    let Some(tv) = v.tile(tile) else {
                        continue;
                    };
                    if !tv.explored
                        || tv.owner.is_some()
                        || tv.terrain.is_none_or(|ter| {
                            matches!(
                                ter,
                                legatum_core::Terrain::Coast
                                    | legatum_core::Terrain::Ocean
                                    | legatum_core::Terrain::Mountains
                            )
                        })
                    {
                        continue;
                    }
                    let Some(res) = tv.resource else {
                        continue;
                    };
                    let priority = match res {
                        Resource::Iron if want_iron => 0,
                        Resource::Niter if want_niter => 1,
                        Resource::Coal if want_coal => 2,
                        Resource::Oil if want_oil => 3,
                        _ => continue,
                    };
                    let touches = tile
                        .neighbors()
                        .into_iter()
                        .any(|n| d.territory.contains(&n));
                    if touches {
                        candidates.push((priority, price, c.id, tile));
                    }
                }
            }
        }
        candidates.sort_by_key(|&(prio, price, cid, tile)| (prio, price, cid, tile));
        let mut used_cities = std::collections::BTreeSet::new();
        for (_, price, city, tile) in candidates {
            if used_cities.contains(&city) || bought_tiles.contains(&tile) {
                continue;
            }
            if self.gold_left - price < reserve {
                continue;
            }
            self.gold_left -= price;
            self.orders.push(Order::BuyTile { city, tile });
            used_cities.insert(city);
            bought_tiles.insert(tile);
        }
    }

    fn plan_buy(&mut self, tally: &mut Tally) {
        if self.campaigns.active.is_some() && self.view().economy.gold_per_turn.total < 0 {
            return;
        }
        if self.saving_wins() {
            return;
        }
        // A funded Great Work can be bought before the treasury award when
        // the purchase still leaves enough Gold to bank that award this turn.
        // Buying one can also finish the public VP race immediately.
        if self.faction == Faction::Switzerland {
            let goal = legatum_core::goals::SWISS_HOARD_GOLD;
            let work_wins = self.view().standings.iter().any(|standing| {
                standing.team == self.view().team && standing.vp + 2 >= standing.target
            });
            for city in &self.ctx.own_cities {
                let detail = city.detail.as_ref().expect("own city detail");
                if self
                    .orders
                    .iter()
                    .any(|o| matches!(o, Order::BuyItem { city: id, .. } if *id == city.id))
                {
                    continue;
                }
                if let Some(option) = detail.options.iter().find(|option| {
                    data::is_great_work_item(option.item)
                        && (work_wins || self.work_plan().is_some_and(|plan| {
                            plan.host == city.id && matches!(option.item,
                                ProductionItem::Wonder { building, .. } | ProductionItem::Building { building }
                                if building == plan.building)
                        }))
                        && option.buy_block.is_none()
                        && option.buy_cost.is_some_and(|cost| {
                            self.gold_left >= cost
                                && ((!self.goal_pending() && !self.hoard_held())
                                    || work_wins
                                    || self.gold_left - cost
                                        + self.view().economy.gold_per_turn.total.min(0)
                                        >= goal)
                        })
                }) {
                    let cost = option.buy_cost.expect("affordable quote");
                    self.gold_left -= cost;
                    self.orders.push(Order::BuyItem {
                        city: city.id,
                        item: option.item,
                    });
                    self.tag_buys("swiss_work");
                    return;
                }
            }
        }
        // Gene `decisive_buy`: a purchase whose forecast capture is worth more VP than the
        // reserve holds may spend it, whatever the plan is called.
        if let Some(item) = self.buy_decisive() {
            tally.add(item);
            self.tag_buys("decisive");
            return;
        }
        // A threatened city's unaffordable defender holds its price back; it doesn't end
        // every other purchase (playtest 8.9.17: the Swiss froze 768 Gold to 1,600 with
        // Mongol Horsemen in sight).
        let hold = match self.buy_frontline_defender(tally) {
            Frontline::Bought => {
                self.tag_buys("frontline");
                return;
            }
            Frontline::Save(gold) => gold,
            Frontline::Clear => 0,
        };
        // Gene `escort_buy`: a second troop before the first Settler meets a visible army.
        let hold = match self.second_troop_buy() {
            Some(Ok((city, item, cost))) => {
                self.gold_left -= cost;
                self.orders.push(Order::BuyItem { city, item });
                tally.add(item);
                self.tag_buys("second_troop");
                return;
            }
            Some(Err(gold)) => hold.max(gold),
            None => hold,
        };
        if self.buy_rome_melee(tally, hold) {
            self.tag_buys("rome_melee");
            return;
        }
        // Spend awarded treasury on the named Great Work route before a
        // generic upgrade uses the same city slot. A Work is rarely buyable
        // until several supporting buildings have been completed.
        if self.faction == Faction::Switzerland
            && !self.goal_pending()
            && let Some(plan) = self.work_plan()
            && plan.turns <= self.turns_remaining()
        {
            let reserve = self
                .gold_reserve()
                .max(self.frontline_upgrade_reserve())
                .max(hold);
            for &(city, building) in &plan.steps {
                let Some(detail) = self
                    .ctx
                    .own_cities
                    .iter()
                    .find(|c| c.id == city)
                    .and_then(|c| c.detail.as_ref())
                else {
                    continue;
                };
                if self
                    .orders
                    .iter()
                    .any(|o| matches!(o, Order::BuyItem { city: id, .. } if *id == city))
                {
                    continue;
                }
                if let Some((item, cost)) = detail.options.iter()
                    .filter(|o| matches!(o.item, ProductionItem::Wonder { building: b, .. } if b == building)
                        && o.turns > 1 && o.buy_block.is_none())
                    .filter_map(|o| o.buy_cost.map(|cost| (o, cost)))
                    .filter(|(_, cost)| self.gold_left - *cost >= reserve)
                    .min_by_key(|(o, _)| self.wonder_site_rank(o))
                    .map(|(o, cost)| (o.item, cost)) {
                    self.gold_left -= cost;
                    self.orders.push(Order::BuyItem { city, item });
                    self.tag_buys("work_plan");
                    return;
                }
            }
        }
        // Gene `buy_hold`: routine purchases leave the Gold the spike and emergencies want.
        let held = self.held_gold();
        let reserve = self
            .gold_reserve()
            .max(self.frontline_upgrade_reserve())
            .max(hold)
            .max(self.gold_reserve() + held);
        // Normal AI: buy an adjacent revealed strategic-resource tile (Iron, Niter, Coal, Oil)
        // within work radius using the shared economic purchase reserve and decision-view quote.
        if self.difficulty == legatum_core::AiDifficulty::Normal {
            self.buy_strategic_tiles(reserve);
        }
        let mut bought_any = false;
        let max_buys = self.ctx.own_cities.len();
        for _ in 0..max_buys {
            let mut best: Option<(
                i32,
                std::cmp::Reverse<i32>,
                std::cmp::Reverse<legatum_core::CityId>,
                ProductionItem,
            )> = None;
            for (ci, c) in self.ctx.own_cities.iter().enumerate() {
                let d = c.detail.as_ref().expect("own city detail");
                if d.resistance > 0 || self.orders.iter().any(|o| {
                    matches!(
                        o,
                        Order::BuyItem { city, .. } | Order::BuyTile { city, .. } if *city == c.id
                    )
                }) {
                    continue;
                }
                for opt in &d.options {
                    // Emergency military and scoring purchases have their own forecast gate.
                    // Natural production supplies ordinary reinforcements.
                    if matches!(opt.item, ProductionItem::Unit { unit } if unit != UnitKind::Settler)
                        || opt.turns <= 1
                        || legatum_core::data::is_great_work_item(opt.item)
                        || (matches!(
                            opt.item,
                            ProductionItem::Building {
                                building: BuildingKind::YamRelayStation
                                    | BuildingKind::ImperialDiwan,
                            }
                        ) && self
                            .orders
                            .iter()
                            .any(|o| matches!(o, Order::BuyItem { item, .. } if *item == opt.item)))
                        || opt.buy_block.is_some()
                        || !self.best_wonder_site(d, opt)
                    {
                        continue;
                    }
                    // A final Market's savings must not freeze a young colony's growth.
                    // Food buildings add population, and a claimed tile per growth; they still pay
                    // the normal reserve and any pending frontline upgrade.
                    let purchase_reserve = if matches!(
                        opt.item,
                        ProductionItem::Building {
                            building: BuildingKind::Granary | BuildingKind::RiceStorehouse,
                        }
                    ) {
                        self.ordinary_gold_reserve()
                            .max(self.frontline_upgrade_reserve())
                            .max(hold)
                            .max(self.ordinary_gold_reserve() + held)
                    } else {
                        reserve
                    };
                    let Some(cost) = opt.buy_cost.filter(|cost| *cost > 0) else {
                        continue;
                    };
                    let value = self.item_value(ci, c, opt, tally);
                    if value <= self.decisions.purchase_min_value {
                        continue;
                    }
                    if self.gold_left - cost < purchase_reserve {
                        continue;
                    }
                    let candidate = (
                        value * 1000 / cost,
                        std::cmp::Reverse(cost),
                        std::cmp::Reverse(c.id),
                        opt.item,
                    );
                    if best.is_none_or(|best| candidate > best) {
                        best = Some(candidate);
                    }
                }
            }
            if let Some((_, std::cmp::Reverse(cost), std::cmp::Reverse(city), item)) = best {
                self.gold_left -= cost;
                self.orders.push(Order::BuyItem { city, item });
                tally.add(item);
                bought_any = true;
            } else {
                break;
            }
        }
        if !bought_any {
            self.buy_surplus_army(tally, reserve);
            self.tag_buys("surplus_army");
        }
    }

    /// Normal Rome cannot buy Settlers: spend early/mid Gold buying melee soldiers (future
    /// founders and conquerors) while below 6 cities through turn 90.
    fn buy_rome_melee(&mut self, tally: &mut Tally, hold: i32) -> bool {
        let eligible = matches!(self.faction, Faction::Rome | Faction::Sparta);
        if !eligible
            || !self.normal_defense()
            || self.view().turn > 90
            || self.ctx.own_cities.len() >= 7
        {
            return false;
        }
        let melee_count = self
            .ctx
            .own_units
            .iter()
            .filter(|u| {
                data::unit_class(u.kind) == Some(legatum_core::UnitClass::Melee)
                    && u.occupation_lock.is_none()
            })
            .count() as i32;
        let target = if self.view().turn <= 40 {
            5
        } else {
            (self.ctx.own_cities.len() as i32 + 3).min(8)
        };
        if melee_count >= target {
            return false;
        }
        let early_push = self.ctx.own_cities.len() < 4
            && self.view().turn <= 70
            && self.planned_net_gold(1) >= -4
            && self.planned_runway(1) != Some(0);
        let floor = hold.max(if self.view().turn <= 40 { 0 } else { 20 });
        let mut best: Option<(i32, legatum_core::CityId, ProductionItem, i32)> = None;
        for (ci, city) in self.ctx.own_cities.iter().enumerate() {
            if self
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { city: id, .. } if *id == city.id))
            {
                continue;
            }
            let Some(detail) = city.detail.as_ref() else {
                continue;
            };
            for opt in &detail.options {
                let ProductionItem::Unit { unit } = opt.item else {
                    continue;
                };
                if data::unit_class(unit) != Some(legatum_core::UnitClass::Melee)
                    || opt.buy_block.is_some()
                    || opt.resource_blocker.is_some()
                    || (self.troop_unfunded(ci, city, unit) && !early_push)
                {
                    continue;
                }
                let Some(cost) = opt.buy_cost else {
                    continue;
                };
                let can_afford = if early_push {
                    self.gold_left - cost >= floor
                } else {
                    self.gold_left - cost >= floor && self.affordable_beyond_runway(cost)
                };
                if !can_afford {
                    continue;
                }
                let strength = data::unit_stats_for(Faction::Rome, unit).strength;
                let score = strength * 10
                    + if unit == UnitKind::Phalangite { 60 } else { 0 }
                    + if city.is_capital { 10 } else { 0 };
                if best.is_none_or(|(s, _, _, _)| score > s) {
                    best = Some((score, city.id, opt.item, cost));
                }
            }
        }
        if let Some((_, city, item, cost)) = best {
            self.gold_left -= cost;
            self.orders.push(Order::BuyItem { city, item });
            tally.add(item);
            return true;
        }
        false
    }

    /// Nothing worth building can be bought: a treasury left idle wins nothing. Turn a
    /// real surplus into army (defense and title strength) while upkeep stays covered.
    fn buy_surplus_army(&mut self, tally: &mut Tally, reserve: i32) {
        // Surplus is routine spending: never on top of this turn's emergency purchase.
        if self
            .orders
            .iter()
            .any(|o| matches!(o, Order::BuyItem { item, .. } if is_military_unit(*item)))
        {
            return;
        }
        let baseline_units = self.upkeep_unit_count() + self.planned_military_purchases();
        let baseline_upkeep = self.military_upkeep_at(baseline_units);
        let max_buys = self.ctx.own_cities.len();
        for _ in 0..max_buys {
            // Each further 400 Gold of idle treasury funds one more unit beyond the
            // routine army: strength wins the Army title and breaks late stalemates.
            let cap = self.desired_army() + 2 + (self.gold_left - reserve).max(0) / 400;
            if tally.army >= cap {
                break;
            }
            // The added upkeep must stay payable for 60 Standard turns from income or treasury.
            let next_units = self.upkeep_unit_count() + self.planned_military_purchases() + 1;
            let added_upkeep = self.military_upkeep_at(next_units) - baseline_upkeep;
            let deficit = (added_upkeep - self.view().economy.gold_per_turn.total).max(0);
            let buy_reserve = reserve + deficit * self.decisions.surplus_upkeep_turns;
            let mut best: Option<(
                i32,
                i32,
                std::cmp::Reverse<i32>,
                legatum_core::CityId,
                ProductionItem,
            )> = None;
            for (ci, c) in self.ctx.own_cities.iter().enumerate() {
                let d = c.detail.as_ref().expect("own city detail");
                if d.resistance > 0
                    || self.military_upgrade_hold(c)
                    || self.orders.iter().any(|o| {
                        matches!(
                            o,
                            Order::BuyItem { city, .. } | Order::BuyTile { city, .. } if *city == c.id
                        )
                    })
                {
                    continue;
                }
                let exposed = self.exposed_city(c) || self.ctx.threat[ci] > 0;
                for o in &d.options {
                    let ProductionItem::Unit { unit } = o.item else {
                        continue;
                    };
                    if !is_military_unit(o.item)
                        || o.buy_block.is_some()
                        || (self.difficulty == AiDifficulty::Normal
                            && self.faction != Faction::Byzantium
                            && data::unit_era_tier(unit) + 1 < self.view().era_of(self.ctx.me))
                        || (self.faction == Faction::Russia
                            && self.difficulty == AiDifficulty::Normal
                            && o.consumes_population
                            && !exposed
                            && c.population <= 3 + o.units)
                    {
                        continue;
                    }
                    if self.materials_refuse(unit, &self.orders)
                        || (self.difficulty == AiDifficulty::Normal
                            && composition::is_combat(unit)
                            && self
                                .purchase_generation(c, unit)
                                .is_some_and(|better| self.materials_refuse(better, &self.orders)))
                    {
                        continue;
                    }
                    let Some(cost) = o.buy_cost.filter(|c| *c > 0) else {
                        continue;
                    };
                    // Keep enough for the reserve plus a second purchase: this is surplus only.
                    if self.gold_left - cost * self.decisions.surplus_purchase_percent / 100
                        < buy_reserve
                    {
                        continue;
                    }
                    let value = self.military_purchase_score(unit, cost, c.pos)
                        + if self.mongol_horde()
                            && composition::is_mounted(unit)
                            && self.best_mounted_option(c) == Some(unit)
                        {
                            1000
                        } else {
                            0
                        }
                        + if exposed { 50 } else { 0 };
                    let key = (0, value, std::cmp::Reverse(cost), c.id, o.item);
                    if best.is_none_or(|b| key > b) {
                        best = Some(key);
                    }
                }
            }
            if let Some((_, _, std::cmp::Reverse(cost), city, item)) = best {
                self.gold_left -= cost;
                self.orders.push(Order::BuyItem { city, item });
                tally.add(item);
            } else {
                break;
            }
        }
    }

    /// Visible enemy military within five tiles of a city held by fewer than two units, or
    /// by less power than the visible force: buy a defender there before any optional
    /// building, and otherwise keep the gold for one (`Frontline::Save`: later purchases leave
    /// its price, they don't stop). The emergency purchase only fires once a capture is
    /// forecast, by which time one bought unit is often too late.
    fn buy_frontline_defender(&mut self, tally: &mut Tally) -> Frontline {
        // The cheapest defender a threatened city could buy, plus the reserve it must leave.
        let mut save: Option<i32> = None;
        for c in self.ctx.own_cities.clone() {
            let d = c.detail.as_ref().expect("own city detail");
            let radius = self.decisions.frontline_purchase_radius;
            // Scouts cannot take a garrisoned city; they do not warrant a purchase.
            let approaching = |e: &legatum_core::view::UnitView| {
                e.military
                    && e.kind != UnitKind::Scout
                    && e.pos.distance(c.pos) <= radius
                    && self.ctx.enemy_reachable(e, c.pos)
            };
            let near_enemy = self.ctx.threat_units.iter().any(|e| approaching(e));
            let held = self
                .ctx
                .own_units
                .iter()
                .filter(|u| u.military && u.kind != UnitKind::Scout && u.pos.distance(c.pos) <= 2)
                .count();
            let outmatched = {
                let enemy: i32 = self
                    .ctx
                    .threat_units
                    .iter()
                    .filter(|e| approaching(e))
                    .map(|e| crate::analysis::threat_power(self.view(), e))
                    .sum();
                enemy > self.local_defense(c)
            };
            if !near_enemy || (held >= 2 && !outmatched) || d.resistance > 0 {
                continue;
            }
            if self.military_upgrade_hold(c) {
                continue;
            }
            // A city that already has this turn's purchase (door defense, a rescue) has its
            // defender; it holds nothing back.
            if self
                .orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { city, .. } if *city == c.id))
            {
                continue;
            }
            // A Mongol horde near an enemy spends held Gold down to solvency and live goals (while
            // still respecting a saved cash goal unless falling); preemptive buys keep the usual
            // reserve and held Gold.
            let keep = if self.mongol_horde()
                && near_enemy
                && !(self.saving_for_goal() && !self.hoard_spent_at_war())
            {
                ((self.marginal_military_upkeep() - self.view().economy.gold_per_turn.total).max(0)
                    * 10)
                    .max(self.door_gold_floor())
            } else {
                let keep = ((self.marginal_military_upkeep()
                    - self.view().economy.gold_per_turn.total)
                    .max(0)
                    * 10)
                    .max(self.gold_reserve())
                    .max(self.live_goal_floor());
                if self.decisions.buy_hold >= 2 && !self.defense_risk(c, None).threatened {
                    keep.max(self.gold_reserve() + self.held_gold())
                } else {
                    keep
                }
            };
            // Military units this city could buy once the Gold is there: unblocked, or blocked
            // only by the treasury.
            // (unit, quote, item, buyable now)
            let quotes: Vec<(UnitKind, i32, ProductionItem, bool)> = d
                .options
                .iter()
                .filter_map(|o| {
                    let ProductionItem::Unit { unit } = o.item else {
                        return None;
                    };
                    if !is_military_unit(o.item)
                        || (self.difficulty == AiDifficulty::Normal
                            && self.faction != Faction::Byzantium
                            && data::unit_era_tier(unit) + 1 < self.view().era_of(self.ctx.me))
                        || o.buy_block.is_some_and(|b| {
                            !matches!(b, legatum_core::economy::BuyBlock::NotEnoughGold)
                        })
                    {
                        return None;
                    }
                    let cost = o.buy_cost.filter(|c| *c > 0)?;
                    Some((unit, cost, o.item, o.buy_block.is_none()))
                })
                .collect();
            let best = quotes
                .iter()
                .filter(|&&(_, cost, _, now)| now && self.gold_left - cost >= keep)
                .map(|&(unit, cost, item, _)| {
                    (
                        self.military_purchase_score(unit, cost, c.pos),
                        std::cmp::Reverse(cost),
                        item,
                    )
                })
                .max();
            if let Some((_, std::cmp::Reverse(cost), item)) = best {
                self.gold_left -= cost;
                self.orders.push(Order::BuyItem { city: c.id, item });
                tally.add(item);
                return Frontline::Bought;
            }
            if let Some(cheapest) = quotes.iter().map(|q| q.1).min() {
                save = Some(save.map_or(keep + cheapest, |s| s.min(keep + cheapest)));
            }
        }
        save.map_or(Frontline::Clear, Frontline::Save)
    }
}

/// What the frontline check (`buy_frontline_defender`) decided for this turn's purchases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frontline {
    /// It bought a defender: this turn's routine purchases stop.
    Bought,
    /// A threatened city can't yet afford its defender: later purchases leave this much Gold
    /// (the reserve plus the cheapest such defender), so the treasury still saves for it.
    Save(i32),
    /// No threatened city wants a purchase it can make.
    Clear,
}

#[cfg(test)]
mod bombardment_purchase_tests {
    use super::*;
    use crate::{
        Knobs,
        fixture::{ENEMY, ME, ViewBuilder, stockpile},
    };
    use legatum_core::Hex;

    #[test]
    fn gunpowder_prioritizes_one_works_then_expands_only_with_demand() {
        use legatum_core::industry::IndustryView;
        let mut v = ViewBuilder::new(30, 20)
            .known_techs(&[
                legatum_core::TechId::Machinery,
                legatum_core::TechId::Gunpowder,
            ])
            .city(1, ME, Hex::new(5, 5), 5)
            .city(2, ME, Hex::new(12, 5), 5)
            .build();
        v.rule_experiments.industry = true;
        v.industry = Some(IndustryView::default());
        let stocks = |munitions| {
            vec![
                stockpile(SupplyKind::Munitions, munitions, 0),
                stockpile(SupplyKind::Niter, 30, 0),
                stockpile(SupplyKind::Iron, 30, 0),
            ]
            .into()
        };
        v.stockpiles = stocks(0);
        let value = |view: &PlayerView, orders| {
            let mut p = Planner::new(view, Knobs::for_faction(Faction::India), Faction::India, 1);
            p.orders = orders;
            p.converter_value(&view.cities[0], false, false, BuildingKind::MunitionsWorks)
        };
        let first = value(&v, vec![]);
        assert!(first > 0);
        let start = Order::SetProduction {
            city: CityId(2),
            item: ProductionItem::Building {
                building: BuildingKind::MunitionsWorks,
            },
        };
        assert!(value(&v, vec![start]) < first);
        v.industry.as_mut().unwrap().munitions_cities = vec![CityId(2)];
        let second = value(&v, vec![]);
        assert!(second > 0 && second < first);
        v.stockpiles = stocks(40);
        assert_eq!(value(&v, vec![]), 0, "a use for each city is in stock");
        v.stockpiles = stocks(0);
        v.stockpiles[1].held = 5;
        assert_eq!(value(&v, vec![]), 0, "the first uses all the Niter");
    }

    #[test]
    fn a_second_chip_fab_waits_until_microchips_run_short() {
        let mut v = ViewBuilder::new(30, 20)
            .known_techs(&[legatum_core::TechId::Semiconductors])
            .city(1, ME, Hex::new(5, 5), 8)
            .build();
        v.rule_experiments.industry = true;
        v.industry = Some(legatum_core::industry::IndustryView {
            factory_cities: vec![CityId(1)],
            ..Default::default()
        });
        let value = |view: &PlayerView| {
            let p = Planner::new(view, Knobs::for_faction(Faction::India), Faction::India, 1);
            p.converter_value(&view.cities[0], false, false, BuildingKind::ChipFab)
        };
        v.stockpiles = vec![
            stockpile(SupplyKind::Microchips, 0, 0),
            stockpile(SupplyKind::Silicon, 30, 0),
            stockpile(SupplyKind::Machines, 30, 0),
        ]
        .into();
        let first = value(&v);
        assert!(first > 0);
        v.industry.as_mut().unwrap().chip_fab_cities.push(CityId(2));
        assert!((1..first).contains(&value(&v)));
        v.stockpiles[0].held = 30;
        assert_eq!(value(&v), 0);
    }

    #[test]
    fn roadworks_value_prioritizes_warlike_factions_and_a_campaign_target_link() {
        use crate::campaign::Campaign;
        use legatum_core::{CityId, UnitId};

        let view = ViewBuilder::new(30, 20)
            .city(1, ME, Hex::new(5, 5), 3)
            .city(2, ENEMY, Hex::new(13, 5), 3)
            .build();
        let own_city = &view.cities[0];
        let mut sparta = Planner::new(
            &view,
            Knobs::for_faction(Faction::Sparta),
            Faction::Sparta,
            1,
        );
        let sparta_value = sparta.roadworks_value(own_city);
        let peaceful = Planner::new(
            &view,
            Knobs::for_faction(Faction::Byzantium),
            Faction::Byzantium,
            1,
        );
        assert!(sparta_value > peaceful.roadworks_value(own_city));

        sparta.campaigns.active = Some(Campaign {
            target: CityId(2),
            start_turn: 1,
            committed: vec![UnitId(1)],
            deadline: None,
            expected_value: 0,
            target_was_unwalled: true,
            target_owner: None,
        });
        assert!(sparta.roadworks_value(own_city) >= sparta_value + 300);
    }

    #[test]
    fn roadworks_value_counts_the_mongol_cities_the_silk_road_does_not_pay_yet() {
        let mut view = ViewBuilder::new(30, 20)
            .faction(Faction::Mongols)
            .city(1, ME, Hex::new(5, 5), 3)
            .city(2, ME, Hex::new(11, 5), 3)
            .city(3, ME, Hex::new(5, 11), 3)
            .build();
        let value = |view: &PlayerView| {
            let knobs = Knobs::for_faction(Faction::Mongols);
            Planner::new(view, knobs, Faction::Mongols, 1).roadworks_value(&view.cities[0])
        };
        let none_paid = value(&view);
        view.cities[1].detail.as_mut().unwrap().silk_road = true;
        assert_eq!(value(&view), none_paid - 30);
        for city in &mut view.cities {
            city.detail.as_mut().unwrap().silk_road = true;
        }
        assert_eq!(value(&view), none_paid - 90);
        for city in &mut view.cities {
            city.detail.as_mut().unwrap().silk_road = false;
        }
        view.cities[1].occupied_from = Some(ENEMY);
        assert_eq!(value(&view), none_paid - 30);
        view.cities[2].occupied_from = Some(ENEMY);
        assert_eq!(value(&view), none_paid - 90);
    }

    #[test]
    fn switzerland_buy_the_next_work_prerequisite_after_banking_the_goal() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::Switzerland)
            .known_techs(&legatum_core::TechId::ALL)
            .gold(300)
            .city(1, ME, Hex::from_offset(5, 5), 8)
            .build();
        crate::fixture::begin_wonder(&mut view, CityId(1));
        view.turn = 70;
        view.turn_limit = None;
        view.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .retain(|option| !legatum_core::data::is_great_work_item(option.item));
        let initial = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        let (city, building) = initial.work_plan().unwrap().steps[0];
        let item = ProductionItem::Building { building };
        let detail = view.cities[0].detail.as_mut().unwrap();
        detail.options.retain(|option| option.item == item);
        detail.options[0].buy_cost = Some(100);
        detail.options[0].turns = 8;

        let mut planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        let mut tally = Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        planner.plan_buy(&mut tally);
        assert!(planner.orders.contains(&Order::BuyItem { city, item }));
        assert_eq!(planner.gold_left, 200);
    }

    #[test]
    fn readiness_funds_two_fronts_once_each_without_overspending_or_replacing_builds() {
        let mut view = ViewBuilder::new(36, 20)
            .city(1, ME, Hex::new(6, 6), 3)
            .city(2, ME, Hex::new(16, 6), 3)
            .unit(50, ENEMY, UnitKind::Spearman, Hex::new(10, 6))
            .unit(51, ENEMY, UnitKind::Spearman, Hex::new(20, 6))
            .build();
        for c in &mut view.cities {
            let d = c.detail.as_mut().unwrap();
            d.producing = Some(ProductionItem::Building {
                building: BuildingKind::Market,
            });
            d.options.retain(|o| {
                o.item
                    == (ProductionItem::Unit {
                        unit: UnitKind::Spearman,
                    })
            });
            d.options[0].buy_cost = Some(100);
        }
        for (gold, expected) in [(150, 1), (250, 2)] {
            view.economy.gold = gold;
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                7,
            );
            // Readiness funding itself; gene buy_hold 2+ (default 3) holds Gold from it and has its own tests.
            p.decisions.buy_hold = 0;
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.prepare_normal_defense();
            p.buy_ready_defenders();
            p.buy_ready_defenders();
            assert_eq!(p.orders.len(), expected);
            assert!(p.orders.iter().all(|o| matches!(o, Order::BuyItem { .. })));
            assert_eq!(p.gold_left, gold - 100 * expected as i32);
        }
        view.players[0].faction_goal_done = false;
        view.economy.gold = 250;
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p.prepare_normal_defense();
        p.buy_ready_defenders();
        assert!(
            p.orders.is_empty(),
            "optional readiness must bank the treasury goal first"
        );
    }

    #[test]
    fn normal_germany_prices_production_building_food_and_protects_small_cities() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::Germany)
            .city(1, ME, Hex::new(5, 5), 1)
            .build();
        let mut option = view.cities[0].detail.as_ref().unwrap().options[0].clone();
        option.item = ProductionItem::Building {
            building: BuildingKind::Workshop,
        };
        option.yields.total.food = 4;
        let mut planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            7,
        );
        planner.difficulty = legatum_core::AiDifficulty::Normal;
        let scarce = planner.german_industry_food_cost(&view.cities[0], &option);
        option.yields.total.food = 12;
        assert_eq!(
            scarce,
            2 * planner.german_industry_food_cost(&view.cities[0], &option)
        );
        option.yields.total.food = 2;
        assert_eq!(
            planner.german_industry_food_cost(&view.cities[0], &option),
            10_000
        );
        planner.difficulty = legatum_core::AiDifficulty::Easy;
        assert_eq!(
            planner.german_industry_food_cost(&view.cities[0], &option),
            0
        );
        option.item = ProductionItem::Building {
            building: BuildingKind::Forge,
        };
        assert_eq!(
            planner.legacy_foundry_food_cost(BuildingKind::Forge),
            2 * (100 + planner.knobs.expansion * 2)
        );
        view.rule_experiments
            .faction_rules_off
            .insert(legatum_core::experiments::FactionRule::GermanyIndustryFood);
        let planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            7,
        );
        assert_eq!(
            planner.german_industry_food_cost(&view.cities[0], &option),
            0
        );
        assert_eq!(planner.legacy_foundry_food_cost(BuildingKind::Forge), 0);
    }

    #[test]
    fn damaged_neighbouring_capture_triggers_emergency_production() {
        let mut view = ViewBuilder::new(30, 18)
            .city(1, ME, Hex::new(5, 5), 3)
            .city(2, ME, Hex::new(12, 5), 2)
            .gold(0)
            .build();
        let d = view.cities[0].detail.as_mut().unwrap();
        d.producing = Some(ProductionItem::Building {
            building: BuildingKind::Granary,
        });
        d.turns_to_complete = Some(10);
        view.cities[1].hp = 0;
        view.cities[1].detail.as_mut().unwrap().resistance = 3;
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            7,
        );
        p.difficulty = legatum_core::AiDifficulty::Normal;
        p.plan_emergency_production();
        assert!(p.orders.iter().any(|o| {
            matches!(o, Order::SetProduction { city, item }
            if city.0 == 1 && is_military_unit(*item))
        }));
    }

    #[test]
    fn falling_city_finishes_a_troop_due_next_turn_but_not_a_civilian() {
        // #1262 (recorded Celtic capital, T24): a city forecast to fall swapped a Spearman one
        // turn from done for an Archer, the threat pass swapped back, and nothing finished.
        let home = Hex::new(8, 8);
        let run = |item: ProductionItem| {
            let mut view = ViewBuilder::new(24, 16)
                .city(1, ME, home, 4)
                .city(2, ME, Hex::new(20, 3), 2)
                .gold(0)
                .unit(50, ENEMY, UnitKind::Archer, Hex::new(10, 8))
                .unit(51, ENEMY, UnitKind::Archer, Hex::new(8, 10))
                .unit(52, ENEMY, UnitKind::Spearman, Hex::new(9, 8))
                .unit(53, ENEMY, UnitKind::Spearman, Hex::new(8, 9))
                .build();
            view.cities[0].hp = 40;
            let d = view.cities[0].detail.as_mut().unwrap();
            d.producing = Some(item);
            d.turns_to_complete = Some(1);
            let mut p = Planner::new(&view, Knobs::for_faction(Faction::Celts), Faction::Celts, 7);
            p.difficulty = AiDifficulty::Normal;
            assert!(
                p.defense_risk(&view.cities[0], None).falls,
                "forecast to fall"
            );
            p.plan_emergency_production();
            p.orders
                .iter()
                .any(|o| matches!(o, Order::SetProduction { city, .. } if city.0 == 1))
        };
        let spear = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        assert!(
            !run(spear),
            "the Spearman due next turn is finished, not swapped for an Archer"
        );
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        assert!(
            run(settler),
            "a civilian due next turn still yields to a defender"
        );
    }

    #[test]
    fn falling_city_keeps_a_part_built_troop_that_beats_the_swap() {
        // #1262 (recorded Indian capital Lahore, T21): a Spearman at 38 of 80 was swapped for a
        // slower Archer, then swapped back; banked Production stays with its item, so neither
        // finished before the capture. A fresh Spearman with nothing banked still yields.
        let home = Hex::new(8, 8);
        let spear = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let run = |stored: i32| {
            let mut view = ViewBuilder::new(24, 16)
                .city(1, ME, home, 4)
                .city(2, ME, Hex::new(20, 3), 2)
                .gold(0)
                .unit(50, ENEMY, UnitKind::Archer, Hex::new(10, 8))
                .unit(51, ENEMY, UnitKind::Archer, Hex::new(8, 10))
                .unit(52, ENEMY, UnitKind::Spearman, Hex::new(9, 8))
                .unit(53, ENEMY, UnitKind::Spearman, Hex::new(8, 9))
                .build();
            view.cities[0].hp = 40;
            let d = view.cities[0].detail.as_mut().unwrap();
            let archer_turns = d
                .options
                .iter()
                .filter(|o| is_military_unit(o.item) && o.turns > 0)
                .map(|o| o.turns)
                .min()
                .unwrap();
            assert!(archer_turns >= 2, "every replacement takes 2 turns or more");
            d.producing = Some(spear);
            d.production_stored = stored;
            d.turns_to_complete = Some(2);
            let mut p = Planner::new(&view, Knobs::for_faction(Faction::Celts), Faction::Celts, 7);
            p.difficulty = AiDifficulty::Normal;
            p.plan_emergency_production();
            p.orders
                .iter()
                .any(|o| matches!(o, Order::SetProduction { city, .. } if city.0 == 1))
        };
        assert!(!run(38), "the part-built Spearman is finished");
        assert!(run(0), "a fresh Spearman still yields to a shooter");
    }

    #[test]
    fn emergency_pass_answers_a_standing_shooter_want() {
        let home = Hex::new(8, 8);
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        let build = |enemies: &[(u32, UnitKind, Hex)]| {
            let mut b = ViewBuilder::new(24, 16)
                .city(1, ME, home, 2)
                .city(2, ME, Hex::new(20, 3), 2)
                .gold(0)
                .unit(1, ME, UnitKind::Spearman, home);
            for (id, kind, at) in enemies {
                b = b.unit(*id, ENEMY, *kind, *at);
            }
            let mut view = b.build();
            let d = view.cities[0].detail.as_mut().unwrap();
            d.producing = Some(granary);
            d.turns_to_complete = Some(10);
            view
        };
        let fires = |view: &legatum_core::PlayerView| {
            let mut p = Planner::new(
                view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                7,
            );
            p.decisions.production_threat_agreement = 0;
            p.plan_emergency_production();
            p.orders
                .iter()
                .any(|o| matches!(o, Order::SetProduction { item, .. } if is_military_unit(*item)))
        };
        let standing = build(&[(50, UnitKind::Spearman, Hex::new(11, 8))]);
        assert!(fires(&standing), "the standing want interrupts");
        let bombarded = build(&[(50, UnitKind::Archer, Hex::new(10, 8))]);
        assert!(fires(&bombarded), "bombardment interrupts");
    }

    #[test]
    fn walled_city_shooter_need_does_not_flip_back_to_spearman() {
        // India capital, Rome 8.9.71 T27: a Spearman garrison, no shooter and
        // six visible Spearmen three hexes out. Reprice only the production
        // choice; the siege matchup and door-production gene are explicit.
        let home = Hex::new(8, 8);
        let spear = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let archer = ProductionItem::Unit {
            unit: UnitKind::Archer,
        };
        let mut view = ViewBuilder::new(24, 18)
            .faction(Faction::India)
            .city(1, ME, home, 3)
            .walled(1)
            .city(2, ME, Hex::new(20, 5), 2)
            .unit(1, ME, UnitKind::Spearman, home)
            .unit(50, ENEMY, UnitKind::Spearman, Hex::new(11, 8))
            .unit(51, ENEMY, UnitKind::Spearman, Hex::new(8, 11))
            .unit(52, ENEMY, UnitKind::Spearman, Hex::new(11, 7))
            .unit(53, ENEMY, UnitKind::Spearman, Hex::new(10, 9))
            .unit(54, ENEMY, UnitKind::Spearman, Hex::new(7, 11))
            .unit(55, ENEMY, UnitKind::Spearman, Hex::new(9, 10))
            .build();
        view.turn = 27;
        let d = view.cities[0].detail.as_mut().unwrap();
        d.producing = Some(archer);
        d.turns_to_complete = Some(8);
        d.options.retain(|o| o.item == spear || o.item == archer);
        let tally = Tally {
            army: 3,
            rangers: 2,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        let pick = |view: &legatum_core::PlayerView, gene| {
            let mut p = Planner::new(view, Knobs::for_faction(Faction::India), Faction::India, 7);
            p.difficulty = AiDifficulty::Normal;
            p.decisions.production_threat_agreement = gene;
            p.decisions.army_door_production = 0;
            p.choose_item(0, &view.cities[0], &tally)
        };
        let mut before_emergency = view.clone();
        before_emergency.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .producing = Some(spear);
        let mut p = Planner::new(
            &before_emergency,
            Knobs::for_faction(Faction::India),
            Faction::India,
            7,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions.production_threat_agreement = 0;
        p.decisions.army_door_production = 0;
        p.plan_emergency_production();
        assert!(
            p.orders.contains(&Order::SetProduction {
                city: before_emergency.cities[0].id,
                item: archer,
            }),
            "old emergency pass starts the Archer"
        );
        assert_eq!(
            pick(&view, 0),
            Some(spear),
            "old routine pass undoes the Archer"
        );
        assert_eq!(
            pick(&view, 1),
            Some(archer),
            "routine keeps the useful shooter"
        );
    }

    #[test]
    fn visible_threat_approach_does_not_resume_mongol_settler() {
        // Rome 8.9.67 T42–T44: the threat pass started an Archer in an open
        // Mongol city, then routine resumed a Settler although the human army
        // was visible at the border. The threat model can read this before war.
        let home = Hex::new(8, 8);
        let ranger = ProductionItem::Unit {
            unit: UnitKind::Archer,
        };
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let mut view = ViewBuilder::new(24, 18)
            .faction(Faction::Mongols)
            .city(1, ME, home, 4)
            .city(2, ENEMY, Hex::new(12, 8), 2)
            .unit(1, ME, UnitKind::Spearman, home)
            .unit(50, ENEMY, UnitKind::Spearman, Hex::new(11, 8))
            .unit(51, ENEMY, UnitKind::Spearman, Hex::new(12, 7))
            .build();
        view.turn = 43;
        view.diplomacy.legacy = false;
        let d = view.cities[0].detail.as_mut().unwrap();
        d.producing = Some(ranger);
        d.turns_to_complete = Some(6);
        d.options.retain(|o| o.item == settler || o.item == ranger);
        let mut model = crate::opponents::OpponentAssessments::default();
        let record = model.threats.records.entry(ENEMY).or_default();
        record.captures = vec![35, 37, 39, 41];
        record.eliminations = vec![legatum_core::PlayerId(3)];
        model.update(&view);
        let tally = Tally {
            army: 3,
            rangers: 1,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 1,
        };
        let pick = |gene| {
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Mongols),
                Faction::Mongols,
                7,
            );
            p.difficulty = AiDifficulty::Normal;
            p.opponents = Some(&model);
            p.decisions.production_threat_agreement = gene;
            p.decisions.army_door_production = 0;
            assert!(p.threat_exposure(&view.cities[0]) > 0);
            p.choose_item(0, &view.cities[0], &tally)
        };
        assert_eq!(pick(0), Some(settler));
        assert_eq!(pick(1), Some(ranger));
    }

    #[test]
    fn choosing_counts_the_active_builds_stored_production() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .known_techs(&legatum_core::TechId::ALL)
            .city(1, ME, Hex::new(4, 4), 3)
            .city(2, ME, Hex::new(12, 4), 3)
            .build();
        view.turn = 30;
        let tally = Tally {
            army: 1,
            rangers: 0,
            scouts: 1,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let ranger = ProductionItem::Unit {
            unit: UnitKind::Archer,
        };
        let pick = |view: &legatum_core::PlayerView| {
            let mut p = Planner::new(view, Knobs::for_faction(Faction::India), Faction::India, 7);
            p.difficulty = legatum_core::AiDifficulty::Normal;
            // Every tech is known, so the era floor would refuse both Era I options;
            // this test is about stored Production, not that floor.
            p.decisions.modern_army = 0;
            p.choose_item_inner(1, &view.cities[1], &tally)
        };
        let mut view = view;
        view.cities[1]
            .detail
            .as_mut()
            .unwrap()
            .options
            .retain(|o| o.item == spearman || o.item == ranger);
        let first = pick(&view).expect("a pick");
        let other = if first == spearman { ranger } else { spearman };
        let mut under_way = view.clone();
        let d = under_way.cities[1].detail.as_mut().unwrap();
        d.producing = Some(other);
        for o in &mut d.options {
            if o.item == other {
                o.production_stored = o.cost - 1;
                o.production_banked = 0;
            }
        }
        assert_eq!(
            pick(&under_way),
            Some(other),
            "the item under way keeps its stored share"
        );
    }

    #[test]
    fn ranged_relief_compares_shooters_after_their_owners_handicap() {
        let home = Hex::new(8, 8);
        let archer = ProductionItem::Unit {
            unit: UnitKind::Archer,
        };
        let buys_relief = |own_cut, foe_cut| {
            let mut view = ViewBuilder::new(24, 16)
                .city(1, ME, home, 2)
                .gold(700)
                .unit(1, ME, UnitKind::Spearman, home)
                .unit(2, ME, UnitKind::Archer, Hex::new(8, 7))
                .unit(50, ENEMY, UnitKind::Archer, Hex::new(10, 7))
                .build();
            for u in &mut view.units {
                u.handicap = if u.owner == ME { own_cut } else { foe_cut };
            }
            let options = &mut view.cities[0].detail.as_mut().unwrap().options;
            options.retain(|o| o.item == archer);
            options[0].buy_cost = Some(100);
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                7,
            );
            p.buy_emergency_defender();
            p.orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { item, .. } if *item == archer))
        };
        assert!(!buys_relief(0, 0));
        assert!(buys_relief(20, 0));
        assert!(!buys_relief(20, 20));
    }

    #[test]
    fn nearby_shooters_out_of_range_do_not_veto_ranged_relief() {
        let home = Hex::new(8, 8);
        let mut view = ViewBuilder::new(24, 16)
            .city(1, ME, home, 2)
            .gold(700)
            .unit_hp(1, ME, UnitKind::Spearman, home, 20)
            .unit(2, ME, UnitKind::Archer, Hex::new(5, 8))
            .unit(50, ENEMY, UnitKind::Archer, Hex::new(10, 8))
            .build();
        view.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .options
            .iter_mut()
            .find(|o| {
                o.item
                    == (ProductionItem::Unit {
                        unit: UnitKind::Archer,
                    })
            })
            .unwrap()
            .buy_cost = Some(100);
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.buy_emergency_defender();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::BuyItem {
                    item: ProductionItem::Unit {
                        unit: UnitKind::Archer
                    },
                    ..
                }
            )),
            "{:?}",
            p.orders
        );
        view.economy.gold = 0;
        let d = view.cities[0].detail.as_mut().unwrap();
        d.producing = Some(ProductionItem::Unit {
            unit: UnitKind::Spearman,
        });
        d.turns_to_complete = Some(20);
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        p.plan_emergency_production();
        assert!(
            p.orders.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    item: ProductionItem::Unit {
                        unit: UnitKind::Archer
                    },
                    ..
                }
            )),
            "{:?}",
            p.orders
        );
    }

    #[test]
    fn mongol_low_gold_bombardment_switches_fresh_melee_to_faster_shooter_but_keeps_committed() {
        let mut view = ViewBuilder::new(24, 16)
            .city(1, ME, Hex::new(8, 8), 2)
            .gold(0)
            .unit_hp(1, ME, UnitKind::Spearman, Hex::new(8, 8), 20)
            .unit(50, ENEMY, UnitKind::Archer, Hex::new(10, 8))
            .build();
        let spear = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let archer = ProductionItem::Unit {
            unit: UnitKind::Archer,
        };
        let d = view.cities[0].detail.as_mut().unwrap();
        (d.producing, d.turns_to_complete) = (Some(spear), Some(20));
        let run = |v: &PlayerView, staged: bool| {
            let mut p = Planner::new(v, Knobs::for_faction(Faction::Mongols), Faction::Mongols, 7);
            p.difficulty = AiDifficulty::Normal;
            p.plan_emergency_production();
            if staged {
                p.plan_threat_defense();
            }
            p.orders
        };
        let picks = |o: &[Order], it| {
            o.iter()
                .any(|x| matches!(x, Order::SetProduction { item, .. } if *item == it))
        };
        assert!(picks(&run(&view, false), archer));
        assert!(picks(&run(&view, true), archer));
        let d = view.cities[0].detail.as_mut().unwrap();
        d.production_stored = d.options.iter().find(|o| o.item == spear).unwrap().cost / 2;
        d.turns_to_complete = Some(3);
        assert!(
            !run(&view, false)
                .iter()
                .any(|o| matches!(o, Order::SetProduction { .. }))
        );
    }
}

#[cfg(test)]
mod rush_tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off};
    use crate::{Knobs, Strategy};
    use legatum_core::{Faction, PlayerView, TechId};

    fn rush_planner(view: &PlayerView) -> Planner<'_> {
        let mut p = crate::fixture::planner(view, 1);
        p.knobs = Strategy::Rush.knobs();
        p
    }

    #[test]
    fn rush_opening_funds_production_and_income_before_the_mixed_force() {
        let mut view = ViewBuilder::new(20, 20)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::Masonry,
                TechId::Feudalism,
                TechId::Irrigation,
                TechId::Currency,
            ])
            .city(1, ME, off(5, 5), 3)
            .build();
        let mut tally = Tally {
            army: 2,
            rangers: 0,
            scouts: 1,
            settler_pipeline: 0,
            relay_started: false,
            sites: 1,
        };
        for building in [BuildingKind::Workshop, BuildingKind::Market] {
            let mut p = rush_planner(&view);
            p.strategy = Some(Strategy::Rush);
            assert_eq!(
                p.rush_opening_item(&view.cities[0], &tally),
                Some(ProductionItem::Building { building })
            );
            view.cities[0]
                .detail
                .as_mut()
                .unwrap()
                .buildings
                .push(building);
        }
        let mut p = rush_planner(&view);
        p.strategy = Some(Strategy::Rush);
        assert_eq!(
            p.rush_opening_item(&view.cities[0], &tally),
            Some(ProductionItem::Unit {
                unit: UnitKind::Archer
            })
        );
        tally.rangers = 2;
        tally.army = 4;
        assert_eq!(
            p.rush_opening_item(&view.cities[0], &tally),
            Some(ProductionItem::Unit {
                unit: UnitKind::Pikeman
            })
        );
        tally.army = 5;
        assert_eq!(p.rush_opening_item(&view.cities[0], &tally), None);
    }

    #[test]
    fn build_overlay_stops_troops_beyond_the_garrison_in_a_quiet_city() {
        let mut view = ViewBuilder::new(20, 20)
            .known_techs(&[TechId::BronzeWorking, TechId::Masonry])
            .city(1, ME, off(5, 5), 3)
            .build();
        view.turn = 122;
        let tally = Tally {
            army: 1,
            rangers: 0,
            scouts: 1,
            settler_pipeline: 0,
            relay_started: false,
            sites: 1,
        };
        let c = &view.cities[0];
        let spearman = |posture| {
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                1,
            );
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.campaigns.plan.posture = posture;
            let opt = c
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .find(|o| {
                    o.item
                        == ProductionItem::Unit {
                            unit: UnitKind::Spearman,
                        }
                })
                .unwrap();
            p.item_value(0, c, opt, &tally)
        };
        assert_eq!(spearman(Some(crate::plan::Posture::Build)), 0);
        assert!(
            spearman(None) > 0,
            "without the overlay the quota still wants troops"
        );
    }

    #[test]
    fn victory_overlay_runs_the_title_planner_from_the_first_turn() {
        let view = ViewBuilder::new(20, 20).city(1, ME, off(5, 5), 3).build();
        let mut p = Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 1);
        p.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!p.pursuing_victory());
        p.campaigns.plan.posture = Some(crate::plan::Posture::Victory);
        assert!(p.pursuing_victory());
    }

    #[test]
    fn rush_reserves_affordable_force_slots_for_ranged_support() {
        let mut view = ViewBuilder::new(20, 20)
            .known_techs(&[TechId::BronzeWorking, TechId::Masonry, TechId::Feudalism])
            .city(1, ME, off(5, 5), 3)
            .build();
        view.turn = 122;
        let mut p = rush_planner(&view);
        p.strategy = Some(Strategy::Rush);
        let tally = Tally {
            army: 3,
            rangers: 0,
            scouts: 1,
            settler_pipeline: 0,
            relay_started: false,
            sites: 1,
        };
        let c = &view.cities[0];
        let ci = 0;
        // Past the scripted opening, the affordable quota still reserves ranged slots.
        let value = |unit| {
            p.item_value(
                ci,
                c,
                c.detail
                    .as_ref()
                    .unwrap()
                    .options
                    .iter()
                    .find(|o| o.item == ProductionItem::Unit { unit })
                    .unwrap(),
                &tally,
            )
        };
        assert_eq!(p.desired_army(), 6);
        assert_eq!(value(UnitKind::Spearman), 0);
        assert!(value(UnitKind::Archer) > 0);
        let ordinary = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            1,
        );
        assert_eq!(ordinary.strategy, None);
    }
}

#[cfg(test)]
mod india_office_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ME, ViewBuilder, off};

    #[test]
    fn production_focus_forecast_counts_provincial_gold_before_an_office() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(4, 4), 3)
            .city(2, ME, off(9, 4), 3)
            .build();
        let detail = view.cities[1].detail.as_mut().unwrap();
        let item = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        detail
            .options
            .iter_mut()
            .find(|o| o.item == item)
            .unwrap()
            .yields
            .total
            .gold = 8;
        let delta = |view: &legatum_core::PlayerView| {
            let mut planner =
                Planner::new(view, Knobs::for_faction(Faction::India), Faction::India, 7);
            planner.orders.push(Order::SetProduction {
                city: legatum_core::CityId(2),
                item,
            });
            planner.campaign_income_delta()
        };
        // A provincial city sends its Gold to the treasury with or without a Revenue Office.
        assert_eq!(delta(&view), 6);
    }

    #[test]
    fn safe_provincial_office_precedes_the_opening_queue_with_one_guard() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .known_techs(&legatum_core::TechId::ALL)
            .city(1, ME, off(4, 4), 3)
            .city(2, ME, off(12, 4), 3)
            .build();
        view.turn = 30;
        let city = &mut view.cities[1];
        let office = ProductionItem::Building {
            building: BuildingKind::Market,
        };
        city.detail
            .as_mut()
            .unwrap()
            .options
            .iter_mut()
            .find(|o| o.item == office)
            .unwrap()
            .yields
            .total
            .gold = 2;
        let tally = Tally {
            army: 1,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 1,
        };
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = legatum_core::AiDifficulty::Normal;
        planner.decisions.india_early_office_min_gold = 2;
        assert_eq!(
            planner.choose_item_inner(1, &view.cities[1], &tally),
            Some(office)
        );
    }

    /// The Office's score in India's city `distance` tiles from the capital, less a plain
    /// Market's, from the view the AI plays on, and the yields the engine says it adds.
    fn office_beyond_a_market(distance: i32, printing_press: bool) -> (i32, legatum_core::Yields) {
        use legatum_core::{Hex, PlayerId, TechId, UnitKind, ViewDetail, game, rules, view};
        let mut s = crate::fixture::peaceful_deals_game(2);
        let me = PlayerId(1);
        s.setup.players[1].faction = Faction::India;
        s.players[1].faction = Faction::India;
        s.players[1].techs.insert(TechId::Currency);
        if printing_press {
            s.players[1].techs.insert(TechId::PrintingPress);
        }
        let capital = s.capital_of(me).unwrap().pos;
        let (col, row) = capital.to_offset();
        let at = Hex::from_offset(col + distance, row);
        let settler = game::spawn_unit(&mut s, me, UnitKind::Settler, at);
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        let city = s.cities.values_mut().find(|c| c.pos == at).unwrap();
        city.population = 8;
        city.buildings
            .extend([BuildingKind::Workshop, BuildingKind::Forge]);
        let id = city.id;
        legatum_core::visibility::update_explored(&mut s);
        let public = view::public_view(&s);
        let v = view::player_view_detail(&s, me, &public, ViewDetail::Decisions);
        let p = crate::fixture::planner(&v, 7);
        let office = ProductionItem::Building {
            building: BuildingKind::Market,
        };
        let c = v.cities.iter().find(|c| c.id == id).unwrap();
        let ci = p.ctx.own_cities.iter().position(|c| c.id == id).unwrap();
        let d = c.detail.as_ref().unwrap();
        let opt = d.options.iter().find(|o| o.item == office).unwrap();
        let tally = Tally {
            army: 3,
            rangers: 1,
            scouts: 1,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        let mut plain = v.clone();
        plain.research.unlocks.retain(|u| u.item != office);
        let market = crate::fixture::planner(&plain, 7).item_base_value(ci, c, opt, &tally);
        assert!(market > 0);
        let mut built = s.clone();
        built
            .cities
            .get_mut(&id)
            .unwrap()
            .buildings
            .insert(BuildingKind::Market);
        let yields = |s: &legatum_core::GameState| {
            legatum_core::economy::city_yields_for(s, &s.cities[&id], None).total
        };
        let quoted = v
            .research
            .unlocks
            .iter()
            .find(|u| u.item == office)
            .unwrap();
        let quoted = quoted.cities.iter().find(|u| u.city == id).unwrap();
        assert_eq!(quoted.yields_after.total, yields(&built));
        (
            p.item_base_value(ci, c, opt, &tally) - market,
            yields(&built) - yields(&s),
        )
    }

    #[test]
    fn an_office_near_the_capital_scores_as_a_market() {
        for printing_press in [false, true] {
            let (extra, adds) = office_beyond_a_market(4, printing_press);
            let gold = 3 + i32::from(printing_press);
            assert_eq!(adds, legatum_core::Yields::new(0, 0, gold, 0));
            assert_eq!(extra, 0);
        }
    }

    #[test]
    fn an_office_far_from_the_capital_also_scores_the_corruption_it_halves() {
        let (far, adds) = office_beyond_a_market(9, false);
        assert!(
            adds.food > 0 && adds.production > 0 && adds.science > 0,
            "{adds:?}"
        );
        let (farther, more) = office_beyond_a_market(12, false);
        assert!(more.food > adds.food, "{more:?}");
        assert!(far > 0 && farther > far, "{far} {farther}");
    }

    #[test]
    fn provincial_office_values_diwan_preparation() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(4, 4), 3)
            .city(2, ME, off(9, 4), 3)
            .build();
        crate::fixture::begin_great_deed(&mut view);
        view.turn = 120;
        view.players[0].faction_goal_done = false;
        let city = &view.cities[1];
        let tally = Tally {
            army: 3,
            rangers: 1,
            scouts: 1,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        let mut office = city.detail.as_ref().unwrap().options[0].clone();
        office.item = ProductionItem::Building {
            building: BuildingKind::Market,
        };
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = legatum_core::AiDifficulty::Normal;
        planner.decisions.india_office_goal_value = 0;
        planner.decisions.india_last_office_value = 0;
        let ordinary = planner.item_base_value(1, city, &office, &tally);
        planner.decisions.india_office_goal_value = 800;
        assert_eq!(
            planner.item_base_value(1, city, &office, &tally) - ordinary,
            800
        );
        // Two cities still lack an Office, so each gets half the last-Office value.
        planner.decisions.india_last_office_value = 1200;
        assert_eq!(
            planner.item_base_value(1, city, &office, &tally) - ordinary,
            1400
        );
    }

    #[test]
    fn peaceful_sparta_border_can_fund_an_anticipatory_guard() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(6, 6), 3)
            .city(2, crate::fixture::ENEMY, off(12, 6), 3)
            .gold(15)
            .build();
        view.players[crate::fixture::ENEMY.0 as usize].faction = Faction::Sparta;
        view.economy.gold_per_turn.total = -5;
        let city = &view.cities[0];
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(planner.assessed_border_threat(city.pos));
        assert!(planner.funding_front(0, city));
        assert!(!planner.troop_unfunded(0, city, UnitKind::Spearman));
        // An insolvent treasury refuses a troop even at a funding front.
        planner.gold_left = 0;
        assert!(planner.troop_unfunded(0, city, UnitKind::Spearman));
        // A peaceful non-rusher neighbour is not a funding front, so the short runway refuses it.
        view.players[crate::fixture::ENEMY.0 as usize].faction = Faction::Germany;
        let city = &view.cities[0];
        let mut calm = Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        calm.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(!calm.funding_front(0, city));
        assert!(calm.troop_unfunded(0, city, UnitKind::Spearman));
    }

    #[test]
    fn threatened_india_city_can_train_a_defender_with_short_runway() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::India)
            .city(1, ME, off(6, 6), 3)
            .unit(5, crate::fixture::ENEMY, UnitKind::Spearman, off(8, 6))
            .gold(15)
            .build();
        view.economy.gold_per_turn.total = -5;
        let city = &view.cities[0];
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(planner.funding_front(0, city));
        assert!(!planner.troop_unfunded(0, city, UnitKind::Spearman));
        // Easy India keeps the 10-turn runway even at a threatened front.
        planner.difficulty = legatum_core::AiDifficulty::Easy;
        assert!(planner.troop_unfunded(0, city, UnitKind::Spearman));
        // Insolvent Normal India still refuses upkeep even at a threatened front.
        planner.difficulty = legatum_core::AiDifficulty::Normal;
        planner.gold_left = 0;
        assert!(planner.troop_unfunded(0, city, UnitKind::Spearman));
    }
}

#[cfg(test)]
mod insolvency_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::forecast::BankruptcyForecast;
    use legatum_core::{Breakdown, PlayerView, UnitId};

    /// Mongols (1 Gold upkeep per unit, as in rush-defense) with six military units: a
    /// Spearman garrisoning a city still in resistance (just captured), three Spearmen and a
    /// Archer in the field, and a Scout.
    fn bankrupt(deficit: i32) -> PlayerView {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Mongols)
            .city_with_detail(1, ME, off(4, 4), 2)
            .city_with_detail(2, ME, off(12, 8), 1)
            .unit_hp(1, ME, UnitKind::Spearman, off(12, 8), 64)
            .unit(2, ME, UnitKind::Spearman, off(8, 8))
            .unit(3, ME, UnitKind::Spearman, off(9, 9))
            .unit(4, ME, UnitKind::Archer, off(10, 8))
            .unit(5, ME, UnitKind::Spearman, off(6, 6))
            .unit(6, ME, UnitKind::Scout, off(2, 2))
            .gold(0)
            .build();
        v.cities[1].hp = 5;
        v.cities[1].detail.as_mut().unwrap().resistance = 4;
        v.economy.bankruptcy = Some(BankruptcyForecast {
            gold: Breakdown {
                total: -deficit,
                parts: Vec::new(),
            },
            disband: None,
        });
        v
    }

    fn disbanded(v: &PlayerView) -> Vec<UnitId> {
        let mut p = Planner::new(v, Knobs::for_faction(v.faction_of(ME)), v.faction_of(ME), 7);
        p.disband_insolvent_unit();
        p.orders
            .iter()
            .filter_map(|o| match o {
                Order::DisbandUnit { unit } => Some(*unit),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_one_gold_deficit_costs_the_least_valuable_unit_never_a_captured_citys_garrison() {
        // The Scout is cheaper, but cannot save any Gold. The field Spearmen tie on value.
        assert_eq!(disbanded(&bankrupt(1)), vec![UnitId(2)]);
    }

    #[test]
    fn a_deficit_worth_several_units_is_covered_by_the_least_useful_not_left_to_the_factory() {
        // The engine would take the costliest unit and, at the same deficit, another one
        // next turn. Cover 3 Gold with the three least valuable units; the captured city's
        // garrison stays.
        let cut = disbanded(&bankrupt(3));
        assert_eq!(cut.len(), 3);
        assert!(!cut.contains(&UnitId(6)));
        assert!(!cut.contains(&UnitId(1)));
    }

    #[test]
    fn no_disband_when_only_the_scout_has_an_action_left() {
        let v = bankrupt(1);
        let mut p = Planner::new(
            &v,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            7,
        );
        for id in 1..=5 {
            let unit = UnitId(id);
            assert!(p.unit_order(unit, Order::SkipUnit { unit }));
        }
        p.disband_insolvent_unit();
        assert_eq!(p.orders.len(), 5);
        assert_eq!(p.upkeep_unit_count(), 5);
    }

    #[test]
    fn campaign_deadline_only_cuts_an_uncommitted_upkeep_payer() {
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Rome)
            .city(1, ME, off(4, 4), 2)
            .city(2, ENEMY, off(15, 8), 1)
            .unit(1, ME, UnitKind::Spearman, off(14, 8))
            .unit(2, ME, UnitKind::Spearman, off(16, 8))
            .unit(3, ME, UnitKind::Spearman, off(6, 4))
            .unit(4, ME, UnitKind::Scout, off(5, 4))
            .build();
        v.cities[1].hp = 1;
        for reserve_committed in [false, true] {
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 7);
            let mut committed = vec![UnitId(1), UnitId(2)];
            if reserve_committed {
                committed.push(UnitId(3));
            }
            assert!(
                p.campaign_siege_estimate(&v.cities[1], &committed)
                    .is_some()
            );
            p.campaigns.active = Some(crate::campaign::Campaign {
                target: CityId(2),
                start_turn: v.turn,
                committed,
                deadline: Some(v.turn + 1),
                expected_value: 100,
                target_was_unwalled: true,
                target_owner: Some(ENEMY),
            });
            p.fund_campaign_clock();
            let cuts: Vec<_> = p
                .orders
                .iter()
                .filter_map(|order| match order {
                    Order::DisbandUnit { unit } => Some(*unit),
                    _ => None,
                })
                .collect();
            if reserve_committed {
                assert!(cuts.is_empty());
            } else {
                assert_eq!(cuts, [UnitId(3)]);
                assert_eq!(p.upkeep_unit_count(), 2);
            }
        }
    }

    #[test]
    fn planned_cut_saves_real_upkeep_without_a_second_engine_disband() {
        use legatum_core::{
            GameSetup, economy, game::spawn_unit, new_game, player_view, resolve_turn,
        };

        let mut setup = GameSetup::all_ai(4);
        setup.players[0].faction = Faction::Rome;
        let mut state = new_game(&setup);
        let scout = state
            .units_of(ME)
            .find(|u| u.kind == UnitKind::Scout)
            .unwrap()
            .id;
        let home = state.capital_of(ME).unwrap().pos;
        let sites: Vec<_> = home
            .within(4)
            .into_iter()
            .filter(|&h| {
                state
                    .map
                    .get(h)
                    .is_some_and(|t| t.terrain.is_land() && t.terrain.move_cost().is_some())
                    && state.units_at(h).next().is_none()
                    && state.city_at(h).is_none()
            })
            .collect();
        for pos in sites {
            spawn_unit(&mut state, ME, UnitKind::Spearman, pos);
            if economy::player_income(&state, ME).gold.total < 0 {
                break;
            }
        }
        state.player_mut(ME).gold = 0;
        let v = player_view(&state, ME);
        assert_eq!(v.economy.bankruptcy.as_ref().unwrap().gold.total, -1);
        let cuts = disbanded(&v);
        assert_eq!(cuts.len(), 1);
        let orders = [(ME, vec![Order::DisbandUnit { unit: cuts[0] }])].into();
        let (next, _) = resolve_turn(&state, &orders);
        assert!(next.units.contains_key(&scout));
        assert!(!next.units.contains_key(&cuts[0]));
        assert_eq!(next.units_of(ME).count() + 1, state.units_of(ME).count());
    }

    #[test]
    fn the_garrison_of_a_city_in_resistance_is_worth_its_city() {
        let v = bankrupt(1);
        let p = Planner::new(
            &v,
            Knobs::for_faction(v.faction_of(ME)),
            v.faction_of(ME),
            7,
        );
        let garrison = p.ctx.own_units.iter().find(|u| u.id == UnitId(1)).unwrap();
        let field = p.ctx.own_units.iter().find(|u| u.id == UnitId(2)).unwrap();
        assert!(p.unit_keep_value(garrison) > 2 * p.unit_keep_value(field));
    }
}

#[cfg(test)]
mod swiss_market_priority_tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off};
    use crate::{DecisionParams, Knobs};

    #[test]
    fn market_priority_only_applies_to_a_swiss_with_a_pending_goal() {
        let mut view = ViewBuilder::new(20, 20)
            .faction(Faction::Switzerland)
            .city(1, ME, off(5, 5), 2)
            .build();
        crate::fixture::begin_great_deed(&mut view);
        view.players[0].faction_goal_done = false;
        let params = DecisionParams {
            swiss_market_priority: 300,
            ..DecisionParams::default()
        };
        let mut planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        planner.decisions = params;
        assert_eq!(planner.swiss_market_priority(), 0);
        planner.difficulty = legatum_core::AiDifficulty::Normal;
        assert_eq!(planner.swiss_market_priority(), 300);

        view.players[0].faction_goal_done = true;
        let mut planner = Planner::new(
            &view,
            Knobs::for_faction(Faction::Switzerland),
            Faction::Switzerland,
            7,
        );
        planner.decisions.swiss_market_priority = 300;
        assert_eq!(planner.swiss_market_priority(), 0);

        view.players[0].faction_goal_done = false;
        let mut planner =
            Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
        planner.decisions.swiss_market_priority = 300;
        assert_eq!(planner.swiss_market_priority(), 0);
    }
}

#[cfg(test)]
mod settler_buy_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::{CityId, Faction};

    fn settler() -> ProductionItem {
        ProductionItem::Unit {
            unit: UnitKind::Settler,
        }
    }

    fn orders_after(population: i32) -> Vec<Order> {
        let view = ViewBuilder::new(20, 20)
            .city(1, ME, off(5, 5), population)
            .city(2, ME, off(12, 5), 3)
            .build();
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Mongols),
            Faction::Mongols,
            1,
        );
        p.orders = vec![
            Order::BuyItem {
                city: CityId(1),
                item: settler(),
            },
            Order::SetProduction {
                city: CityId(1),
                item: settler(),
            },
            Order::SetProduction {
                city: CityId(2),
                item: settler(),
            },
        ];
        p.drop_settler_set_after_settler_buy();
        p.orders
    }

    #[test]
    fn a_bought_settler_leaves_no_second_settler_to_set_in_a_city_it_leaves_too_small() {
        // Population 2 pays a population for the Settler and drops to 1: the follow-up is invalid.
        let small = orders_after(2);
        assert!(!small.contains(&Order::SetProduction {
            city: CityId(1),
            item: settler()
        }));
        // A city of 3 can still build the next one, and other cities are untouched.
        let big = orders_after(3);
        assert!(big.contains(&Order::SetProduction {
            city: CityId(1),
            item: settler()
        }));
        assert!(small.contains(&Order::SetProduction {
            city: CityId(2),
            item: settler()
        }));
    }
}

#[cfg(test)]
mod raze_tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder};
    use legatum_core::Hex;

    #[test]
    fn captured_city_facing_former_owners_counterattack_is_razed_but_safe_city_is_kept() {
        let pos = Hex::new(8, 8);
        let mut view = ViewBuilder::new(20, 18)
            .city(1, ME, pos, 1)
            .unit(20, ENEMY, UnitKind::Spearman, Hex::new(9, 8))
            .unit(21, ENEMY, UnitKind::Spearman, Hex::new(9, 9))
            .unit(22, ENEMY, UnitKind::Spearman, Hex::new(8, 9))
            .build();
        view.cities[0].is_capital = false;
        let d = view.cities[0].detail.as_mut().unwrap();
        d.captured = true;
        d.former_owner = Some(ENEMY);
        d.raze_blocker = None;
        let mut p = crate::fixture::planner(&view, 7);
        p.plan_raze();
        assert!(p.orders.contains(&Order::Raze {
            city: view.cities[0].id,
            razing: true,
        }));

        // Multi-turn raze (pop 2) survives turn T, so it does not count immediate site denial.
        let mut pop2 = view.clone();
        pop2.cities[0].population = 2;
        let mut p2 = crate::fixture::planner(&pop2, 7);
        p2.plan_raze();
        assert!(!p2.orders.iter().any(|o| matches!(o, Order::Raze { .. })));

        view.units.clear();
        let mut p = crate::fixture::planner(&view, 7);
        p.plan_raze();
        assert!(!p.orders.iter().any(|o| matches!(o, Order::Raze { .. })));
    }
}

#[cfg(test)]
mod buy_hold_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ME, ViewBuilder};
    use legatum_core::{CityId, TechId};

    fn tally() -> Tally {
        Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        }
    }

    /// The technology a Spearman's upgrade needs.
    fn phalangite_tech() -> TechId {
        data::unit_stats(UnitKind::Phalangite)
            .requires
            .expect("Phalangite tech")
    }

    /// Athens researching the Phalangite's technology (due in 5 turns) and knowing every
    /// other, four Spearmen, 50 Gold a turn, and one city offering only a Granary at 80 Gold.
    fn fixture(gold: i32) -> legatum_core::PlayerView {
        let known: Vec<_> = TechId::ALL
            .into_iter()
            .filter(|t| *t != phalangite_tech())
            .collect();
        let mut b = ViewBuilder::new(32, 20)
            .faction(Faction::Athens)
            .known_techs(&known)
            .researching(phalangite_tech())
            .gold(gold)
            .city(1, ME, Hex::from_offset(5, 5), 5)
            .city(2, ME, Hex::from_offset(12, 5), 5)
            .city(3, ME, Hex::from_offset(19, 5), 5);
        for id in 0..4 {
            b = b.unit(10 + id, ME, UnitKind::Spearman, Hex::from_offset(12, 5));
        }
        let mut view = b.build();
        view.research.turns_left = Some(5);
        view.economy.gold_per_turn.total = 50;
        for c in &mut view.cities[1..] {
            let d = c.detail.as_mut().unwrap();
            d.buildings.push(BuildingKind::Granary);
            d.options.clear();
        }
        let d = view.cities[0].detail.as_mut().unwrap();
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        d.options.retain(|o| o.item == granary);
        for o in &mut d.options {
            o.turns = 10;
            o.buy_cost = Some(80);
            o.buy_block = None;
        }
        view
    }

    fn buys_granary(view: &legatum_core::PlayerView, gene: i32) -> bool {
        let mut p = Planner::new(
            view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.decisions.buy_hold = gene;
        p.plan_buy(&mut tally());
        p.orders.contains(&Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Building {
                building: BuildingKind::Granary,
            },
        })
    }

    #[test]
    fn a_routine_buy_waits_while_the_gold_is_wanted_for_the_next_upgrades() {
        let probe = fixture(0);
        let reserve = Planner::new(
            &probe,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        )
        .gold_reserve();
        let hold = 25 * probe.economy.gold_per_turn.total;
        // The researched line is long enough to hit the income cap on reserved upgrade Gold.
        let gold = reserve + 80 + hold / 2;
        let view = fixture(gold);
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.decisions.buy_hold = 0;
        assert_eq!(p.held_gold(), 0, "gene off holds nothing");
        let mut held = Planner::new(
            &view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        held.decisions.buy_hold = 1;
        assert_eq!(held.held_gold(), hold);
        assert!(buys_granary(&view, 0));
        assert!(!buys_granary(&view, 1));
        // Gold above the hold is spent as before; research further off holds nothing.
        assert!(buys_granary(&fixture(gold + hold), 1));
        let mut later = fixture(gold);
        later.research.turns_left = Some(20);
        assert!(buys_granary(&later, 1));
    }

    #[test]
    fn the_hold_is_capped_by_income() {
        let mut view = fixture(300);
        view.economy.gold_per_turn.total = 2;
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.decisions.buy_hold = 1;
        assert_eq!(p.held_gold(), 2 * 25);
    }
}

#[cfg(test)]
mod modernization_tests {
    use super::*;
    #[test]
    fn modernization_reconsiders_hiroshimas_twenty_turn_archer_queue() {
        let view = crate::modernization::tests::saved_on(117, 5);
        let city = view
            .cities
            .iter()
            .find(|c| c.id == legatum_core::CityId(24))
            .unwrap();
        let archer = ProductionItem::Unit {
            unit: UnitKind::Archer,
        };
        assert_eq!(city.detail.as_ref().unwrap().producing, Some(archer));
        for enabled in [0, 100] {
            let mut p = crate::fixture::planner(&view, 1);
            p.decisions.modernization_value = enabled;
            p.decisions.modernization_upgrade = 0;
            p.decisions.modernization_return = 0;
            p.plan_cities();
            let chosen = p
                .orders
                .iter()
                .find_map(|o| match o {
                    Order::SetProduction { city: id, item } if *id == city.id => Some(*item),
                    _ => None,
                })
                .unwrap_or(archer);
            if enabled == 0 {
                assert_eq!(chosen, archer);
            } else {
                assert_ne!(chosen, archer, "{:?}", p.orders);
            }
        }
    }

    /// Ranged fire can't finish a fallen city, so a siege with only shooters or Bombers wants a
    /// unit that can walk in, until one is near or in production.
    #[test]
    fn a_ranged_only_siege_of_a_fallen_city_asks_for_a_unit_that_can_take_it() {
        use crate::fixture::{ENEMY, ME, ViewBuilder, off};
        let wants = |unit: Option<UnitKind>, bomber: bool, producing: bool, hp: i32| {
            let mut b = ViewBuilder::new(24, 14)
                .city_with_detail(1, ME, off(4, 6), 4)
                .city(2, ENEMY, off(10, 6), 1);
            if let Some(kind) = unit {
                b = b.unit(10, ME, kind, off(8, 6));
            }
            if bomber {
                b = b
                    .unit(11, ME, UnitKind::Scout, off(8, 7))
                    .aircraft(30, UnitKind::Bomber, 1);
            }
            let mut v = b.build();
            let detail = v.cities[0].detail.as_mut().unwrap();
            detail.producing = producing.then_some(ProductionItem::Unit {
                unit: UnitKind::Spearman,
            });
            v.cities.iter_mut().find(|c| c.owner == ENEMY).unwrap().hp = hp;
            let p = crate::fixture::planner(&v, 1);
            let bonus = p.composition_bonus(UnitKind::Spearman);
            assert_eq!(p.captor_missing(), bonus >= MATCHUP_VALUE);
            p.captor_missing()
        };
        assert!(wants(Some(UnitKind::Archer), false, false, 0));
        assert!(wants(None, true, false, 0));
        assert!(!wants(Some(UnitKind::Archer), false, true, 0), "on its way");
        assert!(!wants(Some(UnitKind::Spearman), true, false, 0), "near");
        assert!(!wants(Some(UnitKind::Archer), false, false, 50), "standing");
        assert!(!wants(None, false, false, 0), "nobody is besieging it");
    }

    #[test]
    fn modernization_values_a_buildable_rifleman_above_obsolete_spearman() {
        let view = crate::modernization::tests::saved(2);
        let mut p = crate::fixture::planner(&view, 1);
        p.decisions.modernization_value = 100;
        let c = p.ctx.own_cities[0];
        let tally = Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        let options = &c.detail.as_ref().unwrap().options;
        let quote = |unit| {
            options
                .iter()
                .find(|o| o.item == ProductionItem::Unit { unit })
                .unwrap()
        };
        assert!(
            p.item_value(0, c, quote(UnitKind::Rifleman), &tally)
                > p.item_value(0, c, quote(UnitKind::Spearman), &tally)
        );
    }
}

#[cfg(test)]
#[path = "frontline_tests.rs"]
mod frontline_tests;

#[cfg(test)]
mod aztecs_tests {
    use super::*;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off, planner};
    use crate::{Brain, ScriptedBrain};
    use legatum_core::AiDifficulty;

    #[test]
    fn aztecs_build_a_foot_defender_without_horses() {
        let v = ViewBuilder::new(24, 18)
            .faction(Faction::Aztecs)
            .city_with_detail(1, ME, off(5, 5), 3)
            .city(2, ENEMY, off(16, 5), 3)
            .unit(10, ENEMY, UnitKind::Horseman, off(7, 5))
            .build();
        let mut brain =
            ScriptedBrain::with_difficulty(Faction::Aztecs, 42, ME, AiDifficulty::Normal);
        let orders = brain.orders(&v);
        assert!(
            orders.iter().any(|o| matches!(o,
            Order::SetProduction { item: ProductionItem::Unit { unit }, .. }
            | Order::BuyItem { item: ProductionItem::Unit { unit }, .. }
            if composition::is_melee_line(*unit) || composition::is_ranged_line(*unit))),
            "{orders:?}"
        );
        assert!(!orders.iter().any(|o| matches!(o,
            Order::SetProduction { item: ProductionItem::Unit { unit }, .. }
            | Order::BuyItem { item: ProductionItem::Unit { unit }, .. }
            if data::is_horse_mounted(*unit))));
    }

    #[test]
    fn the_aztec_playbook_walls_a_frontier_city_first() {
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let view = |enemy_at| {
            ViewBuilder::new(30, 18)
                .faction(Faction::Aztecs)
                .known_techs(&[legatum_core::TechId::Masonry])
                .city_with_detail(1, ME, off(5, 5), 2)
                .city(2, ENEMY, enemy_at, 3)
                .build()
        };
        let mut params = crate::AiParams::builtin();
        params.decisions.aztecs_playbook = AZTEC_WALLS;
        // The plain Normal path (Normal Aztecs play the playbook by default).
        // A built-in faction entry wins over a shared value equal to the default, so the
        // gene goes off through the faction override.
        let mut stock = crate::AiParams::builtin();
        stock.faction_overrides.insert(
            Faction::Aztecs,
            crate::params::DecisionOverrides {
                aztecs_playbook: Some(0),
                ..Default::default()
            },
        );
        let walls_ordered = |v: &legatum_core::PlayerView, params: Option<&crate::AiParams>| {
            let mut brain = match params {
                Some(p) => {
                    ScriptedBrain::with_params(Faction::Aztecs, 42, ME, AiDifficulty::Normal, p)
                }
                None => {
                    ScriptedBrain::with_difficulty(Faction::Aztecs, 42, ME, AiDifficulty::Normal)
                }
            };
            brain
                .orders(v)
                .iter()
                .any(|o| matches!(o, Order::SetProduction { item, .. } if *item == walls))
        };
        // A rival capital seven hexes off: the playbook walls first, the stock AI does not.
        let frontier = view(off(12, 5));
        assert!(walls_ordered(&frontier, Some(&params)));
        assert!(!walls_ordered(&frontier, Some(&stock)));
        // Twenty hexes off it is not a frontier.
        assert!(!walls_ordered(&view(off(25, 5)), Some(&params)));
        // The frontier plan leaves a city under attack to the defense plan.
        let mut blocked = view(off(12, 5));
        let d = blocked.cities[0].detail.as_mut().unwrap();
        d.walls_blocked = true;
        assert!(d.options.iter().any(|o| o.item == walls));
        assert!(d.options.iter().any(|o| o.item != walls));
        assert!(!walls_ordered(&blocked, Some(&params)));
        let mut brain =
            ScriptedBrain::with_params(Faction::Aztecs, 42, ME, AiDifficulty::Normal, &params);
        assert!(brain.orders(&blocked).iter().any(|o| matches!(
            o,
            Order::SetProduction {
                city: CityId(1),
                ..
            }
        )));
    }

    #[test]
    fn the_aztec_playbook_puts_walls_before_the_shooter_unless_a_seen_army_comes_first() {
        let v = ViewBuilder::new(30, 18)
            .faction(Faction::Aztecs)
            .known_techs(&[legatum_core::TechId::Masonry])
            .city_with_detail(1, ME, off(5, 5), 2)
            .city(2, ENEMY, off(10, 5), 3)
            .build();
        let city = v.cities.iter().find(|c| c.owner == ME).unwrap();
        let mut p = planner(&v, 7);
        p.difficulty = AiDifficulty::Normal;
        // Stock: the rival city five hexes off is a deadline the Walls can't meet.
        assert!(!p.walls_beat_arrival(city));
        p.decisions.aztecs_playbook = AZTEC_WALLS;
        assert!(p.walls_beat_arrival(city), "no army in sight: Walls first");
        // A rival army in sight two hexes off still comes first.
        let seen = ViewBuilder { view: v.clone() }
            .unit(9, ENEMY, UnitKind::Spearman, off(7, 5))
            .build();
        let city = seen.cities.iter().find(|c| c.owner == ME).unwrap();
        let mut p = planner(&seen, 7);
        p.difficulty = AiDifficulty::Normal;
        p.decisions.aztecs_playbook = AZTEC_WALLS;
        assert!(!p.walls_beat_arrival(city));
    }

    #[test]
    fn the_aztec_playbook_fights_a_war_with_a_lean_army() {
        use crate::plan::{Plan, PlanKind};
        let v = ViewBuilder::new(30, 18)
            .faction(Faction::Aztecs)
            .city_with_detail(1, ME, off(5, 5), 4)
            .city_with_detail(2, ME, off(5, 10), 3)
            .city(3, ENEMY, off(15, 5), 3)
            .build();
        let enemy = v.team_of(ENEMY);
        assert!(v.teams_at_war(v.team, enemy));
        let quota = |bits: i32| {
            let mut p = planner(&v, 7);
            p.difficulty = AiDifficulty::Normal;
            p.plan_routing = true;
            p.decisions.aztecs_playbook = bits;
            // The former shared war quota, so the Aztec cap is visible.
            p.decisions.army_war_extra = 5;
            p.campaigns.plan.active = Some(Plan {
                kind: PlanKind::Contain { against: enemy },
                start_turn: 1,
                review_turn: 10,
                reserve: 0,
                value: 300,
                terms: Vec::new(),
                breach: false,
                misses: 0,
            });
            assert!(p.contain_war().is_some());
            p.uncapped_army()
        };
        // Two cities: one guard each plus `army_war_extra` (pinned at 5), or plus one.
        assert_eq!(quota(0), 2 + 5);
        assert_eq!(quota(AZTEC_LEAN_ARMY), 2 + AZTEC_WAR_EXTRA);
    }

    #[test]
    fn aztecs_value_melee_captives_and_rivals_value_their_counters() {
        let v = ViewBuilder::new(24, 18)
            .faction(Faction::Aztecs)
            .city_with_detail(1, ME, off(5, 5), 5)
            .city(2, ENEMY, off(13, 5), 3)
            .build();
        let p = planner(&v, 42);
        assert!(
            p.flower_wars_build_value(
                &v.cities[0],
                ProductionItem::Unit {
                    unit: UnitKind::Spearman
                }
            ) > 0
        );
        assert_eq!(
            p.flower_wars_build_value(
                &v.cities[0],
                ProductionItem::Unit {
                    unit: UnitKind::Archer
                }
            ),
            0
        );
        let mut rival = v.clone();
        rival
            .players
            .iter_mut()
            .find(|x| x.id == ME)
            .unwrap()
            .faction = Faction::Athens;
        rival
            .players
            .iter_mut()
            .find(|x| x.id == ENEMY)
            .unwrap()
            .faction = Faction::Aztecs;
        let p = planner(&rival, 42);
        assert!(
            p.flower_wars_build_value(
                &rival.cities[0],
                ProductionItem::Unit {
                    unit: UnitKind::Archer
                }
            ) > 0
        );
        assert!(
            p.flower_wars_build_value(
                &rival.cities[0],
                ProductionItem::Building {
                    building: BuildingKind::Walls
                }
            ) > 0
        );
        // Aztec mirror: both offensive melee `earns` and defensive `denies` (Ranged/Walls)
        // score positively when `base_value > 0` (the caller gates the bonus on `base_value > 0`).
        let mut mirror = rival.clone();
        mirror
            .players
            .iter_mut()
            .find(|x| x.id == ME)
            .unwrap()
            .faction = Faction::Aztecs;
        let mut p_mirror = planner(&mirror, 42);
        p_mirror.difficulty = AiDifficulty::Normal;
        assert!(
            p_mirror.flower_wars_build_value(
                &mirror.cities[0],
                ProductionItem::Unit {
                    unit: UnitKind::Spearman
                },
            ) > 0,
            "Aztec mirror must score melee Flower Wars bonus when base_value > 0"
        );
        assert!(
            p_mirror.flower_wars_build_value(
                &mirror.cities[0],
                ProductionItem::Unit {
                    unit: UnitKind::Archer
                },
            ) > 0,
            "Aztec mirror must preserve defensive Ranged Flower Wars denial bonus"
        );
        assert!(
            p_mirror.flower_wars_build_value(
                &mirror.cities[0],
                ProductionItem::Building {
                    building: BuildingKind::Walls
                },
            ) > 0,
            "Aztec mirror must preserve defensive Walls Flower Wars denial bonus"
        );
    }

    #[test]
    fn additive_bonuses_do_not_bypass_gated_off_items() {
        use legatum_core::view::ImprovementPreview;
        use legatum_core::{ImprovementKind, Yields};

        let tally = Tally {
            army: 1,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 2,
        };

        // 1. Flower Wars `denies` must not resurrect an undamaged, unthreatened UpgradeWalls
        //    whose `item_value` is 0.
        let mut rival = ViewBuilder::new(20, 20)
            .city(1, ME, off(5, 5), 4)
            .city(2, ENEMY, off(10, 5), 4)
            .walled(1)
            .build();
        rival.turn = 80;
        let mut upgrade_opt = rival.cities[0].detail.as_ref().unwrap().options[0].clone();
        upgrade_opt.item = ProductionItem::Building {
            building: BuildingKind::UpgradeWalls,
        };
        upgrade_opt.cost = 80;
        upgrade_opt.turns = 5;
        rival.cities[0].detail.as_mut().unwrap().options = vec![upgrade_opt];
        rival
            .players
            .iter_mut()
            .find(|x| x.id == ENEMY)
            .unwrap()
            .faction = Faction::Aztecs;
        let p = planner(&rival, 42);
        assert_eq!(
            p.item_value(
                0,
                &rival.cities[0],
                &rival.cities[0].detail.as_ref().unwrap().options[0],
                &tally,
            ),
            0,
            "unthreatened undamaged UpgradeWalls must have 0 base value"
        );
        assert_eq!(
            p.choose_item(0, &rival.cities[0], &tally),
            None,
            "Flower Wars denies bonus must not resurrect a gated-off UpgradeWalls"
        );

        // 2. Improvement `food_support` bonus must not resurrect a stalled (turns == -1) improvement.
        let mut stalled = ViewBuilder::new(20, 20).city(1, ME, off(5, 5), 1).build();
        stalled.turn = 15;
        stalled.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::Granary);
        let mut opt = stalled.cities[0].detail.as_ref().unwrap().options[0].clone();
        opt.item = ProductionItem::Improvement {
            improvement: ImprovementKind::Farm,
            tile: off(6, 5),
        };
        opt.cost = 40;
        opt.turns = -1;
        opt.improvement = Some(ImprovementPreview {
            tile: off(6, 5),
            resource: None,
            gain: Yields::new(2, 0, 0, 0),
            upgrade: None,
            repair: false,
        });
        stalled.cities[0].detail.as_mut().unwrap().options = vec![opt];
        let mut p_imp = planner(&stalled, 7);
        p_imp.difficulty = AiDifficulty::Normal;
        assert_eq!(
            p_imp.item_value(
                0,
                &stalled.cities[0],
                &stalled.cities[0].detail.as_ref().unwrap().options[0],
                &tally,
            ),
            0,
            "food_support bonus must not resurrect a stalled improvement"
        );
    }
}

#[cfg(test)]
mod swiss_playbook_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ME, ViewBuilder, off};
    use legatum_core::TechId;

    fn tally() -> Tally {
        Tally {
            army: 2,
            rangers: 1,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        }
    }

    /// Germany's Foundry-goal bonus raises a Settler that passed its gates; it must not
    /// revive one the gates refused. With no free site left, a Germany below four cities
    /// with Iron Working values a Settler at 0 instead of the goal bonus (idle Settlers).
    #[test]
    fn germanys_foundry_goal_bonus_never_bypasses_the_settler_gates() {
        let mut view = ViewBuilder::new(30, 20)
            .faction(Faction::Germany)
            .known_techs(&[TechId::IronWorking])
            .city(1, ME, off(6, 6), 6)
            .city(2, ME, off(14, 6), 6)
            .city(3, ME, off(6, 14), 6)
            .build();
        crate::fixture::begin_great_deed(&mut view);
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            7,
        );
        p.difficulty = legatum_core::AiDifficulty::Normal;
        assert!(
            p.factory_goal_expansion_cost() < 0,
            "the goal bonus applies here"
        );
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let c = &view.cities[0];
        let opt = c
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .find(|o| o.item == settler)
            .expect("a Settler is buildable");
        // No free site: the gates refuse the Settler, and the goal bonus must not lift it.
        assert_eq!(p.item_base_value(0, c, opt, &tally()), 0);
    }

    /// Gene `swiss_playbook` 1: a founded Swiss city's Redoubt is its garrison. The quiet colony
    /// prices its Redoubt as the troop it replaces, the garrison floor stops at the two free
    /// units, and the capital keeps its usual Walls price.
    #[test]
    fn a_founded_swiss_citys_redoubt_is_its_garrison() {
        let view = ViewBuilder::new(30, 20)
            .faction(Faction::Switzerland)
            .known_techs(&[TechId::Masonry])
            .city(1, ME, off(6, 6), 4)
            .city(2, ME, off(14, 6), 2)
            .city(3, ME, off(6, 14), 2)
            .build();
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let value = |gene: i32, ci: usize| {
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                7,
            );
            p.difficulty = legatum_core::AiDifficulty::Normal;
            p.decisions.swiss_playbook = gene;
            // The Swiss gene alone, not the shared rule (`walls_garrison`).
            p.decisions.walls_garrison = 0;
            let c = &view.cities[ci];
            let opt = c
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .find(|o| o.item == walls)
                .expect("Masonry known: the Redoubt is buildable");
            (
                p.item_base_value(ci, c, opt, &tally()),
                p.troop_garrison_cities(),
                p.uncapped_army(),
            )
        };
        let (colony_off, troops_off, army_off) = value(0, 1);
        let (colony_on, troops_on, army_on) = value(1, 1);
        let (capital_off, _, _) = value(0, 0);
        let (capital_on, _, _) = value(1, 0);
        assert!(colony_off < GARRISON_FLOOR_VALUE, "{colony_off}");
        assert!(colony_on >= GARRISON_FLOOR_VALUE, "{colony_on}");
        assert_eq!(capital_on, capital_off);
        assert_eq!((troops_off, troops_on), (3, 0));
        assert_eq!(army_off, 3);
        assert_eq!(army_on, legatum_core::data::FREE_MILITARY_UNITS);
    }

    /// Gene `walls_garrison`: the same rule for any faction's Walls, and only on Normal.
    #[test]
    fn walls_garrison_applies_the_redoubt_rule_to_any_faction() {
        let view = ViewBuilder::new(30, 20)
            .faction(Faction::India)
            .known_techs(&[TechId::Masonry])
            .city(1, ME, off(6, 6), 4)
            .city(2, ME, off(14, 6), 2)
            .city(3, ME, off(6, 14), 2)
            .build();
        let walls = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let value = |gene: i32, difficulty: legatum_core::AiDifficulty| {
            let mut p = Planner::new(&view, Knobs::for_faction(Faction::India), Faction::India, 7);
            p.difficulty = difficulty;
            p.decisions.walls_garrison = gene;
            let c = &view.cities[1];
            let opt = c
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .find(|o| o.item == walls)
                .expect("Masonry known: Walls are buildable");
            (
                p.item_base_value(1, c, opt, &tally()),
                p.troop_garrison_cities(),
            )
        };
        let normal = legatum_core::AiDifficulty::Normal;
        let (colony_off, troops_off) = value(0, normal);
        let (colony_on, troops_on) = value(1, normal);
        assert!(colony_off < GARRISON_FLOOR_VALUE, "{colony_off}");
        assert!(colony_on >= GARRISON_FLOOR_VALUE, "{colony_on}");
        assert_eq!((troops_off, troops_on), (3, 0));
        assert_eq!(value(1, legatum_core::AiDifficulty::Easy).1, 3);
    }
}

#[cfg(test)]
mod unit_concentration_tests {
    use super::*;
    use crate::fixture::{ME, ViewBuilder, off, planner};

    #[test]
    fn slow_city_defers_a_duplicate_until_the_fast_city_finishes() {
        let mut view = ViewBuilder::new(20, 12)
            .city(1, ME, off(4, 4), 4)
            .city(2, ME, off(12, 4), 4)
            .build();
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        for (city, turns) in view.cities.iter_mut().zip([8, 20]) {
            city.detail
                .as_mut()
                .unwrap()
                .options
                .iter_mut()
                .find(|o| o.item == spearman)
                .unwrap()
                .turns = turns;
        }
        let slow_option = view.cities[1]
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .find(|o| o.item == spearman)
            .unwrap();
        let mut p = planner(&view, 1);
        p.difficulty = AiDifficulty::Normal;
        assert!(p.defer_slow_duplicate_unit(&view.cities[1], slow_option));
        p.decisions.unit_concentration_turns = 0;
        assert!(!p.defer_slow_duplicate_unit(&view.cities[1], slow_option));
        p.decisions.unit_concentration_turns = 20;
        assert!(!p.defer_slow_duplicate_unit(&view.cities[1], slow_option));
    }
}

#[cfg(test)]
mod ai_caps_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::{CityId, TechId};

    fn empty_tally() -> Tally {
        Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        }
    }

    #[test]
    fn held_gold_stays_nonzero_on_negative_gpt_and_prices_current_era_defender() {
        let mut view = ViewBuilder::new(24, 16)
            .faction(Faction::Athens)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::IronWorking,
                TechId::Gunpowder,
            ])
            .gold(1500)
            .city(1, ME, off(5, 5), 5)
            .city(2, ENEMY, off(14, 5), 5)
            .build();
        // ViewBuilder sets legacy diplomacy (ME and ENEMY at war); set negative net GPT.
        view.economy.gold_per_turn.total = -10;
        view.economy.upkeep = 40;
        let opts = &mut view.cities[0].detail.as_mut().unwrap().options;
        opts.retain(|o| {
            matches!(
                o.item,
                ProductionItem::Unit {
                    unit: UnitKind::Spearman | UnitKind::Musketman
                }
            )
        });
        for o in opts.iter_mut() {
            o.buy_block = None;
            o.buy_cost = match o.item {
                ProductionItem::Unit {
                    unit: UnitKind::Spearman,
                } => Some(80),
                ProductionItem::Unit {
                    unit: UnitKind::Musketman,
                } => Some(260),
                _ => o.buy_cost,
            };
        }
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions.buy_hold = 1;
        assert_eq!(
            p.held_gold(),
            260,
            "Normal should hold the current-era defender quote even at negative net GPT"
        );
    }

    #[test]
    fn plan_buy_purchases_in_multiple_cities_when_treasury_comfortably_exceeds_reserve() {
        let mut view = ViewBuilder::new(30, 16)
            .faction(Faction::Athens)
            .gold(2500)
            .city(1, ME, off(4, 5), 5)
            .city(2, ME, off(12, 5), 5)
            .city(3, ME, off(20, 5), 5)
            .build();
        view.economy.gold_per_turn.total = 40;
        let granary = ProductionItem::Building {
            building: BuildingKind::Granary,
        };
        for c in &mut view.cities {
            let d = c.detail.as_mut().unwrap();
            d.options.retain(|o| o.item == granary);
            for o in &mut d.options {
                o.turns = 10;
                o.buy_cost = Some(120);
                o.buy_block = None;
            }
        }
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.decisions.buy_hold = 0;
        p.plan_buy(&mut empty_tally());
        let bought_cities: Vec<CityId> = p
            .orders
            .iter()
            .filter_map(|o| match *o {
                Order::BuyItem { city, item } if item == granary => Some(city),
                _ => None,
            })
            .collect();
        assert_eq!(
            bought_cities.len(),
            3,
            "expected routine purchases across all 3 distinct cities, got {bought_cities:?}"
        );
    }

    #[test]
    fn buy_surplus_army_purchases_in_multiple_cities_in_one_turn() {
        let mut view = ViewBuilder::new(30, 16)
            .faction(Faction::Athens)
            .gold(4000)
            .city(1, ME, off(4, 5), 5)
            .city(2, ME, off(12, 5), 5)
            .city(3, ME, off(20, 5), 5)
            .build();
        view.economy.gold_per_turn.total = 80;
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        for c in &mut view.cities {
            let d = c.detail.as_mut().unwrap();
            d.options.retain(|o| o.item == spearman);
            for o in &mut d.options {
                o.turns = 6;
                o.buy_cost = Some(100);
                o.buy_block = None;
            }
        }
        let mut p = Planner::new(
            &view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        p.decisions.buy_hold = 0;
        p.plan_buy(&mut empty_tally());
        let bought_cities: Vec<CityId> = p
            .orders
            .iter()
            .filter_map(|o| match *o {
                Order::BuyItem { city, item } if item == spearman => Some(city),
                _ => None,
            })
            .collect();
        assert!(
            bought_cities.len() >= 2,
            "expected surplus army purchases in >1 distinct city, got {bought_cities:?}"
        );
    }

    #[test]
    fn air_defence_scores_positive_in_modern_era_and_higher_under_air_threat() {
        let modern_era = legatum_core::eras::era_of_tech(TechId::GuidedMissiles);
        let air_power_era = legatum_core::eras::era_of_tech(TechId::AirPower);
        let mut peace_view = ViewBuilder::new(30, 16)
            .faction(Faction::Athens)
            .known_techs(&[TechId::GuidedMissiles])
            .era_of(ME.0, modern_era + 1)
            .era_of(ENEMY.0, 1)
            .city(1, ME, off(5, 5), 6)
            .city(2, ENEMY, off(10, 5), 6)
            .build();
        peace_view.cities[0].is_capital = true;
        let peace_planner = Planner::new(
            &peace_view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        let peace_score = peace_planner.air_defence_value(&peace_view.cities[0]);
        assert!(
            peace_score > 0,
            "AirDefence should score > 0 in Modern era, got {peace_score}"
        );

        let mut war_view = ViewBuilder::new(30, 16)
            .faction(Faction::Athens)
            .known_techs(&[TechId::GuidedMissiles])
            .era_of(ME.0, modern_era + 1)
            .era_of(ENEMY.0, air_power_era + 1)
            .city(1, ME, off(5, 5), 6)
            .city(2, ENEMY, off(10, 5), 6)
            .build();
        war_view.cities[0].is_capital = true;
        let war_planner = Planner::new(
            &war_view,
            Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            7,
        );
        let war_score = war_planner.air_defence_value(&war_view.cities[0]);
        assert!(
            war_score > peace_score && war_score >= 500,
            "AirDefence should score strongly under at-war air threat ({war_score} vs {peace_score})"
        );
    }

    #[test]
    fn swiss_surplus_army_reserves_cumulative_upkeep_across_free_boundary_and_tech_rounding() {
        let spearman = ProductionItem::Unit {
            unit: UnitKind::Spearman,
        };
        let run = |gold: i32, techs: &[TechId]| -> usize {
            let mut view = ViewBuilder::new(30, 16)
                .faction(Faction::Switzerland)
                .known_techs(techs)
                .gold(gold)
                .city(1, ME, off(4, 5), 5)
                .city(2, ME, off(12, 5), 5)
                .city(3, ME, off(20, 5), 5)
                // One existing upkeep-bearing unit: the 1st buy is still within the
                // 2-free-unit allowance (0 upkeep), while the 2nd crosses it (+3 GPT).
                .unit(10, ME, UnitKind::Spearman, off(4, 6))
                .build();
            view.economy.gold_per_turn.total = 0;
            for c in &mut view.cities {
                let d = c.detail.as_mut().unwrap();
                d.options.retain(|o| o.item == spearman);
                for o in &mut d.options {
                    o.turns = 6;
                    o.buy_cost = Some(100);
                    o.buy_block = None;
                }
            }
            let mut p = Planner::new(
                &view,
                Knobs::for_faction(Faction::Switzerland),
                Faction::Switzerland,
                7,
            );
            p.decisions.buy_hold = 0;
            p.decisions.surplus_upkeep_turns = 88;
            p.decisions.surplus_purchase_percent = 200;
            let mut tally = empty_tally();
            tally.army = 1;
            p.buy_surplus_army(&mut tally, 0);
            p.orders
                .iter()
                .filter(|o| matches!(o, Order::BuyItem { item, .. } if *item == spearman))
                .count()
        };

        // Crossing the 2-free-unit boundary (1 -> 3 units => +3 GPT => 3 * 88 = 264 reserve).
        // With 450 Gold: 1st buy leaves 350 (free), 2nd needs 350 - 200 >= 264 (fails).
        assert_eq!(
            run(450, &[]),
            1,
            "Switzerland must reserve stepped-up upkeep when a 2nd surplus buy crosses the free-unit boundary"
        );
        // With 600 Gold: 2nd buy has 500 - 200 = 300 >= 264 (succeeds), 3rd needs 400 - 200 >= 528 (fails).
        assert_eq!(
            run(600, &[]),
            2,
            "Switzerland should allow the 2nd surplus buy once treasury covers the 264-Gold runway"
        );

        // Technology rounding (MilitaryEngineering / Strategic Logistics):
        // At 4 units (2 paid, base 6): rounded upkeep is (3 * 6 + 3) / 4 = 5 (440 reserve) vs 6 (528 reserve).
        // With 860 Gold after 2 buys (660 left): 660 - 200 = 460 covers 440 (with tech) but not 528 (without).
        assert_eq!(
            run(860, &[]),
            2,
            "without MilitaryEngineering, 3rd buy needs 6 * 88 = 528 reserve"
        );
        assert_eq!(
            run(860, &[TechId::MilitaryEngineering]),
            3,
            "with MilitaryEngineering rounding (5 * 88 = 440 reserve), 3rd buy should be affordable"
        );
    }
}

#[cfg(test)]
mod obsolete_and_thrashing_tests {
    use super::*;
    use crate::Knobs;
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use legatum_core::{Order, TechId};

    fn sparta_industrial_view(home: Hex, units_offered: &[(UnitKind, i32, i32)]) -> PlayerView {
        let mut v = ViewBuilder::new(28, 18)
            .faction(Faction::Sparta)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::IronWorking,
                TechId::Feudalism,
                TechId::Chivalry,
                TechId::Gunpowder,
                TechId::MilitaryScience,
            ])
            .city(1, ME, home, 6)
            .walled(1)
            .unit(1, ME, UnitKind::Musketman, home)
            .unit(
                50,
                ENEMY,
                UnitKind::Rifleman,
                off(home.to_offset().0 + 3, home.to_offset().1),
            )
            .build();
        v.turn = 140;
        let detail = v.cities[0].detail.as_mut().unwrap();
        let template = detail.options[0].clone();
        detail.options = units_offered
            .iter()
            .map(|&(unit, cost, turns)| {
                let mut opt = template.clone();
                opt.item = ProductionItem::Unit { unit };
                opt.cost = cost;
                opt.turns = turns;
                opt.production_stored = 0;
                opt.production_banked = 0;
                opt.resource_blocker = None;
                opt
            })
            .collect();
        v
    }

    fn normal_planner(v: &PlayerView) -> Planner<'_> {
        let mut p = Planner::new(v, Knobs::for_faction(Faction::Sparta), Faction::Sparta, 7);
        p.difficulty = AiDifficulty::Normal;
        p
    }

    fn empty_tally() -> Tally {
        Tally {
            army: 1,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        }
    }

    #[test]
    fn mongols_keep_ranged_garrisons_until_they_can_train_keshigs() {
        let score = |techs: &[TechId], blocked: bool| {
            let home = off(5, 5);
            let mut view = ViewBuilder::new(24, 16)
                .faction(Faction::Mongols)
                .known_techs(techs)
                .city(1, ME, home, 3)
                .city(2, ME, off(12, 5), 3)
                .unit(1, ME, UnitKind::Cataphract, home)
                .build();
            view.rule_experiments.industry = true;
            let options = &mut view.cities[0].detail.as_mut().unwrap().options;
            if blocked {
                let keshig = options
                    .iter_mut()
                    .find(|o| {
                        o.item
                            == ProductionItem::Unit {
                                unit: data::KESHIG_KIND,
                            }
                    })
                    .unwrap();
                keshig.resource_blocker = Some("Needs Steel".into());
            }
            let mut p = crate::fixture::planner(&view, 7);
            p.difficulty = AiDifficulty::Normal;
            p.decisions.mongol_horde = 3;
            assert_eq!(p.unique_unit_bonus(UnitKind::Cataphract), 150);
            assert_eq!(p.unique_unit_bonus(data::KESHIG_KIND), 350);
            let c = &view.cities[0];
            let archer = c
                .detail
                .as_ref()
                .unwrap()
                .options
                .iter()
                .find(|o| {
                    o.item
                        == ProductionItem::Unit {
                            unit: UnitKind::Archer,
                        }
                })
                .unwrap();
            p.item_base_value(0, c, archer, &empty_tally())
        };
        let medieval = &[TechId::Horsemanship, TechId::Chivalry];
        let classical = score(&[TechId::Horsemanship], false);
        assert!(classical >= 3300, "{classical}");
        assert_eq!(score(medieval, true), classical);
        assert!(score(medieval, false) < classical);
    }

    #[test]
    fn ranged_relief_and_routine_scoring_never_queue_archer_or_spearman_when_modern_units_unlocked()
    {
        let home = off(8, 8);
        let v = sparta_industrial_view(
            home,
            &[
                (UnitKind::Spearman, 80, 2),
                (UnitKind::Archer, 80, 2),
                (UnitKind::CompositeArcher, 120, 4),
                (UnitKind::Musketman, 240, 8),
                (UnitKind::Arquebusier, 260, 9),
                (UnitKind::Rifleman, 320, 11),
            ],
        );
        let p = normal_planner(&v);
        assert!(
            p.ranged_relief_needed(&v.cities[0]).1,
            "test setup must exercise ranged_relief_needed"
        );
        assert_eq!(p.city_combat_floor(&v.cities[0]), 3);
        let tally = empty_tally();
        let chosen = p.choose_item(0, &v.cities[0], &tally);
        let Some(ProductionItem::Unit { unit }) = chosen else {
            panic!("expected a combat unit choice, got {chosen:?}");
        };
        assert!(
            data::unit_era_tier(unit) >= 3,
            "must queue a Renaissance/Industrial unit instead of obsolete {unit:?}"
        );
    }

    #[test]
    fn resource_blocked_modern_units_still_allow_fallback_to_unblocked_early_units() {
        let home = off(8, 8);
        let mut v = sparta_industrial_view(
            home,
            &[
                (UnitKind::Spearman, 80, 2),
                (UnitKind::Archer, 80, 2),
                (UnitKind::Musketman, 240, 8),
                (UnitKind::Rifleman, 320, 11),
            ],
        );
        for opt in &mut v.cities[0].detail.as_mut().unwrap().options {
            if matches!(
                opt.item,
                ProductionItem::Unit {
                    unit: UnitKind::Musketman | UnitKind::Rifleman
                }
            ) {
                opt.resource_blocker = Some("Needs strategic supply".into());
            }
        }
        let p = normal_planner(&v);
        assert_eq!(p.city_combat_floor(&v.cities[0]), 0);
        let chosen = p.choose_item(0, &v.cities[0], &empty_tally());
        assert!(
            matches!(
                chosen,
                Some(ProductionItem::Unit {
                    unit: UnitKind::Spearman | UnitKind::Archer
                })
            ),
            "when higher-era units are resource-blocked, fallback must remain available: {chosen:?}"
        );
    }

    #[test]
    fn no_obsolete_supply_fallback_refuses_era1_fodder_and_pivots_to_economy_or_walls() {
        let home = off(8, 8);
        let mut v = ViewBuilder::new(28, 18)
            .faction(Faction::Rome)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::IronWorking,
                TechId::Feudalism,
                TechId::Chivalry,
                TechId::Gunpowder,
                TechId::Currency,
            ])
            .city(1, ME, home, 6)
            .walled(1)
            .unit(1, ME, UnitKind::Musketman, home)
            .unit(
                50,
                ENEMY,
                UnitKind::Cuirassier,
                off(home.to_offset().0 + 3, home.to_offset().1),
            )
            .build();
        v.turn = 129;
        v.research.era = 3; // 0-based Era IV Renaissance
        v.players.iter_mut().find(|p| p.id == ME).unwrap().era = 4; // 1-based Era IV Renaissance
        let detail = v.cities[0].detail.as_mut().unwrap();
        let template = detail.options[0].clone();
        let make_opt = |item: ProductionItem, cost: i32, turns: i32, blocked: bool| {
            let mut opt = template.clone();
            opt.item = item;
            opt.cost = cost;
            opt.turns = turns;
            opt.resource_blocker = blocked.then(|| "Needs strategic supply".into());
            opt
        };
        detail.options = vec![
            make_opt(
                ProductionItem::Unit {
                    unit: UnitKind::Spearman,
                },
                80,
                2,
                false,
            ),
            make_opt(
                ProductionItem::Unit {
                    unit: UnitKind::Archer,
                },
                80,
                2,
                false,
            ),
            make_opt(
                ProductionItem::Unit {
                    unit: UnitKind::Musketman,
                },
                240,
                8,
                true,
            ),
            make_opt(
                ProductionItem::Building {
                    building: BuildingKind::Market,
                },
                120,
                4,
                false,
            ),
            make_opt(
                ProductionItem::Building {
                    building: BuildingKind::UpgradeWalls,
                },
                140,
                5,
                false,
            ),
        ];

        let affordable = crate::supply::affordable(&v);
        let p = normal_planner(&affordable);
        assert_eq!(p.city_combat_floor(&affordable.cities[0]), 2);
        let chosen = p.choose_item(0, &affordable.cities[0], &empty_tally());
        assert!(
            !matches!(
                chosen,
                Some(ProductionItem::Unit {
                    unit: UnitKind::Spearman | UnitKind::Archer
                })
            ),
            "Era IV supply-blocked Rome must not train Era I fodder, got {chosen:?}"
        );
        assert!(
            matches!(
                chosen,
                Some(ProductionItem::Building {
                    building: BuildingKind::UpgradeWalls | BuildingKind::Market
                })
            ),
            "supply-blocked city should pivot to UpgradeWalls or Market, got {chosen:?}"
        );
    }

    #[test]
    fn no_obsolete_supply_fallback_preserves_city_saving_defender_for_unwalled_city() {
        use legatum_core::{GameSetup, Terrain, new_game, player_view, resolve_turn};

        // 1. Same-turn lethal attack (`turns_to_fall == Some(1)`): combat precedes production,
        // so a 1-turn Spearman cannot save the city via SetProduction.
        let home = off(8, 8);
        let adj = off(9, 8);
        let mut v_imminent = ViewBuilder::new(28, 18)
            .faction(Faction::Rome)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::IronWorking,
                TechId::Feudalism,
                TechId::Chivalry,
                TechId::Gunpowder,
                TechId::Currency,
            ])
            .city(1, ME, home, 3)
            .unit(50, ENEMY, UnitKind::Spearman, adj)
            .build();
        v_imminent.turn = 129;
        v_imminent.research.era = 3;
        v_imminent
            .players
            .iter_mut()
            .find(|p| p.id == ME)
            .unwrap()
            .era = 4;
        v_imminent.cities[0].hp = 15;
        let p_imminent = normal_planner(&v_imminent);
        assert_eq!(
            p_imminent
                .defense_risk(&v_imminent.cities[0], None)
                .turns_to_fall,
            Some(1),
            "15-HP unwalled city must be forecast to fall on turn 1"
        );
        assert!(
            !p_imminent.obsolete_defender_saves_city(&v_imminent.cities[0], UnitKind::Spearman, 1),
            "1-turn SetProduction must not be treated as saving a same-turn lethal capture"
        );

        // 2. Approaching threat on a real GameState (`front.arrival == 2`): enemy Spearman stands
        // 3 hexes away (distance 3, 2 moves/turn => reaches adjacent on turn 1, attacks city on
        // turn 2). A 1-turn Spearman finishes at end of turn 1 before turn 2's lethal attack and
        // prevents capture when resolved through `resolve_turn`.
        let mut setup = GameSetup::all_ai(1136);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::Rome;
        setup.players[0].difficulty = AiDifficulty::Normal;
        setup.players[1].faction = Faction::Celts;
        setup.players[1].difficulty = AiDifficulty::Normal;
        let mut state = new_game(&setup);
        let me = state.players[0].id;
        let foe = state.players[1].id;
        for tech in [
            TechId::BronzeWorking,
            TechId::IronWorking,
            TechId::Feudalism,
            TechId::Chivalry,
            TechId::Gunpowder,
            TechId::Currency,
        ] {
            state.player_mut(me).techs.insert(tech);
        }
        state.player_mut(me).gold = 0; // no purchase possible; tests production exception
        for t in &mut state.map.tiles {
            if t.owner == Some(me) {
                t.resource = None;
            }
        }
        let mut enemy = state
            .units
            .values()
            .find(|u| u.owner == foe)
            .expect("rival unit")
            .clone();
        state.units.clear();
        let city = state
            .cities
            .values()
            .find(|c| c.owner == me)
            .expect("Roman city")
            .clone();
        let city_id = city.id;
        let city_pos = city.pos;
        // Find a clear land step-in path: city_pos <- adj_pos <- step2_pos <- enemy_pos (dist 3)
        // on flat Grassland/Plains so a 2-move Spearman marches to adj_pos on turn 1 and strikes
        // city_pos on turn 2 (`strike_turns == 2`).
        let (adj_pos, enemy_pos) = city_pos
            .neighbors()
            .into_iter()
            .find_map(|adj| {
                let adj_ok = state
                    .map
                    .get(adj)
                    .is_some_and(|t| t.terrain.is_land() && t.terrain != Terrain::Mountains);
                if !adj_ok {
                    return None;
                }
                let start = city_pos.ring(3).into_iter().find(|&h| {
                    h.distance(adj) == 2
                        && state
                            .map
                            .get(h)
                            .is_some_and(|t| t.terrain.is_land() && t.terrain != Terrain::Mountains)
                })?;
                Some((adj, start))
            })
            .expect("land approach path at distance 3");
        // Flatten terrain along the approach so move cost is 1 per hex.
        for h in city_pos.within(3) {
            if let Some(t) = state.map.get_mut(h)
                && t.terrain.is_land()
            {
                t.terrain = Terrain::Grassland;
            }
            if let Some(idx) = state.map.index(h) {
                state.player_mut(me).explored.set(idx);
            }
        }
        let me_team = state.player(me).team;
        let foe_team = state.player(foe).team;
        if let Some(dip) = state.diplomacy.as_mut()
            && let Some(rel) = dip.relations.iter_mut().find(|r| {
                (r.a == me_team && r.b == foe_team) || (r.b == me_team && r.a == foe_team)
            })
        {
            rel.state = legatum_core::diplomacy::RelationState::War;
        }
        let enemy_id = legatum_core::UnitId(500);
        enemy.id = enemy_id;
        enemy.kind = UnitKind::Spearman;
        enemy.pos = enemy_pos;
        enemy.hp = data::UNIT_HP;
        state.units.insert(enemy_id, enemy);
        // Low HP unwalled city: falls to the approaching enemy on turn 2 without a defender,
        // survives if a 1-turn Spearman spawns at end of turn 1.
        let spear_cost = data::unit_stats_for(Faction::Rome, UnitKind::Spearman).cost;
        {
            let c_mut = state.cities.get_mut(&city_id).unwrap();
            c_mut.hp = 15;
            c_mut.producing = Some(ProductionItem::Building {
                building: BuildingKind::Market,
            });
            c_mut
                .production_banked
                .push(legatum_core::state::BankedProduction {
                    item: ProductionItem::Unit {
                        unit: UnitKind::Spearman,
                    },
                    progress: spear_cost - 1,
                });
        }
        // Make sure the approaching enemy is visible to `me` (e.g. via a friendly Scout nearby).
        let scout_pos = enemy_pos
            .neighbors()
            .into_iter()
            .find(|&h| h != adj_pos && h.distance(city_pos) >= 2 && state.map.get(h).is_some())
            .expect("scout tile");
        let mut scout = state.units[&enemy_id].clone();
        let scout_id = legatum_core::UnitId(501);
        scout.id = scout_id;
        scout.owner = me;
        scout.kind = UnitKind::Scout;
        scout.pos = scout_pos;
        state.units.insert(scout_id, scout);

        let v = player_view(&state, me);
        let aff = crate::supply::affordable(&v);
        let mut p = normal_planner(&aff);
        let cv = aff.cities.iter().find(|c| c.id == city_id).unwrap();
        assert!(
            !p.defense_risk(cv, None).falls,
            "enemy at distance 3 cannot capture on turn 1"
        );
        assert!(
            p.obsolete_defender_saves_city(cv, UnitKind::Spearman, 1),
            "1-turn Spearman finishing before turn-2 arrival must qualify as city-saving"
        );
        p.plan_door_defense();
        let queued_spear = p.orders.iter().any(|o| {
            matches!(
                o,
                Order::SetProduction {
                    city,
                    item: ProductionItem::Unit {
                        unit: UnitKind::Spearman
                    }
                } if *city == city_id
            )
        });
        assert!(
            queued_spear,
            "door_production must queue the city-saving 1-turn Spearman; orders={:?}",
            p.orders
        );

        // Resolve 2 turns in the real engine:
        // - With Spearman queued on turn 1, it spawns before turn 2's attack and the city survives.
        // - Without Spearman (control), the city is captured on turn 2.
        let mut orders_t1_save = std::collections::BTreeMap::new();
        orders_t1_save.insert(
            me,
            vec![Order::SetProduction {
                city: city_id,
                item: ProductionItem::Unit {
                    unit: UnitKind::Spearman,
                },
            }],
        );
        orders_t1_save.insert(
            foe,
            vec![Order::MoveUnit {
                unit: enemy_id,
                to: adj_pos,
            }],
        );
        let (saved_t1, _) = resolve_turn(&state, &orders_t1_save);
        assert!(
            saved_t1
                .units
                .values()
                .any(|u| u.owner == me && u.kind == UnitKind::Spearman && u.pos == city_pos),
            "1-turn Spearman must spawn at end of turn 1 before enemy arrives"
        );
        let mut orders_t2 = std::collections::BTreeMap::new();
        orders_t2.insert(
            foe,
            vec![Order::MoveUnit {
                unit: enemy_id,
                to: city_pos,
            }],
        );
        let (saved_t2, _) = resolve_turn(&saved_t1, &orders_t2);
        assert_eq!(
            saved_t2.cities[&city_id].owner, me,
            "trained Spearman must prevent capture through turn 2 resolved combat"
        );

        let mut orders_t1_ctrl = std::collections::BTreeMap::new();
        orders_t1_ctrl.insert(
            foe,
            vec![Order::MoveUnit {
                unit: enemy_id,
                to: adj_pos,
            }],
        );
        let (ctrl_t1, _) = resolve_turn(&state, &orders_t1_ctrl);
        let (ctrl_t2, _) = resolve_turn(&ctrl_t1, &orders_t2);
        assert!(
            ctrl_t2.cities.get(&city_id).is_none_or(|c| c.owner != me),
            "control without Spearman must lose the city on turn 2"
        );

        // 3. Two-front regression: when an earlier front (offset 1, distance 3) already captures
        // the city before a 2-turn build completes AND a second enemy is visible at offset 2
        // (distance 5), `obsolete_defender_saves_city(..., 2)` must return false rather than
        // evaluating both fronts together at offset 2 with the defender already present.
        let mut two_front_v = ViewBuilder::new(28, 18)
            .faction(Faction::Rome)
            .known_techs(&[
                TechId::BronzeWorking,
                TechId::IronWorking,
                TechId::Feudalism,
                TechId::Chivalry,
                TechId::Gunpowder,
                TechId::Currency,
            ])
            .city(1, ME, home, 3)
            .unit(
                50,
                ENEMY,
                UnitKind::Spearman,
                off(home.to_offset().0 + 3, home.to_offset().1),
            )
            .unit(
                51,
                ENEMY,
                UnitKind::Spearman,
                off(home.to_offset().0 + 5, home.to_offset().1),
            )
            .build();
        two_front_v.turn = 129;
        two_front_v.research.era = 3;
        two_front_v
            .players
            .iter_mut()
            .find(|p| p.id == ME)
            .unwrap()
            .era = 4;
        two_front_v.cities[0].hp = 15;
        let p_two = normal_planner(&two_front_v);
        assert!(
            p_two.obsolete_defender_saves_city(&two_front_v.cities[0], UnitKind::Spearman, 1),
            "1-turn build finishes before offset-1 front and saves the city"
        );
        assert!(
            !p_two.obsolete_defender_saves_city(&two_front_v.cities[0], UnitKind::Spearman, 2),
            "2-turn build must be rejected when offset-1 front already captures before completion"
        );
    }

    #[test]
    fn keep_committed_settler_reads_active_production_stored_when_bank_is_zero() {
        let home = off(8, 8);
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let mut v = ViewBuilder::new(28, 18)
            .faction(Faction::Sparta)
            .city(1, ME, home, 4)
            .unit(9, ENEMY, UnitKind::Rifleman, off(11, 8))
            .producing(1, settler, 171)
            .build();
        let detail = v.cities[0].detail.as_mut().unwrap();
        detail.turns_to_complete = Some(3);
        let opt = detail
            .options
            .iter_mut()
            .find(|o| o.item == settler)
            .expect("Settler option");
        opt.cost = 240;
        opt.production_stored = 171;
        // Core view zeroes `production_banked` for the item currently under way.
        opt.production_banked = 0;

        let p = normal_planner(&v);
        assert!(
            p.keep_committed_settler(&v.cities[0]),
            "171/240 stored Settler must be preserved even when production_banked is 0"
        );
    }

    #[test]
    fn walled_capital_finishes_half_built_knight_instead_of_thrashing_under_threat() {
        let home = off(8, 8);
        let knight = ProductionItem::Unit {
            unit: UnitKind::Knight,
        };
        let mut v = sparta_industrial_view(
            home,
            &[
                (UnitKind::Spearman, 80, 2),
                (UnitKind::Archer, 80, 2),
                (UnitKind::Pikeman, 180, 6),
                (UnitKind::Knight, 220, 3),
                (UnitKind::Musketman, 240, 8),
                (UnitKind::Arquebusier, 260, 9),
            ],
        );
        // Sparta is in Renaissance (Gunpowder, era 3), so Knight (era 2) is NOT obsolete (lag 1).
        v.research.known.retain(|t| *t != TechId::MilitaryScience);
        let detail = v.cities[0].detail.as_mut().unwrap();
        detail.producing = Some(knight);
        detail.production_stored = 126;
        detail.turns_to_complete = Some(3);
        detail
            .options
            .iter_mut()
            .find(|o| o.item == knight)
            .unwrap()
            .production_stored = 126;

        let mut p = normal_planner(&v);
        p.plan_cities();
        let switched = p.orders.iter().find_map(|o| match o {
            Order::SetProduction { city, item } if *city == CityId(1) && *item != knight => {
                Some(*item)
            }
            _ => None,
        });
        assert_eq!(
            switched, None,
            "half-built Knight (126/220) in walled capital should be finished, not swapped to {switched:?}"
        );
    }

    #[test]
    fn nearly_finished_unit_is_kept_while_slow_obsolete_unit_is_replaced() {
        let home = off(8, 8);
        let phalangite = ProductionItem::Unit {
            unit: UnitKind::Phalangite,
        };
        let pikeman = ProductionItem::Unit {
            unit: UnitKind::Pikeman,
        };
        let archer = ProductionItem::Unit {
            unit: UnitKind::Archer,
        };
        let rifleman = ProductionItem::Unit {
            unit: UnitKind::Rifleman,
        };
        let mut v = sparta_industrial_view(
            home,
            &[
                (UnitKind::Archer, 80, 5),
                (UnitKind::Phalangite, 120, 2),
                (UnitKind::Pikeman, 180, 6),
                (UnitKind::Rifleman, 320, 11),
            ],
        );
        {
            let detail = v.cities[0].detail.as_mut().unwrap();
            detail.producing = Some(phalangite);
            detail.production_stored = 84;
            detail.turns_to_complete = Some(2);
            detail
                .options
                .iter_mut()
                .find(|o| o.item == phalangite)
                .unwrap()
                .production_stored = 84;
        }
        let p = normal_planner(&v);
        assert!(
            p.keeps_unit_build(v.cities[0].detail.as_ref().unwrap(), pikeman),
            "2-turns-left Phalangite (84/120) must be finished instead of banked for Pikeman"
        );

        {
            let detail = v.cities[0].detail.as_mut().unwrap();
            detail.producing = Some(archer);
            detail.production_stored = 10;
            detail.turns_to_complete = Some(5);
            detail
                .options
                .iter_mut()
                .find(|o| o.item == archer)
                .unwrap()
                .production_stored = 10;
        }
        let p = normal_planner(&v);
        assert!(
            !p.keeps_unit_build(v.cities[0].detail.as_ref().unwrap(), rifleman),
            "slow obsolete Archer (5 turns left, era lag >= 2) must still be replaceable by Rifleman"
        );
    }

    /// `air_guard_fighters`: with enemy aircraft known, a missing guard Fighter is put into
    /// production (first where a build holds Oil), and once under way no other pass's order
    /// replaces it.
    #[test]
    fn air_guard_fighters_starts_a_fighter_and_keeps_it_under_way() {
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let fighter = ProductionItem::Unit {
            unit: UnitKind::Fighter,
        };
        let mut v = sparta_industrial_view(
            off(8, 8),
            &[(UnitKind::EarlyTank, 300, 6), (UnitKind::Fighter, 400, 8)],
        );
        v.units.retain(|u| u.owner == ME);
        let mut rival = v.cities[0].clone();
        rival.id = legatum_core::CityId(9);
        rival.owner = ENEMY;
        rival.pos = off(13, 8);
        rival.detail = None;
        v.cities.push(rival);
        v.air_sightings.push(legatum_core::view::AirSighting {
            owner: ENEMY,
            kind: UnitKind::Bomber,
            city: legatum_core::CityId(9),
        });
        {
            let detail = v.cities[0].detail.as_mut().unwrap();
            detail.producing = Some(early_tank);
            detail.production_stored = 60;
            detail.turns_to_complete = Some(6);
        }
        let city = legatum_core::CityId(1);
        let mut off_gene = normal_planner(&v);
        off_gene.decisions.air_guard_fighters = 0;
        off_gene.plan_air_guard();
        assert!(off_gene.orders.is_empty());
        let mut p = normal_planner(&v);
        p.decisions.air_guard_fighters = 2;
        p.plan_air_guard();
        assert_eq!(
            p.orders,
            vec![Order::SetProduction {
                city,
                item: fighter
            }]
        );

        v.cities[0].detail.as_mut().unwrap().producing = Some(fighter);
        let mut p = normal_planner(&v);
        p.decisions.air_guard_fighters = 2;
        p.orders = vec![Order::SetProduction {
            city,
            item: early_tank,
        }];
        p.keep_guard_builds();
        assert!(p.orders.is_empty(), "the Fighter under way is finished");
    }

    /// With Jet Engines a Biplane becomes a Jet Fighter, which needs Microchips.
    #[test]
    fn a_biplane_that_cannot_upgrade_is_no_guard_once_fighters_can_be_built() {
        let guards = |offered: UnitKind, chips: i32, planes: UnitKind| {
            let mut v = sparta_industrial_view(off(8, 8), &[(offered, 400, 8)]);
            let seen = ViewBuilder::new(28, 18)
                .city(1, ME, off(8, 8), 6)
                .aircraft(30, planes, 1)
                .aircraft(31, planes, 1)
                .build();
            v.aircraft = seen.aircraft;
            v.rule_experiments.industry = true;
            for a in &mut v.aircraft {
                a.upgrade_options = vec![legatum_core::view::AircraftUpgradeOption {
                    via: UnitKind::Fighter,
                    to: UnitKind::JetFighter,
                    cost: 130,
                }];
            }
            let mut rival = v.cities[0].clone();
            rival.id = legatum_core::CityId(9);
            rival.owner = ENEMY;
            rival.pos = off(13, 8);
            rival.detail = None;
            v.cities.push(rival);
            v.air_sightings.push(legatum_core::view::AirSighting {
                owner: ENEMY,
                kind: UnitKind::Bomber,
                city: legatum_core::CityId(9),
            });
            v.stockpiles = vec![crate::fixture::stockpile(SupplyKind::Microchips, chips, 0)].into();
            let mut p = normal_planner(&v);
            p.decisions.air_guard_fighters = 5;
            p.guard_fighters_missing()
        };
        use UnitKind::{Biplane, Fighter};
        assert_eq!(guards(Fighter, 0, Biplane), 5, "stuck Biplanes");
        assert_eq!(guards(Fighter, 30, Biplane), 3, "they can upgrade");
        assert_eq!(guards(Biplane, 0, Biplane), 3, "nothing better to build");
        assert_eq!(guards(Fighter, 0, Fighter), 3, "Fighters always count");
    }

    /// On Normal, a top-scored aircraft may take the Oil a ground unit under way holds (unless
    /// nearly done), and this turn's aircraft orders claim spare Oil first.
    #[test]
    fn air_oil_lets_an_aircraft_replace_a_ground_oil_build_and_claim_oil_first() {
        let home = off(8, 8);
        let early_tank = ProductionItem::Unit {
            unit: UnitKind::EarlyTank,
        };
        let biplane = ProductionItem::Unit {
            unit: UnitKind::Biplane,
        };
        let mut v = sparta_industrial_view(
            home,
            &[(UnitKind::EarlyTank, 300, 6), (UnitKind::Biplane, 340, 7)],
        );
        {
            let detail = v.cities[0].detail.as_mut().unwrap();
            detail.producing = Some(early_tank);
            detail.production_stored = 60;
            detail.turns_to_complete = Some(6);
        }
        let mut p = normal_planner(&v);
        let d = v.cities[0].detail.as_ref().unwrap();
        assert!(
            !p.keeps_unit_build(d, biplane),
            "the Biplane takes the Early Tank's Oil"
        );
        let mut nearly_done = d.clone();
        nearly_done.turns_to_complete = Some(2);
        assert!(
            p.keeps_unit_build(&nearly_done, biplane),
            "an Early Tank finishing within 2 turns is kept"
        );

        let city = |id| legatum_core::CityId(id);
        let tank = Order::SetProduction {
            city: city(1),
            item: early_tank,
        };
        let plane = Order::SetProduction {
            city: city(2),
            item: biplane,
        };
        let buy = Order::BuyItem {
            city: city(3),
            item: early_tank,
        };
        p.orders = vec![buy.clone(), tank.clone(), plane.clone()];
        p.air_orders_claim_oil_first();
        assert_eq!(p.orders, vec![buy.clone(), plane.clone(), tank.clone()]);

        // Through the materials budget, with three cities and Oil for two: the aircraft outranks
        // a competing ground build, but never a purchase listed before it.
        let mut sv = ViewBuilder::new(28, 18)
            .city(1, ME, off(4, 4), 3)
            .city(2, ME, off(10, 4), 3)
            .city(3, ME, off(16, 4), 3)
            .build();
        sv.stockpiles.push(crate::fixture::stockpile(
            legatum_core::SupplyKind::Oil,
            20,
            0,
        ));
        assert_eq!(
            crate::supply::within_budget(&sv, p.orders.clone()),
            vec![buy.clone(), plane.clone()]
        );
        // A purchase that door defence appended after other production stays ahead of the
        // aircraft: with Oil for one the purchase keeps it.
        let granary = Order::SetProduction {
            city: city(1),
            item: ProductionItem::Building {
                building: legatum_core::BuildingKind::Granary,
            },
        };
        p.orders = vec![granary.clone(), buy.clone(), plane.clone()];
        p.air_orders_claim_oil_first();
        assert_eq!(p.orders, vec![granary.clone(), buy.clone(), plane.clone()]);
        sv.stockpiles[0].held = 10;
        assert_eq!(
            crate::supply::within_budget(&sv, p.orders.clone()),
            vec![granary, buy]
        );
    }

    #[test]
    fn egypt_nile_improvement_value_ignores_production_and_boosts_food() {
        use legatum_core::view::ImprovementPreview;
        use legatum_core::{ImprovementKind, Yields};

        let v = ViewBuilder::new(20, 20)
            .faction(Faction::Egypt)
            .city(1, ME, off(8, 8), 3)
            .build();
        let mut p = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Egypt),
            Faction::Egypt,
            1,
        );
        p.difficulty = AiDifficulty::Normal;

        let template = v.cities[0].detail.as_ref().unwrap().options[0].clone();
        let make_opt = |kind: ImprovementKind, gain: Yields| {
            let mut opt = template.clone();
            opt.item = ProductionItem::Improvement {
                improvement: kind,
                tile: off(9, 8),
            };
            opt.cost = 30;
            opt.turns = 5;
            opt.improvement = Some(ImprovementPreview {
                tile: off(9, 8),
                resource: None,
                gain,
                upgrade: None,
                repair: false,
            });
            opt
        };

        let bare_mine = make_opt(ImprovementKind::Mine, Yields::new(0, 2, 0, 0));
        let farm = make_opt(ImprovementKind::Farm, Yields::new(2, 0, 0, 0));
        assert_eq!(
            p.improvement_value(&bare_mine),
            0,
            "non-strategic Production-only Mine is worth 0 on the Nile"
        );
        assert!(
            p.improvement_value(&farm) > 0,
            "Food-producing Farm must have positive Nile improvement value"
        );

        // Very Easy and Easy preserve the original shared improvement valuation.
        p.difficulty = AiDifficulty::Easy;
        assert!(
            p.improvement_value(&bare_mine) > 0,
            "Easy Egypt preserves pre-Normal improvement valuation"
        );
    }

    #[test]
    fn egypt_grow_instead_ignores_distant_barbarians_beyond_four_hexes() {
        let mut v = ViewBuilder::new(24, 20)
            .faction(Faction::Egypt)
            .city(1, ME, off(8, 8), 3)
            .unit(10, ME, UnitKind::Spearman, off(8, 8))
            .unit(
                20,
                legatum_core::PlayerId::BARBARIAN,
                UnitKind::Spearman,
                off(14, 8),
            )
            .build();
        v.diplomacy.legacy = false;
        let mut p = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Egypt),
            Faction::Egypt,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions = crate::DecisionParams::builtin_for(Faction::Egypt);
        assert!(
            p.egypt_grow_instead(&v.cities[0], UnitKind::Spearman),
            "barbarian 6 hexes away should not suppress Egypt's peacetime growth"
        );

        v.units.iter_mut().find(|u| u.id.0 == 20).unwrap().pos = off(11, 8);
        let mut p2 = Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Egypt),
            Faction::Egypt,
            1,
        );
        p2.difficulty = AiDifficulty::Normal;
        p2.decisions = crate::DecisionParams::builtin_for(Faction::Egypt);
        assert!(
            !p2.egypt_grow_instead(&v.cities[0], UnitKind::Spearman),
            "barbarian 3 hexes away must allow Egypt to train a defender"
        );
    }

    #[test]
    fn very_easy_and_easy_egypt_idle_city_keeps_grow_instead_of_economic_project() {
        let grow = ProductionItem::Project {
            project: legatum_core::IndustryProject::Grow,
        };
        let gold = ProductionItem::Project {
            project: legatum_core::IndustryProject::Gold,
        };
        let mut v = ViewBuilder::new(20, 20)
            .faction(Faction::Egypt)
            .city(1, ME, off(8, 8), 6)
            .build();
        let d = v.cities[0].detail.as_mut().unwrap();
        let template = d.options[0].clone();
        let make_proj = |item| {
            let mut opt = template.clone();
            opt.item = item;
            opt.cost = 0;
            opt.turns = 0;
            opt.buy_cost = None;
            opt.improvement = None;
            opt
        };
        d.options = vec![make_proj(grow), make_proj(gold)];
        d.producing = Some(grow);
        // Make growth payback exceed `egypt_grow_payback` so a spurious Gold project would NOT be
        // turned back into Grow by `egypt_nile_choice`.
        d.growth_threshold = 500;
        d.food_stored = 0;

        for difficulty in [AiDifficulty::VeryEasy, AiDifficulty::Easy] {
            let mut p = Planner::new(
                &v,
                crate::Knobs::for_faction(Faction::Egypt),
                Faction::Egypt,
                1,
            );
            p.difficulty = difficulty;
            let tally = empty_tally();
            assert_eq!(
                p.choose_item(0, &v.cities[0], &tally),
                Some(grow),
                "{difficulty:?} Egypt idle city on Grow must keep Grow instead of falling back to Gold project"
            );
        }
    }
}

#[cfg(test)]
mod coastal_fish_tests {
    use crate::Brain;
    use legatum_core::{
        AiDifficulty, BuildingKind, Faction, GameSetup, ImprovementKind, Order, PlayerId,
        ProductionItem, Resource, SupplyKind, Terrain, new_game, player_view,
    };

    #[test]
    fn existing_improvement_tie_break_ids_are_preserved() {
        assert_eq!(ImprovementKind::Farm as u64, 0);
        assert_eq!(ImprovementKind::Pasture as u64, 1);
        assert_eq!(ImprovementKind::Quarry as u64, 2);
        assert_eq!(ImprovementKind::Mine as u64, 3);
        assert_eq!(ImprovementKind::LumberMill as u64, 4);
        assert_eq!(ImprovementKind::Aquaculture as u64, 5);
        assert_eq!(ImprovementKind::OilWell as u64, 6);
        assert_eq!(ImprovementKind::SaltpetreWorks as u64, 7);
        assert_eq!(ImprovementKind::QuartzMine as u64, 8);
        assert_eq!(ImprovementKind::FishingBoats as u64, 9);
    }

    #[test]
    fn normal_ai_values_and_picks_fishing_boats_on_worked_fish() {
        let mut setup = GameSetup::all_ai(3);
        setup.seed = 932;
        setup.players[0].faction = Faction::Athens;
        setup.players[0].difficulty = AiDifficulty::Normal;
        let mut state = new_game(&setup);
        let owner = PlayerId(0);
        state.turn = 10;
        let city_id = state
            .cities
            .values()
            .find(|c| c.owner == owner)
            .expect("capital")
            .id;
        let city_pos = state.cities[&city_id].pos;

        // Place an owned, worked Coast + Fish tile adjacent to the capital (pop 1 with Granary
        // built) so Fishing Boats competes directly as the peaceful opening food improvement.
        let fish_hex = city_pos
            .neighbors()
            .into_iter()
            .find(|&h| {
                h != city_pos
                    && state.map.get(h).is_some_and(|t| t.city == Some(city_id))
                    && !state.units.values().any(|u| u.pos == h)
            })
            .expect("adjacent owned tile");
        {
            let tile = state.map.get_mut(fish_hex).unwrap();
            tile.terrain = Terrain::Coast;
            tile.resource = Some(Resource::Fish);
            tile.improved = false;
            tile.pillaged = false;
            tile.ruin = false;
            tile.landmark = None;
        }
        {
            let city = state.cities.get_mut(&city_id).unwrap();
            city.population = 1;
            city.producing = None;
            city.buildings.insert(BuildingKind::Granary);
            city.buildings.insert(BuildingKind::Library);
            city.buildings.insert(BuildingKind::Market);
        }
        // Give Athens a balanced peacetime garrison so Normal is past its early military floor and
        // picks an economic build directly.
        let template = state
            .units
            .values()
            .find(|u| u.owner == owner)
            .expect("starting unit")
            .clone();
        let garrison_kinds = [
            legatum_core::UnitKind::Spearman,
            legatum_core::UnitKind::Spearman,
            legatum_core::UnitKind::Archer,
            legatum_core::UnitKind::Horseman,
        ];
        let mut next_uid = state.units.keys().map(|id| id.0).max().unwrap_or(0) + 1;
        let mut added = 0;
        for h in city_pos.within(2) {
            if added >= garrison_kinds.len() {
                break;
            }
            if h == fish_hex
                || state.units.values().any(|u| u.pos == h)
                || state
                    .map
                    .get(h)
                    .is_none_or(|t| !t.terrain.is_land() || t.terrain == Terrain::Mountains)
            {
                continue;
            }
            let id = legatum_core::UnitId(next_uid);
            next_uid += 1;
            let mut u = template.clone();
            u.id = id;
            u.kind = garrison_kinds[added];
            u.pos = h;
            added += 1;
            state.units.insert(id, u);
        }
        // Keep treasury modest so Normal chooses to produce (not only buy) and has no debt crisis.
        state.player_mut(owner).gold = 20;

        let view = player_view(&state, owner);
        let fish_item = ProductionItem::Improvement {
            improvement: ImprovementKind::FishingBoats,
            tile: fish_hex,
        };
        let detail = view
            .cities
            .iter()
            .find(|c| c.id == city_id)
            .and_then(|c| c.detail.as_ref())
            .expect("own city detail");
        let fish_opt = detail
            .options
            .iter()
            .find(|o| o.item == fish_item)
            .expect("FishingBoats option must be offered on worked Fish");

        let mut planner = super::Planner::new(
            &view,
            crate::Knobs::for_faction(Faction::Athens),
            Faction::Athens,
            932,
        );
        planner.difficulty = AiDifficulty::Normal;
        let value = planner.improvement_value(fish_opt);
        assert!(
            value > 0,
            "Normal planner must give positive improvement_value to FishingBoats on Fish, got {value}"
        );

        let mut brain = crate::ScriptedBrain::with_difficulty(
            Faction::Athens,
            932,
            owner,
            AiDifficulty::Normal,
        );
        let orders = brain.plan(&view);
        let picked_boats = orders.iter().any(|o| match *o {
            Order::SetProduction { city, item } | Order::BuyItem { city, item } => {
                city == city_id && item == fish_item
            }
            _ => false,
        });
        assert!(
            picked_boats,
            "Normal AI should pick FishingBoats on worked Fish; orders were: {orders:?}"
        );
    }

    #[test]
    fn mongol_strategic_tile_buy_counts_in_the_air_budget() {
        use legatum_core::resources::Resource;
        use legatum_core::{GameSetup, TechId, Terrain, new_game, player_view};

        let mut setup = GameSetup::all_ai(957);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::Mongols;
        setup.players[0].difficulty = AiDifficulty::Normal;
        setup.players[1].faction = Faction::Sparta;
        setup.players[1].difficulty = AiDifficulty::Normal;
        let mut state = new_game(&setup);
        let me = state.players[0].id;
        state.player_mut(me).techs.insert(TechId::BronzeWorking);
        state.player_mut(me).techs.insert(TechId::IronWorking);
        state.player_mut(me).gold = 400;

        let city = state
            .cities
            .values()
            .find(|c| c.owner == me)
            .expect("mongol capital");
        let city_pos = city.pos;
        let city_id = city.id;
        // Place an explored unowned Iron tile on ring 2 touching our territory.
        let iron_tile = city_pos
            .ring(2)
            .into_iter()
            .find(|&h| {
                state.map.get(h).is_some_and(|t| {
                    t.owner.is_none() && t.terrain.is_land() && t.terrain != Terrain::Mountains
                })
            })
            .expect("ring-2 land tile");
        state.map.get_mut(iron_tile).unwrap().resource = Some(Resource::Iron);
        let idx = state.map.index(iron_tile).expect("tile index");
        state.player_mut(me).explored.set(idx);

        // Build a compact decision view (buyable_tiles omitted) at peace: tile is bought and
        // air::planned_gold_spent counts its exact decision-view quote.
        let mut peace_view = player_view(&state, me);
        for c in &mut peace_view.cities {
            if let Some(d) = c.detail.as_mut() {
                d.buyable_tiles.clear();
            }
        }
        let expected_quote = super::tile_buy_quote(
            &peace_view,
            peace_view.cities.iter().find(|c| c.id == city_id).unwrap(),
            iron_tile,
        )
        .expect("decision-view tile quote");
        assert!(expected_quote > 0);

        let mut brain =
            crate::ScriptedBrain::with_difficulty(Faction::Mongols, 957, me, AiDifficulty::Normal);
        let peace_orders = brain.plan(&peace_view);
        assert!(
            peace_orders
                .iter()
                .any(|o| matches!(o, Order::BuyTile { city, tile } if *city == city_id && *tile == iron_tile)),
            "peaceful Normal Mongols should buy adjacent unowned Iron tile; orders={peace_orders:?}"
        );
        let spent = crate::air::planned_gold_spent(&peace_view, &peace_orders);
        assert!(
            spent >= expected_quote,
            "air::planned_gold_spent ({spent}) must include BuyTile quote ({expected_quote})"
        );
    }

    #[test]
    fn normal_sparta_buys_adjacent_niter_tile_while_easy_and_control_do_not() {
        use legatum_core::resources::Resource;
        use legatum_core::{GameSetup, TechId, Terrain, new_game, player_view};

        let mut setup = GameSetup::all_ai(957);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::Sparta;
        setup.players[0].difficulty = AiDifficulty::Normal;
        setup.players[1].faction = Faction::Germany;
        setup.players[1].difficulty = AiDifficulty::Normal;
        let mut state = new_game(&setup);
        state.turn = 95;
        let me = state.players[0].id;
        state.player_mut(me).techs.insert(TechId::BronzeWorking);
        state.player_mut(me).techs.insert(TechId::IronWorking);
        state.player_mut(me).techs.insert(TechId::Gunpowder);
        state.player_mut(me).gold = 1200;

        let city = state
            .cities
            .values()
            .find(|c| c.owner == me)
            .expect("sparta capital");
        let city_pos = city.pos;
        let city_id = city.id;
        let niter_tile = city_pos
            .ring(2)
            .into_iter()
            .find(|&h| {
                state.map.get(h).is_some_and(|t| {
                    t.owner.is_none() && t.terrain.is_land() && t.terrain != Terrain::Mountains
                })
            })
            .expect("ring-2 land tile");
        state.map.get_mut(niter_tile).unwrap().resource = Some(Resource::Niter);
        let idx = state.map.index(niter_tile).expect("tile index");
        state.player_mut(me).explored.set(idx);

        let view = player_view(&state, me);

        let mut normal =
            crate::ScriptedBrain::with_difficulty(Faction::Sparta, 957, me, AiDifficulty::Normal);
        let normal_orders = normal.plan(&view);
        assert!(
            normal_orders.iter().any(
                |o| matches!(o, Order::BuyTile { city, tile } if *city == city_id && *tile == niter_tile)
            ),
            "Normal Sparta should buy adjacent unowned Niter tile; orders={normal_orders:?}"
        );

        let mut easy =
            crate::ScriptedBrain::with_difficulty(Faction::Sparta, 957, me, AiDifficulty::Easy);
        let easy_orders = easy.plan(&view);
        assert!(
            !easy_orders.iter().any(
                |o| matches!(o, Order::BuyTile { city, tile } if *city == city_id && *tile == niter_tile)
            ),
            "Easy Sparta should not buy strategic tiles; orders={easy_orders:?}"
        );
    }

    #[test]
    fn normal_sparta_strategic_iron_mine_receives_priority_bonus() {
        use legatum_core::resources::Resource;
        use legatum_core::{GameSetup, ImprovementKind, TechId, Terrain, new_game, player_view};

        let mut setup = GameSetup::all_ai(957);
        setup.players.truncate(2);
        setup.players[0].faction = Faction::Sparta;
        setup.players[0].difficulty = AiDifficulty::Normal;
        setup.players[1].faction = Faction::Germany;
        setup.players[1].difficulty = AiDifficulty::Normal;
        let mut state = new_game(&setup);
        let me = state.players[0].id;
        state.player_mut(me).techs.insert(TechId::BronzeWorking);
        state.player_mut(me).techs.insert(TechId::IronWorking);

        let city = state
            .cities
            .values()
            .find(|c| c.owner == me)
            .expect("sparta capital");
        let city_pos = city.pos;
        let iron_tile = city_pos
            .ring(1)
            .into_iter()
            .find(|&h| {
                state.map.get(h).is_some_and(|t| {
                    t.owner == Some(me) && t.terrain.is_land() && t.terrain != Terrain::Mountains
                })
            })
            .expect("ring-1 owned land tile");
        state.map.get_mut(city_pos).unwrap().resource = None;
        state.map.get_mut(iron_tile).unwrap().resource = Some(Resource::Iron);

        let view = player_view(&state, me);
        let mine_opt = view
            .cities
            .iter()
            .find(|c| c.owner == me)
            .and_then(|c| c.detail.as_ref())
            .and_then(|d| {
                d.options.iter().find(|o| {
                    matches!(
                        o.item,
                        ProductionItem::Improvement {
                            improvement: ImprovementKind::Mine,
                            tile,
                        } if tile == iron_tile
                    )
                })
            })
            .expect("Iron Mine option on owned ring-1 tile");

        let score = |difficulty: AiDifficulty| {
            let mut p = crate::scripted::Planner::new(
                &view,
                crate::Knobs::for_faction(Faction::Sparta),
                Faction::Sparta,
                1,
            );
            p.difficulty = difficulty;
            p.decisions = crate::AiParams::default().decisions_for(Faction::Sparta, difficulty);
            p.improvement_value(mine_opt)
        };

        let normal_on = score(AiDifficulty::Normal);
        let easy_on = score(AiDifficulty::Easy);
        assert_eq!(
            normal_on - easy_on,
            1200,
            "Normal Sparta should get +1200 strategic Mine bonus over Easy (normal={normal_on}, easy={easy_on}, imp={:?}, stockpiles={:?})",
            mine_opt.improvement,
            view.stockpiles
        );
    }

    #[test]
    fn normal_mongols_unwalled_war_drops_committed_settler_and_peace_control() {
        use crate::fixture::{ENEMY, ME, ViewBuilder, off};
        let settler = ProductionItem::Unit {
            unit: legatum_core::UnitKind::Settler,
        };
        let mut v = ViewBuilder::new(28, 18)
            .faction(Faction::Mongols)
            .city(1, ME, off(6, 8), 4)
            .city(10, ENEMY, off(20, 8), 4)
            .unit(1, ME, legatum_core::UnitKind::Horseman, off(6, 8))
            .producing(1, settler, 171)
            .build();
        let d = v.cities[0].detail.as_mut().unwrap();
        d.turns_to_complete = Some(3);
        let opt = d.options.iter_mut().find(|o| o.item == settler).unwrap();
        (opt.cost, opt.production_stored, opt.production_banked) = (240, 171, 0);
        let keeps = |v: &legatum_core::PlayerView| {
            let mut p = crate::scripted::Planner::new(
                v,
                crate::Knobs::for_faction(Faction::Mongols),
                Faction::Mongols,
                1,
            );
            p.difficulty = AiDifficulty::Normal;
            p.decisions =
                crate::AiParams::default().decisions_for(Faction::Mongols, AiDifficulty::Normal);
            p.keep_committed_settler(&v.cities[0])
        };
        v.diplomacy.legacy = true;
        assert!(
            !keeps(&v),
            "unwalled Normal Mongols at war with < cities+2 army drops Settler"
        );
        v.diplomacy.legacy = false;
        v.diplomacy.relations.clear();
        assert!(
            keeps(&v),
            "peaceful Normal Mongols control preserves half-built Settler"
        );
    }

    #[test]
    fn normal_germany_settler_guard_requires_enabled_and_held_ruhr_foundries() {
        use crate::Knobs;
        use crate::fixture::{ME, ViewBuilder, off};
        use crate::scripted::Planner;
        use legatum_core::UnitKind;
        let mut v = ViewBuilder::new(24, 18)
            .faction(Faction::Germany)
            .city(1, ME, off(6, 6), 4)
            .build();
        crate::fixture::begin_great_deed(&mut v);
        v.turn = 120;
        v.players[0].faction_goal_done = true;
        v.standings.push(legatum_core::view::TeamStanding {
            team: v.team,
            members: vec![ME],
            vp: 10,
            target: 10,
            victory_hold: Some(legatum_core::view::VictoryHold {
                turns_held: 3,
                turns_needed: 10,
            }),
            fought: true,
        });
        let settler = ProductionItem::Unit {
            unit: UnitKind::Settler,
        };
        let opt = v.cities[0]
            .detail
            .as_ref()
            .unwrap()
            .options
            .iter()
            .find(|o| o.item == settler)
            .unwrap()
            .clone();
        let tally = super::Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 1,
        };
        let score = |view: &legatum_core::PlayerView| {
            let mut p = Planner::new(
                view,
                Knobs::for_faction(Faction::Germany),
                Faction::Germany,
                7,
            );
            p.difficulty = AiDifficulty::Normal;
            p.item_base_value(0, &view.cities[0], &opt, &tally)
        };
        assert_eq!(
            score(&v),
            0,
            "held Ruhr Foundries during hold suppresses Settler"
        );
        v.rule_experiments
            .faction_rules_off
            .insert(legatum_core::experiments::FactionRule::GermanyGoal);
        assert!(
            score(&v) > 0,
            "GermanyGoal switched off must not suppress Settler"
        );
    }

    #[test]
    fn normal_germany_surgical_raze_requires_positive_vp_shortfall() {
        use crate::Knobs;
        use crate::fixture::{ME, ViewBuilder, off};
        use crate::scripted::Planner;
        let mut v = ViewBuilder::new(24, 18)
            .faction(Faction::Germany)
            .known_techs(&[legatum_core::TechId::IronWorking])
            .city(1, ME, off(3, 4), 4)
            .city(2, ME, off(6, 4), 4)
            .city(3, ME, off(9, 4), 4)
            .city(4, ME, off(12, 4), 4)
            .city(5, ME, off(15, 4), 4)
            .city(6, ME, off(18, 4), 2)
            .build();
        crate::fixture::begin_great_deed(&mut v);
        for c in &mut v.cities[0..5] {
            c.detail
                .as_mut()
                .unwrap()
                .buildings
                .push(BuildingKind::Forge);
        }
        let d6 = v.cities[5].detail.as_mut().unwrap();
        d6.captured = true;
        d6.former_owner = Some(legatum_core::PlayerId(1));
        v.players[0].faction_goal_done = false;
        v.standings.push(legatum_core::view::TeamStanding {
            team: v.team,
            members: vec![ME],
            vp: 8,
            target: 10,
            victory_hold: None,
            fought: true,
        });
        let razed = |view: &legatum_core::PlayerView| {
            let mut p = Planner::new(
                view,
                Knobs::for_faction(Faction::Germany),
                Faction::Germany,
                7,
            );
            p.difficulty = AiDifficulty::Normal;
            p.plan_raze();
            p.orders
                .iter()
                .filter_map(|o| match o {
                    Order::Raze { city, razing: true } => Some(*city),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(
            razed(&v).is_empty(),
            "pop-2 blocker survives this turn, so immediate-win Ruhr shortcut must not fire"
        );
        v.cities[5].population = 1;
        assert_eq!(
            razed(&v),
            vec![legatum_core::CityId(6)],
            "2 VP short razes sole pop-1 Forge-less non-capital blocker"
        );
        v.standings[0].vp = 10;
        assert!(
            razed(&v).is_empty(),
            "already at target VP (short == 0) must not raze"
        );
    }

    #[test]
    fn india_unfunded_troop_and_diwan_reserved_fall_back_to_idle_project_when_store_full() {
        use crate::Knobs;
        use crate::fixture::{ENEMY, ME, ViewBuilder, off};
        use crate::production::Tally;
        use crate::scripted::Planner;
        use legatum_core::{IndustryProject, UnitKind};

        let mut v = ViewBuilder::new(24, 18)
            .faction(Faction::India)
            .gold(2)
            .city(1, ME, off(6, 6), 6)
            .unit(10, ENEMY, UnitKind::Spearman, off(11, 6))
            .build();
        v.turn = 120;
        v.economy.gold_per_turn.total = -5;
        let gold_proj = ProductionItem::Project {
            project: IndustryProject::Gold,
        };
        let science_proj = ProductionItem::Project {
            project: IndustryProject::Science,
        };
        let diwan = ProductionItem::Building {
            building: BuildingKind::ImperialDiwan,
        };
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.options.retain(|o| {
                matches!(
                    o.item,
                    ProductionItem::Unit {
                        unit: UnitKind::Spearman
                    } | ProductionItem::Project {
                        project: IndustryProject::Gold | IndustryProject::Science
                    }
                )
            });
            d.production_stored = d.idle_production_cap;
            d.yields.total.production = 10;
        }
        let tally = Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        let mut p = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 7);
        p.difficulty = AiDifficulty::Normal;
        assert_eq!(
            p.choose_item(0, &v.cities[0], &tally),
            Some(gold_proj),
            "mature India city with unfunded troop and full idle bank must run Gold project"
        );

        // When the idle bank still has room, keep idling to bank Production.
        v.cities[0].detail.as_mut().unwrap().production_stored = 0;
        let mut p_bank = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 7);
        p_bank.difficulty = AiDifficulty::Normal;
        assert_eq!(
            p_bank.choose_item(0, &v.cities[0], &tally),
            None,
            "unfunded troop fallback should still bank Production while below idle cap"
        );

        // Same idle-project fallback when a second mature city only has a reserved Imperial Diwan.
        v.economy.gold_per_turn.total = 20;
        v.economy.gold = 500;
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.production_stored = d.idle_production_cap;
            d.options
                .retain(|o| matches!(o.item, ProductionItem::Project { .. }));
            let mut diwan_opt = d.options[0].clone();
            diwan_opt.item = diwan;
            diwan_opt.cost = 120;
            diwan_opt.turns = 12;
            d.options.push(diwan_opt);
        }
        let mut p_diwan = Planner::new(&v, Knobs::for_faction(Faction::India), Faction::India, 7);
        p_diwan.difficulty = AiDifficulty::Normal;
        p_diwan.orders.push(Order::SetProduction {
            city: legatum_core::CityId(99),
            item: diwan,
        });
        assert_eq!(
            p_diwan.choose_item(0, &v.cities[0], &tally),
            Some(science_proj),
            "mature India city blocked by reserved Diwan with full idle bank must run Science project"
        );
    }

    #[test]
    fn normal_inca_mita_granary_fast_improvement_and_great_work_gate_keep_easy_unchanged() {
        use crate::Knobs;
        use crate::fixture::{ME, ViewBuilder, off};
        use crate::investment::WorkPlan;
        use crate::production::Tally;
        use crate::scripted::Planner;
        use legatum_core::CityId;

        let mut v = ViewBuilder::new(24, 18)
            .faction(Faction::Inca)
            .known_techs(&[legatum_core::TechId::Irrigation])
            .city(1, ME, off(6, 6), 3)
            .build();
        crate::fixture::begin_wonder(&mut v, CityId(1));
        v.turn = 25;
        assert!(v.rule_experiments.inca_mita());

        let tally = Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };

        let make_planner = |difficulty: AiDifficulty| {
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::Inca), Faction::Inca, 7);
            p.difficulty = difficulty;
            p.work_plan = Some(WorkPlan {
                building: BuildingKind::MaribDam,
                host: CityId(1),
                steps: vec![(CityId(1), BuildingKind::MaribDam)],
                research: Default::default(),
                turns: 20,
            })
            .into();
            p
        };

        let normal = make_planner(AiDifficulty::Normal);
        let easy = make_planner(AiDifficulty::Easy);
        let detail = v.cities[0].detail.as_ref().unwrap();

        // 1. Granary-first (+2200) on unthreatened early Normal Inca capital; Easy unchanged.
        let granary_opt = detail
            .options
            .iter()
            .find(|o| {
                o.item
                    == ProductionItem::Building {
                        building: BuildingKind::Granary,
                    }
            })
            .expect("Granary option present");
        let normal_granary = normal.item_base_value(0, &v.cities[0], granary_opt, &tally);
        let easy_granary = easy.item_base_value(0, &v.cities[0], granary_opt, &tally);
        assert_eq!(
            normal_granary - easy_granary,
            2200,
            "Normal Inca must add +2200 early Granary boost over Easy"
        );

        // 2. Fast Mit'a tile improvement (<= 3 turns, turn <= 60) adds +450 on Normal; Easy unchanged.
        let mut imp_opt = granary_opt.clone();
        imp_opt.item = ProductionItem::Improvement {
            improvement: legatum_core::ImprovementKind::Farm,
            tile: off(7, 6),
        };
        imp_opt.cost = 20;
        imp_opt.turns = 2;
        imp_opt.improvement = Some(legatum_core::view::ImprovementPreview {
            tile: off(7, 6),
            resource: None,
            gain: legatum_core::Yields::new(2, 0, 0, 0),
            upgrade: None,
            repair: false,
        });
        let normal_imp = normal.item_base_value(0, &v.cities[0], &imp_opt, &tally);
        let easy_imp = easy.item_base_value(0, &v.cities[0], &imp_opt, &tally);
        assert_eq!(
            normal_imp - easy_imp,
            450,
            "Normal Inca must add +450 for <=3-turn Mit'a improvements before T60"
        );

        // Slow improvements (> 3 turns) do not receive the Mit'a opening boost.
        let mut slow_imp_opt = imp_opt.clone();
        slow_imp_opt.turns = 4;
        assert_eq!(
            normal.item_base_value(0, &v.cities[0], &slow_imp_opt, &tally),
            easy.item_base_value(0, &v.cities[0], &slow_imp_opt, &tally),
            "improvements taking > 3 turns must not receive the fast Mit'a opening boost"
        );

        // 3. Great Work gated while cities < 5 && turn < 80 on Normal Inca; Easy still scores it.
        let mut work_opt = granary_opt.clone();
        work_opt.item = ProductionItem::Building {
            building: BuildingKind::MaribDam,
        };
        work_opt.cost = 200;
        work_opt.turns = 20;
        assert_eq!(
            normal.item_base_value(0, &v.cities[0], &work_opt, &tally),
            0,
            "Normal Inca with < 5 cities before T80 must defer Great Works"
        );
        assert!(
            easy.item_base_value(0, &v.cities[0], &work_opt, &tally) > 0,
            "Easy Inca Great Work scoring must stay unchanged"
        );
    }

    #[test]
    fn normal_athens_opening_granary_workshop_weak_market_and_great_work_gate_keep_easy_unchanged()
    {
        use crate::Knobs;
        use crate::fixture::{ME, ViewBuilder, off};
        use crate::investment::WorkPlan;
        use crate::production::Tally;
        use crate::scripted::Planner;
        use legatum_core::CityId;

        let mut v = ViewBuilder::new(24, 18)
            .faction(Faction::Athens)
            .known_techs(&[
                legatum_core::TechId::Irrigation,
                legatum_core::TechId::BronzeWorking,
                legatum_core::TechId::Currency,
            ])
            .city(1, ME, off(6, 6), 3)
            .build();
        crate::fixture::begin_wonder(&mut v, CityId(1));
        v.turn = 25;

        let tally = Tally {
            army: 0,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };

        let make_planner = |difficulty: AiDifficulty| {
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::Athens), Faction::Athens, 7);
            p.difficulty = difficulty;
            p.work_plan = Some(WorkPlan {
                building: BuildingKind::MaribDam,
                host: CityId(1),
                steps: vec![(CityId(1), BuildingKind::MaribDam)],
                research: Default::default(),
                turns: 20,
            })
            .into();
            p
        };
        let normal = make_planner(AiDifficulty::Normal);
        let easy = make_planner(AiDifficulty::Easy);
        let detail = v.cities[0].detail.as_ref().expect("city detail");
        let opt_for = |building: BuildingKind| {
            detail
                .options
                .iter()
                .find(|o| o.item == ProductionItem::Building { building })
                .unwrap_or_else(|| panic!("{building:?} option present"))
                .clone()
        };

        let granary = opt_for(BuildingKind::Granary);
        assert_eq!(
            normal.item_base_value(0, &v.cities[0], &granary, &tally)
                - easy.item_base_value(0, &v.cities[0], &granary, &tally),
            2200
        );

        let workshop = opt_for(BuildingKind::Workshop);
        assert_eq!(
            normal.item_base_value(0, &v.cities[0], &workshop, &tally)
                - easy.item_base_value(0, &v.cities[0], &workshop, &tally),
            1800
        );

        let market = opt_for(BuildingKind::Market);
        assert!(
            normal.item_base_value(0, &v.cities[0], &market, &tally)
                < easy.item_base_value(0, &v.cities[0], &market, &tally),
            "Normal Athens must discount nerfed +1 Gold Market relative to Easy"
        );

        let mut work_opt = granary;
        work_opt.item = ProductionItem::Building {
            building: BuildingKind::MaribDam,
        };
        work_opt.cost = 200;
        work_opt.turns = 20;
        assert_eq!(
            normal.item_base_value(0, &v.cities[0], &work_opt, &tally),
            0
        );
        assert!(easy.item_base_value(0, &v.cities[0], &work_opt, &tally) > 0);
    }

    #[test]
    fn normal_armour_matches_infantry_kind_bonus_and_skips_post_triangle_melee_penalty() {
        use crate::fixture::{ENEMY, ME, ViewBuilder, off};
        use crate::knobs::Knobs;
        use crate::production::Tally;
        use crate::scripted::Planner;
        use legatum_core::{UnitKind, data};
        let mut v = ViewBuilder::new(24, 16)
            .faction(Faction::Rome)
            .known_techs(&[
                legatum_core::TechId::Combustion,
                legatum_core::TechId::ReplaceableParts,
                legatum_core::TechId::MassMobilisation,
                legatum_core::TechId::ArmouredWarfare,
            ])
            .city_with_detail(1, ME, off(5, 5), 6)
            .city(2, ENEMY, off(14, 5), 6)
            .unit(10, ENEMY, UnitKind::Infantry, off(10, 5))
            .unit(11, ENEMY, UnitKind::Infantry, off(11, 5))
            .unit(12, ENEMY, UnitKind::Infantry, off(11, 6))
            .build();
        v.turn = 140;
        let make_planner = |difficulty: AiDifficulty| {
            let mut p = Planner::new(&v, Knobs::for_faction(Faction::Rome), Faction::Rome, 1);
            p.difficulty = difficulty;
            p
        };
        let normal = make_planner(AiDifficulty::Normal);
        let easy = make_planner(AiDifficulty::Easy);
        assert!(
            normal.composition_bonus(UnitKind::Tank) > normal.composition_bonus(UnitKind::Infantry),
            "Normal Tank ({}) must outscore Infantry ({}) against enemy Infantry once triangle ends",
            normal.composition_bonus(UnitKind::Tank),
            normal.composition_bonus(UnitKind::Infantry),
        );
        assert!(
            normal.composition_bonus(UnitKind::Tank) > easy.composition_bonus(UnitKind::Tank),
            "Normal post-triangle Tank composition_bonus must exceed Easy's penalized value",
        );

        let tally = Tally {
            army: 1,
            rangers: 0,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        let base_opt = v.cities[0].detail.as_ref().unwrap().options[0].clone();
        let make_opt = |unit: UnitKind| {
            let mut o = base_opt.clone();
            o.item = ProductionItem::Unit { unit };
            o.cost = data::unit_stats(unit).cost;
            o.turns = 4;
            o.resource_blocker = None;
            o
        };
        let tank_val = normal.item_base_value(0, &v.cities[0], &make_opt(UnitKind::Tank), &tally);
        let inf_val =
            normal.item_base_value(0, &v.cities[0], &make_opt(UnitKind::Infantry), &tally);
        assert!(
            tank_val > inf_val,
            "Normal Tank item_base_value ({tank_val}) must outscore Infantry ({inf_val})",
        );
        let et_val =
            normal.item_base_value(0, &v.cities[0], &make_opt(UnitKind::EarlyTank), &tally);
        let ti_val =
            normal.item_base_value(0, &v.cities[0], &make_opt(UnitKind::TrenchInfantry), &tally);
        assert!(
            et_val >= ti_val,
            "Normal EarlyTank item_base_value ({et_val}) should not trail TrenchInfantry ({ti_val}) by -575",
        );
    }

    #[test]
    fn normal_no_obsolete_unit_buys_skips_ancient_spearman_in_medieval_era() {
        use super::Tally;
        use legatum_core::UnitKind;
        let mut v = crate::fixture::ViewBuilder::new(16, 16)
            .faction(Faction::Germany)
            .city(0, crate::fixture::ME, crate::fixture::off(4, 4), 4)
            .gold(800)
            .build();
        v.players[crate::fixture::ME.0 as usize].era = 3; // era 3 (Spearman tier <= 1, tier + 1 < 3)
        if let Some(d) = v.cities[0].detail.as_mut() {
            d.options.retain(|o| {
                matches!(
                    o.item,
                    ProductionItem::Unit {
                        unit: UnitKind::Spearman
                    }
                )
            });
            for o in &mut d.options {
                o.buy_cost = Some(100);
                o.buy_block = None;
            }
        }
        let run = |difficulty: AiDifficulty| {
            let mut p = crate::scripted::Planner::new(
                &v,
                crate::Knobs::for_faction(Faction::Germany),
                Faction::Germany,
                1,
            );
            p.difficulty = difficulty;
            p.decisions =
                crate::DecisionParams::builtin_for_difficulty(Faction::Germany, difficulty);
            let mut tally = Tally {
                army: 1,
                rangers: 0,
                scouts: 0,
                settler_pipeline: 0,
                relay_started: false,
                sites: 0,
            };
            p.buy_surplus_army(&mut tally, 0);
            p.orders.iter().any(|o| {
                matches!(
                    o,
                    Order::BuyItem {
                        item: ProductionItem::Unit {
                            unit: UnitKind::Spearman
                        },
                        ..
                    }
                )
            })
        };
        assert!(
            !run(AiDifficulty::Normal),
            "Normal Germany must not buy Ancient Spearman in Medieval era"
        );
        assert!(run(AiDifficulty::Easy), "Easy difficulty remains unchanged");
    }

    #[test]
    fn local_defense_invalidates_after_remove_own_unit() {
        use super::{attack_power, defense_power};
        use crate::fixture::{ME, ViewBuilder, off};
        use legatum_core::UnitKind;
        let view = ViewBuilder::new(14, 10)
            .faction(Faction::Sparta)
            .city(1, ME, off(5, 5), 3)
            .unit(10, ME, UnitKind::Archer, off(4, 5))
            .unit(11, ME, UnitKind::Spearman, off(6, 5))
            .build();
        let mut p = crate::scripted::Planner::new(
            &view,
            crate::Knobs::for_faction(Faction::Sparta),
            Faction::Sparta,
            1,
        );
        let city = view.cities[0].clone();
        let before = p.local_defense(&city);
        assert!(before > 0);
        // Warm cache, then disband unit 11 mid-turn.
        assert_eq!(p.local_defense(&city), before);
        p.remove_own_unit(legatum_core::UnitId(11));
        let after = p.local_defense(&city);
        assert!(
            after < before,
            "local_defense must drop after remove_own_unit: before={before}, after={after}"
        );
        let expected: i32 = p
            .ctx
            .own_units
            .iter()
            .filter(|u| u.military && u.kind != UnitKind::Scout && u.pos.distance(city.pos) <= 2)
            .map(|u| defense_power(&view, u).max(attack_power(&view, u)))
            .sum();
        assert_eq!(after, expected);
    }

    #[test]
    fn industry_egypt_plan_buy_caps_stripped_workshops_at_three_in_one_turn() {
        use super::Tally;
        use crate::fixture::{ME, ViewBuilder, off};
        use legatum_core::TechId;

        let mut v = ViewBuilder::new(28, 16)
            .faction(Faction::Egypt)
            .city_with_detail(1, ME, off(3, 5), 6)
            .city_with_detail(2, ME, off(9, 5), 6)
            .city_with_detail(3, ME, off(15, 5), 6)
            .city_with_detail(4, ME, off(21, 5), 6)
            .gold(4_000)
            .known_techs(&[TechId::BronzeWorking, TechId::Industrialization])
            .build();
        v.rule_experiments.industry = true;
        v.players[ME.0 as usize].era = 4;
        v.economy.gold_per_turn.total = 120;
        for c in &mut v.cities {
            let d = c.detail.as_mut().unwrap();
            d.yields.total.food = 18;
            let tpl = d.options[0].clone();
            let mut ws = tpl;
            ws.item = ProductionItem::Building {
                building: BuildingKind::Workshop,
            };
            ws.cost = 60;
            ws.turns = 4;
            ws.buy_cost = Some(120);
            ws.buy_block = None;
            ws.resource_blocker = None;
            ws.yields = d.yields.clone();
            d.options = vec![ws];
        }

        let mut p = crate::scripted::Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Egypt),
            Faction::Egypt,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Egypt, AiDifficulty::Normal);
        let mut tally = Tally {
            army: 4,
            rangers: 1,
            scouts: 1,
            settler_pipeline: 0,
            relay_started: false,
            sites: 0,
        };
        p.plan_buy(&mut tally);
        let bought_workshops = p
            .orders
            .iter()
            .filter(|o| {
                matches!(
                    o,
                    Order::BuyItem {
                        item: ProductionItem::Building {
                            building: BuildingKind::Workshop
                        },
                        ..
                    }
                )
            })
            .count();
        assert_eq!(
            bought_workshops, 3,
            "Egypt must buy at most 3 stripped Workshops in one turn across 4 eligible Nile cities: {:?}",
            p.orders
        );
    }

    #[test]
    fn a_city_banks_production_only_while_iron_for_the_better_unit_beats_the_bank() {
        use crate::fixture::{ME, ViewBuilder, off, stockpile};
        use legatum_core::{TechId, UnitKind};

        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::Germany)
            .city_with_detail(1, ME, off(4, 5), 4)
            .known_techs(&[TechId::IronWorking, TechId::Mathematics])
            .build();
        let mut saves = |held, income, stored| {
            v.stockpiles = vec![stockpile(SupplyKind::Iron, held, income)].into();
            v.cities[0].detail.as_mut().unwrap().production_stored = stored;
            let p = crate::fixture::planner(&v, 1);
            p.saves_for_better(0, &v.cities[0], UnitKind::Spearman)
                .is_some()
        };
        // Six turns until Iron for a Phalangite, and room to bank fifteen turns of Production.
        assert!(saves(4, 1, 0));
        assert!(!saves(4, 1, 50), "the bank fills in two turns");
        assert!(!saves(4, 0, 0), "no Iron comes in");
        assert!(!saves(10, 1, 0), "a Phalangite can start now");
    }

    #[test]
    fn industry_queued_bomber_does_not_double_reserve_machines() {
        use crate::fixture::{ME, ViewBuilder, off};
        use legatum_core::{CityId, TechId, UnitKind};

        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::Germany)
            .city_with_detail(1, ME, off(4, 5), 6)
            .city_with_detail(2, ME, off(10, 5), 6)
            .known_techs(&[TechId::Combustion, TechId::Flight, TechId::AirPower])
            .build();
        v.rule_experiments.industry = true;
        v.cities[0].detail.as_mut().unwrap().producing = Some(ProductionItem::Unit {
            unit: UnitKind::Bomber,
        });
        v.industry = Some(legatum_core::industry::IndustryView {
            factory_cities: vec![CityId(1), CityId(2)],
            ..Default::default()
        });
        v.stockpiles = vec![legatum_core::stockpile::StockpileView {
            set_aside: 30,
            ..crate::fixture::stockpile(SupplyKind::Machines, 60, 0)
        }]
        .into();
        let mut p = crate::scripted::Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Germany, AiDifficulty::Normal);
        assert_eq!(p.own_bombers_in_flight_or_queue(), 1);
        assert_eq!(p.stock_left().uses(SupplyKind::Machines), 1);
        assert!(
            !p.bombers_need(
                &[legatum_core::industry::Cost {
                    kind: SupplyKind::Machines,
                    amount: 30
                }],
                &p.orders
            ),
            "the Bomber in progress has its Machines set aside and satisfies the 1-Bomber Industry target"
        );
    }

    #[test]
    fn industry_surplus_purchase_generation_replacement_does_not_displace_factory() {
        use crate::fixture::{ME, ViewBuilder, off};
        use legatum_core::{CityId, TechId, UnitKind};

        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::Germany)
            .city_with_detail(1, ME, off(4, 5), 6)
            .city_with_detail(2, ME, off(10, 5), 6)
            .gold(2_500)
            .known_techs(&[
                TechId::Gunpowder,
                TechId::Industrialization,
                TechId::Rifling,
            ])
            .build();
        v.rule_experiments.industry = true;
        v.players[ME.0 as usize].era = 4;
        v.economy.gold_per_turn.total = 80;
        for c in &mut v.cities {
            let d = c.detail.as_mut().unwrap();
            d.buildings = vec![BuildingKind::Workshop, BuildingKind::Forge];
            let tpl = d.options[0].clone();
            let mut musket = tpl.clone();
            musket.item = ProductionItem::Unit {
                unit: UnitKind::Musketman,
            };
            musket.cost = 120;
            musket.turns = 4;
            musket.buy_cost = Some(220);
            musket.buy_block = None;
            musket.resource_blocker = None;
            musket.supply_need = None;
            let mut rifle = tpl.clone();
            rifle.item = ProductionItem::Unit {
                unit: UnitKind::Rifleman,
            };
            rifle.cost = 180;
            rifle.turns = 6;
            rifle.buy_cost = Some(300);
            rifle.buy_block = None;
            rifle.resource_blocker = None;
            rifle.supply_need = None;
            let mut factory = tpl;
            factory.item = ProductionItem::Building {
                building: BuildingKind::Factory,
            };
            factory.cost = 240;
            factory.turns = 1;
            factory.buy_cost = Some(480);
            factory.buy_block = None;
            factory.resource_blocker = None;
            factory.supply_need = None;
            d.options = vec![musket, rifle, factory];
        }
        v.stockpiles = vec![
            crate::fixture::stockpile(legatum_core::SupplyKind::Niter, 20, 2),
            crate::fixture::stockpile(legatum_core::SupplyKind::Coal, 50, 1),
            crate::fixture::stockpile(legatum_core::SupplyKind::Steel, 50, 1),
        ]
        .into();

        // City planning, generation enforcement and the materials budget together:
        // one Factory must survive and no surplus Rifleman may displace it.
        let mut p = crate::scripted::Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Germany, AiDifficulty::Normal);
        p.plan_cities();
        p.enforce_purchase_generation();
        let budgeted = crate::supply::within_budget(&v, p.orders);
        assert!(
            budgeted.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    item: ProductionItem::Building {
                        building: BuildingKind::Factory
                    },
                    ..
                } | Order::BuyItem {
                    item: ProductionItem::Building {
                        building: BuildingKind::Factory
                    },
                    ..
                }
            )),
            "at least one Factory must survive generation enforcement and final budgeting: {budgeted:?}"
        );

        // Direct generation-pass check: a Factory start survives alongside a Rifleman.
        let mut p2 = crate::scripted::Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p2.difficulty = AiDifficulty::Normal;
        p2.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Germany, AiDifficulty::Normal);
        p2.orders.push(Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Musketman,
            },
        });
        p2.orders.push(Order::SetProduction {
            city: CityId(2),
            item: ProductionItem::Building {
                building: BuildingKind::Factory,
            },
        });
        p2.enforce_purchase_generation();
        let budgeted2 = crate::supply::within_budget(&v, p2.orders);
        assert!(
            budgeted2.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(2),
                    item: ProductionItem::Building {
                        building: BuildingKind::Factory
                    }
                }
            )),
            "Factory start must survive after enforce_purchase_generation: {budgeted2:?}"
        );
    }

    #[test]
    fn industry_single_factory_city_generation_and_rome_buy_preserve_queued_factory() {
        use crate::fixture::{ME, ViewBuilder, off};
        use legatum_core::{CityId, TechId, UnitKind};

        let build_view = |faction: Faction, turn: u32| {
            let mut v = ViewBuilder::new(20, 14)
                .faction(faction)
                .city_with_detail(1, ME, off(4, 5), 6)
                .city_with_detail(2, ME, off(10, 5), 6)
                .gold(2_500)
                .known_techs(&[
                    TechId::Gunpowder,
                    TechId::Industrialization,
                    TechId::Rifling,
                ])
                .build();
            v.rule_experiments.industry = true;
            v.turn = turn;
            v.players[ME.0 as usize].era = 5;
            v.economy.gold_per_turn.total = 80;
            // City 1 has no Forge and no Factory option.
            {
                let d = v.cities[0].detail.as_mut().unwrap();
                d.buildings.clear();
                let tpl = d.options[0].clone();
                let mut musket = tpl.clone();
                musket.item = ProductionItem::Unit {
                    unit: UnitKind::Musketman,
                };
                musket.cost = 120;
                musket.turns = 4;
                musket.buy_cost = Some(220);
                musket.buy_block = None;
                musket.resource_blocker = None;
                musket.supply_need = None;
                let mut rifle = tpl;
                rifle.item = ProductionItem::Unit {
                    unit: UnitKind::Rifleman,
                };
                rifle.cost = 180;
                rifle.turns = 6;
                rifle.buy_cost = Some(300);
                rifle.buy_block = None;
                rifle.resource_blocker = None;
                rifle.supply_need = None;
                d.options = vec![musket, rifle];
            }
            // City 2 is the sole Forge-equipped city with a 1-turn Factory option.
            {
                let d = v.cities[1].detail.as_mut().unwrap();
                d.buildings = vec![BuildingKind::Workshop, BuildingKind::Forge];
                let tpl = d.options[0].clone();
                let mut factory = tpl;
                factory.item = ProductionItem::Building {
                    building: BuildingKind::Factory,
                };
                factory.cost = 240;
                factory.turns = 1;
                factory.buy_cost = Some(480);
                factory.buy_block = None;
                factory.resource_blocker = None;
                factory.supply_need = None;
                d.options = vec![factory];
            }
            v.stockpiles = vec![
                crate::fixture::stockpile(legatum_core::SupplyKind::Niter, 20, 2),
                crate::fixture::stockpile(legatum_core::SupplyKind::Coal, 50, 1),
                crate::fixture::stockpile(legatum_core::SupplyKind::Steel, 50, 1),
            ]
            .into();
            v
        };

        // Case A: Direct generation pass with a single Factory city.
        let v_ger = build_view(Faction::Germany, 140);
        let mut p = crate::scripted::Planner::new(
            &v_ger,
            crate::Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Germany, AiDifficulty::Normal);
        p.orders.push(Order::BuyItem {
            city: CityId(1),
            item: ProductionItem::Unit {
                unit: UnitKind::Musketman,
            },
        });
        p.orders.push(Order::SetProduction {
            city: CityId(2),
            item: ProductionItem::Building {
                building: BuildingKind::Factory,
            },
        });
        p.enforce_purchase_generation();
        let budgeted = crate::supply::within_budget(&v_ger, p.orders);
        assert!(
            budgeted.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(2),
                    item: ProductionItem::Building {
                        building: BuildingKind::Factory
                    }
                }
            )),
            "sole queued Factory must survive generation enforcement: {budgeted:?}"
        );

        // Case B: Normal Rome on turn 85 (`buy_rome_melee` window, no injected orders).
        let v_rome = build_view(Faction::Rome, 85);
        let mut pr = crate::scripted::Planner::new(
            &v_rome,
            crate::Knobs::for_faction(Faction::Rome),
            Faction::Rome,
            1,
        );
        pr.difficulty = AiDifficulty::Normal;
        pr.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Rome, AiDifficulty::Normal);
        pr.plan_cities();
        pr.enforce_purchase_generation();
        let budgeted_rome = crate::supply::within_budget(&v_rome, pr.orders);
        assert!(
            budgeted_rome.iter().any(|o| matches!(
                o,
                Order::SetProduction {
                    city: CityId(2),
                    item: ProductionItem::Building {
                        building: BuildingKind::Factory
                    }
                } | Order::BuyItem {
                    city: CityId(2),
                    item: ProductionItem::Building {
                        building: BuildingKind::Factory
                    }
                }
            )),
            "Normal Rome turn-85 melee buy must not displace the sole Factory: {budgeted_rome:?}"
        );
    }

    #[test]
    fn factory_unlock_priority_survives_low_food_surplus_and_redundant_forge_is_suppressed() {
        use crate::fixture::{ME, ViewBuilder, off, stockpile};
        use legatum_core::{TechId, UnitKind};

        let mut v = ViewBuilder::new(20, 14)
            .faction(Faction::Aztecs)
            .city_with_detail(1, ME, off(4, 5), 6)
            .city_with_detail(2, ME, off(10, 5), 6)
            .known_techs(&[
                TechId::IronWorking,
                TechId::Gunpowder,
                TechId::Industrialization,
                TechId::Combustion,
            ])
            .build();
        v.rule_experiments.industry = true;
        v.industry = Some(legatum_core::industry::IndustryView {
            forge_cities: vec![legatum_core::CityId(1)],
            ..Default::default()
        });
        v.players[ME.0 as usize].era = 5;
        v.stockpiles = vec![
            stockpile(SupplyKind::Iron, 60, 2),
            stockpile(SupplyKind::Coal, 80, 2),
            stockpile(SupplyKind::Steel, 120, 3),
            stockpile(SupplyKind::Niter, 60, 2),
            stockpile(SupplyKind::Munitions, 5, 0),
        ]
        .into();
        // Low food surplus (food - 2*pop = 13 - 12 = 1 < 4) in City 1, which has Forge and
        // can build Factory or a routine Market.
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.buildings = vec![BuildingKind::Workshop, BuildingKind::Forge];
            d.yields.total.food = 13;
            let tpl = d.options[0].clone();
            let mut factory = tpl.clone();
            factory.item = ProductionItem::Building {
                building: BuildingKind::Factory,
            };
            factory.cost = 240;
            factory.turns = 6;
            factory.resource_blocker = None;
            factory.supply_need = None;
            let mut market = tpl;
            market.item = ProductionItem::Building {
                building: BuildingKind::Market,
            };
            market.cost = 120;
            market.turns = 3;
            market.resource_blocker = None;
            market.supply_need = None;
            d.options = vec![market, factory];
        }
        // City 2 has Workshop only and could build a redundant 2nd Forge.
        {
            let d = v.cities[1].detail.as_mut().unwrap();
            d.buildings = vec![BuildingKind::Workshop];
            let tpl = d.options[0].clone();
            let mut forge = tpl;
            forge.item = ProductionItem::Building {
                building: BuildingKind::Forge,
            };
            forge.cost = 180;
            forge.turns = 5;
            forge.resource_blocker = None;
            forge.supply_need = None;
            d.options = vec![forge];
        }
        let mut p = crate::scripted::Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Aztecs),
            Faction::Aztecs,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Aztecs, AiDifficulty::Normal);
        let tally = super::Tally {
            army: 4,
            rangers: 1,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: -1,
        };
        let d0 = v.cities[0].detail.as_ref().unwrap();
        let market_score = p.item_base_value(0, &v.cities[0], &d0.options[0], &tally);
        let factory_score = p.item_base_value(0, &v.cities[0], &d0.options[1], &tally);
        assert!(
            factory_score > market_score + 1000,
            "first Factory past Industrialization/Combustion must outbid routine builds even when food - 2*pop < 4 (factory={factory_score}, market={market_score})"
        );
        let d1 = v.cities[1].detail.as_ref().unwrap();
        let redundant_forge_score = p.item_base_value(1, &v.cities[1], &d1.options[0], &tally);
        assert_eq!(
            redundant_forge_score, 0,
            "redundant 2nd Forge must be suppressed when Steel > 80 / AztecsNoHorses has 0 Factories"
        );
        // Once City 1 completes Factory #1, City 2's Forge becomes the missing prerequisite for
        // Factory #2 and must NOT be suppressed even with 120 Steel.
        let mut v_second = v.clone();
        v_second.cities[0]
            .detail
            .as_mut()
            .unwrap()
            .buildings
            .push(BuildingKind::Factory);
        v_second.industry.as_mut().unwrap().factory_cities = vec![legatum_core::CityId(1)];
        let mut p_second = crate::scripted::Planner::new(
            &v_second,
            crate::Knobs::for_faction(Faction::Aztecs),
            Faction::Aztecs,
            1,
        );
        p_second.difficulty = AiDifficulty::Normal;
        p_second.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Aztecs, AiDifficulty::Normal);
        let d1_second = v_second.cities[1].detail.as_ref().unwrap();
        let prereq_forge_score =
            p_second.item_base_value(1, &v_second.cities[1], &d1_second.options[0], &tally);
        assert!(
            prereq_forge_score > 0,
            "2nd city's Forge must remain eligible as prerequisite for the 2nd Factory at 120 Steel: {prereq_forge_score}"
        );
        // Also verify MunitionsWorks keeps high priority under mild threat (not undefended)
        // when works == 0 and Munitions are low.
        let mut v_mun = v.clone();
        v_mun.units.push(
            ViewBuilder::new(20, 14)
                .unit(1, ME, UnitKind::Pikeman, off(4, 5))
                .build()
                .units[0]
                .clone(),
        );
        let p_mun = crate::scripted::Planner::new(
            &v_mun,
            crate::Knobs::for_faction(Faction::Aztecs),
            Faction::Aztecs,
            1,
        );
        let mun_val =
            p_mun.converter_value(&v_mun.cities[0], true, false, BuildingKind::MunitionsWorks);
        assert!(
            mun_val >= 1400,
            "first MunitionsWorks should carry strong military unlock value under defended threat: {mun_val}"
        );
    }

    #[test]
    fn late_game_city_does_not_train_settler_when_no_reachable_valid_site_exists() {
        use crate::fixture::{ENEMY, ME, ViewBuilder, off};
        use legatum_core::UnitKind;

        // Compact map where our city sits at (1, 5) and a wall of enemy war territory cuts off
        // all legal tiles on x >= 7, while the remaining corners on x <= 3 are already within
        // spacing of another own city or enemy war territory, so military move_region can cross
        // enemy war land to open tiles on x >= 7 but a Settler cannot reach any valid site.
        let mut v = ViewBuilder::new(14, 10)
            .faction(Faction::Germany)
            .city_with_detail(1, ME, off(1, 5), 6)
            .city_with_detail(2, ME, off(1, 1), 4)
            .city_with_detail(3, ME, off(1, 9), 4)
            .unit(1, ME, UnitKind::Rifleman, off(1, 5))
            .unit(2, ME, UnitKind::Rifleman, off(2, 5))
            .build();
        v.turn = 140;
        v.turn_limit = Some(250);
        // Wall of enemy war territory across x = 4..=6 (leaving open tiles on x = 7..13 that
        // military move_region can reach through war tiles, but a Settler cannot cross!).
        for x in 4..=6 {
            for y in 0..10 {
                if let Some(i) = v.index(off(x, y)) {
                    v.tiles[i].owner = Some(ENEMY);
                }
            }
        }
        {
            let d = v.cities[0].detail.as_mut().unwrap();
            d.buildings = vec![BuildingKind::Workshop, BuildingKind::Granary];
            let mut settler = d.options[0].clone();
            settler.item = ProductionItem::Unit {
                unit: UnitKind::Settler,
            };
            settler.cost = 140;
            settler.turns = 4;
            d.options = vec![settler];
        }
        let mut p = crate::scripted::Planner::new(
            &v,
            crate::Knobs::for_faction(Faction::Germany),
            Faction::Germany,
            1,
        );
        p.difficulty = AiDifficulty::Normal;
        p.decisions =
            crate::DecisionParams::builtin_for_difficulty(Faction::Germany, AiDifficulty::Normal);
        let tally = super::Tally {
            army: 4,
            rangers: 1,
            scouts: 0,
            settler_pipeline: 0,
            relay_started: false,
            sites: -1,
        };
        let score = p.item_base_value(
            0,
            &v.cities[0],
            &v.cities[0].detail.as_ref().unwrap().options[0],
            &tally,
        );
        assert_eq!(
            score, 0,
            "city must not train a homeless late-game Settler when no reachable valid site exists"
        );
    }
}

/// Extra Air Defence score for a city of ours at 0 HP within reach of an enemy at war that flies
/// (rules 147: its garrison no longer shields its people from a volley of strikes).
const FALLEN_AIR_DEFENCE_BONUS: i32 = 200;
