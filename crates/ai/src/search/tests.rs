use super::*;
use crate::winchance::WinFacts;
use legatum_core::{GameSetup, player_view, resolve_turn};
use serde::Deserialize;

#[derive(Deserialize)]
struct PlaytestFixture {
    state: GameState,
    memories: Vec<(PlayerId, Option<crate::OpponentMemory>)>,
    #[serde(default)]
    future_orders: Vec<BTreeMap<PlayerId, Vec<legatum_core::Order>>>,
}

fn playtest_fixture(bytes: &[u8]) -> PlaytestFixture {
    serde_json::from_slice(&zstd::decode_all(bytes).expect("compressed playtest fixture"))
        .expect("playtest fixture")
}

fn playtest_brain(fixture: &PlaytestFixture, player: PlayerId) -> ScriptedBrain {
    let seed = Rng::derive(
        fixture.state.setup.seed,
        &[legatum_core::rng::purpose::AI, u64::from(player.0)],
    )
    .next_u64();
    let mut brain = ScriptedBrain::with_difficulty(
        fixture.state.player(player).faction,
        seed,
        player,
        AiDifficulty::Normal,
    );
    if let Some(memory) = fixture
        .memories
        .iter()
        .find(|(id, _)| *id == player)
        .and_then(|(_, m)| m.clone())
    {
        brain.restore_opponent_memory(memory);
    }
    brain
}

#[test]
fn mongols_partial_reviews_campaign_counterfactual() {
    let f = playtest_fixture(include_bytes!("fixtures/mongols-partial-t51.json.zst"));
    assert_eq!(f.state.turn, 51);
    assert_eq!(f.future_orders.len(), 4);
    let india = PlayerId(2);
    let byzantium = PlayerId(3);
    // This archived order sequence predates the new diplomacy valuations. Keep the
    // replay on its recorded model; current prices have separate position tests.
    let archived = |player| {
        let mut brain = playtest_brain(&f, player);
        brain.decisions.second_front_siege_price = 0;
        brain.decisions.rival_redeclare_percent = 0;
        brain.decisions.peace_withdraw_price = 0;
        brain.decisions.ally_defense_percent = 0;
        brain.decisions.ally_vision_cost = 0;
        brain.decisions.ally_passage_cost = 0;
        brain.decisions.ally_exit_discount_percent = 0;
        brain.decisions.leader_peace_horizon = 0;
        brain.decisions.ally_commitment_model = 0;
        brain.decisions.modernization_value = 0;
        brain
    };
    let mut strike = SearchBrain::new(archived(india), SearchConfig::in_app(4));
    let mut ally = SearchBrain::new(archived(byzantium), SearchConfig::in_app(4));
    let mut campaign = archived(india);
    campaign.campaigns.plan.forced = Some(ForcedPlan {
        kind: PlanKind::Campaign {
            against: legatum_core::TeamId(0),
            target: legatum_core::CityId(9),
        },
        until: 55,
    });
    let mut state = f.state.clone();
    for (i, recorded) in f.future_orders.iter().enumerate() {
        let orders = strike.orders(&player_view(&state, india));
        if i == 0 {
            let verdict = strike.search_events().last().expect("T51 search review");
            assert!(!verdict.omniscient);
            assert!(
                verdict
                    .options
                    .iter()
                    .any(|o| matches!(&o.kind, PlanKind::Economy))
            );
            assert!(verdict.options.iter().any(|o| matches!(
                &o.kind,
                PlanKind::Campaign {
                    target: legatum_core::CityId(9),
                    ..
                }
            )));
            // Which plan wins depends on how well the rollouts' default Normal rivals
            // defend (Strongest Army, door defense), so only both being compared is
            // pinned here; the forced campaign below plays the campaign either way.
        }
        assert!(legatum_core::validate_orders(&state, india, &orders).is_empty());
        let campaign_orders = campaign.orders(&player_view(&state, india));
        if i == 0 {
            assert!(campaign_orders.iter().any(|o| matches!(
                o,
                legatum_core::Order::DeclareWar {
                    against: legatum_core::TeamId(0),
                    ..
                }
            )));
        }
        if i == 1 {
            assert!(
                campaign
                    .campaign_events()
                    .iter()
                    .any(|e| e.target == legatum_core::CityId(9)
                        && e.turn <= 52
                        && e.end.is_none())
            );
        }
        let byzantium_view = player_view(&state, byzantium);
        let proposal = ally.orders(&byzantium_view);
        if i == 3 {
            let coalition_offer = byzantium_view.diplomacy.proposals.iter().find(|p| {
                p.from == legatum_core::TeamId(2)
                    && p.kind == legatum_core::diplomacy::TreatyKind::Alliance
            });
            if let Some(coalition_offer) = coalition_offer {
                assert!(
                    proposal.iter().any(|o| matches!(
                        o,
                        legatum_core::Order::RespondToProposal { proposal, accept: true, .. }
                            if *proposal == coalition_offer.id
                    )),
                    "coalition Alliance orders: {proposal:?}"
                );
            }
        }
        // Force the campaign throughout the replay to exercise its coalition reply
        // and capture, regardless of later search reviews.
        let mut together = recorded.clone();
        together.insert(india, campaign_orders);
        state = resolve_turn(&state, &together).0;
    }
    assert_eq!(
        state.cities.get(&legatum_core::CityId(9)).unwrap().owner,
        india
    );
}

#[test]
fn mongols_partial_byzantium_queues_walls_under_attack() {
    for (bytes, turn, city) in [
        (
            include_bytes!("fixtures/mongols-partial-t27.json.zst").as_slice(),
            27,
            legatum_core::CityId(4),
        ),
        (
            include_bytes!("fixtures/mongols-partial-t29.json.zst").as_slice(),
            29,
            legatum_core::CityId(5),
        ),
    ] {
        let f = playtest_fixture(bytes);
        assert_eq!(f.state.turn, turn);
        let player = PlayerId(3);
        let mut brain = SearchBrain::new(playtest_brain(&f, player), SearchConfig::in_app(4));
        let orders = brain.orders(&player_view(&f.state, player));
        assert!(orders.iter().any(|o| matches!(
            o,
            legatum_core::Order::SetProduction {
                city: id,
                item: legatum_core::ProductionItem::Building {
                    building: legatum_core::BuildingKind::Walls
                }
            } if *id == city
        )));
    }
}

#[test]
fn mongols_win_t14_search_stages_and_presses_attack_after_early_defense() {
    let f = playtest_fixture(include_bytes!("fixtures/mongols-win-t14.json.zst"));
    let me = PlayerId(2);
    let mut state = f.state.clone();
    state.players[0].is_human = false;
    state.setup.players[0].is_human = false;
    state.setup.players.iter_mut().for_each(|p| {
        p.difficulty = AiDifficulty::Normal;
        p.search = true;
    });
    let mut brains: BTreeMap<_, SearchBrain> = state
        .players
        .iter()
        .map(|p| {
            (
                p.id,
                SearchBrain::new(playtest_brain(&f, p.id), SearchConfig::in_app(4)),
            )
        })
        .collect();
    let mut declared = None;
    while state.turn <= 32 && !state.finished {
        let turn = state.turn;
        let orders: BTreeMap<_, _> = brains
            .iter_mut()
            .filter(|(id, _)| state.player(**id).alive)
            .map(|(id, brain)| (*id, brain.orders(&player_view(&state, *id))))
            .collect();
        if turn == 14 {
            brains[&me].search_events().last().expect("T14 search");
            assert!(matches!(
                brains[&me]
                    .inner
                    .campaigns
                    .plan
                    .active
                    .as_ref()
                    .map(|p| &p.kind),
                Some(PlanKind::Campaign {
                    target: legatum_core::CityId(1),
                    ..
                })
            ));
            assert!(
                orders[&me]
                    .iter()
                    .filter(|o| matches!(o, legatum_core::Order::MoveUnit { .. }))
                    .count()
                    >= 2
            );
            assert!(
                !orders[&me]
                    .iter()
                    .any(|o| matches!(o, legatum_core::Order::DeclareWar { .. }))
            );
        }
        if orders[&me].iter().any(|o| {
            matches!(
                o,
                legatum_core::Order::DeclareWar {
                    against: legatum_core::TeamId(0),
                    ..
                }
            )
        }) {
            declared = Some(turn);
        }
        state = resolve_turn(&state, &orders).0;
    }
    // With the audited defaults, the rival can complete Walls before the capture. The
    // campaign must still declare promptly and take the city.
    assert!(declared.is_some_and(|turn| turn <= 20), "{declared:?}");
    let target = state
        .cities
        .get(&legatum_core::CityId(1))
        .expect("capital survives capture");
    assert_eq!(target.owner, me);
}

