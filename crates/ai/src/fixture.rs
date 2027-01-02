//! Hand-built PlayerViews for tests (the real `player_view` lives in core and is built
//! elsewhere). Player 0 is "me" on team 0, player 1 is a teammate on team 0, players 2 and 3 are
//! enemies on teams 2 and 3.

use legatum_core::data;
use legatum_core::economy::CityYields;
use legatum_core::kind_set::KindSet;
use legatum_core::view::*;
use legatum_core::*;

/// Decode a gzipped JSON fixture embedded with `include_bytes!`.
pub fn load<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> T {
    serde_json::from_reader(flate2::read::GzDecoder::new(bytes)).unwrap()
}

/// A revealed stockpile with `held` in stock and `income` a turn.
pub fn stockpile(
    kind: SupplyKind,
    held: i32,
    income: i32,
) -> legatum_core::stockpile::StockpileView {
    let mut per_turn = Breakdown::default();
    per_turn.add("Deposits", income);
    legatum_core::stockpile::StockpileView {
        kind,
        revealed_by: None,
        revealed: true,
        held,
        set_aside: 0,
        set_aside_by: Vec::new(),
        peace_reserve: 0,
        income: per_turn,
        coming: (1..=legatum_core::stockpile::OUTLOOK_TURNS as i32)
            .map(|turn| turn * income)
            .collect(),
        used: Vec::new(),
        saved: 0,
        works: None,
        hint: String::new(),
        deposits: Vec::new(),
    }
}

/// A stable personality for hand-built AI tests. These fixtures exercise one decision at a
/// time; their unrelated behavior must not move when a faction's climbed defaults are banked.
pub const TEST_KNOBS: crate::Knobs = crate::Knobs::new(55, 40, 45, 80, 35);

/// Preserve the audited behavior for focused decision tests. Production defaults are gated
/// separately; these fixtures assert what each decision does when its gene is enabled.
fn test_decisions() -> crate::DecisionParams {
    crate::DecisionParams {
        modernization_value: 0,
        modernization_upgrade: 0,
        modernization_return: 0,
        // Existing fixtures predate the capitals victory; its tests turn the gene on.
        capitals: 0,
        production_threat_agreement: 0,
        ..crate::DecisionParams::default()
    }
}

pub fn planner(view: &PlayerView, seed: u64) -> crate::scripted::Planner<'_> {
    let mut p = crate::scripted::Planner::new(view, TEST_KNOBS, view.faction_of(view.me), seed);
    p.decisions = test_decisions();
    p
}

pub fn brain(view: &PlayerView, seed: u64, difficulty: AiDifficulty) -> crate::ScriptedBrain {
    let faction = view.faction_of(view.me);
    let knobs = crate::difficulty::scale_knobs(TEST_KNOBS, difficulty);
    let mut brain = crate::ScriptedBrain::with_knobs(faction, seed, view.me, knobs);
    brain.base = TEST_KNOBS;
    brain.difficulty = difficulty;
    brain.decisions = test_decisions();
    brain
}

pub const ME: PlayerId = PlayerId(0);
pub const MATE: PlayerId = PlayerId(1);
pub const ENEMY: PlayerId = PlayerId(2);

/// The five ordinary building families, for fixtures that need a developed city.
pub const ORDINARY_BUILDINGS: [BuildingKind; 5] = [
    BuildingKind::Granary,
    BuildingKind::Workshop,
    BuildingKind::Market,
    BuildingKind::Library,
    BuildingKind::Walls,
];

/// The full research queue ordered, if any.
/// A view recorded before rules 104: the empire keeps what its four split technologies gave
/// (`legatum_core::eras::grant_split_techs`, for a view).
pub fn grant_split_techs(view: &mut PlayerView) {
    for (_, old, new) in legatum_core::eras::SPLIT_TECHS {
        if view.research.known.contains(&old) && !view.research.known.contains(&new) {
            view.research.known.push(new);
        }
    }
    for tech in TechId::ALL {
        if !legatum_core::eras::in_tree(view.rule_experiments, tech)
            && !view.research.known.contains(&tech)
        {
            view.research.known.push(tech);
        }
    }
}

pub fn research_queue(orders: &[Order]) -> Option<Vec<TechId>> {
    orders.iter().find_map(|o| match o {
        Order::SetResearchQueue { techs } => Some(techs.clone()),
        _ => None,
    })
}

/// The technology a set of orders researches first: a `SetResearch`, or the head of a
/// `SetResearchQueue`.
pub fn research_head(orders: &[Order]) -> Option<TechId> {
    orders.iter().find_map(|o| match o {
        Order::SetResearch { tech } => Some(*tech),
        Order::SetResearchQueue { techs } => techs.first().copied(),
        _ => None,
    })
}

pub fn off(col: i32, row: i32) -> Hex {
    Hex::from_offset(col, row)
}

/// Set a player's public army strength in `view`.
pub fn set_army(view: &mut PlayerView, player: PlayerId, value: i32) {
    for p in view.players.iter_mut().filter(|p| p.id == player) {
        p.army = value;
    }
}

/// Set several players' public army strengths in `view`.
pub fn set_armies(view: &mut PlayerView, values: &[(PlayerId, i32)]) {
    for (player, value) in values {
        set_army(view, *player, *value);
    }
}

