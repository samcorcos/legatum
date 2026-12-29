//! AI decisions for Industry (Beta) Slice 2: Provinces & Conquest Disposition (#3333).
//!
//! Reads only `PlayerView` (never cheats). Inactive when `rule_experiments.provinces == false`.

use crate::scripted::Planner;
use legatum_core::view::CityView;
use legatum_core::{
    BuildingKind, CityDisposition, CityDispositionChoice, Order, ProductionItem, ProvinceProgramme,
    TechId, data, resources,
};

impl Planner<'_> {
    /// Resolve `Pending` conquered cities (`Occupy` / `Annex` / `Raze`), promote safe `Occupied`
    /// outposts to `Annex` after peace when economical, and pick standing `ProvinceProgramme`s
    /// for active provincial Seats based on threat and tech.
    pub(crate) fn plan_provinces(&mut self) {
        let v = self.view();
        if !v.rule_experiments.provinces {
            return;
        }
        let no_gold = data::no_gold_rules(v.rule_experiments.faction_rules_off, self.faction);
        let added_upkeep = v.added_city_upkeep;
        let gpt = v.economy.gold_per_turn.total;
        let never_walls = data::never_walls(v.rule_experiments.faction_rules_off, self.faction);

        // 1. Conquest disposition for Pending and Occupied cities.
        let mut disposition_orders = Vec::new();
        for (i, city) in self.ctx.own_cities.iter().copied().enumerate() {
            let Some(detail) = &city.detail else {
                continue;
            };
            match detail.disposition {
                CityDisposition::Pending => {
                    let has_strategic = city_has_revealed_strategic_deposit(v, city);
                    let high_upkeep = !no_gold && added_upkeep >= 3;
                    let tiny_or_exposed = city.population <= 2
                        || self.ctx.threat[i] > 0
                        || city.occupation_lock.is_some();
                    let can_raze = detail.raze_blocker.is_none() && !city.original_capital;
                    let choice = if can_raze && !has_strategic && self.raze_by_value(i, city) {
                        CityDispositionChoice::Raze
                    } else if has_strategic && (high_upkeep || tiny_or_exposed) {
                        CityDispositionChoice::Occupy
                    } else {
                        CityDispositionChoice::Annex
                    };
                    disposition_orders.push((city.id, choice));
                }
                CityDisposition::Occupied => {
                    // After peace and when safe, annex if upkeep is modest or the city is large /
                    // the treasury easily carries it.
                    let at_peace = city.occupation_lock.is_none();
                    let safe = self.ctx.threat[i] == 0 && !self.defense_risk(city, None).threatened;
                    let affordable = no_gold
                        || added_upkeep <= 2
                        || (city.population >= 4 && gpt >= added_upkeep + 6)
                        || gpt >= added_upkeep + 15;
                    if at_peace && safe && affordable {
                        disposition_orders.push((city.id, CityDispositionChoice::Annex));
                    }
                }
                CityDisposition::Annexed => {}
            }
        }
        for (city, disposition) in disposition_orders {
            self.orders
                .push(Order::SetCityDisposition { city, disposition });
        }

        // 2. Choose standing programmes for active provincial Seats.
        let known = &v.research.known;
        let era = v.research.era;
        let rules = v.rule_experiments;
        let building_available = |b: BuildingKind| {
            rules.available_to_player(self.faction, era, ProductionItem::Building { building: b })
        };
        let has_industry_tech = (known.contains(&TechId::BronzeWorking)
            && building_available(BuildingKind::Workshop))
            || (known.contains(&TechId::IronWorking) && building_available(BuildingKind::Forge))
            || (known.contains(&TechId::Industrialization)
                && building_available(BuildingKind::Factory));
        let mut programme_orders = Vec::new();
        for prov in &v.provinces {
            let mut threatened = false;
            let mut wants_industry = false;
            for &mid in &prov.members {
                let Some((idx, member)) = self
                    .ctx
                    .own_cities
                    .iter()
                    .copied()
                    .enumerate()
                    .find(|(_, c)| c.id == mid)
                else {
                    continue;
                };
                if self.ctx.threat[idx] > 0 || self.defense_risk(member, None).threatened {
                    threatened = true;
                }
                if let Some(d) = &member.detail {
                    let needs_factory_line = has_industry_tech
                        && ((!data::has_building(&d.buildings, BuildingKind::Workshop)
                            && known.contains(&TechId::BronzeWorking)
                            && building_available(BuildingKind::Workshop))
                            || (!data::has_building(&d.buildings, BuildingKind::Forge)
                                && known.contains(&TechId::IronWorking)
                                && building_available(BuildingKind::Forge))
                            || (!data::has_building(&d.buildings, BuildingKind::Factory)
                                && known.contains(&TechId::Industrialization)
                                && building_available(BuildingKind::Factory)));
                    let has_unimproved_strategic = city_has_unimproved_strategic_deposit(v, member);
                    if needs_factory_line || has_unimproved_strategic {
                        wants_industry = true;
                    }
                }
            }
            let desired = if threatened && !never_walls {
                ProvinceProgramme::Fortify
            } else if wants_industry {
                ProvinceProgramme::Industrialize
            } else {
                ProvinceProgramme::Develop
            };
            if desired != prov.programme {
                programme_orders.push((prov.seat, desired));
            }
        }
        for (seat, programme) in programme_orders {
            self.orders
                .push(Order::SetProvinceProgramme { seat, programme });
        }
    }

    /// Whether core's provincial scheduler (`provinces::choose_city_build_for_programme`) will
    /// select a legal paid build for `city` this turn, given the Seat's active (or just-ordered)
    /// programme. Reads core's authoritative fog-safe `CityDetail::province_scheduled_programmes`
    /// preview directly instead of re-approximating scheduler eligibility.
    pub(crate) fn province_will_schedule_city(&self, city: &CityView) -> bool {
        if city.detail.as_ref().is_some_and(|d| d.colony) {
            return true;
        }
        let v = self.view();
        if !v.rule_experiments.provinces {
            return false;
        }
        let Some(d) = &city.detail else {
            return false;
        };
        let manual = self
            .orders
            .iter()
            .rev()
            .find_map(|o| match *o {
                Order::SetCityProvinceOverride { city: id, manual } if id == city.id => {
                    Some(manual)
                }
                _ => None,
            })
            .unwrap_or(d.province_manual_override);
        if manual {
            return false;
        }
        let Some(seat_id) = d.province_of else {
            return false;
        };
        let Some(prov) = v.provinces.iter().find(|p| p.seat == seat_id) else {
            return false;
        };
        let programme = self
            .orders
            .iter()
            .rev()
            .find_map(|o| match *o {
                Order::SetProvinceProgramme { seat, programme } if seat == seat_id => {
                    Some(programme)
                }
                _ => None,
            })
            .unwrap_or(prov.programme);
        d.province_scheduled_programmes.contains(&programme)
    }
}