#[test]
fn mongols_win_contain_never_starts_an_immediate_failed_siege() {
    let f = playtest_fixture(include_bytes!("fixtures/mongols-win-t53.json.zst"));
    assert_eq!(f.state.turn, 53);
    assert_eq!(f.future_orders.len(), 3);
    let sparta = PlayerId(2);
    let mut brain = SearchBrain::new(playtest_brain(&f, sparta), SearchConfig::in_app(4));
    let mut state = f.state;
    let mut declared = false;
    for recorded in f.future_orders {
        let view = player_view(&state, sparta);
        let mine = brain.orders(&view);
        // The T53 forecast was 15% before the Spartan phalanx (2026-10-17): a Hoplite beside another
        // fights five stronger, which lifts the capture odds of this army past the Contain threshold.
        // The war is still judged by its outcome below: it must not start and then abort for want of army.
        declared |= mine.iter().any(|o| {
            matches!(
                o,
                legatum_core::Order::DeclareWar {
                    against: legatum_core::TeamId(0),
                    ..
                }
            )
        });
        let mut together = recorded;
        together.insert(sparta, mine);
        state = resolve_turn(&state, &together).0;
    }
    let abort = brain.campaign_events().iter().any(|e| {
        e.turn >= 53
            && e.turn <= 55
            && e.end == Some(crate::campaign::CampaignEnd::InsufficientArmy)
    });
    assert!(
        !declared || !abort,
        "new Contain war aborted with insufficient army"
    );
}

#[test]
#[ignore = "economic counterfactual diagnostic"]
fn mongols_win_t14_forced_plan_trajectories() {
    let f = playtest_fixture(include_bytes!("fixtures/mongols-win-t14.json.zst"));
    let me = PlayerId(2);
    let view = player_view(&f.state, me);
    let mut search = SearchBrain::new(playtest_brain(&f, me), SearchConfig::in_app(4));
    let _ = search.orders(&view);
    eprintln!("T14 search: {:?}", search.search_events().last());
    let target = view
        .cities
        .iter()
        .find(|c| c.id.0 == 1)
        .expect("human capital");
    {
        let mut state = f.state.clone();
        let mut seat = playtest_brain(&f, me);
        seat.campaigns.plan.forced = Some(ForcedPlan {
            kind: PlanKind::Campaign {
                against: view.team_of(target.owner),
                target: target.id,
            },
            until: 34,
        });
        let mut rivals: BTreeMap<PlayerId, Box<dyn Brain>> = state
            .players
            .iter()
            .filter(|p| p.id != me)
            .map(|p| {
                let seed = Rng::derive(77, &[STREAM, u64::from(p.id.0)]).next_u64();
                (p.id, rival_brain(p.faction, seed, p.id, 0, 14, None))
            })
            .collect();
        for _ in 0..6 {
            let mut orders: BTreeMap<_, _> = rivals
                .iter_mut()
                .map(|(id, brain)| (*id, brain.orders(&player_view(&state, *id))))
                .collect();
            let mine = seat.orders(&player_view(&state, me));
            eprintln!(
                "trace T{} plan {:?} campaign {:?} orders {:?}",
                state.turn,
                seat.plan_events().last(),
                seat.campaign_events().last(),
                mine
            );
            orders.insert(me, mine);
            state = resolve_turn(&state, &orders).0;
        }
    }
    for plan in [
        PlanKind::Economy,
        PlanKind::Campaign {
            against: view.team_of(target.owner),
            target: target.id,
        },
    ] {
        for horizon in [1, 4, 10, 16, 26, 36, 46, 86, 136] {
            let mut brain = playtest_brain(&f, me);
            brain.campaigns.plan.forced = Some(ForcedPlan {
                kind: plan.clone(),
                until: f.state.turn + 20,
            });
            eprintln!("forced {plan:?}, to T{}:", f.state.turn + horizon);
            let _ = rollout_with(
                f.state.clone(),
                me,
                rollout_seat(brain, 0, f.state.turn),
                horizon,
                77,
                0,
                |state, me| {
                    let target = state.cities.get(&legatum_core::CityId(1));
                    eprintln!(
                        "  actual T{} finished {} war {} target {:?} field {:?}",
                        state.turn,
                        state.finished,
                        state.at_war(me, PlayerId(0)),
                        target.map(|c| (c.owner.0, c.hp, &c.buildings)),
                        state
                            .units_of(me)
                            .filter(|u| u.kind != legatum_core::UnitKind::Scout)
                            .map(|u| (u.id.0, u.kind, u.hp, u.pos.distance(target.unwrap().pos)))
                            .collect::<Vec<_>>()
                    );
                    for player in [me, PlayerId(0)] {
                        let cities: Vec<_> = state.cities_of(player).collect();
                        let yields: i32 = cities
                            .iter()
                            .map(|c| {
                                let y = legatum_core::economy::city_yields(state, c).total;
                                y.food + y.production + y.gold + y.science
                            })
                            .sum();
                        eprintln!(
                            "  P{}: cities {} pop {} yields {} VP {}",
                            player.0,
                            cities.len(),
                            cities.iter().map(|c| c.population).sum::<i32>(),
                            yields,
                            legatum_core::scoring::team_vp(state, state.team_of(player)),
                        );
                    }
                    chance_in(state, me)
                },
            );
        }
    }
}

/// An 8-seat Standard Normal game played by scripted brains to `turn`.
fn game_at(seed: u64, turn: u32) -> GameState {
    let mut setup = GameSetup::all_ai(seed);
    for p in &mut setup.players {
        p.difficulty = AiDifficulty::Normal;
    }
    let mut state = legatum_core::new_game(&setup);
    let mut brains: Vec<ScriptedBrain> = state
        .players
        .iter()
        .map(|p| ScriptedBrain::with_difficulty(p.faction, 3, p.id, AiDifficulty::Normal))
        .collect();
    while state.turn < turn && !state.finished {
        let orders = brains
            .iter_mut()
            .filter(|b| state.player(b.player).alive)
            .map(|b| (b.player, b.orders(&player_view(&state, b.player))))
            .collect();
        state = resolve_turn(&state, &orders).0;
    }
    state
}