/// Quote every Settler in `view` as the empire's `trained`-th next one: the base price plus the
/// per-Settler step, with no first-Settler discount. A fixture is built with none trained.
pub fn settlers_trained(view: &mut PlayerView, trained: i32) {
    let settler = ProductionItem::Unit {
        unit: UnitKind::Settler,
    };
    let base = legatum_core::experiments::RuleExperiments::default()
        .base_production_cost(view.faction_of(ME), settler);
    let cost = base + data::SETTLER_COST_STEP * trained;
    for option in view
        .cities
        .iter_mut()
        .filter_map(|c| c.detail.as_mut())
        .flat_map(|d| d.options.iter_mut())
        .filter(|o| o.item == settler)
    {
        option.cost = cost;
        let production = option.yields.total.production.max(1);
        option.turns = (cost + production - 1) / production;
    }
}

pub struct ViewBuilder {
    pub view: PlayerView,
}

impl ViewBuilder {
    /// A fully explored, visible map of plains, turn 20 in the Standard horizon.
    pub fn new(width: i32, height: i32) -> Self {
        let tile = TileView {
            landmark: None,
            explored: true,
            visible: true,
            terrain: Some(Terrain::Plains),
            ruin: false,
            wonder: None,
            wonder_found: false,
            owner: None,
            resource: None,
            ground: None,
            emptied: None,
            improvement: None,
            road: 0,
            river: 0,
            blocked: false,
        };
        let players: Vec<PlayerPublic> = [(0u8, 0u8), (1, 0), (2, 2), (3, 3)]
            .iter()
            .map(|&(id, team)| PlayerPublic {
                id: PlayerId(id),
                name: format!("P{id}"),
                faction: Faction::Switzerland,
                team: TeamId(team),
                is_human: false,
                difficulty: AiDifficulty::Normal,
                search: false,
                alive: true,
                vp: 0,
                vp_sources: Vec::new(),
                capitals_taken: Vec::new(),
                capital_stands: true,
                cities: 0,
                occupied_cities: 0,
                faction_goal_done: true,
                tomb_work: false,
                tomb_turns: 0,
                era: 1,
                gold: 0,
                economy: 0,
                army: 0,
                advancement: 0,
                science: 0,
                power: 0,
                lead_percent: 0,
                wild_called_turn: None,
                unmet: false,
                wears: None,
            })
            .collect();
        let mut b = Self {
            view: PlayerView {
                army_breakdown: Vec::new(),
                replay_terrain: Vec::new(),
                map_expansion: None,
                provinces: Default::default(),
                rule_experiments: legatum_core::experiments::RuleExperiments::default(),
                ai_alliances: false,
                // Existing tactical fixtures explicitly model the legacy all-war rules.
                diplomacy: legatum_core::diplomacy::DiplomacyView {
                    replies: Vec::new(),
                    coalition: None,
                    limited: None,
                    pact: None,
                    exploration: Default::default(),
                    betrayals: Vec::new(),
                    upkeep_waivers: Vec::new(),
                    queued: vec![],
                    legacy: true,
                    relations: vec![],
                    alliances: vec![],
                    proposals: vec![],
                    calls: vec![],
                    superseded: vec![],
                    peace_cooldowns: vec![],
                    met: vec![],
                    actions: vec![],
                    units_inside: vec![],
                    deals: false,
                    open_borders: Default::default(),
                    gpt_deals: Vec::new(),
                    concessions: Vec::new(),
                    food_deals: Vec::new(),
                    commercial_partners: Vec::new(),
                    blocked_partners: Vec::new(),
                    food_sent_fixed: Vec::new(),
                    offer_gpt_cap: None,
                    exportable_food: Vec::new(),
                    effective_food_transfers: Vec::new(),
                    spare_supply: Default::default(),
                }
                .into(),
                turn: 20,
                turn_limit: Some(300),
                me: ME,
                team: TeamId(0),
                observer: false,
                width,
                height,
                tiles: vec![tile; (width * height) as usize].into(),
                units: Default::default(),
                cities: Default::default(),
                failed_city_sites: Default::default(),
                city_gap_blocked: Default::default(),
                observed_threats: Vec::new(),
                barbarian_camps: Vec::new(),
                players: players.into(),
                economy: EconomyView {
                    gold_forecast: None,
                    military_purchases: 0,
                    gold: 100,
                    gold_per_turn: Breakdown {
                        total: 5,
                        parts: Vec::new(),
                    },
                    science_per_turn: Breakdown {
                        total: 3,
                        parts: Vec::new(),
                    },
                    upkeep: 0,
                    upkeep_breakdown: Default::default(),
                    bankruptcy: None,
                }
                .into(),
                stockpiles: Default::default(),
                stock_plan: None,
                market: Default::default(),
                industry: None,
                research: ResearchView {
                    ocean_tech: None,
                    ocean_open: false,
                    science_conversion: Default::default(),
                    era: 0,
                    era_name: String::new(),
                    era_total: 0,
                    era_known: 0,
                    era_firsts: Vec::new(),
                    schedule: Vec::new(),
                    queue: Vec::new(),
                    current: None,
                    progress: 0,
                    cost: None,
                    turns_left: None,
                    known: Vec::new(),
                    skipped: Vec::new(),
                    again: None,
                    goal: None,
                    available: Vec::new(),
                    catalog: Vec::new(),
                    unlocks: Vec::new(),
                }
                .into(),
                world_age: 1,
                development: None,
                faction_goal: None,
                missions: Vec::new(),
                mission_choice: None,
                actions: Default::default(),
                deed_preview: None,
                courier_halls: Vec::new(),
                imperial_diwans: Vec::new(),
                colonias: Vec::new(),
                royal_tombs: Vec::new(),
                tomb_sites: Vec::new(),
                caravans: Vec::new(),
                scholars: Vec::new(),
                aircraft: Vec::new(),
                air_sightings: Vec::new(),
                air_contacts: Vec::new(),
                city_buys: Vec::new(),
                cities_bought: 0,
                hire: None,
                byzantine_capitals: Vec::new(),
                great_works: Vec::new(),
                standings: Default::default(),
                winner: None,
                finished: false,
                continued_after_victory: false,
                ended_early: false,
                history: None,
            },
        };
        b.refresh_research();
        b
    }

