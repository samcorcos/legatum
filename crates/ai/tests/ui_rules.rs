#![recursion_limit = "512"]
//! The offline guide can open before a game/WASM client exists. Export its numbers from
//! the rules, and fail CI if the checked-in snapshot drifts. Refresh with:
//! UPDATE_UI_RULES=1 cargo test -p legatum-ai --test ui_rules
use legatum_core::{
    AiDifficulty, BuildingKind, Faction, ImprovementKind, Resource, TechId, Terrain, UnitKind,
    data,
    diplomacy::{ALLIANCE_PROTECTED_TURNS, BETRAYAL_TURNS, PEACE_TRUCE_TURNS, TreatyKind},
    experiments::RuleExperiments,
    goals,
    resources::{self, DepositSize},
    rules::promotion,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

/// The display calendar's labels are exported for turns 0..=this; the UI clamps beyond it.
const CALENDAR_LABEL_TURNS: u32 = 1000;

/// Every unit the UI knows: `UnitKind::ALL` without the retired Heir (rules 81), which stays in
/// the enum only so old records keep their unit indices.
fn ui_units() -> impl Iterator<Item = UnitKind> {
    UnitKind::ALL
        .into_iter()
        .filter(|u| *u != UnitKind::HeirToTheThrone)
}

/// The technologies this mode's tree leaves out (`eras::in_tree`).
fn left_out(rules: RuleExperiments) -> Vec<TechId> {
    TechId::ALL
        .into_iter()
        .filter(|tech| !legatum_core::eras::in_tree(rules, *tech))
        .collect()
}

/// Industry supply requirements and changes to the standard technology tree (#3784).
fn industry_tree() -> Value {
    let standard = RuleExperiments::default();
    let industry = RuleExperiments {
        industry: true,
        ..standard
    };
    let changed = |of: &dyn Fn(RuleExperiments) -> Value| {
        let now = of(industry);
        (now != of(standard)).then_some(now)
    };
    let per_faction = |of: &dyn Fn(RuleExperiments, Faction, TechId) -> Value| {
        Faction::ALL
            .into_iter()
            .map(|faction| {
                let techs = TechId::ALL
                    .into_iter()
                    .filter_map(|tech| {
                        changed(&|rules| of(rules, faction, tech))
                            .map(|value| (format!("{tech:?}"), value))
                    })
                    .collect::<BTreeMap<_, _>>();
                (format!("{faction:?}"), techs)
            })
            .collect::<BTreeMap<_, _>>()
    };
    let techs = TechId::ALL
        .into_iter()
        .filter_map(|tech| {
            changed(&|rules| {
                let def = legatum_core::eras::tech_def(rules, tech);
                json!({ "cost": def.cost, "prerequisites": def.prerequisites })
            })
            .map(|value| (format!("{tech:?}"), value))
        })
        .collect::<BTreeMap<_, _>>();
    let requires = ui_units()
        .filter_map(|unit| {
            changed(&|rules| json!(data::unit_requires(rules, unit)))
                .map(|value| (format!("{unit:?}"), value))
        })
        .chain(BuildingKind::ALL.into_iter().filter_map(|building| {
            changed(&|rules| json!(data::building_requires(rules, building)))
                .map(|value| (format!("{building:?}"), value))
        }))
        .collect::<BTreeMap<_, _>>();
    let revealed_by = Resource::ALL
        .into_iter()
        .filter_map(|resource| {
            changed(&|rules| json!(resources::revealed_by(rules, resource)))
                .map(|value| (format!("{resource:?}"), value))
        })
        .collect::<BTreeMap<_, _>>();
    let no_techs = Default::default();
    let building_costs = BuildingKind::ALL
        .into_iter()
        .map(|building| {
            let item = legatum_core::ProductionItem::Building { building };
            let costs =
                legatum_core::industry::item_costs(industry, Faction::Switzerland, &no_techs, item);
            (format!("{building:?}"), costs)
        })
        .filter(|(_, costs)| !costs.is_empty())
        .collect::<BTreeMap<_, _>>();
    json!({
        "unitCosts": ui_units()
            .map(|unit| (format!("{unit:?}"), legatum_core::industry::unit_costs(industry, unit)))
            .collect::<BTreeMap<_, _>>(),
        "buildingCosts": building_costs,
        "siegeCost": legatum_core::industry::siege_cost(industry),
        "fasterDigging": legatum_core::resources::Resource::STRATEGIC.into_iter()
            .map(|r| (format!("{r:?}"), json!(legatum_core::resources::faster_digging(r))))
            .collect::<serde_json::Map<_, _>>(),
        "recipes": legatum_core::SupplyKind::ALL.into_iter()
            .filter(|kind| kind.as_resource().is_none() || *kind == legatum_core::SupplyKind::Niter)
            .map(|made| {
                let recipe = legatum_core::industry::recipe(made);
                (made.name().to_string(), json!({ "uses": recipe.uses, "makes": recipe.makes }))
            })
            .collect::<serde_json::Map<_, _>>(),
        "recursiveAiMicrochips": legatum_core::recursive_ai::COST.amount,
        "techsLeftOut": left_out(industry),
        "techs": techs,
        "requires": requires,
        "revealedBy": revealed_by,
        "techCardEffects": per_faction(&|rules, faction, tech| {
            json!(data::tech_card_effects_in(rules, faction, tech))
        }),
        "techBenefit": per_faction(&|rules, faction, tech| {
            json!(data::tech_has_benefit(rules, faction, tech))
        }),
    })
}

#[test]
fn ui_rules_match_core() {
    let wound_immunity = Faction::ALL
        .map(|faction| {
            (
                format!("{faction:?}"),
                ui_units()
                    .filter(|kind| data::ignores_wounds(faction, *kind))
                    .collect::<Vec<_>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let resources = Resource::ALL
        .map(|r| {
            let stats = resources::stats(r);
            (
                format!("{r:?}"),
                json!({
                    "name": resources::name(r),
                    "class": stats.class,
                    "terrains": stats.terrains,
                    "bonus": stats.bonus,
                    "revealedBy": stats.revealed_by,
                }),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let improvement_kinds = ImprovementKind::ALL
        .map(|kind| {
            (
                format!("{kind:?}"),
                json!({
                    "name": legatum_core::improvements::name(kind, false),
                    "upgradedName": legatum_core::improvements::name(kind, true),
                    "cost": legatum_core::improvements::base_cost(kind),
                    "upgradeTech": legatum_core::improvements::upgrade_tech(kind),
                    "terrainBaseYields": legatum_core::improvements::terrain_base_yields(kind),
                    "terrainUpgradeYields": legatum_core::improvements::terrain_upgrade_yields(kind),
                }),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let improvement_for_resource = Resource::ALL
        .map(|r| {
            (
                format!("{r:?}"),
                json!({
                    "kind": legatum_core::improvements::kind_for(r),
                    "upgradeYields": legatum_core::improvements::upgrade_yields(r),
                    "productionBonusTech": legatum_core::improvements::production_bonus_tech(r),
                }),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    // Per faction: effects that do nothing under a faction's rules are dropped (pillar 5).
    let tech_card_effects = Faction::ALL
        .map(|faction| {
            (
                format!("{faction:?}"),
                TechId::ALL
                    .map(|tech| {
                        (
                            format!("{tech:?}"),
                            data::tech_card_effects_for(faction, tech),
                        )
                    })
                    .into_iter()
                    .collect::<BTreeMap<_, _>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let tech_benefit = Faction::ALL
        .map(|faction| {
            (
                format!("{faction:?}"),
                TechId::ALL
                    .map(|tech| {
                        (
                            format!("{tech:?}"),
                            data::tech_has_benefit(Default::default(), faction, tech),
                        )
                    })
                    .into_iter()
                    .collect::<BTreeMap<_, _>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    // Faction replacement names (only where they differ from the generic item).
    let faction_names = Faction::ALL
        .map(|faction| {
            let buildings = BuildingKind::ALL.into_iter().filter_map(|b| {
                let name = data::building_name_for(faction, b);
                (name != data::building_name(b)).then(|| (format!("{b:?}"), name))
            });
            let units = ui_units().filter_map(|u| {
                let name = data::unit_name_for(faction, u);
                (name != data::unit_name(u)).then(|| (format!("{u:?}"), name))
            });
            (
                format!("{faction:?}"),
                buildings.chain(units).collect::<BTreeMap<_, _>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    // The unit names that the setup option "New rules for peoples" changes.
    let new_rules = legatum_core::experiments::RuleExperiments {
        peoples_test: true,
        ..Default::default()
    };
    let test_unit_names = Faction::ALL
        .into_iter()
        .filter_map(|faction| {
            let names = ui_units()
                .filter_map(|u| {
                    let name = new_rules.unit_name(faction, u);
                    (name != data::unit_name_for(faction, u)).then(|| (format!("{u:?}"), name))
                })
                .collect::<BTreeMap<_, _>>();
            (!names.is_empty()).then(|| (format!("{faction:?}"), names))
        })
        .collect::<BTreeMap<_, _>>();
    // The technology table, so the app does not hand-mirror it (era overhaul).
    let techs = TechId::ALL
        .into_iter()
        .map(|tech| {
            let def = legatum_core::eras::tech_def(Default::default(), tech);
            (
                format!("{tech:?}"),
                json!({
                    "name": def.name,
                    "era": def.era,
                    "cost": def.cost,
                    "prerequisites": def.prerequisites,
                }),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let industry = industry_tree();
    let yields_json = |y: legatum_core::Yields| {
        json!({
            "food": y.food,
            "production": y.production,
            "gold": y.gold,
            "science": y.science,
        })
    };
    let building_names = BuildingKind::ALL
        .into_iter()
        .map(|b| (format!("{b:?}"), data::building_name(b)))
        .collect::<BTreeMap<_, _>>();
    let building_stats = BuildingKind::ALL
        .into_iter()
        .map(|b| {
            let stats = data::building_stats(b);
            (
                format!("{b:?}"),
                json!({
                    "cost": stats.cost,
                    "yields": yields_json(stats.yields),
                    "cityStrength": stats.city_strength,
                    "requires": stats.requires,
                    "warBuilding": stats.war_building,
                }),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let unit_stats = ui_units()
        .map(|u| {
            let stats = data::unit_stats(u);
            (
                format!("{u:?}"),
                json!({
                    "cost": stats.cost,
                    "moves": stats.moves,
                    "strength": stats.strength,
                    "ranged": stats.ranged,
                    "designStrength": data::design_stats(u).strength,
                    "designRanged": data::design_stats(u).ranged,
                    "siegeBonus": data::siege_city_bonus(u),
                    "range": stats.range,
                    "military": stats.military,
                    "requires": stats.requires,
                    "upgradesTo": stats.upgrades_to,
                    "class": data::unit_class(u),
                    "eraTier": data::unit_era_tier(u),
                }),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let unit_stats_json = |stats: data::UnitStats| {
        json!({
            "cost": stats.cost, "moves": stats.moves, "strength": stats.strength,
            "ranged": stats.ranged, "range": stats.range, "military": stats.military,
            "requires": stats.requires, "upgradesTo": stats.upgrades_to,
        })
    };
    let building_stats_json = |stats: data::BuildingStats| {
        json!({
            "cost": stats.cost, "yields": yields_json(stats.yields),
            "cityStrength": stats.city_strength, "requires": stats.requires,
            "warBuilding": stats.war_building,
        })
    };
    let faction_unit_stats = Faction::ALL
        .map(|faction| {
            (
                format!("{faction:?}"),
                ui_units()
                    .map(|kind| {
                        (
                            format!("{kind:?}"),
                            unit_stats_json(data::unit_stats_for(faction, kind)),
                        )
                    })
                    .collect::<BTreeMap<_, _>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let standard_unit_stats = Faction::ALL
        .map(|faction| {
            (
                format!("{faction:?}"),
                ui_units()
                    .map(|kind| {
                        (
                            format!("{kind:?}"),
                            unit_stats_json(data::standard_unit_stats_for(faction, kind)),
                        )
                    })
                    .collect::<BTreeMap<_, _>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let faction_building_stats = Faction::ALL
        .map(|faction| {
            (
                format!("{faction:?}"),
                BuildingKind::ALL
                    .map(|kind| {
                        (
                            format!("{kind:?}"),
                            building_stats_json(data::building_stats_for(faction, kind)),
                        )
                    })
                    .into_iter()
                    .collect::<BTreeMap<_, _>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let standard_building_stats = Faction::ALL
        .map(|faction| {
            (
                format!("{faction:?}"),
                BuildingKind::ALL
                    .map(|kind| {
                        (
                            format!("{kind:?}"),
                            building_stats_json(data::standard_building_stats_for(faction, kind)),
                        )
                    })
                    .into_iter()
                    .collect::<BTreeMap<_, _>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let terrain_yields = Terrain::ALL
        .map(|terrain| {
            (
                format!("{terrain:?}"),
                yields_json(data::terrain_yields(Faction::India, terrain)),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let city_gaps = Faction::ALL
        .map(|faction| (format!("{faction:?}"), data::min_city_gap(faction)))
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let phalanx_units = Faction::ALL
        .map(|faction| {
            (
                format!("{faction:?}"),
                ui_units()
                    .map(|kind| {
                        let mut breakdown = legatum_core::Breakdown::default();
                        legatum_core::combat::add_phalanx(&mut breakdown, faction, kind, true);
                        (format!("{kind:?}"), breakdown.total)
                    })
                    .collect::<BTreeMap<_, _>>(),
            )
        })
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let unit_needs = ui_units()
        .filter_map(|unit| resources::unit_need(unit).map(|r| (format!("{unit:?}"), json!(r))))
        .collect::<BTreeMap<_, _>>();
    let building_needs = BuildingKind::ALL
        .into_iter()
        .filter_map(|b| resources::building_need(b).map(|r| (format!("{b:?}"), json!(r))))
        .collect::<BTreeMap<_, _>>();
    let expected = json!({
        "factionGoals": Faction::ALL.map(|faction| {
            let spec = goals::spec(faction);
            (
                format!("{faction:?}"),
                json!({
                    "rule": format!("{:?}", spec.rule),
                    "kind": format!("{:?}", spec.kind),
                    "target": spec.target,
                    "label": spec.label,
                }),
            )
        }).into_iter().collect::<BTreeMap<_, _>>(),
        "signalFreeTechs": goals::SIGNAL_FREE_TECHS,
        "aztecNoHorses": data::AZTEC_NO_HORSES,
        "horseMounted": ui_units().filter(|u| data::is_horse_mounted(*u)).collect::<Vec<_>>(),
        "armour": ui_units().filter(|u| data::is_armour(*u)).collect::<Vec<_>>(),
        "celtsSackGoldPerPopulation": legatum_core::economy::SACK_GOLD_PER_POPULATION,
        "razeGoldPerPopulation": data::RAZE_GOLD_PER_POP,
        "celtsWarbandFeedGold": data::CELTS_WARBAND_FEED_GOLD,
        "celtsWarbandFeedRadius": data::CELTS_WARBAND_FEED_RADIUS,
        "spartaRetireLevel": goals::SPARTA_RETIRE_LEVEL,
        "coloniaLevel": goals::COLONIA_LEVEL,
        "coloniaBorderReach": goals::COLONIA_BORDER_REACH,
        "tombTurns": goals::TOMB_TURNS,
        "hajjTurns": goals::HAJJ_TURNS,
        "sankoreSciencePerDeposit": data::SANKORE_SCIENCE_PER_DEPOSIT,
        "sankoreDepositScienceCap": data::SANKORE_DEPOSIT_SCIENCE_CAP,
        "incaGranariesNetFood": goals::INCA_GRANARIES_NET_FOOD,
        "incaMitaProductionPercent": data::INCA_MITA_PRODUCTION_PERCENT,
        "incaMitaArmyFoodUpkeep": data::INCA_MITA_ARMY_FOOD_UPKEEP,
        "tambosCost": data::TAMBOS_COST,
        "tambosRange": data::TAMBOS_RANGE,
        "railwaysTambosRange": data::RAILWAYS_TAMBOS_RANGE,
        "tambosHealBonus": data::TAMBOS_HEAL_BONUS,
        "wildCooldownTurns": goals::WILD_COOLDOWN_TURNS,
        "buyCity": {
            "base": legatum_core::buy_city::BASE,
            "perPopulation": legatum_core::buy_city::PER_POP,
            "buildingPercent": legatum_core::buy_city::BUILDING_PERCENT,
            "wallsPercent": legatum_core::buy_city::WALLS_PERCENT,
            "guardPercent": legatum_core::buy_city::GUARD_PERCENT,
            "goalMultiplier": legatum_core::buy_city::GOAL_MULTIPLIER,
            "priorPurchasePercent": legatum_core::buy_city::PRIOR_PURCHASE_PERCENT,
        },
        "firstGrowth": data::FIRST_GROWTH,
        "growthBase": data::GROWTH_BASE,
        "growthPerPop": data::GROWTH_PER_POP,
        "settlerCostStep": data::SETTLER_COST_STEP,
        "firstSettlerPercent": data::FIRST_SETTLER_PERCENT,
        "germanyProjectGoldPercent": data::GERMANY_GOLD_PROJECT_PERCENT,
        "egyptNileFoodPercent": legatum_core::experiments::EGYPT_NILE_FOOD_PERCENT,
        "egyptNileBuildPercent": legatum_core::experiments::EGYPT_NILE_BUILD_PERCENT,
        "germanyProjectSciencePercent": data::GERMANY_SCIENCE_PROJECT_PERCENT,
        "projectGoldPercent": data::PROJECT_GOLD_PERCENT,
        "projectSciencePercent": data::PROJECT_SCIENCE_PERCENT,
        "projectFoodPercent": data::PROJECT_FOOD_PERCENT,
        "keshig": {
            "kind": format!("{:?}", data::KESHIG_KIND),
            "cost": data::KESHIG_COST,
            "ranged": data::KESHIG_RANGED,
            "range": data::KESHIG_RANGE,
        },
        "specialUnits": Faction::ALL
            .map(|f| (format!("{f:?}"), format!("{:?}", data::special_unit(f))))
            .into_iter()
            .collect::<BTreeMap<_, _>>(),
        // What each special unit changes against the unit it replaces, as the stats and the
        // breakdown lines carry it (era-scaled), so the app never mirrors the arithmetic.
        "specialUnitNumbers": {
            "eagleWarriorStrength": data::unit_stats_for(Faction::Aztecs, UnitKind::Spearman).strength - data::unit_stats(UnitKind::Spearman).strength,
            "eagleWarriorCost": data::EAGLE_WARRIOR_COST,
            "gaesataeAttack": legatum_core::combat::gaesatae_attack(Default::default(), Faction::Celts, UnitKind::Phalangite),
            "gaesataeDefense": legatum_core::combat::gaesatae_defense(Default::default(), Faction::Celts, UnitKind::Phalangite),
            "peltastMoves": data::unit_stats_for(Faction::Athens, UnitKind::CompositeArcher).moves,
            "warElephantStrength": data::unit_stats_for(Faction::India, UnitKind::Knight).strength - data::unit_stats(UnitKind::Knight).strength,
            "warElephantMoves": data::unit_stats_for(Faction::India, UnitKind::Knight).moves,
            "reislauferMountedPercent": data::REISLAUFER_MOUNTED_PERCENT,
            "panzerMoves": data::unit_stats_for(Faction::Germany, UnitKind::Tank).moves,
            "chariotArcherMoves": data::unit_stats_for(Faction::Egypt, UnitKind::Archer).moves,
            "chariotArcherVolleyPercent": data::CHARIOT_ARCHER_VOLLEY_PERCENT,
            "warakaqHillsBonusPercent": data::WARAKAQ_HILLS_BONUS_PERCENT,
        },
        "indiaCapitalRadius": data::INDIA_CAPITAL_RADIUS,
        "indiaNetworkRadius": data::INDIA_NETWORK_RADIUS,
        "indiaNetworkPercentPerCity": data::INDIA_NETWORK_PERCENT_PER_CITY,
        "indiaYieldPercentPerHex": data::INDIA_YIELD_PERCENT_PER_HEX,
        "swissInterestThreshold": data::SWISS_INTEREST_THRESHOLD,
        "swissTollPopulation": data::SWISS_TOLL_POPULATION,
        "startGold": data::START_GOLD,
        "resources": resources,
        "improvements": {
            "kinds": improvement_kinds,
            "forResource": improvement_for_resource,
        },
        "eraNames": legatum_core::eras::ERA_NAMES,
        "calendarLabels": (0..=CALENDAR_LABEL_TURNS).map(legatum_core::calendar::calendar_label).collect::<Vec<_>>(),
        "techDiffusionPerEmpire": data::TECH_DIFFUSION_PER_EMPIRE,
        "techDiffusionMax": data::TECH_DIFFUSION_MAX,
        "educationDiffusionPercent": data::EDUCATION_DIFFUSION_PERCENT,
        "recursiveAiPercent": legatum_core::recursive_ai::PERCENT,
        "hoplitePhalanxStrength": data::HOPLITE_PHALANX_STRENGTH,
        "railwayMoves": data::RAILWAY_MOVES,
        "techOrder": TechId::ALL.iter().map(|t| format!("{t:?}")).collect::<Vec<_>>(),
        "techs": techs,
        "techsLeftOut": left_out(Default::default()),
        "industry": industry,
        "buildingNames": building_names,
        "buildingStats": building_stats,
        "factionBuildingStats": faction_building_stats,
        "standardBuildingStats": standard_building_stats,
        "terrainYields": terrain_yields,
        "cityGaps": city_gaps,
        "unitStats": unit_stats,
        "factionUnitStats": faction_unit_stats,
        "standardUnitStats": standard_unit_stats,
        "unitOrder": ui_units()
            .map(|u| format!("{u:?}"))
            .collect::<Vec<_>>(),
        "unlimitedAirRange": ui_units()
            .filter(|u| data::has_unlimited_air_range(*u))
            .map(|u| format!("{u:?}"))
            .collect::<Vec<_>>(),
        "unitNames": ui_units()
            .map(|u| (format!("{u:?}"), data::unit_name(u)))
            .collect::<BTreeMap<_, _>>(),
        "armyStrengthReference": legatum_core::army::STRENGTH_REFERENCE,
        "classBonusPercent": legatum_core::combat::CLASS_BONUS_PERCENT,
        "mountedStrengthPercent": data::MOUNTED_STRENGTH_PERCENT,
        "mountedCityPenaltyPercent": legatum_core::combat::MOUNTED_CITY_PENALTY_PERCENT,
        "armourCloseTerrainPenaltyPercent": legatum_core::combat::ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT,
        "meleeVsMountedLabel": legatum_core::combat::MELEE_VS_MOUNTED_LABEL,
        "mountedVsRangedLabel": legatum_core::combat::MOUNTED_VS_RANGED_LABEL,
        "mountedCityLabel": legatum_core::combat::MOUNTED_CITY_LABEL,
        "armourCloseTerrainLabel": legatum_core::combat::ARMOUR_CLOSE_TERRAIN_LABEL,
        "rollMin": legatum_core::combat::ROLL_MIN,
        "rollMax": legatum_core::combat::ROLL_MAX,
        "unitHp": data::UNIT_HP,
        "cityHp": data::CITY_HP,
        "cityHeal": data::CITY_HEAL,
        "defaultTurnLimit": data::DEFAULT_TURN_LIMIT,
        "maxWallTier": data::MAX_WALL_TIER,
        "wallsBaseHp": legatum_core::combat::WALLS_BASE_HP,
        "wallsHpPerLevel": legatum_core::combat::WALLS_HP_PER_LEVEL,
        "wallsRepairPerTurn": legatum_core::combat::WALLS_REPAIR_PER_TURN,
        "wallsQuietTurns": legatum_core::combat::WALLS_QUIET_TURNS,
        "constantinopleWallsHp": legatum_core::combat::CONSTANTINOPLE_WALLS_HP,
        "constantinopleWallsRecoveryPercent": legatum_core::combat::CONSTANTINOPLE_WALLS_RECOVERY_PERCENT,
        "constantinopleWallsQuietTurns": legatum_core::combat::CONSTANTINOPLE_WALLS_QUIET_TURNS,
        "wallTiers": [
            [0, 0, 0],
            [
                data::legacy_wall_tier([BuildingKind::Walls].iter()),
                data::legacy_wall_tier([BuildingKind::Walls, BuildingKind::Castle].iter()),
                data::legacy_wall_tier([BuildingKind::Walls, BuildingKind::Castle, BuildingKind::StarFort].iter()),
            ],
        ],
        "phalanxLabel": legatum_core::combat::PHALANX_LABEL,
        "phalanxUnits": phalanx_units,
        "eraCurve": {
            "stepPercent": data::ERA_STEP_PERCENT,
            "meleeLine": data::MELEE_LINE,
            "designMeleeLine": data::DESIGN_MELEE_LINE,
        },
        "walls": {
            "damagePercent": legatum_core::combat::WALLS_DAMAGE_PERCENT,
            "siegePartialPercent": legatum_core::combat::SIEGE_PARTIAL_PERCENT,
        },
        "siege": {
            "baseGold": data::SIEGE_BASE_GOLD,
            "usesIron": data::SIEGE_USES_IRON,
            "builtInEra": data::BUILT_IN_SIEGE_ERA,
            "builtInNote": data::BUILT_IN_SIEGE_NOTE,
        },
        "mountedMoves": data::MOUNTED_MOVES,
        "mongolWallsReason": data::MONGOL_WALLS_REASON,
        "silkRoadGold": legatum_core::data::SILK_ROAD_GOLD,
        "mongolsHorseCostPercent": legatum_core::economy::MONGOLS_HORSE_COST_PERCENT,
        "romeBarbarianBonusPercent": data::ROME_BARBARIAN_BONUS_PERCENT,
        "russiaConscriptionCostPercent": data::RUSSIA_CONSCRIPTION_COST_PERCENT,
        "russiaConscriptPenaltyPercent": data::RUSSIA_CONSCRIPT_PENALTY_PERCENT,
        "russiaTestCostPercent": data::RUSSIA_TEST_COST_PERCENT,
        "russiaTestPenaltyPercent": data::RUSSIA_TEST_PENALTY_PERCENT,
        "conscriptsPerBuild": data::CONSCRIPTS_PER_BUILD,
        "peoplesTestUnitNames": test_unit_names,
        "aiHandicap": BTreeMap::from([AiDifficulty::VeryEasy, AiDifficulty::Easy].map(|level| {
            let h = legatum_core::handicap::Handicap::of(level);
            // Keyed by the stored name, which is what the app receives.
            let stored = json!(level).as_str().unwrap().to_string();
            (stored, json!({ "yields": h.yields, "strength": h.strength }))
        })),
        "cossackHomelandPercent": data::COSSACK_HOMELAND_PERCENT,
        "tankMoves": data::TANK_MOVES,
        "earlyTankMoves": data::EARLY_TANK_MOVES,
        "indirectFire": ui_units()
            .filter(|kind| data::indirect_fire(*kind, true))
            .collect::<Vec<_>>(),
        "autonomousArmourMoves": data::AUTONOMOUS_ARMOUR_MOVES,
        "triangleEndsAtEraTier": legatum_core::combat::TRIANGLE_END_ERA_TIER,
        "airBaseCap": data::AIR_BASE_CAP,
        "fighterStrikeRange": data::FIGHTER_STRIKE_RANGE,
        "bomberRange": data::BOMBER_RANGE,
        "jetFighterStrikeRange": data::JET_FIGHTER_STRIKE_RANGE,
        "jetBomberRange": data::JET_BOMBER_RANGE,
        "stealthBomberRange": data::STEALTH_BOMBER_RANGE,
        "artilleryRange": data::ARTILLERY_RANGE,
        "rocketArtilleryRange": data::ROCKET_ARTILLERY_RANGE,
        "mechanisedInfantryMoves": data::MECHANISED_INFANTRY_MOVES,
        "biplaneStrikeRange": data::BIPLANE_STRIKE_RANGE,
        "aircraftSight": data::AIRCRAFT_SIGHT,
        "reconRadius": data::RECON_RADIUS,
        "biplaneCityDamagePercent": data::BIPLANE_CITY_DAMAGE_PERCENT,
        "techCardEffects": tech_card_effects,
        "techBenefit": tech_benefit,
        "factionNames": faction_names,
        "supply": {
            "cost": legatum_core::industry::SMALL_COST,
            "marketMost": legatum_core::market::MOST_A_TURN,
            "marketNewsTurns": legatum_core::market::NEWS_TURNS,
            "marketReserveTurns": legatum_core::market::RESERVE_TURNS,
            "perMine": resources::SUPPLY_PER_MINE,
            "depositGoldPrices": Resource::STRATEGIC.into_iter()
                .map(|r| (format!("{r:?}"), resources::deposit_gold_price(r)))
                .collect::<BTreeMap<_, _>>(),
            "deposits": DepositSize::ALL.map(|s| json!({ "size": s, "holds": s.holds() })),
            "lowDepositTurns": resources::LOW_DEPOSIT_TURNS,
            "depositSiteValue": resources::site_value(DepositSize::Medium.holds()),
            "unitNeeds": unit_needs,
            "buildingNeeds": building_needs,
            "eraResources": resources::ERA_RESOURCES,
            "strategic": Resource::STRATEGIC,
        },
        "captureResistanceTurns": data::CAPTURE_RESISTANCE_TURNS,
        "aiAllianceAfterTurn": legatum_ai::ALLIANCE_ACQUAINTANCE_TURNS,
        "campClearGold": legatum_core::rules::barbarians::CAMP_CLEAR_GOLD,
        "firstCampTurn": legatum_core::rules::barbarians::FIRST_CAMP_TURN,
        "campInterval": legatum_core::rules::barbarians::CAMP_INTERVAL,
        "celtsHireRange": legatum_core::hire::HIRE_RANGE,
        "campDistance": legatum_core::rules::barbarians::CAMP_MIN_CITY_DISTANCE,
        "campUnitDistance": legatum_core::rules::barbarians::CAMP_MIN_UNIT_DISTANCE,
        "barbarians": {
            "restedHp": legatum_core::rules::barbarians::RESTED_HP,
            "armyCap": legatum_core::rules::barbarians::MAX_ARMY,
            "scatterRaidTurns": legatum_core::rules::barbarians::SCATTER_RAID_TURNS,
            "killGoldPercent": legatum_core::rules::barbarians::KILL_GOLD_PERCENT,
            "burnGoldPerPop": legatum_core::rules::barbarians::BURN_GOLD_PER_POP,
            "lootGoldPerPop": legatum_core::rules::barbarians::LOOT_GOLD_PER_POP,
            "lootRespite": legatum_core::rules::barbarians::LOOT_RESPITE,
        },
        "woundImmunity": wound_immunity,
        "promotion": {
            "maxLevel": promotion::MAX_LEVEL,
            "xp": (1..=promotion::MAX_LEVEL)
                .map(|level| promotion::threshold(level).unwrap())
                .collect::<Vec<_>>(),
            "ironGuardXp": promotion::threshold_for(Faction::Sparta, promotion::SPARTA_MAX_LEVEL).unwrap(),
            "spartaMaxLevel": promotion::SPARTA_MAX_LEVEL,
            "spartaXpPercent": 150,
            "strengthPercent": data::PROMOTION_STRENGTH_PERCENT,
            "maxVeteranTiers": promotion::MAX_VETERAN_TIERS,
            "healHp": promotion::PROMOTION_HEAL_HP,
            "groundCrewHeal": promotion::GROUND_CREW_HEAL,
            "maxUnitNameChars": promotion::MAX_UNIT_NAME_CHARS,
            "slayerKills": legatum_core::rules::battle_record::SLAYER_KILLS,
            "perks": promotion::ALL_PERKS
                .iter()
                .map(|&perk| {
                    let key = serde_json::to_value(perk).unwrap().as_str().unwrap().to_string();
                    (
                        key,
                        json!({
                            "name": promotion::perk_name(perk),
                            "summary": promotion::perk_summary(perk),
                        }),
                    )
                })
                .collect::<BTreeMap<_, _>>(),
            "meleeXp": data::XP_MELEE_BONUS,
            "rangedXp": data::XP_RANGED_BONUS,
            "initiatorXp": data::XP_INITIATOR_BONUS,
            "unitFightCap": data::XP_UNIT_FIGHT_CAP,
            "cityAttackXp": data::XP_CITY_ATTACK,
            "cityDefeatedXp": data::XP_CITY_DEFEATED,
        },
        "treaty": {
            "guaranteeTurns": PEACE_TRUCE_TURNS,
            "Alliance": {
                "upkeep": TreatyKind::Alliance.upkeep(),
                "breachCost": TreatyKind::Alliance.breach_cost(),
                "protectedTurns": ALLIANCE_PROTECTED_TURNS,
                "betrayalTurns": BETRAYAL_TURNS,
            },
        },
        "siteBands": {
            "floors": legatum_core::settlement::SITE_BAND_FLOORS,
            "names": legatum_core::settlement::SiteBand::ALL.map(|band| band.name()),
        },
        "territory": {
            "workRadius": data::CITY_WORK_RADIUS,
            "capitalReach": legatum_core::capital_supply::CAPITAL_REACH,
            "tileGoldBase": data::TILE_GOLD_BASE,
            "tileGoldPerTile": data::TILE_GOLD_PER_TILE,
            "tileRingStepPercent": data::TILE_RING_STEP_PERCENT,
            "irrigationFood": data::IRRIGATION_FOOD,
            "indiaNetworkFood": data::INDIA_NETWORK_FOOD,
            "claimPullWeight": legatum_core::rules::cities::CLAIM_PULL_WEIGHT,
        },
    });
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/rules.generated.json");
    if std::env::var_os("UPDATE_UI_RULES").is_some() {
        fs::write(
            &file,
            format!("{}\n", serde_json::to_string_pretty(&expected).unwrap()),
        )
        .unwrap();
    }
    let actual: Value =
        serde_json::from_str(&fs::read_to_string(file).expect("generate UI rules first")).unwrap();
    assert_eq!(
        actual, expected,
        "Refresh with UPDATE_UI_RULES=1 cargo test -p legatum-ai --test ui_rules"
    );
}