#[test]
fn a_determinized_state_shows_the_seat_exactly_what_it_knows() {
    let state = game_at(3_600_001, 30);
    let me = PlayerId(0);
    let view = player_view(&state, me);
    let prior = prior_map(&view, 9);
    let det = determinize(&view, &prior, 17);
    let again = player_view(&det, me);
    let own = |v: &PlayerView| {
        let mut u: Vec<_> = v
            .units
            .iter()
            .filter(|u| u.owner == me)
            .map(|u| (u.id, u.kind, u.pos, u.hp, u.moves_left))
            .collect();
        u.sort();
        u
    };
    assert_eq!(own(&view), own(&again));
    assert_eq!(view.economy.gold, again.economy.gold);
    assert_eq!(view.research.known, again.research.known);
    assert_eq!(view.research.current, again.research.current);
    let cities = |v: &PlayerView| {
        v.cities
            .iter()
            .map(|c| (c.id, c.owner, c.pos, c.population))
            .collect::<Vec<_>>()
    };
    // Every city the seat knows is where it knew it; unseen rival cities are added.
    for c in cities(&view) {
        assert!(
            det.cities
                .values()
                .any(|d| (d.id, d.owner, d.pos, d.population) == c)
        );
    }
    for p in &view.players {
        assert_eq!(
            det.cities_of(p.id).count() as u32,
            p.cities,
            "public city count of {:?}",
            p.id
        );
    }
    // Same seed, same state.
    assert_eq!(determinize(&view, &prior, 17).hash(), det.hash());
}

#[test]
fn a_determinized_celtic_seat_keeps_its_raise_the_warbands_wait() {
    use legatum_core::rules::actions::wild_blocker;
    let mut state = game_at(3_600_001, 30);
    let me = PlayerId(0);
    state.player_mut(me).faction = legatum_core::Faction::Celts;
    state.player_mut(me).wild_called_turn = Some(state.turn - 3);
    legatum_core::missions::fixture::begin_great_deed(&mut state, me);
    let view = player_view(&state, me);
    let mut det = determinize(&view, &prior_map(&view, 9), 17);
    // A rollout begins its own missions, so the work under way is put back to read the wait.
    legatum_core::missions::fixture::begin_great_deed(&mut det, me);
    assert_eq!(det.player(me).wild_called_turn, Some(state.turn - 3));
    assert_eq!(wild_blocker(&det, me), wild_blocker(&state, me));
    assert!(wild_blocker(&det, me).is_some_and(|b| b.contains("7 turns")));
}

#[test]
fn a_determinized_state_never_depends_on_hidden_state() {
    // Two true states that differ only where seat 0 can't see give the same determinization.
    let state = game_at(3_600_002, 25);
    let me = PlayerId(0);
    let view = player_view(&state, me);
    let mut hidden = state.clone();
    let rival = hidden
        .players
        .iter()
        .find(|p| p.team != view.team)
        .map(|p| p.id)
        .expect("rival");
    hidden.player_mut(rival).science_stored += 50;
    for c in hidden.cities.values_mut().filter(|c| c.owner == rival) {
        c.production_stored += 30;
    }
    assert_eq!(player_view(&hidden, me), view);
    let prior = prior_map(&view, 1);
    assert_eq!(
        determinize(&player_view(&hidden, me), &prior, 5).hash(),
        determinize(&view, &prior, 5).hash()
    );
}

#[test]
fn unseen_wartime_army_is_sampled_on_the_approach() {
    use crate::fixture::{ENEMY, ME, ViewBuilder};
    let home = legatum_core::Hex::new(5, 8);
    let mut view = ViewBuilder::new(28, 18)
        .city(1, ME, home, 3)
        .city(2, ENEMY, legatum_core::Hex::new(18, 8), 3)
        .build();
    view.players[ME.0 as usize].cities = 1;
    view.players[ENEMY.0 as usize].cities = 1;
    crate::fixture::set_armies(&mut view, &[(ME, 0), (ENEMY, 80)]);
    for i in 0..view.tiles.len() {
        if i as i32 % view.width >= 8 {
            view.tiles[i].visible = false;
        }
    }
    let det = determinize(&view, &prior_map(&view, 17), 17);
    assert!(
        det.units
            .values()
            .any(|u| u.owner == ENEMY && u.pos.distance(home) <= 4),
        "an army already at war should have a forward fog prior"
    );
    let prior = prior_map(&view, 17);
    let legacy = determinize::determinize_with(&view, &prior, 17, 0, None);
    assert!(
        !legacy
            .units
            .values()
            .any(|u| u.owner == ENEMY && u.pos.distance(home) <= 4)
    );
    view.diplomacy.legacy = false;
    let watched = determinize::determinize_with(&view, &prior, 17, 70, Some(ENEMY));
    assert!(
        watched
            .units
            .values()
            .any(|u| u.owner == ENEMY && u.pos.distance(home) <= 4),
        "the top threat gets a forward prior even during Peace"
    );
}

#[test]
fn rollouts_replay_exactly_and_score_the_seat() {
    let state = game_at(3_600_003, 20);
    let me = PlayerId(1);
    let view = legatum_core::ai_view(&state, me);
    let det = determinize(&view, &prior_map(&view, 0), 8);
    let brain =
        || ScriptedBrain::with_difficulty(state.player(me).faction, 4, me, AiDifficulty::Normal);
    let a = rollout(det.clone(), me, Box::new(brain()), 6, 99, 0);
    let b = rollout(det, me, Box::new(brain()), 6, 99, 0);
    assert_eq!(a, b);
    assert!((0..=10_000).contains(&a));
    // Before any turn is played, the score is the view's own estimate.
    assert_eq!(
        chance_in(&state, me),
        WinFacts::of(&view)
            .with_relative(&crate::DecisionParams::default())
            .search_chance()
    );
}

#[test]
fn search_options_parse() {
    let c = SearchConfig::parse("k=4,h=10,d=3").unwrap();
    assert_eq!(
        (c.candidates, c.horizon, c.samples, c.omniscient),
        (4, 10, 3, false)
    );
    assert!(SearchConfig::parse("omniscient").unwrap().omniscient);
    assert!(SearchConfig::parse("zz=1").is_err());
    let c = SearchConfig::parse("w,g,f,s,sh=6").unwrap();
    assert_eq!(c.label(), "k3h20d4-w-g-f-s6");
    assert_eq!(SearchConfig::default().label(), "k3h20d4");
    let c = SearchConfig::parse("h=end,v=2,t").unwrap();
    assert_eq!(c.label(), "k3hendd4-v2-t");
    assert!(SearchConfig::parse("o").is_err());
    assert!(SearchConfig::parse("oh=80").is_err());
    assert_eq!(SearchConfig::parse("a=2").unwrap().label(), "k3h20d4-a2");
    assert_eq!(
        SearchConfig::parse("c=12,y").unwrap().label(),
        "k3h20d4-c12-y"
    );
}