    /// `available` follows core's prerequisite + rolling two-era foundation legality.
    fn refresh_research(&mut self) {
        let known: KindSet<TechId> = self.view.research.known.iter().copied().collect();
        let era = legatum_core::eras::current_era(&known);
        let rules = self.view.rule_experiments;
        let option = |t: TechId| {
            let def = legatum_core::eras::tech_def(rules, t);
            TechOption {
                known_by: 0,
                cheaper_from: Vec::new(),
                effects: Default::default(),
                income_change: Vec::new(),
                tech: t,
                cost: Breakdown {
                    total: def.cost,
                    parts: Vec::new(),
                },
                turns: Some(5),
                era: def.era,
                prerequisites: def.prerequisites.to_vec(),
                missing_prerequisites: legatum_core::eras::missing_prerequisites(rules, &known, t),
                foundation_era: legatum_core::eras::foundation_era(t),
                missing_foundations: legatum_core::eras::missing_foundations(&known, t),
                researchable: legatum_core::eras::researchable_with(rules, &known, t),
            }
        };
        self.view.research.era = era;
        self.view.research.era_name = legatum_core::eras::era_name(era).into();
        self.view.research.era_total = legatum_core::eras::era_techs(era).count() as u32;
        self.view.research.era_known = legatum_core::eras::era_techs(era)
            .filter(|t| known.contains(t))
            .count() as u32;
        self.view.players[0].era = era;
        let catalog: Vec<TechOption> = TechId::ALL.iter().map(|t| option(*t)).collect();
        self.view.research.available = catalog.iter().filter(|o| o.researchable).cloned().collect();
        self.view.research.catalog = catalog;
    }

    /// Sets another empire's public era.
    pub fn era_of(mut self, player: u8, era: u8) -> Self {
        self.view.players[usize::from(player)].era = era;
        self
    }

    pub fn known_techs(mut self, techs: &[TechId]) -> Self {
        self.view.research.known = techs.to_vec();
        self.refresh_research();
        self
    }

    pub fn researching(mut self, tech: TechId) -> Self {
        self.view.research.current = Some(tech);
        self
    }

    pub fn faction(mut self, f: Faction) -> Self {
        self.view.players[0].faction = f;
        self
    }

    pub fn gold(mut self, gold: i32) -> Self {
        self.view.economy.gold = gold;
        self
    }

    pub fn terrain(mut self, h: Hex, t: Terrain) -> Self {
        let i = self.view.index(h).expect("on map");
        self.view.tiles[i].terrain = Some(t);
        self
    }

    /// Every tile within `radius` of `h` gets terrain `t`.
    pub fn patch(mut self, h: Hex, radius: i32, t: Terrain) -> Self {
        for n in h.within(radius) {
            if let Some(i) = self.view.index(n) {
                self.view.tiles[i].terrain = Some(t);
            }
        }
        self
    }

    /// Tiles in columns >= `col` are unexplored (unknown terrain).
    pub fn unexplored_from_col(mut self, col: i32) -> Self {
        for i in 0..self.view.tiles.len() {
            if (i as i32) % self.view.width >= col {
                let t = &mut self.view.tiles[i];
                t.explored = false;
                t.visible = false;
                t.terrain = None;
            }
        }
        self
    }

    pub fn owner(mut self, h: Hex, p: PlayerId) -> Self {
        let i = self.view.index(h).expect("on map");
        self.view.tiles[i].owner = Some(p);
        self
    }

    pub fn ruin(mut self, h: Hex) -> Self {
        let i = self.view.index(h).expect("on map");
        self.view.tiles[i].ruin = true;
        self
    }

    /// An aircraft in `city`'s hangar (`legatum_core::rules::air`), owned by the city's owner.
    pub fn aircraft(mut self, id: u32, kind: UnitKind, city: u32) -> Self {
        let owner = self
            .view
            .cities
            .iter()
            .find(|c| c.id == CityId(city))
            .expect("hangar city")
            .owner;
        self.view.aircraft.push(legatum_core::view::AircraftView {
            id: UnitId(id),
            owner,
            kind,
            city: CityId(city),
            hp: data::UNIT_HP,
            level: 0,
            xp: 0,
            xp_next: None,
            promotions: Vec::new(),
            promotion_choices: None,
            name: None,
            record: Default::default(),
            upgrade_cost: None,
            upgrade_options: Vec::new(),
            resting_heal: Default::default(),
        });
        self
    }

    pub fn unit(self, id: u32, owner: PlayerId, kind: UnitKind, pos: Hex) -> Self {
        self.unit_hp(id, owner, kind, pos, data::UNIT_HP)
    }