fn city_has_revealed_strategic_deposit(view: &legatum_core::PlayerView, city: &CityView) -> bool {
    let Some(detail) = &city.detail else {
        return false;
    };
    detail.territory.iter().any(|&h| {
        view.tile(h)
            .and_then(|t| t.resource)
            .is_some_and(resources::is_strategic)
    })
}

fn city_has_unimproved_strategic_deposit(view: &legatum_core::PlayerView, city: &CityView) -> bool {
    let Some(detail) = &city.detail else {
        return false;
    };
    detail.territory.iter().any(|&h| {
        h != city.pos
            && h.distance(city.pos) <= data::CITY_WORK_RADIUS
            && view.tile(h).is_some_and(|t| {
                t.resource.is_some_and(resources::is_strategic)
                    && t.improvement.as_ref().is_none_or(|imp| imp.pillaged)
            })
    })
}

#[cfg(test)]
mod tests {
    use crate::fixture::{ENEMY, ME, ViewBuilder, off};
    use crate::{Brain, ScriptedBrain};
    use legatum_core::{
        AiDifficulty, BuildingKind, CityDisposition, CityDispositionChoice, CityId, Faction,
        GameSetup, Order, PlayerId, PlayerSetup, ProductionItem, ProvinceProgramme, Resource,
        TeamId, TechId, UnitKind, new_game, player_view, resolve_turn,
    };
    use std::collections::BTreeMap;