#[test]
fn determinize_preserves_intact_and_pillaged_improvements_pillage_repair_and_income() {
    use legatum_core::resources::Resource;
    use legatum_core::types::{ImprovementKind, ProductionItem, TechId, Terrain, UnitKind};

    let mut state = game_at(3_600_004, 15);
    let me = PlayerId(0);
    let rival = state
        .players
        .iter()
        .find(|p| p.team != state.player(me).team)
        .map(|p| p.id)
        .expect("rival");
    state.player_mut(me).techs.insert(TechId::BronzeWorking);
    state.player_mut(me).techs.insert(TechId::IronWorking);
    if let Some(d) = &mut state.diplomacy {
        for r in &mut d.relations {
            r.state = legatum_core::diplomacy::RelationState::War;
        }
    }

    let my_city = state.cities_of(me).next().expect("own city").id;
    let my_pos = state.cities[&my_city].pos;
    let my_neighbors: Vec<_> = my_pos
        .neighbors()
        .into_iter()
        .filter(|h| {
            state
                .map
                .get(*h)
                .is_some_and(|t| t.city == Some(my_city) && t.terrain != Terrain::Ocean)
        })
        .collect();
    assert!(
        my_neighbors.len() >= 2,
        "need two owned land neighbors around capital"
    );
    let intact_iron = my_neighbors[0];
    let pillaged_iron = my_neighbors[1];
    for &(hex, pillaged) in &[(intact_iron, false), (pillaged_iron, true)] {
        let t = state.map.get_mut(hex).unwrap();
        t.terrain = Terrain::Hills;
        t.resource = Some(Resource::Iron);
        t.improved = true;
        t.pillaged = pillaged;
    }

    let rival_city = state.cities_of(rival).next().expect("rival city").id;
    let rival_farm = state.cities[&rival_city]
        .pos
        .neighbors()
        .into_iter()
        .find(|h| {
            state
                .map
                .get(*h)
                .is_some_and(|t| t.city == Some(rival_city) && t.terrain != Terrain::Ocean)
        })
        .expect("rival land neighbor");
    {
        let t = state.map.get_mut(rival_farm).unwrap();
        t.terrain = Terrain::Plains;
        t.resource = Some(Resource::Wheat);
        t.improved = true;
        t.pillaged = false;
    }
    // Clear any unit occupying rival_farm and place our Horseman there so we can see and pillage it.
    state.units.retain(|_, u| u.pos != rival_farm);
    let raider_id = legatum_core::game::spawn_unit(&mut state, me, UnitKind::Horseman, rival_farm);
    state.units.get_mut(&raider_id).unwrap().hp = 70;
    legatum_core::visibility::update_explored(&mut state);

    let view = player_view(&state, me);
    let prior = prior_map(&view, 9);
    let det = determinize(&view, &prior, 17);

    let intact_tile = det.map.get(intact_iron).unwrap();
    assert!(intact_tile.improved && !intact_tile.pillaged);
    let pillaged_tile = det.map.get(pillaged_iron).unwrap();
    assert!(pillaged_tile.improved && pillaged_tile.pillaged);
    let farm_tile = det.map.get(rival_farm).unwrap();
    assert!(farm_tile.improved && !farm_tile.pillaged);

    // What the stockpiles gain matches the true state (only intact Iron counts).
    let income = |s| legatum_core::stockpile::income(s, me)[&legatum_core::SupplyKind::Iron].total;
    assert_eq!(income(&det), income(&state));
    assert!(income(&det) >= 1);

    // Determinized view exposes legal Pillage for our Horseman and half-cost Repair for our pillaged Mine.
    let det_view = player_view(&det, me);
    let det_raider = det_view
        .units
        .iter()
        .find(|u| u.id == raider_id)
        .expect("raider in det view");
    assert!(
        det_raider.pillage.is_some(),
        "Order::Pillage must be legal in determinized state"
    );
    let det_city = det_view
        .cities
        .iter()
        .find(|c| c.id == my_city)
        .and_then(|c| c.detail.as_ref())
        .expect("own city detail");
    let repair_opt = det_city
        .options
        .iter()
        .find(|o| {
            o.item
                == ProductionItem::Improvement {
                    tile: pillaged_iron,
                    improvement: ImprovementKind::Mine,
                }
        })
        .expect("repair option for pillaged Mine");
    assert_eq!(
        repair_opt.cost,
        legatum_core::improvements::base_cost(ImprovementKind::Mine) / 2,
        "determinized repair must keep half cost"
    );
    assert!(
        repair_opt
            .improvement
            .as_ref()
            .is_some_and(|imp| imp.repair),
        "determinized repair preview must have repair=true"
    );
}

#[test]
fn determinize_preserves_walls_we_broke_last_turn() {
    use legatum_core::{BuildingKind, Faction, Order, TeamId, Terrain, UnitKind};

    let mut setup = GameSetup::all_ai(1);
    setup.width = 14;
    setup.height = 10;
    setup.turn_limit = Some(40);
    setup.players.truncate(2);
    setup.players[0].faction = Faction::Rome;
    setup.players[0].team = TeamId(0);
    setup.players[1].faction = Faction::India;
    setup.players[1].team = TeamId(1);
    setup.legacy_all_war = true;
    let mut state = legatum_core::game::new_game(&setup);
    let me = PlayerId(0);
    let rival = PlayerId(1);

    let found_at = |s: &mut GameState, owner: PlayerId, pos: legatum_core::hex::Hex| {
        if let Some(t) = s.map.get_mut(pos) {
            t.terrain = Terrain::Plains;
        }
        let settler = legatum_core::game::spawn_unit(s, owner, UnitKind::Settler, pos);
        let mut ev = Vec::new();
        legatum_core::rules::cities::found_city(s, settler, &mut ev).expect("found city");
        s.city_at(pos).expect("founded city").id
    };

    // Give rival a non-capital walled city in sight of P0's siege + melee units.
    let target_pos = (3..state.map.width - 1)
        .flat_map(|q| (1..state.map.height - 1).map(move |r| legatum_core::hex::Hex::new(q, r)))
        .find(|&h| state.cities.values().all(|c| c.pos.distance(h) >= 4))
        .expect("free hex for target city");
    for h in target_pos.within(2) {
        if let Some(t) = state.map.get_mut(h) {
            t.terrain = Terrain::Plains;
        }
    }
    state.units.retain(|_, u| u.pos.distance(target_pos) > 2);
    // Ensure rival already has a capital somewhere else so `target` is non-capital.
    if state.cities_of(rival).next().is_none() {
        found_at(&mut state, rival, legatum_core::hex::Hex::new(1, 1));
    }
    let target = found_at(&mut state, rival, target_pos);
    {
        let c = state.cities.get_mut(&target).unwrap();
        c.buildings.insert(BuildingKind::Walls);
        c.walls_level = 1;
        c.walls_damage = legatum_core::combat::walls_max_hp(1) - 1;
    }
    let siege_pos = legatum_core::hex::Hex::new(target_pos.q - 2, target_pos.r);
    let captor_pos = legatum_core::hex::Hex::new(target_pos.q - 1, target_pos.r);
    let siege = legatum_core::game::spawn_unit(&mut state, me, UnitKind::Archer, siege_pos);
    let captor = legatum_core::game::spawn_unit(&mut state, me, UnitKind::Knight, captor_pos);
    legatum_core::visibility::update_explored(&mut state);

    // Turn t: P0 breaks the city's Walls with a ranged shot, without capturing it yet.
    let mut orders = BTreeMap::new();
    orders.insert(
        me,
        vec![Order::RangedAttack {
            unit: siege,
            target: target_pos,
        }],
    );
    let (mut state, _) = resolve_turn(&state, &orders);

    // Turn t+1: Walls are gone, but walls_breached_by records P0.
    let real_city = &state.cities[&target];
    assert_eq!(real_city.wall_tier(), 0, "Walls must be broken on turn t");
    assert_eq!(
        real_city.walls_breached_by,
        Some(me),
        "real city must retain walls_breached_by on turn t+1"
    );

    // Project through PlayerView -> CityView::walls_breached must be true.
    let view = player_view(&state, me);
    let city_view = view
        .cities
        .iter()
        .find(|c| c.id == target)
        .expect("target city in PlayerView");
    assert!(!city_view.walls, "broken Walls are no longer standing");
    assert!(
        city_view.walls_breached,
        "PlayerView must expose walls_breached for the breaching team"
    );

    // Determinize from PlayerView: the simulated city must remember who broke its Walls.
    let prior = prior_map(&view, 7);
    let mut det = determinize(&view, &prior, 19);
    assert_eq!(
        det.cities[&target].walls_breached_by,
        Some(me),
        "determinized city must reconstruct walls_breached_by"
    );
    // Capture the city on turn t+1 in both the real state and the determinized state.
    state.cities.get_mut(&target).unwrap().hp = 1;
    det.cities.get_mut(&target).unwrap().hp = 1;
    let mut cap_orders = BTreeMap::new();
    cap_orders.insert(
        me,
        vec![Order::MoveUnit {
            unit: captor,
            to: target_pos,
        }],
    );
    let (state, _) = resolve_turn(&state, &cap_orders);
    let (det, det_events) = resolve_turn(&det, &cap_orders);

    assert_eq!(state.cities[&target].owner, me, "real capture succeeded");
    assert_eq!(
        det.cities[&target].owner, me,
        "det capture succeeded (finished={}, events={det_events:?})",
        det.finished
    );
}