    pub fn unit_hp(mut self, id: u32, owner: PlayerId, kind: UnitKind, pos: Hex, hp: i32) -> Self {
        let s = data::unit_stats_for(self.view.faction_of(owner), kind);
        self.view.units.push(UnitView {
            exit_path: None,
            upgrade_to: None,
            upgrade_steps: Vec::new(),
            upgrade_breakdown: None,
            upgrade_need: None,
            upgrade_supply_needs: Vec::new(),
            upgrade_supply_blocker: None,
            upgrade_held_back: None,
            upgrade_full_plan: None,
            siege: false,
            siege_offer: None,
            sight: None,
            resting_heal: None,
            disband_saves: None,
            id: UnitId(id),
            owner,
            kind,
            pos,
            hp,
            moves_left: s.moves,
            max_moves: s.moves,
            goto: None,
            path: Vec::new(),
            path_stop_on_block: false,
            automation: None,
            standing_order: None,
            needs_orders: false,
            attack_target: None,
            fortify: 0,
            created_turn: None,
            strength: s.strength,
            ranged: s.ranged,
            range: s.range,
            military: s.military,
            handicap: 0,
            level: 0,
            xp: None,
            xp_next: None,
            promotions: Vec::new(),
            name: None,
            record: Default::default(),
            promotion_choices: None,
            occupation_lock: None,
            upgrade_cost: None,
            pillage: None,
        });
        self
    }

    pub fn goto(mut self, id: u32, to: Hex) -> Self {
        let u = self
            .view
            .units
            .iter_mut()
            .find(|u| u.id == UnitId(id))
            .expect("unit exists");
        u.goto = Some(to);
        // It walked last turn (a unit with full moves and a goto was stuck).
        u.moves_left = 0;
        self
    }

    /// A city. Own cities (and, adversarially, any city passed `detail = true`) get full detail
    /// with every currently producible item as an option and nothing in production.
    pub fn city(mut self, id: u32, owner: PlayerId, pos: Hex, pop: i32) -> Self {
        let detail = (owner == ME).then(|| self.detail(pos, pop));
        self.push_city(id, owner, pos, pop, detail);
        self
    }

    pub fn city_with_detail(mut self, id: u32, owner: PlayerId, pos: Hex, pop: i32) -> Self {
        let detail = Some(self.detail(pos, pop));
        self.push_city(id, owner, pos, pop, detail);
        self
    }

    fn push_city(
        &mut self,
        id: u32,
        owner: PlayerId,
        pos: Hex,
        pop: i32,
        detail: Option<CityDetail>,
    ) {
        let strength = legatum_core::combat::city_defense_strength(pop, false, data::CITY_HP).total;
        for h in pos.within(1) {
            if let Some(i) = self.view.index(h) {
                self.view.tiles[i].owner = Some(owner);
            }
        }
        let is_capital = !self.view.cities.iter().any(|c| c.owner == owner);
        let foreign_team = !owner.is_barbarian()
            && self
                .view
                .players
                .iter()
                .find(|p| p.id == owner)
                .is_some_and(|p| p.team != self.view.team);
        self.view.cities.push(CityView {
            walls_level: 0,
            walls_upgrades: 0,
            walls_hp: 0,
            walls_max_hp: 0,
            citadel: false,
            star_fort: false,
            has_workshop: false,
            has_forge: false,
            raze_progress: None,
            has_air_defence: false,
            occupation_lock: foreign_team.then_some(owner),
            occupied_from: None,
            last_city: false,
            freed_for: None,
            construction: None,
            walls_building: false,
            constantinople_walls: false,
            constantinople_walls_stage: 0,
            great_works: detail
                .as_ref()
                .map(|d| {
                    d.buildings
                        .iter()
                        .copied()
                        .filter(|b| data::is_great_work(*b))
                        .collect()
                })
                .unwrap_or_default(),
            id: CityId(id),
            owner,
            name: format!("C{id}"),
            pos,
            population: pop,
            hp: data::CITY_HP,
            max_hp: data::CITY_HP,
            strength,
            capture_bounty: None,
            greece_captive_tech: false,
            greece_captive_at_risk: false,
            is_capital,
            original_capital: is_capital,
            original_capital_of: is_capital.then_some(owner),
            founder: Some(owner),
            walls: false,
            walls_breached: false,
            razing: false,
            visible: true,
            population_known: true,
            detail: detail.map(Into::into),
        });
    }