    #[test]
    fn hard_ai_occupies_high_upkeep_strategic_outpost_and_annexes_rich_city() {
        let mut v = ViewBuilder::new(24, 18)
            .known_techs(&[TechId::IronWorking])
            .city(1, ME, off(4, 8), 4)
            .city(2, ME, off(14, 8), 1)
            .city(3, ME, off(10, 12), 5)
            .build();
        v.rule_experiments.provinces = true;
        v.added_city_upkeep = 4;

        // City 2: tiny (pop 1), Pending, has Iron deposit -> should choose Occupy.
        let iron_tile = off(15, 8);
        let idx = v.index(iron_tile).unwrap();
        v.tiles[idx].resource = Some(Resource::Iron);
        v.cities[1].is_capital = false;
        let d2 = v.cities[1].detail.as_mut().unwrap();
        d2.captured = true;
        d2.disposition = CityDisposition::Pending;
        d2.territory = vec![off(14, 8), iron_tile];

        // City 3: large (pop 5), Pending, no strategic deposit -> should choose Annex.
        v.cities[2].is_capital = false;
        let d3 = v.cities[2].detail.as_mut().unwrap();
        d3.captured = true;
        d3.disposition = CityDisposition::Pending;
        d3.territory = vec![off(10, 12)];

        let mut p = crate::fixture::planner(&v, 7);
        p.difficulty = AiDifficulty::Hard;
        p.plan_provinces();
        assert!(
            p.orders.contains(&Order::SetCityDisposition {
                city: CityId(2),
                disposition: CityDispositionChoice::Occupy,
            }),
            "expected Occupy for strategic high-upkeep outpost, got {:?}",
            p.orders
        );
        assert!(
            p.orders.contains(&Order::SetCityDisposition {
                city: CityId(3),
                disposition: CityDispositionChoice::Annex,
            }),
            "expected Annex for rich peaceful city, got {:?}",
            p.orders
        );
    }

    #[test]
    fn hard_ai_switches_province_programme_on_threat_and_tech() {
        let mut v = ViewBuilder::new(24, 18)
            .known_techs(&[TechId::Feudalism, TechId::BronzeWorking, TechId::Masonry])
            .city(1, ME, off(6, 8), 4)
            .city(2, ME, off(9, 8), 3)
            .unit(10, ENEMY, legatum_core::UnitKind::Pikeman, off(10, 8))
            .build();
        v.rule_experiments.provinces = true;
        v.cities[0].detail.as_mut().unwrap().province_seat = true;
        v.cities[1].detail.as_mut().unwrap().province_of = Some(CityId(1));
        v.provinces.push(legatum_core::ProvinceView {
            seat: CityId(1),
            name: "Seat".into(),
            programme: ProvinceProgramme::Develop,
            members: vec![CityId(2)],
            pattern: vec![BuildingKind::Granary],
            remaining_pattern_production: 50,
            estimated_turns: Some(10),
            manual_overrides: Vec::new(),
        });

        let mut p = crate::fixture::planner(&v, 7);
        p.difficulty = AiDifficulty::Hard;
        p.plan_provinces();
        assert!(
            p.orders.contains(&Order::SetProvinceProgramme {
                seat: CityId(1),
                programme: ProvinceProgramme::Fortify,
            }),
            "expected Fortify under enemy threat, got {:?}",
            p.orders
        );

        // Without threat, Industrialize is chosen while member lacks Workshop.
        v.units.clear();
        let mut p2 = crate::fixture::planner(&v, 7);
        p2.difficulty = AiDifficulty::Hard;
        p2.plan_provinces();
        assert!(
            p2.orders.contains(&Order::SetProvinceProgramme {
                seat: CityId(1),
                programme: ProvinceProgramme::Industrialize,
            }),
            "expected Industrialize when safe and lacking Workshop, got {:?}",
            p2.orders
        );
    }