#[test]
fn walls_breached_view_excludes_third_party_peace_and_fog_rebuilds() {
    use legatum_core::{BuildingKind, Faction, Order, TeamId, Terrain, UnitKind};

    let mut setup = GameSetup::all_ai(11);
    setup.turn_limit = Some(40);
    setup.players.truncate(4);
    setup.players[0].faction = Faction::Rome;
    setup.players[0].team = TeamId(0);
    setup.players[1].faction = Faction::India;
    setup.players[1].team = TeamId(1);
    setup.players[2].faction = Faction::Egypt;
    setup.players[2].team = TeamId(2);
    setup.players[3].faction = Faction::Athens;
    setup.players[3].team = TeamId(0); // teammate of P0
    let mut state = legatum_core::game::new_game(&setup);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let p2 = PlayerId(2);
    let p3 = PlayerId(3);

    let found_at = |s: &mut GameState, owner: PlayerId, pos: legatum_core::hex::Hex| {
        if let Some(t) = s.map.get_mut(pos) {
            t.terrain = Terrain::Plains;
        }
        let settler = legatum_core::game::spawn_unit(s, owner, UnitKind::Settler, pos);
        let mut ev = Vec::new();
        legatum_core::rules::cities::found_city(s, settler, &mut ev).expect("found city");
        s.city_at(pos).expect("founded city").id
    };

    // Clear units and place three non-capital cities of P1.
    state.units.clear();
    let pos_own = legatum_core::hex::Hex::new(4, 4);
    let pos_ally = legatum_core::hex::Hex::new(8, 4);
    let pos_third = legatum_core::hex::Hex::new(12, 4);
    for center in [pos_own, pos_ally, pos_third] {
        for h in center.within(2) {
            if let Some(t) = state.map.get_mut(h) {
                t.terrain = Terrain::Plains;
            }
        }
    }
    if state.cities_of(p1).next().is_none() {
        found_at(&mut state, p1, legatum_core::hex::Hex::new(1, 1));
    }
    let c_own = found_at(&mut state, p1, pos_own);
    let c_ally = found_at(&mut state, p1, pos_ally);
    let c_third = found_at(&mut state, p1, pos_third);

    // Put P0's team and P1's team at war, then set breach markers.
    let teams = state.teams();
    state.diplomacy.as_mut().unwrap().meet_all(&teams);
    let mut war_orders = BTreeMap::new();
    war_orders.insert(
        p0,
        vec![Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        }],
    );
    let (mut state, _) = resolve_turn(&state, &war_orders);
    state.cities.get_mut(&c_own).unwrap().walls_breached_by = Some(p0);
    state.cities.get_mut(&c_ally).unwrap().walls_breached_by = Some(p3);
    state.cities.get_mut(&c_third).unwrap().walls_breached_by = Some(p2);

    // Give P0 vision of all three cities.
    let s1 = legatum_core::game::spawn_unit(
        &mut state,
        p0,
        UnitKind::Scout,
        legatum_core::hex::Hex::new(4, 5),
    );
    let _s2 = legatum_core::game::spawn_unit(
        &mut state,
        p0,
        UnitKind::Scout,
        legatum_core::hex::Hex::new(8, 5),
    );
    let _s3 = legatum_core::game::spawn_unit(
        &mut state,
        p0,
        UnitKind::Scout,
        legatum_core::hex::Hex::new(12, 5),
    );
    legatum_core::visibility::update_explored(&mut state);

    let view = player_view(&state, p0);
    fn city_view(
        v: &legatum_core::view::PlayerView,
        id: legatum_core::CityId,
    ) -> &legatum_core::view::CityView {
        v.cities.iter().find(|c| c.id == id).expect("city in view")
    }
    assert!(
        city_view(&view, c_own).walls_breached,
        "own breach is visible to P0"
    );
    assert!(
        city_view(&view, c_ally).walls_breached,
        "teammate breach is visible to P0"
    );
    assert!(
        !city_view(&view, c_third).walls_breached,
        "third-party breach must NOT be exposed to P0"
    );

    // Move P0's scout away from c_own so c_own enters fog, then rebuild Walls in fog.
    state.units.remove(&s1);
    legatum_core::visibility::update_explored(&mut state);
    assert!(
        !city_view(&player_view(&state, p0), c_own).visible,
        "c_own must now be in fog"
    );
    {
        let c = state.cities.get_mut(&c_own).unwrap();
        c.buildings.insert(BuildingKind::Walls);
        c.walls_level = 1;
        c.walls_breached_by = None;
    }
    legatum_core::visibility::update_explored(&mut state);
    let fog_view = player_view(&state, p0);
    let fog_c = city_view(&fog_view, c_own);
    assert!(
        fog_c.walls && !fog_c.walls_breached,
        "Walls rebuilt in fog are public and end the remembered breach"
    );

    // Regaining vision reveals the rebuilt Walls and clears walls_breached.
    let _s1_back = legatum_core::game::spawn_unit(
        &mut state,
        p0,
        UnitKind::Scout,
        legatum_core::hex::Hex::new(4, 5),
    );
    legatum_core::visibility::update_explored(&mut state);
    let rescouted = player_view(&state, p0);
    let rescouted_c = city_view(&rescouted, c_own);
    assert!(
        rescouted_c.walls && !rescouted_c.walls_breached,
        "re-scouting rebuilt Walls clears walls_breached"
    );

    // Making Peace clears walls_breached (including on remembered fogged cities).
    state.units.retain(|_, u| u.owner != p0);
    legatum_core::visibility::update_explored(&mut state);
    assert!(
        city_view(&player_view(&state, p0), c_ally).walls_breached,
        "c_ally breach is still remembered in fog before peace"
    );
    let mut propose = BTreeMap::new();
    propose.insert(
        p0,
        vec![Order::ProposeTreaty {
            to: TeamId(1),
            kind: legatum_core::diplomacy::TreatyKind::Peace,
            gold: 0,
            gold_per_turn: 0,
            food_per_turn: 0,
            resources: Vec::new(),
        }],
    );
    let (state, _) = resolve_turn(&state, &propose);
    let pid = state
        .diplomacy
        .as_ref()
        .unwrap()
        .proposals
        .iter()
        .find(|p| p.kind == legatum_core::diplomacy::TreatyKind::Peace)
        .expect("peace proposal")
        .id;
    let mut accept = BTreeMap::new();
    accept.insert(
        p1,
        vec![Order::RespondToProposal {
            proposal: pid,
            accept: true,
            explanation: None,
        }],
    );
    let (state, _) = resolve_turn(&state, &accept);
    assert!(
        !city_view(&player_view(&state, p0), c_ally).walls_breached,
        "Peace must clear walls_breached even on fogged cities"
    );
}