    fn detail(&self, pos: Hex, population: i32) -> CityDetail {
        let known = &self.view.research.known;
        let mut items: Vec<ProductionItem> = UnitKind::ALL
            .iter()
            .map(|u| ProductionItem::Unit { unit: *u })
            .chain(
                BuildingKind::ALL
                    .iter()
                    .map(|b| ProductionItem::Building { building: *b }),
            )
            // Every empire's Gold, Science and Food projects, as in core.
            .chain(
                [
                    legatum_core::IndustryProject::Gold,
                    legatum_core::IndustryProject::Science,
                    legatum_core::IndustryProject::Food,
                ]
                .map(|project| ProductionItem::Project { project }),
            )
            .filter(|i| {
                data::item_requires_for_rules(Default::default(), *i)
                    .is_none_or(|t| known.contains(&t))
            })
            // The Rice Storehouse, Yam Relay Station and Walls of Constantinople belong to one
            // faction each, as in core.
            .filter(|i| {
                data::available_to_faction(self.view.faction_of(ME), *i)
                    || !matches!(
                        i,
                        ProductionItem::Building {
                            building: BuildingKind::RiceStorehouse
                                | BuildingKind::YamRelayStation
                                | BuildingKind::WallsOfConstantinople
                        } | ProductionItem::Unit {
                            unit: UnitKind::HeirToTheThrone
                        }
                    )
            })
            .collect();
        items.sort();
        let production = 4;
        CityDetail {
            shared_food: 0,
            capital_supply: None,
            silk_road: false,
            captured: false,
            original_capital: false,
            former_owner: None,
            raze_blocker: None,
            occupied: false,
            colony: false,
            province: None,
            governed: false,
            normal_speed: None,
            governor_next: None,
            governor_walls_neighbour: None,
            asks_forge: false,

            idle_yields: None,
            corruption: None,
            growth_breakdown: Default::default(),
            yields: CityYields {
                total: Yields::new(5, production, 2, 2),
                sources: Vec::new(),
                worked: Vec::new(),
                focus: CityFocus::Balanced,
                focus_reason: "no active build".into(),
            },
            food_stored: 0,
            growth_threshold: data::growth_threshold(population),
            turns_to_grow: Some(5),
            food_construction_paused: None,
            producing: None,
            production_queue: Vec::new(),
            production_stored: 0,
            production_cost: None,
            turns_to_complete: None,
            production_stall: None,
            idle_production_cap: legatum_core::rules::cities::IDLE_PRODUCTION_CAP,
            idle_production_waste: 0,
            building_rate: 0,
            buy_cost: None,
            buildings: Vec::new(),
            unavailable: Vec::new(),
            production_banked: Vec::new(),
            options: items
                .into_iter()
                .map(|item| {
                    let faction = self.view.faction_of(ME);
                    let experiments = legatum_core::experiments::RuleExperiments::default();
                    let base = experiments.base_production_cost(faction, item);
                    let sparta_premium = faction == Faction::Sparta
                        && !matches!(item, ProductionItem::Unit { unit } if data::unit_stats(unit).military)
                        && !matches!(item, ProductionItem::Building { building } if data::building_stats(building).war_building);
                    let adjusted = if sparta_premium {
                        (base * 3 + 1) / 2
                    } else {
                        base
                    };
                    let full = adjusted;
                    // Fixtures have trained no Settler yet: the first uses the core discount
                    // after the current Standard quote has been scaled.
                    let cost = if item
                        == (ProductionItem::Unit {
                            unit: UnitKind::Settler,
                        }) {
                        full * data::FIRST_SETTLER_PERCENT / 100
                    } else {
                        full
                    };
                    ProductionOption {
                        fertilizer_food: None,
                        fertilizer_farms: Vec::new(),
                        wonder: None,
                        item,
                        cost,
                        production_stored: 0,
                        production_banked: 0,
                        buy_cost: None,
                        buy_blocker: None,
                        buy_block: None,
                        buy_quote: None,
                        turns: (cost + production - 1) / production,
                        yields: CityYields {
                            total: Yields::new(5, production, 2, 2),
                            sources: Vec::new(),
                            worked: Vec::new(),
                            focus: CityFocus::Balanced,
                            focus_reason: "test fixture".into(),
                        },
                        gain: None,
                        supply_need: None,
                        supply_needs: Vec::new(),
                        resource_blocker: None,
                        no_room: false,
                        upkeep: None,
                        improvement: None,
                        consumes_population: false,
                        units: 1,
                    }
                })
                .collect(),
            territory: pos.within(1),
            grown_tiles: Vec::new(),
            next_claim: None,
            tile_base_price: 40,
            buyable_tiles: Vec::new(),
            buy_tile_blocker: None,
            resistance: 0,
            turns_to_starve: None,
            turns_to_heal: None,
            heal_blocked: false,
            attacked_last_turn: false,
            walls_blocked: false,
            wall_work:None,
            walls_repair_in: None,
            walls_repair_blocked: false,
            population_unlocks: Vec::new(),
        }
    }

    /// Give a city Walls: it gains their strength and, being walled, fires (city strike).
    pub fn walled(mut self, city: u32) -> Self {
        let c = self
            .view
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(city))
            .expect("city exists");
        c.walls = true;
        c.strength = legatum_core::combat::city_defense_strength(c.population, true, c.hp).total;
        if let Some(d) = c.detail.as_mut() {
            d.buildings.push(BuildingKind::Walls);
        }
        self
    }

    /// Put an own city's production in progress (with a buy price).
    pub fn producing(mut self, city: u32, item: ProductionItem, buy_cost: i32) -> Self {
        let c = self
            .view
            .cities
            .iter_mut()
            .find(|c| c.id == CityId(city))
            .expect("city exists");
        let d = c.detail.as_mut().expect("own city");
        d.producing = Some(item);
        d.buy_cost = Some(buy_cost);
        if let Some(opt) = d.options.iter_mut().find(|o| o.item == item) {
            opt.buy_cost = Some(buy_cost);
        }
        self
    }

    pub fn build(self) -> PlayerView {
        self.view
    }
}