    #[test]
    #[ignore = "Two full games for the Colonies playtest"]
    fn colonies_race_under_fog() {
        let mut colonies = 0;
        for seed in [42, 4035] {
            let mut setup = GameSetup::all_ai(seed);
            setup.width = legatum_core::colonies::map_width(setup.width, true);
            setup.industry = true;
            setup.rule_experiments.colonies = true;
            setup.rule_experiments.missions = true;
            setup.barbarians = true;
            let mut state = new_game(&setup);
            let mut brains: Vec<_> = setup
                .players
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    ScriptedBrain::with_difficulty(
                        p.faction,
                        seed + i as u64,
                        PlayerId(i as u8),
                        AiDifficulty::Hard,
                    )
                })
                .collect();
            let mut opened = None;
            let mut landed = None;
            while !state.finished && state.turn <= 180 {
                let mut orders = BTreeMap::new();
                for (i, b) in brains.iter_mut().enumerate() {
                    let p = PlayerId(i as u8);
                    if !state.player(p).alive {
                        continue;
                    }
                    if state.can_cross_ocean(p) {
                        opened.get_or_insert(state.turn);
                    }
                    if state.units.values().any(|u| {
                        u.owner == p
                            && state.overseas(u.pos)
                            && state.map.get(u.pos).unwrap().terrain.is_land()
                    }) {
                        landed.get_or_insert(state.turn);
                    }
                    orders.insert(p, b.plan(&player_view(&state, p)));
                }
                (state, _) = resolve_turn(&state, &orders);
                if state.cities.values().any(|c| state.overseas(c.pos)) {
                    break;
                }
            }
            eprintln!(
                "seed {seed} opened {opened:?} landed {landed:?} end {}",
                state.turn
            );
            colonies += usize::from(state.cities.values().any(|c| state.overseas(c.pos)));
        }
        assert_eq!(colonies, 2);
    }

    #[test]
    fn six_empire_hard_ai_provinces_smoke_test_150_turns() {
        let factions = [
            Faction::Switzerland,
            Faction::India,
            Faction::Germany,
            Faction::Athens,
            Faction::Rome,
            Faction::Byzantium,
        ];
        let run_game = |provinces_on: bool| -> (u32, usize, usize) {
            let mut setup = GameSetup {
                seed: 42,
                width: 40,
                height: 26,
                players: factions
                    .iter()
                    .enumerate()
                    .map(|(i, &faction)| PlayerSetup {
                        name: format!("Hard {}", i + 1),
                        faction,
                        team: TeamId(i as u8),
                        is_human: false,
                        difficulty: AiDifficulty::Hard,
                        search: false,
                        experimental: false,
                    })
                    .collect(),
                turn_limit: Some(160),
                legacy_all_war: false,
                barbarians: true,
                ai_alliances: false,
                deals: true,
                blitz: false,
                industry: false,
                rule_experiments: Default::default(),
            };
            setup.rule_experiments.provinces = provinces_on;
            let mut state = new_game(&setup);
            // Seed Feudalism + Engineering + Roadworks on capitals at turn 1? No — play a real
            // game from turn 1, and count manual economic catch-up orders across 160 turns!
            let mut brains: Vec<ScriptedBrain> = (0..6)
                .map(|i| {
                    ScriptedBrain::with_difficulty(
                        factions[i],
                        42 + i as u64,
                        PlayerId(i as u8),
                        AiDifficulty::Hard,
                    )
                })
                .collect();
            let mut manual_catchup_orders = 0usize;
            let mut province_turns = 0usize;
            for _ in 0..155 {
                if state.finished {
                    break;
                }
                let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                for (i, brain) in brains.iter_mut().enumerate() {
                    let pid = PlayerId(i as u8);
                    if !state.player(pid).alive {
                        continue;
                    }
                    let view = player_view(&state, pid);
                    if !view.provinces.is_empty() {
                        province_turns += 1;
                    }
                    let list = brain.plan(&view);
                    // Count manual SetProduction catch-up orders on non-capital cities for ordinary
                    // buildings and tile improvements.
                    for o in &list {
                        if let Order::SetProduction { city, item } = o {
                            let is_cap = view
                                .cities
                                .iter()
                                .find(|c| c.id == *city)
                                .is_some_and(|c| c.is_capital);
                            let is_catchup = match *item {
                                ProductionItem::Building { building } => {
                                    legatum_core::provinces::is_pattern_building(building)
                                }
                                ProductionItem::Improvement { .. } => true,
                                _ => false,
                            };
                            if !is_cap && is_catchup {
                                manual_catchup_orders += 1;
                            }
                        }
                    }
                    orders.insert(pid, list);
                }
                state = resolve_turn(&state, &orders).0;
                legatum_core::validation::check_state(&state).expect("valid state every turn");
            }
            (state.turn, manual_catchup_orders, province_turns)
        };

        let (turns_off, catchup_off, _) = run_game(false);
        let (turns_on, catchup_on, province_turns) = run_game(true);
        assert!(
            turns_on >= 150,
            "6-empire --provinces game should run 150+ turns cleanly (got {turns_on})"
        );
        assert!(
            turns_off >= 150,
            "baseline 6-empire game should run 150+ turns cleanly (got {turns_off})"
        );
        // Verify Provinces actually activated and reduced manual catch-up orders on non-capitals.
        eprintln!(
            "smoke 6-empire 155t: provinces_off catchup={catchup_off}, provinces_on catchup={catchup_on}, province_seat_turns={province_turns}"
        );
        assert!(
            catchup_on <= catchup_off,
            "expected provinces to not increase manual catch-up orders (on={catchup_on} vs off={catchup_off})"
        );
        // Also verify direct province catch-up reduction when Roadworks + Feudalism are established.
        let mut setup = GameSetup::all_ai(11);
        setup.width = 40;
        setup.height = 26;
        setup.players.truncate(6);
        setup.barbarians = false;
        setup.turn_limit = Some(60);
        let run_midgame = |provinces_on: bool| -> (usize, usize) {
            let mut st_setup = setup.clone();
            st_setup.rule_experiments.provinces = provinces_on;
            let mut state = new_game(&st_setup);
            for p_idx in 0..6u8 {
                let pid = PlayerId(p_idx);
                for tech in [
                    TechId::Irrigation,
                    TechId::BronzeWorking,
                    TechId::Currency,
                    TechId::Writing,
                    TechId::Masonry,
                    TechId::Engineering,
                    TechId::Feudalism,
                ] {
                    state.player_mut(pid).techs.insert(tech);
                }
                let cap = state.capital_of(pid).unwrap().id;
                let cap_pos = state.cities[&cap].pos;
                let c = state.cities.get_mut(&cap).unwrap();
                c.buildings.insert(BuildingKind::Roadworks);
                c.buildings.insert(BuildingKind::Granary);
                c.buildings.insert(BuildingKind::Market);
                c.buildings.insert(BuildingKind::Library);
                if provinces_on {
                    c.province_seat = true;
                    c.province_programme = Some(ProvinceProgramme::Develop);
                    c.province_pattern = legatum_core::provinces::seed_pattern(c);
                }
                // Found a satellite city within 4 hexes of capital.
                if let Some(site) = cap_pos.within(5).into_iter().find(|&h| {
                    h.distance(cap_pos) == 4
                        && state.map.get(h).is_some_and(|t| {
                            t.terrain.is_land()
                                && t.terrain.move_cost().is_some()
                                && t.owner.is_none()
                                && t.wonder.is_none()
                        })
                }) {
                    let settler =
                        legatum_core::game::spawn_unit(&mut state, pid, UnitKind::Settler, site);
                    let mut ev = Vec::new();
                    let _ = legatum_core::rules::cities::found_city(&mut state, settler, &mut ev);
                }
            }
            let mut brains: Vec<ScriptedBrain> = (0..6)
                .map(|i| {
                    ScriptedBrain::with_difficulty(
                        state.players[i].faction,
                        100 + i as u64,
                        PlayerId(i as u8),
                        AiDifficulty::Hard,
                    )
                })
                .collect();
            let mut manual = 0usize;
            let mut completed_buildings = 0usize;
            for _ in 0..35 {
                let mut orders: BTreeMap<PlayerId, Vec<Order>> = BTreeMap::new();
                for (i, brain) in brains.iter_mut().enumerate() {
                    let pid = PlayerId(i as u8);
                    if !state.player(pid).alive {
                        continue;
                    }
                    let view = player_view(&state, pid);
                    let list = brain.plan(&view);
                    for o in &list {
                        if let Order::SetProduction { city, item } = o {
                            let is_cap = view
                                .cities
                                .iter()
                                .find(|c| c.id == *city)
                                .is_some_and(|c| c.is_capital);
                            let is_catchup = match *item {
                                ProductionItem::Building { building } => {
                                    legatum_core::provinces::is_pattern_building(building)
                                }
                                ProductionItem::Improvement { .. } => true,
                                _ => false,
                            };
                            if !is_cap && is_catchup {
                                manual += 1;
                            }
                        }
                    }
                    orders.insert(pid, list);
                }
                let (next, events) = resolve_turn(&state, &orders);
                for e in &events {
                    if let legatum_core::Event::ProductionCompleted {
                        item: ProductionItem::Building { .. } | ProductionItem::Improvement { .. },
                        ..
                    } = e
                    {
                        completed_buildings += 1;
                    }
                }
                state = next;
            }
            (manual, completed_buildings)
        };
        let (mid_off, _) = run_midgame(false);
        let (mid_on, mid_completed) = run_midgame(true);
        assert!(
            mid_on < mid_off,
            "provinces must measurably reduce manual catch-up orders (on={mid_on} vs off={mid_off}, completed={mid_completed})"
        );
        assert!(mid_completed > 0);
    }

    #[test]
    fn develop_empty_pattern_does_not_suppress_library_build() {
        let mut v = ViewBuilder::new(24, 18)
            .known_techs(&[TechId::Feudalism, TechId::Writing])
            .city(1, ME, off(6, 8), 4)
            .city(2, ME, off(9, 8), 3)
            .build();
        v.rule_experiments.provinces = true;
        v.cities[0].detail.as_mut().unwrap().province_seat = true;
        let d2 = v.cities[1].detail.as_mut().unwrap();
        d2.province_of = Some(CityId(1));
        d2.producing = None;
        // Only Library is available (no improvement candidates, empty Pattern on Seat).
        d2.options.retain(|o| {
            o.item
                == ProductionItem::Building {
                    building: BuildingKind::Library,
                }
        });
        assert_eq!(d2.options.len(), 1);
        v.provinces.push(legatum_core::ProvinceView {
            seat: CityId(1),
            name: "Seat".into(),
            programme: ProvinceProgramme::Develop,
            members: vec![CityId(2)],
            pattern: Vec::new(),
            remaining_pattern_production: 0,
            estimated_turns: Some(0),
            manual_overrides: Vec::new(),
        });

        let mut p = crate::fixture::planner(&v, 7);
        p.difficulty = AiDifficulty::Hard;
        assert!(
            !p.province_will_schedule_city(&v.cities[1]),
            "Develop with empty Pattern and no improvements cannot schedule Library"
        );
        p.plan_cities();
        assert!(
            p.orders.contains(&Order::SetProduction {
                city: CityId(2),
                item: ProductionItem::Building {
                    building: BuildingKind::Library
                },
            }),
            "AI must still schedule Library instead of leaving member idle, got {:?}",
            p.orders
        );
    }

    #[test]
    fn egypt_nile_does_not_demand_industrialize_for_unavailable_workshop_line() {
        let mut v = ViewBuilder::new(24, 18)
            .faction(Faction::Egypt)
            .known_techs(&[
                TechId::Feudalism,
                TechId::BronzeWorking,
                TechId::IronWorking,
                TechId::Industrialization,
            ])
            .city(1, ME, off(6, 8), 4)
            .city(2, ME, off(9, 8), 3)
            .build();
        v.rule_experiments.provinces = true;
        v.cities[0].detail.as_mut().unwrap().province_seat = true;
        v.cities[1].detail.as_mut().unwrap().province_of = Some(CityId(1));
        v.provinces.push(legatum_core::ProvinceView {
            seat: CityId(1),
            name: "Seat".into(),
            programme: ProvinceProgramme::Develop,
            members: vec![CityId(2)],
            pattern: vec![BuildingKind::Granary],
            remaining_pattern_production: 50,
            estimated_turns: Some(10),
            manual_overrides: Vec::new(),
        });

        let mut p = crate::fixture::planner(&v, 7);
        p.difficulty = AiDifficulty::Hard;
        p.plan_provinces();
        assert!(
            !p.orders.iter().any(|o| matches!(
                o,
                Order::SetProvinceProgramme {
                    programme: ProvinceProgramme::Industrialize,
                    ..
                }
            )),
            "Egypt must not switch to Industrialize for unavailable Workshop/Forge/Factory, got {:?}",
            p.orders
        );
    }

    #[test]
    fn enemy_scout_on_wheat_does_not_leave_develop_member_idle() {
        let mut setup = GameSetup::all_ai(19);
        setup.width = 28;
        setup.height = 20;
        setup.barbarians = false;
        setup.rule_experiments.provinces = true;
        setup.rule_experiments.start_met = true;
        setup.players.truncate(2);
        setup.players[0].faction = Faction::Switzerland;
        setup.players[1].faction = Faction::Germany;
        let mut s = legatum_core::game::blank_game(
            &setup,
            legatum_core::state::Map::new(28, 20, legatum_core::Terrain::Desert),
        );
        let p0 = PlayerId(0);
        let p1 = PlayerId(1);
        for tech in [TechId::Engineering, TechId::Feudalism] {
            s.player_mut(p0).techs.insert(tech);
        }
        // Put p0 and p1 at War.
        let pair = legatum_core::diplomacy::pair(s.team_of(p0), s.team_of(p1));
        if let Some(d) = &mut s.diplomacy
            && let Some(r) = d.relations.iter_mut().find(|r| (r.a, r.b) == pair)
        {
            r.state = legatum_core::diplomacy::RelationState::War;
        }
        let seat_pos = legatum_core::Hex::from_offset(6, 8);
        let member_pos = legatum_core::Hex::from_offset(10, 8);
        let enemy_cap_pos = legatum_core::Hex::from_offset(24, 16);
        let wheat_hex = legatum_core::Hex::from_offset(13, 8); // 3 tiles away from member
        let add_bare =
            |s: &mut legatum_core::GameState, owner: PlayerId, at: legatum_core::Hex, pop: i32| {
                let settler = legatum_core::game::spawn_unit(s, owner, UnitKind::Settler, at);
                let mut ev = Vec::new();
                legatum_core::rules::cities::found_city(s, settler, &mut ev).unwrap();
                let id = s.city_at(at).unwrap().id;
                s.cities.get_mut(&id).unwrap().population = pop;
                id
            };
        let seat = add_bare(&mut s, p0, seat_pos, 3);
        let member = add_bare(&mut s, p0, member_pos, 1);
        let _enemy_cap = add_bare(&mut s, p1, enemy_cap_pos, 3);

        // Seat has Roadworks + empty Develop Pattern; member's ONLY unimproved tile is Wheat 3
        // tiles away, held by an enemy Scout, with a friendly Spearman garrisoning member.
        let sc = s.cities.get_mut(&seat).unwrap();
        sc.buildings.insert(BuildingKind::Roadworks);
        sc.province_seat = true;
        sc.province_programme = Some(ProvinceProgramme::Develop);
        sc.province_pattern.clear();
        {
            let t = s.map.get_mut(wheat_hex).unwrap();
            t.terrain = legatum_core::Terrain::Grassland;
            t.resource = Some(Resource::Wheat);
            t.owner = Some(p0);
            t.city = Some(member);
        }
        let _garrison = legatum_core::game::spawn_unit(&mut s, p0, UnitKind::Spearman, member_pos);
        let _enemy_scout = legatum_core::game::spawn_unit(&mut s, p1, UnitKind::Scout, wheat_hex);

        // Core's view still lists the Farm option (with +2 Food and no resource blocker),
        // yet core's shared eligibility preview excludes Develop because the enemy Scout blocks it!
        let view = player_view(&s, p0);
        let mv = view.cities.iter().find(|c| c.id == member).unwrap();
        let md = mv.detail.as_ref().unwrap();
        assert!(
            md.options.iter().any(|o| matches!(
                o.item,
                ProductionItem::Improvement { tile, .. } if tile == wheat_hex
            ) && o.resource_blocker.is_none()),
            "view should list the Wheat Farm option"
        );
        assert!(
            !md.province_scheduled_programmes
                .contains(&ProvinceProgramme::Develop),
            "core eligibility must report Develop cannot schedule on enemy-held Wheat"
        );
        assert_eq!(
            legatum_core::provinces::choose_city_build(&s, &s.cities[&member]),
            None
        );

        // Hard AI reads core's eligibility directly and therefore issues a real build for member
        // instead of discarding its plan and leaving the city idle!
        let mut brain =
            ScriptedBrain::with_difficulty(Faction::Switzerland, 7, p0, AiDifficulty::Hard);
        let orders = brain.plan(&view);
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::SetProduction { city, .. } | Order::SetProductionQueue { city, .. }
                    if *city == member
            )),
            "Hard AI must issue a city build when enemy Scout blocks the only Wheat tile, got {:?}",
            orders
        );
    }
}