#[test]
fn determinize_propagates_continued_after_victory_past_turn_limit() {
    let mut state = game_at(3_600_001, 5);
    let me = PlayerId(0);
    let my_team = state.player(me).team;
    for p in &mut state.players {
        p.is_human = p.id == me;
    }
    state.setup.turn_limit = Some(5);
    state.winner = Some(my_team);
    state.finished = true;
    state.continue_after_victory().expect("continue");
    assert!(state.continued_after_victory && !state.finished);

    let view = player_view(&state, me);
    assert!(view.continued_after_victory && !view.finished);
    let prior = prior_map(&view, 9);
    let det = determinize(&view, &prior, 17);
    assert!(det.continued_after_victory && !det.finished);
    assert_eq!(det.winner, Some(my_team));

    let (next, _) = resolve_turn(&det, &BTreeMap::new());
    assert!(
        !next.finished && next.continued_after_victory,
        "reconstructed continued view at/past turn_limit must not finish again"
    );
    assert_eq!(next.winner, Some(my_team));
}

#[test]
fn determinize_preserves_gpt_deals_income_expiry_and_war_cancellation() {
    use legatum_core::diplomacy::{ActiveFoodDeal, ActiveGptDeal, TreatyKind};
    use legatum_core::{Order, TeamId};

    let mut setup = GameSetup::all_ai(11);
    setup.deals = true;
    setup.players.truncate(3);
    let mut state = legatum_core::game::new_game(&setup);
    let p0 = PlayerId(0);
    let p1 = PlayerId(1);
    let p2 = PlayerId(2);
    for p in &mut state.players {
        p.gold = 1000;
    }
    crate::fixture::connect_markets(&mut state);
    legatum_core::visibility::reveal_all_to_team(&mut state, p0);
    // Establish contact and add an active 2-turn GPT deal between p0 and p1, plus a private
    // p1->p2 deal that p0 must not see.
    if let Some(d) = state.diplomacy.as_mut() {
        d.contacts = None;
        d.food_deals.push(ActiveFoodDeal {
            from: p1,
            to: p0,
            food_per_turn: 1,
            turns_left: 2,
        });
        d.food_deals.push(ActiveFoodDeal {
            from: p1,
            to: p2,
            food_per_turn: 2,
            turns_left: 5,
        });
        d.gpt_deals.push(ActiveGptDeal {
            from: p0,
            to: p1,
            gold_per_turn: 4,
            turns_left: 2,
        });
        d.gpt_deals.push(ActiveGptDeal {
            from: p1,
            to: p2,
            gold_per_turn: 3,
            turns_left: 5,
        });
    }

    let view = player_view(&state, p0);
    assert_eq!(view.diplomacy.gpt_deals.len(), 1);
    let prior = prior_map(&view, 7);
    let det = determinize(&view, &prior, 7);

    // Determinized state preserves p0's visible GPT deal and excludes third-party private deals.
    let det_deals = &det.diplomacy.as_ref().unwrap().gpt_deals;
    assert_eq!(det_deals.len(), 1);
    assert_eq!(det_deals[0].from, p0);
    assert_eq!(det_deals[0].to, p1);
    assert_eq!(det_deals[0].gold_per_turn, 4);
    assert_eq!(det_deals[0].turns_left, 2);

    let food = &det.diplomacy.as_ref().unwrap().food_deals;
    assert_eq!(food.len(), 1);
    assert_eq!(
        (food[0].from, food[0].to, food[0].food_per_turn),
        (p1, p0, 1)
    );
    // Reconstructed income includes the -4 GPT obligation.
    let det_income = legatum_core::economy::player_income(&det, p0);
    assert!(
        det_income
            .gold
            .parts
            .iter()
            .any(|(label, amt)| label.contains("Deal to") && *amt == -4),
        "determinized income must include visible GPT obligation: {:?}",
        det_income.gold.parts
    );

    // Expiry: after 2 turns, the deal decrements and expires cleanly.
    let (det_t1, _) = resolve_turn(&det, &BTreeMap::new());
    assert_eq!(det_t1.diplomacy.as_ref().unwrap().gpt_deals.len(), 1);
    assert_eq!(
        det_t1.diplomacy.as_ref().unwrap().gpt_deals[0].turns_left,
        1
    );
    let (det_t2, _) = resolve_turn(&det_t1, &BTreeMap::new());
    assert!(det_t2.diplomacy.as_ref().unwrap().gpt_deals.is_empty());

    // Cancellation on War: declaring war cancels the determinized GPT deal immediately.
    let mut war_orders = BTreeMap::new();
    war_orders.insert(
        p0,
        vec![Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        }],
    );
    let (det_war, _) = resolve_turn(&det, &war_orders);
    assert!(det_war.at_war(p0, p1));
    assert!(det_war.diplomacy.as_ref().unwrap().gpt_deals.is_empty());
    assert!(det_war.diplomacy.as_ref().unwrap().food_deals.is_empty());
    let _ = TreatyKind::OpenBorders;
}

/// The model holds the empire's own stock exactly, and of a rival's only what the view shows it
/// could sell.
#[test]
fn determinize_keeps_own_stock_and_only_what_the_view_shows_of_a_rivals() {
    use legatum_core::{SupplyKind, TechId};

    let mut setup = GameSetup::all_ai(11);
    setup.deals = true;
    setup.rule_experiments.industry = true;
    setup.players.truncate(3);
    let mut state = legatum_core::game::new_game(&setup);
    let (me, met, unmet) = (PlayerId(0), PlayerId(1), PlayerId(2));
    for p in [me, met, unmet] {
        let player = state.player_mut(p);
        player
            .techs
            .extend([TechId::BronzeWorking, TechId::Mining, TechId::IronWorking]);
        player.stock.insert(SupplyKind::Iron, 34);
        player.stock.insert(SupplyKind::Machines, 21);
    }
    let contact = legatum_core::diplomacy::pair(state.team_of(me), state.team_of(met));
    state.diplomacy.as_mut().unwrap().contacts = Some([contact].into());

    let view = player_view(&state, me);
    let det = determinize(&view, &prior_map(&view, 7), 7);
    assert_eq!(det.player(me).stock, state.player(me).stock);
    // Its Machines are private.
    assert_eq!(det.player(met).stock, [(SupplyKind::Iron, 34)].into());
    assert!(det.player(unmet).stock.is_empty());
}

#[test]
fn determinize_preserves_byzantium_cities_bought_surcharge() {
    let mut setup = GameSetup::all_ai(77);
    setup.players.truncate(2);
    setup.players[0].faction = legatum_core::Faction::Byzantium;
    setup.players[1].faction = legatum_core::Faction::Sparta;
    let mut state = legatum_core::new_game(&setup);
    let me = PlayerId(0);
    let rival = PlayerId(1);
    let rival_city = state
        .cities
        .values()
        .find(|c| c.owner == rival)
        .expect("rival city")
        .id;
    // Reveal rival city to Byzantium and record one prior city purchase.
    let pos = state.cities[&rival_city].pos;
    let idx = state.map.index(pos).expect("city tile index");
    state.player_mut(me).cities_bought = 1;
    state.player_mut(me).explored.set(idx);
    let view = player_view(&state, me);
    assert_eq!(view.cities_bought, 1);

    let prior = crate::search::determinize::prior_map(&view, 77);
    let det = crate::search::determinize::determinize(&view, &prior, 77);
    assert_eq!(det.player(me).cities_bought, 1);
    let det_city = &det.cities[&rival_city];
    let det_bd = legatum_core::buy_city::price_breakdown(&det, me, det_city);
    assert!(
        det_bd
            .parts
            .iter()
            .any(|(label, amt)| label.contains("Previous city bought (1): +50%") && *amt > 0),
        "determinized price breakdown must preserve progressive surcharge: {:?}",
        det_bd.parts
    );
}