fn begin(view: &mut PlayerView, city: CityId, deed: impl Fn(legatum_core::missions::Deed) -> bool) {
    use legatum_core::missions::{DeedProgress, MissionView, Slot, Status};
    let faction = view.faction_of(view.me);
    let slot = Slot::all()
        .find(|s| s.mission(faction).deeds.iter().copied().any(&deed))
        .unwrap_or_else(|| panic!("{faction:?} has no such mission"));
    view.missions.push(MissionView {
        demand: None,
        targets: Vec::new(),
        travellers: Default::default(),
        gifts_back: Default::default(),
        player: view.me,
        chapter: slot.chapter,
        route: slot.route,
        status: Status::Active,
        blocker: None,
        city: Some(city),
        city_name: None,
        since: Some(1),
        prize_given: false,
        muster: None,
        prize_use: None,
        // Every deed is open, so no single one finishes the mission.
        deeds: slot
            .mission(faction)
            .deeds
            .iter()
            .map(|_| DeedProgress {
                have: 0,
                need: 1,
                done: false,
                now: None,
                saved: None,
                total: None,
            })
            .collect(),
        stand_in: None,
        next: None,
        cities: vec![],
    });
}

/// Put the mission that asks for the viewer's great deed under way in its first city.
pub fn begin_great_deed(view: &mut PlayerView) {
    let me = view.me;
    let city = view.cities.iter().find(|c| c.owner == me).unwrap().id;
    begin(view, city, |d| d == legatum_core::missions::Deed::GreatDeed);
}

/// Put a mission that asks for any world wonder under way in `city`.
pub fn begin_wonder(view: &mut PlayerView, city: CityId) {
    begin(view, city, |d| {
        d == legatum_core::missions::Deed::Wonder(None)
    });
}