#[test]
fn rollout_continuation_parse_label_and_non_recursive_invariants() {
    // Default config keeps LegacyPlain and leaves labels/JSON unchanged.
    assert_eq!(
        SearchConfig::experimental_full().rollout_continuation,
        RolloutContinuation::LegacyPlain
    );
    assert_eq!(
        SearchConfig::parse("k=0,jt,vf,wp").unwrap(),
        SearchConfig::experimental_full()
    );
    assert_eq!(
        SearchConfig::fast_normal(),
        SearchConfig::experimental_full()
    );
    assert_eq!(SearchConfig::fast_normal().joint_tactics_depth, 0);
    assert!(!SearchConfig::fast_normal().joint_tactics_air);
    assert_eq!(
        SearchConfig::parse("fast").unwrap(),
        SearchConfig::fast_normal()
    );
    assert_eq!(
        SearchConfig::live_normal(),
        SearchConfig::parse("k=0,jt,jtd=3,jta,vf,wp").unwrap()
    );
    assert_eq!(SearchConfig::live_normal().joint_tactics_depth, 3);
    assert!(SearchConfig::live_normal().joint_tactics_air);
    assert_eq!(
        SearchConfig::parse("live").unwrap(),
        SearchConfig::live_normal()
    );
    assert_eq!(
        SearchConfig::parse("fast,jtd=3,jta").unwrap(),
        SearchConfig::live_normal()
    );
    assert_eq!(
        SearchConfig::parse("live,opr").unwrap(),
        SearchConfig {
            op_ranker: true,
            ..SearchConfig::live_normal()
        }
    );
    assert!(SearchConfig::parse("live=1").is_err());
    assert!(SearchConfig::parse("fast=0").is_err());
    assert!(SearchConfig::parse("k=3,live").is_err());
    assert!(SearchConfig::parse("k=0,fast").is_err());
    assert!(SearchConfig::parse("live,live").is_err());
    assert!(SearchConfig::parse("fast,fast").is_err());
    assert!(SearchConfig::parse("fast,live").is_err());
    assert!(
        !serde_json::to_string(&SearchConfig::experimental_full())
            .unwrap()
            .contains("rollout_continuation")
    );

    let macro_cfg = SearchConfig::parse("k=3,h=8,d=2,jt,vf,wp,rc=macro").unwrap();
    assert_eq!(
        macro_cfg.rollout_continuation,
        RolloutContinuation::MacroRefined
    );
    assert!(macro_cfg.label().ends_with("-rcmacro"));

    let full_cfg = SearchConfig::parse("k=3,h=8,d=2,jt,jtb=200,vf,wp,rc=full").unwrap();
    assert_eq!(
        full_cfg.rollout_continuation,
        RolloutContinuation::FullNonRecursive
    );
    assert!(full_cfg.label().ends_with("-rcfull"));
    assert!(SearchConfig::parse("rc=bogus").is_err());

    // Even when every recursive flag is enabled on the outer config, continuation configs are
    // strictly non-recursive.
    let aggressive_outer = SearchConfig {
        candidates: 4,
        horizon: 12,
        samples: 2,
        omniscient: true,
        triggers: true,
        postures: true,
        fitted_plan: true,
        stances: true,
        composites: 6,
        collapse: true,
        joint_tactics: true,
        joint_tactics_budget: 240,
        value_fn: true,
        win_plan: true,
        rollout_continuation: RolloutContinuation::LegacyPlain,
        ..SearchConfig::default()
    };

    // LegacyPlain matches historical rollout_copy: keeps only fitted_plan, strips jt/vf/wp.
    let legacy_cont = RolloutContinuation::LegacyPlain
        .continuation_search_config(aggressive_outer)
        .expect("fitted_plan keeps legacy continuation");
    assert_eq!(legacy_cont.candidates, 0);
    assert!(!legacy_cont.postures && !legacy_cont.triggers && !legacy_cont.stances);
    assert_eq!(legacy_cont.composites, 0);
    assert!(!legacy_cont.collapse && !legacy_cont.omniscient);
    assert!(legacy_cont.fitted_plan);
    assert!(!legacy_cont.joint_tactics && !legacy_cont.value_fn && !legacy_cont.win_plan);
    assert_eq!(
        RolloutContinuation::LegacyPlain.rival_search_config(aggressive_outer),
        None
    );

    // MacroRefined preserves vf/wp/fitted_plan while keeping jt and nested rollouts off.
    let macro_cont = RolloutContinuation::MacroRefined
        .continuation_search_config(aggressive_outer)
        .expect("macro continuation");
    assert_eq!(macro_cont.candidates, 0);
    assert!(!macro_cont.postures && !macro_cont.triggers && !macro_cont.stances);
    assert_eq!(macro_cont.composites, 0);
    assert!(!macro_cont.collapse && !macro_cont.omniscient);
    assert!(macro_cont.fitted_plan && macro_cont.value_fn && macro_cont.win_plan);
    assert!(!macro_cont.joint_tactics && macro_cont.joint_tactics_budget == 0);
    assert_eq!(
        macro_cont.rollout_continuation,
        RolloutContinuation::LegacyPlain
    );
    assert_eq!(
        RolloutContinuation::MacroRefined.rival_search_config(aggressive_outer),
        Some(macro_cont)
    );

    // FullNonRecursive preserves jt/jtb + vf + wp + fitted_plan while stripping nested rollouts.
    let full_cont = RolloutContinuation::FullNonRecursive
        .continuation_search_config(aggressive_outer)
        .expect("full non-recursive continuation");
    assert_eq!(full_cont.candidates, 0);
    assert!(!full_cont.postures && !full_cont.triggers && !full_cont.stances);
    assert_eq!(full_cont.composites, 0);
    assert!(!full_cont.collapse && !full_cont.omniscient);
    assert!(full_cont.joint_tactics && full_cont.joint_tactics_budget == 240);
    assert!(full_cont.fitted_plan && full_cont.value_fn && full_cont.win_plan);
    assert_eq!(
        full_cont.rollout_continuation,
        RolloutContinuation::LegacyPlain
    );

    // ScriptedBrain::rollout_copy uses the outer config's continuation policy.
    let make_base = || {
        ScriptedBrain::with_difficulty(
            legatum_core::Faction::Rome,
            42,
            PlayerId(0),
            AiDifficulty::Normal,
        )
    };
    let legacy_brain = make_base().with_search(SearchConfig {
        rollout_continuation: RolloutContinuation::LegacyPlain,
        fitted_plan: false,
        ..aggressive_outer
    });
    assert_eq!(
        legacy_brain.rollout_copy().plan_profile().unwrap().search,
        None
    );
    let macro_brain = make_base().with_search(SearchConfig {
        rollout_continuation: RolloutContinuation::MacroRefined,
        ..aggressive_outer
    });
    assert_eq!(
        macro_brain.rollout_copy().plan_profile().unwrap().search,
        Some(macro_cont)
    );
    let full_brain = make_base().with_search(SearchConfig {
        rollout_continuation: RolloutContinuation::FullNonRecursive,
        ..aggressive_outer
    });
    assert_eq!(
        full_brain.rollout_copy().plan_profile().unwrap().search,
        Some(full_cont)
    );
}

#[test]
fn rollout_continuation_macro_refined_replays_deterministically() {
    let cfg = SearchConfig::parse("k=3,h=6,d=2,t,z,r=4,a=1,jt,vf,wp,rc=macro").unwrap();
    assert_eq!(cfg.rollout_continuation, RolloutContinuation::MacroRefined);

    // MacroRefined continuation runs deterministically on a live position.
    let state = game_at(3_600_003, 18);
    let me = PlayerId(1);
    let view = player_view(&state, me);
    let make = || {
        let normal =
            ScriptedBrain::with_difficulty(state.player(me).faction, 4, me, AiDifficulty::Normal);
        SearchBrain::new(normal, cfg)
    };
    let mut a = make();
    let mut b = make();
    assert_eq!(a.orders(&view), b.orders(&view));
    assert_eq!(a.opponent_memory(), b.opponent_memory());
    assert_eq!(a.search_events(), b.search_events());
}

/// Rollouts draw a people for an empire this seat has not met, whatever people the view names, and give it its
/// public VP (issue 4157).
#[test]
fn an_unmet_empire_is_drawn_not_known() {
    use legatum_core::Faction;
    let setup = GameSetup::standard(7, [Faction::Athens, Faction::Rome]);
    let mut state = legatum_core::new_game(&setup);
    state.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    let me = PlayerId(0);
    let mut view = legatum_core::ai_view(&state, me);
    // Seats 0 and 1 are one team; the other six are strangers.
    let mates = [Faction::Athens, Faction::Rome];
    assert!(view.players[2..].iter().all(|p| p.unmet));
    view.players[2].vp = 2;
    let drawn: std::collections::BTreeSet<Vec<Faction>> = (0..20u64)
        .map(|seed| {
            let s = determinize(&view, &prior_map(&view, 1), seed);
            assert_eq!([s.players[0].faction, s.players[1].faction], mates);
            let people: Vec<Faction> = s.players[2..].iter().map(|p| p.faction).collect();
            assert!(!people.iter().any(|f| mates.contains(f)));
            assert_eq!(legatum_core::scoring::vp_total(&s, PlayerId(2)), 2);
            people
        })
        .collect();
    assert!(drawn.len() > 10, "each sample draws its own peoples");
}

/// Our friend fights an empire close to winning that we have not met, so its Alliance is free (#4775). Search takes
/// one it could not pay for, though the games it samples have no such War and charge for the Alliance.
#[test]
fn search_takes_an_alliance_that_an_unmet_leader_makes_free() {
    use legatum_core::diplomacy::{
        PeaceProposal, ProposalId, RelationState, TreatyKind, upkeep_waived_by,
    };
    use legatum_core::{Hex, Order, TeamId, UnitKind};
    let (me, us, friend) = (PlayerId(0), TeamId(0), TeamId(1));
    let mut setup = GameSetup::all_ai(44);
    (setup.width, setup.height) = (28, 20);
    setup.players.truncate(4);
    let map = legatum_core::state::Map::new(28, 20, legatum_core::Terrain::Grassland);
    let mut state = legatum_core::game::blank_game(&setup, map);
    for (p, x, y) in [(0, 4, 6), (1, 10, 6), (2, 4, 15), (3, 24, 15)] {
        let at = Hex::from_offset(x, y);
        let settler =
            legatum_core::game::spawn_unit(&mut state, PlayerId(p), UnitKind::Settler, at);
        legatum_core::rules::cities::found_city(&mut state, settler, &mut vec![]).unwrap();
    }
    state.turn = 50;
    // Each Spearman beyond two costs 1 Gold a turn: we earn nothing, and cannot pay for 20 turns of an Alliance.
    while legatum_core::economy::player_income(&state, me).gold.total > 0 {
        let at = Hex::from_offset(4, 6);
        legatum_core::game::spawn_unit(&mut state, me, UnitKind::Spearman, at);
    }
    state.player_mut(me).gold = 5;
    legatum_core::visibility::update_explored(&mut state);
    let d = state.diplomacy.as_mut().unwrap();
    d.contacts = Some(Default::default());
    d.meet(us, friend);
    d.meet(us, TeamId(2));
    d.meet(friend, TeamId(2));
    d.meet(friend, TeamId(3));
    for r in &mut d.relations {
        // The shared enemy makes the Alliance worth having.
        r.state = if r.between(us, TeamId(2)) || !r.between(us, r.b) && r.a == friend {
            RelationState::War
        } else {
            RelationState::Peace
        };
        r.effective_turn = 10;
    }
    let version = (d.relations.iter()).find(|r| r.between(us, friend));
    let relation_version = version.unwrap().version;
    d.proposals.push(PeaceProposal {
        settlement: None,
        explanation: None,
        id: ProposalId(700),
        kind: TreatyKind::Alliance,
        from: friend,
        to: us,
        proposer: PlayerId(1),
        created_turn: 49,
        respond_by: 52,
        relation_version,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: vec![],
        consents: vec![friend],
        needs: vec![],
        required_teams: vec![],
    });
    let mut ordinary = state.clone();
    state.vp_holds.insert(TeamId(3), 1);
    ordinary.vp_holds.clear();

    let answer = |s: &GameState, config: Option<SearchConfig>| {
        let view = legatum_core::ai_view(s, me);
        let faction = s.player(me).faction;
        let mut brain = ScriptedBrain::with_difficulty(faction, 1, me, AiDifficulty::Normal);
        let orders = match config {
            Some(config) => SearchBrain::new(brain, config).orders(&view),
            None => brain.orders(&view),
        };
        orders.iter().find_map(|o| match *o {
            Order::RespondToProposal { accept, .. } => Some(accept),
            _ => None,
        })
    };
    let view = legatum_core::ai_view(&state, me);
    let cost = crate::diplomacy::treaty_cost(&view, TreatyKind::Alliance, friend);
    assert_eq!((cost.penalty, cost.affordable), (0, true));
    let paid = legatum_core::ai_view(&ordinary, me);
    assert!(!crate::diplomacy::treaty_cost(&paid, TreatyKind::Alliance, friend).affordable);
    let sampled = determinize(&view, &prior_map(&view, 1), 1);
    assert_eq!(
        upkeep_waived_by(&sampled, us, friend),
        None,
        "no invented War"
    );

    let configs = [
        None,
        Some(SearchConfig::fast_normal()),
        Some(SearchConfig::live_normal()),
        Some(SearchConfig::in_app(4)),
    ];
    for config in configs {
        assert_eq!(answer(&state, config), Some(true), "free: {config:?}");
        assert_ne!(answer(&ordinary, config), Some(true), "{config:?}");
    }
}

#[test]
fn live_and_traced_search_place_the_same_market_orders() {
    use legatum_core::{Order, SupplyKind, ai_view};
    let mut f = playtest_fixture(include_bytes!("fixtures/mongols-partial-t51.json.zst"));
    let me = PlayerId(2);
    f.state
        .player_mut(me)
        .techs
        .insert(legatum_core::TechId::IronWorking);
    f.state.player_mut(me).stock.insert(SupplyKind::Iron, 400);
    let view = ai_view(&f.state, me);
    let config = SearchConfig::fast_normal();
    let scripted = || playtest_brain(&f, me).with_search(config);
    let brain = || SearchBrain::new(playtest_brain(&f, me), config);
    let mut normal = brain();
    let live = normal.orders(&view);
    let mut observer = brain();
    let (traced, trace) = observer.orders_with_decision_trace(&view);
    assert!(trace.is_some());
    assert_eq!(live, traced);
    assert_eq!(normal.search_events(), observer.search_events());
    assert_eq!(live, scripted().orders(&view));
    assert!(live.iter().any(|o| matches!(
        o,
        Order::MarketSell {
            kind: SupplyKind::Iron,
            ..
        }
    )));

    let mut lazy = rollout_seat(scripted(), 4, view.turn);
    assert_eq!(lazy.orders(&view), live);
    let mut rest = view;
    rest.turn += 1;
    assert!(lazy.orders(&rest).is_empty());
}