/// Check orders the way validate_orders would, judged from the view: own alive units and
/// cities only, one unit-action order per unit, one BuyItem per city, passable known move
/// targets, legal found sites, producible items for idle cities, available research.
pub fn assert_valid(view: &PlayerView, orders: &[Order]) {
    use std::collections::BTreeSet;
    let own_unit = |id: UnitId| {
        view.units
            .iter()
            .find(|u| u.id == id && u.owner == view.me)
            .unwrap_or_else(|| panic!("order for a unit that isn't mine: {id:?} in {orders:?}"))
    };
    let own_city = |id: CityId| {
        view.cities
            .iter()
            .find(|c| c.id == id && c.owner == view.me && c.detail.is_some())
            .unwrap_or_else(|| panic!("order for a city that isn't mine: {id:?}"))
    };
    let mut acted = BTreeSet::new();
    let mut bought = BTreeSet::new();
    let mut research = 0;
    for o in orders {
        match o {
            Order::SetAutoFire { .. } => panic!("AI seats do not set human garrison automation"),
            Order::BuyTile { city, tile } => {
                let c = own_city(*city);
                assert!(
                    bought.insert(*city),
                    "two purchases in {city:?} in one turn"
                );
                let d = c.detail.as_ref().expect("own city detail");
                assert!(c.occupation_lock.is_none() && d.resistance <= 0);
                let tv = view
                    .tile(*tile)
                    .unwrap_or_else(|| panic!("BuyTile outside map: {tile:?}"));
                assert!(
                    tv.explored && tv.owner.is_none(),
                    "BuyTile target not explored+unowned: {tile:?}"
                );
                assert!(
                    tile.distance(c.pos) <= legatum_core::data::CITY_WORK_RADIUS,
                    "BuyTile outside work radius: {tile:?}"
                );
                assert!(
                    tile.neighbors()
                        .into_iter()
                        .any(|n| d.territory.contains(&n)),
                    "BuyTile not touching city territory: {tile:?}"
                );
            }
            // Buy a city (rules 85): only a purchase the view says is legal now.
            Order::BuyCity { city } => {
                assert!(
                    view.city_buys.iter().any(|b| b.city == *city
                        && b.buyer == view.me
                        && b.blocker.is_none()
                        && b.price <= view.economy.gold),
                    "city purchase the view refuses: {city:?}"
                );
            }
            Order::HireUnit { camp, kind: unit } => {
                assert!(
                    view.hire
                        .iter()
                        .any(|h| h.sites.iter().any(|s| s.at == *camp))
                        && crate::hire::option(view, *unit).is_some_and(|o| o.blocker.is_none()),
                    "hire the view refuses: {unit:?} at {camp:?}"
                );
            }
            // Deals (rules 61): Normal's coalition Gold, only with deals on.
            Order::GiveGold { to, amount } => {
                assert!(
                    view.diplomacy.deals,
                    "AI seats give Gold only with deals on"
                );
                assert!(*amount >= 1 && *amount <= view.economy.gold && *to != view.me);
                let team = view.team_of(*to);
                assert!(view.diplomacy.met.contains(&team) && !view.teams_at_war(view.team, team));
            }
            Order::Raze { city, razing } => {
                let c = own_city(*city);
                if *razing {
                    assert!(
                        c.detail
                            .as_ref()
                            .is_some_and(|d| d.captured && d.raze_blocker.is_none())
                    );
                    assert!(!orders.iter().any(|other| matches!(other,
                        Order::SetProduction { city: id, .. } | Order::SetProductionQueue { city: id, .. }
                        | Order::BuyItem { city: id, .. } if id == city)));
                }
            }
            // Coalition pact (rules 97): only a pledge the view says is open to us.
            Order::Coalition { against, join } => {
                let pact = view
                    .diplomacy
                    .pact
                    .as_ref()
                    .expect("a coalition to pledge to");
                assert!(pact.target == *against);
                let member = pact.members.contains(&view.team);
                assert!(if *join {
                    !member && pact.join_blocked.is_none()
                } else {
                    member
                });
            }
            Order::BreakTreaty { .. }
            | Order::DeclareWar { .. }
            | Order::ProposeTreaty { .. }
            | Order::ProposeSettlement { .. }
            | Order::RespondToProposal { .. }
            | Order::WithdrawProposal { .. } => {
                assert!(
                    view.diplomacy
                        .actions
                        .iter()
                        .any(|a| legatum_core::diplomacy::same_action(&a.order, o)
                            && a.blocked_reason.is_none())
                );
            }
            Order::SetAutomation { unit, .. } => {
                own_unit(*unit);
                assert!(acted.insert(*unit));
            }
            Order::MoveUnit { unit, to } | Order::MoveUnitPath { unit, to, .. } => {
                let u = own_unit(*unit);
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
                assert_ne!(u.pos, *to, "move to own position");
                let t = view.tile(*to).expect("target on map");
                assert!(t.explored, "move target unexplored: {to:?}");
                assert!(
                    view.tile_move_cost_for(u.owner, *to).is_some()
                        || view.can_attack_peak(u.owner, u.kind, *to),
                    "move target impassable"
                );
            }
            Order::SleepUnit { unit, .. }
            | Order::SkipUnit { unit }
            | Order::DisbandUnit { unit } => {
                own_unit(*unit);
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
            }
            Order::AirStrike { plane, .. }
            | Order::Rebase { plane, .. }
            | Order::AirHeal { plane }
            | Order::AirRecon { plane, .. }
            | Order::UpgradeAircraft { plane, .. } => {
                assert!(
                    view.aircraft
                        .iter()
                        .any(|a| a.id == *plane && a.owner == view.me),
                    "order for an aircraft that isn't mine: {plane:?}"
                );
                assert!(acted.insert(*plane), "two orders for aircraft {plane:?}");
            }
            Order::UpgradeUnit { unit } => {
                let u = own_unit(*unit);
                assert!(u.upgrade_cost.is_some(), "upgrade not available");
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
            }
            Order::UpgradeSiege { unit } => {
                let u = own_unit(*unit);
                assert!(
                    u.siege_offer.as_ref().is_some_and(|o| o.blocker.is_none()),
                    "Siege not available"
                );
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
            }
            Order::RemoveSiege { unit } => {
                assert!(own_unit(*unit).siege, "no Siege to remove");
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
            }
            Order::PromoteUnit { unit, perk } if view.aircraft.iter().any(|a| a.id == *unit) => {
                let a = view
                    .aircraft
                    .iter()
                    .find(|a| a.id == *unit && a.owner == view.me)
                    .expect("own aircraft");
                assert!(
                    a.promotion_choices.is_some_and(|c| c.contains(perk)),
                    "promotion {perk:?} not available for aircraft {unit:?}"
                );
            }
            Order::PromoteUnit { unit, perk } => {
                let u = own_unit(*unit);
                assert!(
                    u.promotion_choices.is_some_and(|c| c.contains(perk)),
                    "promotion {perk:?} not available for {unit:?}"
                );
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
            }
            Order::RenameUnit { unit, .. } => {
                let u = own_unit(*unit);
                assert!(
                    u.level >= 3,
                    "rename not available for level {} {unit:?}",
                    u.level
                );
            }
            Order::Pillage { unit } => {
                let u = own_unit(*unit);
                assert!(u.pillage.is_some(), "pillage not available for {unit:?}");
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
            }
            Order::FoundCity { unit } => {
                let u = own_unit(*unit);
                assert_eq!(u.kind, UnitKind::Settler);
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
                let t = view.tile(u.pos).expect("on map");
                assert!(
                    t.terrain
                        .is_some_and(|t| t.is_land() && t.move_cost().is_some())
                );
                assert!(
                    t.owner.is_none_or(|o| o == view.me),
                    "found on foreign land"
                );
                for c in &view.cities {
                    assert!(
                        c.pos.distance(u.pos) > data::MIN_CITY_GAP,
                        "found within {} of a city",
                        data::MIN_CITY_GAP
                    );
                }
            }
            Order::RangedAttack { unit, target } => {
                let u = own_unit(*unit);
                assert!(acted.insert(*unit), "two unit orders for {unit:?}");
                assert!(u.ranged > 0);
                let d = u.pos.distance(*target);
                assert!(d >= 1 && d <= u.range, "ranged target out of range");
                let hostile = |p: PlayerId| {
                    view.players
                        .iter()
                        .find(|x| x.id == p)
                        .is_some_and(|x| x.team != view.team)
                };
                let unit_there = view
                    .units
                    .iter()
                    .any(|e| e.pos == *target && e.military && hostile(e.owner));
                let city_there = view
                    .cities
                    .iter()
                    .any(|c| c.pos == *target && c.visible && hostile(c.owner));
                assert!(unit_there || city_there, "nothing to shoot at {target:?}");
            }
            Order::SetProduction { city, item } => {
                let c = own_city(*city);
                let d = c.detail.as_ref().unwrap();
                assert!(
                    d.options.iter().any(|o| o.item == *item),
                    "item not available"
                );
            }
            Order::SetProductionQueue { city, queue } => {
                own_city(*city);
                assert!(queue.len() <= 50);
            }
            Order::BuyItem { city, item } => {
                let c = own_city(*city);
                let d = c.detail.as_ref().unwrap();
                assert!(bought.insert(*city), "two buys for one city");
                let cost = d
                    .options
                    .iter()
                    .find(|o| o.item == *item)
                    .and_then(|o| o.buy_cost)
                    .expect("buyable");
                assert_ne!(
                    *item,
                    ProductionItem::Building {
                        building: BuildingKind::GreatLibrary
                    }
                );
                assert!(cost <= view.economy.gold);
            }
            Order::SetResearchQueue { techs } => {
                research += 1;
                let mut seen = BTreeSet::new();
                for tech in techs {
                    assert!(
                        view.research.available.iter().any(|t| t.tech == *tech),
                        "{tech:?} queued outside the current era or already known"
                    );
                    assert!(seen.insert(*tech), "{tech:?} queued twice");
                }
            }
            Order::Action { action } => {
                use legatum_core::orders::Action;
                match action {
                    Action::Tomb { build } => assert!(
                        view.actions
                            .tomb
                            .as_ref()
                            .is_some_and(|t| t.working != *build && t.blocker.is_none()),
                        "Royal tomb ordered while unavailable"
                    ),
                    Action::Broadcast => assert!(
                        view.actions
                            .broadcast
                            .as_ref()
                            .is_some_and(|b| b.blocker.is_none()),
                        "Broadcast ordered while unavailable"
                    ),
                    Action::RetireVeteran { unit } => assert!(
                        view.actions.retire.as_ref().is_some_and(|r| {
                            r.veterans
                                .iter()
                                .any(|v| v.unit == *unit && v.blocker.is_none())
                        }),
                        "veteran retired while unavailable"
                    ),
                    Action::CallTheWild => assert!(
                        view.actions
                            .wild
                            .as_ref()
                            .is_some_and(|w| w.blocker.is_none()),
                        "the Wild called while unavailable"
                    ),
                    Action::ChooseFreeTechs { techs } => {
                        assert!(
                            view.actions.free_techs.as_ref().is_some_and(
                                |f| !techs.is_empty() && techs.len() <= f.pending as usize
                            ),
                            "free techs chosen without a pending grant"
                        )
                    }
                }
            }
            Order::SetResearch { tech } => {
                research += 1;
                assert!(view.research.available.iter().any(|t| t.tech == *tech));
            }
            Order::SetScienceConversion { .. } => {
                assert_eq!(view.research.known.len(), legatum_core::TechId::ALL.len());
            }
            Order::PursueMission { city: None, .. } => {}
            Order::MarketBuy { .. }
            | Order::MarketSell { .. }
            | Order::SetSellAbove { .. }
            | Order::SetStandingBuy { .. } => {}
            Order::SetResearchGoal { .. } => panic!("the AI never sets a research goal"),
            Order::PursueMission {
                city: Some(city), ..
            }
            | Order::RunByHand { city: Some(city) } => {
                assert!(
                    view.cities
                        .iter()
                        .any(|c| c.id == *city && c.owner == view.me)
                );
            }
            Order::SetProvinceFocus { province, .. } => {
                assert!((view.provinces.provinces.iter()).any(|p| p.id == *province));
            }
            Order::JoinProvince { .. } => panic!("the AI keeps the cities it runs"),
            Order::RunByHand { city: None } | Order::DeclineForge { .. } => {
                panic!("the AI turns down no province offer")
            }
        }
    }
    assert!(research <= 1, "more than one research order");
}

/// A road known to every partner for tests of active trade.
pub(crate) fn connect_markets(s: &mut GameState) {
    let cities: Vec<_> = s.cities.values().map(|c| c.pos).collect();
    legatum_core::roads::connect(&mut s.map, cities[0], &cities[1..]);
    for p in &mut s.players {
        for (i, t) in s.map.tiles.iter().enumerate() {
            if t.is_road() {
                p.explored.set(i);
            }
        }
    }
}

/// `n` neighbours with a city each at Peace, Iron revealed, joined by roads, deals on.
pub(crate) fn peaceful_deals_game(n: usize) -> GameState {
    let mut setup = GameSetup::all_ai(77);
    setup.width = 28;
    setup.height = 20;
    setup.deals = true;
    setup.barbarians = false;
    setup.players.truncate(n);
    // Road discovery puts the neighbor in range of the military threat check.
    // Use equal-strength Spearmen on both sides instead of Sparta's stronger unit.
    setup.players[1].faction = Faction::Rome;
    let mut s = game::blank_game(
        &setup,
        state::Map::new(setup.width, setup.height, Terrain::Grassland),
    );
    for i in 0..n {
        let pid = PlayerId(i as u8);
        let pos = Hex::from_offset(3 + (i as i32) * 7, 10);
        let settler = game::spawn_unit(&mut s, pid, UnitKind::Settler, pos);
        rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        let city_id = s
            .cities
            .values()
            .find(|c| c.owner == pid)
            .expect("founded")
            .id;
        s.cities.get_mut(&city_id).unwrap().population = 4;
        s.players[i].gold = 500;
        // Iron, and the Phalangite that costs it.
        s.players[i].techs.insert(legatum_core::TechId::IronWorking);
        s.players[i].techs.insert(legatum_core::TechId::Mathematics);
    }
    let teams = s.teams();
    if let Some(d) = s.diplomacy.as_mut() {
        d.meet_all(&teams);
        for r in &mut d.relations {
            r.state = diplomacy::RelationState::Peace;
        }
    }
    s.turn = 6;
    connect_markets(&mut s);
    visibility::update_explored(&mut s);
    s
}
