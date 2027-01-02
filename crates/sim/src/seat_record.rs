//! Per-seat observations for the report (never passed to brains).
use legatum_core::{Event, GameState, PlayerId, UnitKind, data, events::Defender};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `--legacy-normal` values: `all` or zero-based seat numbers.
pub fn legacy_seats(args: &[String]) -> Result<[bool; 8], String> {
    let mut seats = [false; 8];
    for arg in args {
        if arg == "all" {
            seats = [true; 8];
        } else {
            let seat: usize = arg.parse().map_err(|_| format!("invalid seat: {arg}"))?;
            *seats
                .get_mut(seat)
                .ok_or_else(|| format!("seat {seat} outside 0..7"))? = true;
        }
    }
    Ok(seats)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeatRecord {
    /// Cumulative observer counters after each reached checkpoint, Rome seats only.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub rome_opening: BTreeMap<String, crate::rome_opening::Snapshot>,
    /// Competition rank by final individual VP; tied VP has tied rank.
    pub rank: u32,
    pub won: bool,
    /// After resolving these literal turns. Null = game ended earlier.
    pub cities_at_turns: BTreeMap<String, Option<u32>>,
    /// Ordinary city buildings (`ProductionItem::Building`) finished or bought by this seat
    /// during the observed game. Tile projects and tile-placed Great Works
    /// (`ProductionItem::Wonder`) are tracked separately so benchmark and census denominators
    /// remain comparable.
    pub buildings_completed: u32,
    /// Roman non-capital foundations observed from city founding events.
    pub roman_foundations: u32,
    /// First resolved military foundation, for the T60 Normal expansion check.
    pub first_roman_foundation_turn: Option<u32>,
    /// First turn a Roman melee unit earned promotion level 1.
    pub first_roman_promotion_turn: Option<u32>,
    /// CityFounded events during play, excluding any preplaced capital.
    pub city_founding_turns: Vec<u32>,
    pub wars_declared: u32,
    pub cities_captured: u32,
    pub cities_lost: u32,
    /// Cities lost within 30 turns of their founding (placement risk).
    pub young_cities_lost: u32,
    pub strategy_switches: Vec<legatum_ai::opponents::StrategySwitch>,
    /// First resolved completion of Walls or their faction replacement.
    pub first_walls_turn: Option<u32>,
    /// Duel-only first declaration by this seat against the other player's team.
    pub first_opponent_war_turn: Option<u32>,
    /// Duel-only first non-Scout military adjacency at war, attack, or occupation,
    /// against the other player's city. Barbarian combat and city strikes do not count.
    pub first_opponent_city_pressure_turn: Option<u32>,
    /// Founding turns with another owned city and a friendly non-Scout military
    /// unit within one hex of the new city after resolution (escort or garrison).
    pub guarded_expansion_turns: Vec<u32>,
    /// Threat-driven decisions from the brain (`Brain::threat_log`), copied at game end.
    pub threat_log: Vec<legatum_ai::threat::ThreatEvent>,
    /// Persistent campaign starts and explicit endings from the scripted seat.
    #[serde(default)]
    pub campaign_events: Vec<legatum_ai::CampaignEvent>,
    /// Goal-driven plan switches (each with its reason) and blocked purchases (Normal).
    #[serde(default)]
    pub plan_events: Vec<legatum_ai::plan::PlanEvent>,
    /// Every purchase the plan layer blocked, including those not kept as events.
    #[serde(default)]
    pub blocked_expenses: u32,
    /// Normal+Search rollouts at plan review points (`--search`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub search_events: Vec<legatum_ai::search::SearchEvent>,
    /// Wall time of this seat's decisions per turn (ms); only in games with a search seat.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decision_ms: Vec<u32>,
    /// Every resolved Walls (or replacement) completion by this seat.
    pub walls_completed_turns: Vec<u32>,
    /// Agreements that took effect for this seat's team.
    pub treaties: Vec<TreatyRecord>,
    /// Wars this seat's team declared, with what each gained and lost (observer truth).
    pub wars: Vec<WarRecord>,
    /// Turn this seat was eliminated.
    pub eliminated_turn: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreatyRecord {
    pub turn: u32,
    pub with: u8,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarRecord {
    pub turn: u32,
    pub against: u8,
    /// Battles this seat's units started against the enemy team while this war lasted,
    /// plus the Settlers they took from it and the tiles they pillaged.
    #[serde(default)]
    pub attacks: u32,
    /// Cities this seat took from the enemy team while this war lasted.
    pub captures: u32,
    /// Cities this seat lost to the enemy team while this war lasted.
    pub losses: u32,
    pub ended_turn: Option<u32>,
}
impl Default for SeatRecord {
    fn default() -> Self {
        Self {
            rank: 0,
            rome_opening: BTreeMap::new(),
            won: false,
            cities_at_turns: [25, 50, 75, 100]
                .into_iter()
                .map(|t| (t.to_string(), None))
                .collect(),
            buildings_completed: 0,
            roman_foundations: 0,
            first_roman_foundation_turn: None,
            first_roman_promotion_turn: None,
            city_founding_turns: Vec::new(),
            wars_declared: 0,
            cities_captured: 0,
            cities_lost: 0,
            young_cities_lost: 0,
            strategy_switches: Vec::new(),
            first_walls_turn: None,
            first_opponent_war_turn: None,
            first_opponent_city_pressure_turn: None,
            guarded_expansion_turns: Vec::new(),
            threat_log: Vec::new(),
            campaign_events: Vec::new(),
            plan_events: Vec::new(),
            blocked_expenses: 0,
            search_events: Vec::new(),
            decision_ms: Vec::new(),
            walls_completed_turns: Vec::new(),
            treaties: Vec::new(),
            wars: Vec::new(),
            eliminated_turn: None,
        }
    }
}
impl SeatRecord {
    pub fn observe(&mut self, seat: PlayerId, turn: u32, state: &GameState, events: &[Event]) {
        let team = state.team_of(seat);
        let opponent = (state.players.len() == 2)
            .then(|| state.players.iter().find(|p| p.team != team).map(|p| p.id))
            .flatten();
        let military = |kind| kind != UnitKind::Scout && data::unit_stats(kind).military;
        if let Some(count) = self.cities_at_turns.get_mut(&turn.to_string()) {
            *count = Some(state.cities_of(seat).count() as u32);
        }
        if state.player(seat).faction == legatum_core::Faction::Rome
            && self.first_roman_promotion_turn.is_none()
            && state.units_of(seat).any(|u| {
                data::unit_class(u.kind) == Some(legatum_core::UnitClass::Melee)
                    && legatum_core::rules::promotion::level_for(legatum_core::Faction::Rome, u.xp)
                        >= 1
            })
        {
            self.first_roman_promotion_turn = Some(turn);
        }
        for event in events {
            // An enemy we struck, pillaged, or took a Settler from.
            let struck = match event {
                Event::Battle {
                    attacker: legatum_core::events::Attacker::Unit(_),
                    attacker_owner,
                    defender: Defender::Unit { owner, .. } | Defender::City { owner, .. },
                    ..
                } if *attacker_owner == seat => Some(*owner),
                Event::SettlerCaptured { from, to, .. } if *to == seat => Some(*from),
                Event::TilePillaged { raider, owner, .. } if *raider == seat => Some(*owner),
                _ => None,
            };
            if let Some(owner) = struck
                && let Some(war) = self
                    .wars
                    .iter_mut()
                    .find(|w| w.ended_turn.is_none() && w.against == state.team_of(owner).0)
            {
                war.attacks += 1;
            }
            if let Event::CityFounded { owner, veteran, .. } = event
                && *owner == seat
            {
                self.city_founding_turns.push(turn);
                if *veteran {
                    self.roman_foundations += 1;
                    self.first_roman_foundation_turn.get_or_insert(turn);
                }
            }
            match event {
                // A purchase emits both ItemBought and ProductionCompleted.
                // Count only ordinary `ProductionItem::Building` completions here; tile projects
                // and tile-placed Great Works (`ProductionItem::Wonder`) stay separate so
                // `buildings_completed` denominators remain comparable across benchmarks.
                Event::ProductionCompleted {
                    owner,
                    item: legatum_core::ProductionItem::Building { building },
                    ..
                } if *owner == seat => {
                    self.buildings_completed += 1;
                    if data::has_building(
                        &std::collections::BTreeSet::from([*building]),
                        legatum_core::BuildingKind::Walls,
                    ) {
                        self.first_walls_turn.get_or_insert(turn);
                        self.walls_completed_turns.push(turn);
                    }
                }
                Event::TreatyActivated { relation, .. }
                    if (relation.a == team || relation.b == team)
                        && relation.state == legatum_core::diplomacy::RelationState::Alliance =>
                {
                    self.treaties.push(TreatyRecord {
                        turn,
                        with: if relation.a == team {
                            relation.b.0
                        } else {
                            relation.a.0
                        },
                        kind: format!("{:?}", relation.state),
                    });
                }
                Event::PeaceEstablished { relation } => {
                    for war in self.wars.iter_mut().filter(|w| w.ended_turn.is_none()) {
                        let other = legatum_core::TeamId(war.against);
                        if (relation.a == team && relation.b == other)
                            || (relation.b == team && relation.a == other)
                        {
                            war.ended_turn = Some(turn);
                        }
                    }
                }
                Event::PlayerEliminated { player, .. } if *player == seat => {
                    self.eliminated_turn = Some(turn);
                    for war in self.wars.iter_mut().filter(|w| w.ended_turn.is_none()) {
                        war.ended_turn = Some(turn);
                    }
                }
                Event::WarDeclared { relation }
                    if relation.declarers.contains(&state.team_of(seat)) =>
                {
                    self.wars.push(WarRecord {
                        turn,
                        against: if relation.a == team {
                            relation.b.0
                        } else {
                            relation.a.0
                        },
                        attacks: 0,
                        captures: 0,
                        losses: 0,
                        ended_turn: None,
                    });
                    self.wars_declared += 1;
                    if opponent.is_some_and(|other| {
                        let other_team = state.team_of(other);
                        (relation.a == team && relation.b == other_team)
                            || (relation.b == team && relation.a == other_team)
                    }) {
                        self.first_opponent_war_turn.get_or_insert(turn);
                    }
                }
                Event::CityCaptured { city, from, to, .. } => {
                    self.cities_captured += u32::from(*to == seat);
                    self.cities_lost += u32::from(*from == seat);
                    if *from == seat
                        && state
                            .cities
                            .get(city)
                            .is_some_and(|c| turn.saturating_sub(c.founded_turn) <= 30)
                    {
                        self.young_cities_lost += 1;
                    }
                    for war in self.wars.iter_mut().filter(|w| w.ended_turn.is_none()) {
                        let other = legatum_core::TeamId(war.against);
                        if *to == seat && state.team_of(*from) == other {
                            war.captures += 1;
                        }
                        if *from == seat && state.team_of(*to) == other {
                            war.losses += 1;
                        }
                    }
                    // Occupying an already-zero-HP city need not emit a Battle.
                    // Observe its old owner from the event, before it became ours.
                    if *to == seat
                        && Some(*from) == opponent
                        && state.cities.get(city).is_some_and(|city| {
                            state
                                .units_of(seat)
                                .any(|u| military(u.kind) && u.pos.distance(city.pos) <= 1)
                        })
                    {
                        self.first_opponent_city_pressure_turn.get_or_insert(turn);
                    }
                }
                Event::CityFounded { owner, at, .. }
                    if *owner == seat
                        && state.cities_of(seat).count() >= 2
                        && state.units.values().any(|u| {
                            state.team_of(u.owner) == team
                                && military(u.kind)
                                && u.pos.distance(*at) <= 1
                        }) =>
                {
                    self.guarded_expansion_turns.push(turn);
                }
                Event::Battle {
                    attacker,
                    attacker_owner,
                    defender: Defender::City { owner, .. },
                    ..
                } if *attacker_owner == seat && Some(*owner) == opponent => {
                    // A military attacker can die in this very battle. Recover its
                    // kind from the destruction event, not from a surviving-unit count.
                    let kind = attacker.unit().and_then(|id| {
                        state.units.get(&id).map(|u| u.kind).or_else(|| {
                            events.iter().find_map(|e| match e {
                                Event::UnitDestroyed {
                                    unit, unit_kind, ..
                                } if *unit == id => Some(*unit_kind),
                                _ => None,
                            })
                        })
                    });
                    if kind.is_some_and(military) {
                        self.first_opponent_city_pressure_turn.get_or_insert(turn);
                    }
                }
                _ => {}
            }
        }
        if self.first_opponent_city_pressure_turn.is_none()
            && let Some(other) = opponent
            && state.at_war(seat, other)
            && state.units_of(seat).any(|u| {
                military(u.kind)
                    && state
                        .cities_of(other)
                        .any(|city| u.pos.distance(city.pos) <= 1)
            })
        {
            self.first_opponent_city_pressure_turn = Some(turn);
        }
    }
    pub fn finish(&mut self, seat: PlayerId, state: &GameState) {
        let vp = legatum_core::scoring::vp_total(state, seat);
        self.rank = 1 + state
            .players
            .iter()
            .filter(|p| legatum_core::scoring::vp_total(state, p.id) > vp)
            .count() as u32;
        self.won = state.winner == Some(state.team_of(seat));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::rules::cities::found_city;
    use legatum_core::state::Map;
    use legatum_core::{GameSetup, Hex, Order, TeamId, Terrain, resolve_turn};

    fn duel() -> GameState {
        let mut setup = GameSetup::all_ai(93);
        setup.players.truncate(2);
        let mut state = blank_game(&setup, Map::new(24, 16, Terrain::Plains));
        for (seat, pos) in [(0, Hex::new(4, 5)), (1, Hex::new(12, 5))] {
            let settler = spawn_unit(&mut state, PlayerId(seat), UnitKind::Settler, pos);
            found_city(&mut state, settler, &mut Vec::new()).unwrap();
        }
        state
    }

    #[test]
    fn counts_bought_and_constructed_buildings_once_each_for_the_owner() {
        use legatum_core::{BuildingKind, ProductionItem};
        let s = duel();
        let owner = PlayerId(0);
        let city = s.cities_of(owner).next().unwrap().id;
        let item = ProductionItem::Building {
            building: BuildingKind::Walls,
        };
        let events = [
            Event::ItemBought {
                city,
                owner,
                item,
                gold: 100,
            },
            Event::ProductionCompleted { city, owner, item },
            Event::ProductionCompleted {
                city,
                owner,
                item: ProductionItem::Unit {
                    unit: UnitKind::Scout,
                },
            },
            Event::ProductionCompleted {
                city,
                owner,
                item: ProductionItem::Wonder {
                    building: BuildingKind::GrandCanal,
                    tile: Hex::new(5, 5),
                },
            },
            Event::ProductionCompleted {
                city,
                owner,
                item: ProductionItem::Wonder {
                    building: BuildingKind::YamRelayStation,
                    tile: Hex::new(5, 6),
                },
            },
        ];
        let mut r = SeatRecord::default();
        r.observe(owner, 5, &s, &events);
        assert_eq!(r.buildings_completed, 1);
        assert_eq!(r.walls_completed_turns, [5]);
        r.observe(
            owner,
            6,
            &s,
            &[Event::ProductionCompleted {
                city,
                owner,
                item: ProductionItem::Building {
                    building: BuildingKind::Granary,
                },
            }],
        );
        assert_eq!(r.buildings_completed, 2);
        let mut other = SeatRecord::default();
        other.observe(PlayerId(1), 5, &s, &events);
        assert_eq!(other.buildings_completed, 0);
    }

    #[test]
    fn identity_counts_only_the_seats_own_declaration_against_its_duel_opponent() {
        let s = duel();
        let mut r = SeatRecord::default();
        let mut relation = s.diplomacy.as_ref().unwrap().relations[0].clone();
        relation.declarers = vec![s.team_of(PlayerId(1))];
        r.observe(
            PlayerId(0),
            5,
            &s,
            &[Event::WarDeclared {
                relation: relation.clone(),
            }],
        );
        assert_eq!(r.first_opponent_war_turn, None);
        relation.declarers = vec![s.team_of(PlayerId(0))];
        relation.b = TeamId::BARBARIAN;
        r.observe(
            PlayerId(0),
            6,
            &s,
            &[Event::WarDeclared {
                relation: relation.clone(),
            }],
        );
        assert_eq!(r.first_opponent_war_turn, None);
        relation.b = s.team_of(PlayerId(1));
        r.observe(
            PlayerId(0),
            7,
            &s,
            &[Event::WarDeclared {
                relation: relation.clone(),
            }],
        );
        r.observe(PlayerId(0), 9, &s, &[Event::WarDeclared { relation }]);
        assert_eq!(r.first_opponent_war_turn, Some(7));
        assert_eq!(r.first_opponent_city_pressure_turn, None);
    }

    #[test]
    fn identity_adjacency_requires_war_and_non_scout_military_and_is_read_only() {
        let mut s = duel();
        let me = PlayerId(0);
        let mut r = SeatRecord::default();
        let unit = spawn_unit(&mut s, me, UnitKind::Spearman, Hex::new(11, 5));
        r.observe(me, 1, &s, &[]);
        assert_eq!(
            r.first_opponent_city_pressure_turn, None,
            "peaceful adjacency"
        );
        s.diplomacy.as_mut().unwrap().relations[0].state =
            legatum_core::diplomacy::RelationState::War;
        s.units.get_mut(&unit).unwrap().kind = UnitKind::Scout;
        r.observe(me, 2, &s, &[]);
        assert_eq!(
            r.first_opponent_city_pressure_turn, None,
            "scout is not an assault force"
        );
        s.units.get_mut(&unit).unwrap().kind = UnitKind::Spearman;
        s.units.get_mut(&unit).unwrap().owner = PlayerId::BARBARIAN;
        r.observe(me, 3, &s, &[]);
        assert_eq!(r.first_opponent_city_pressure_turn, None);
        s.units.get_mut(&unit).unwrap().owner = me;
        let hash = s.hash();
        r.observe(me, 4, &s, &[]);
        r.observe(me, 5, &s, &[]);
        assert_eq!(r.first_opponent_city_pressure_turn, Some(4));
        assert_eq!(s.hash(), hash);
        assert_eq!(
            r.first_opponent_war_turn, None,
            "being at war is not declaring"
        );
    }

    #[test]
    fn identity_counts_actual_ranged_city_attack_even_if_attacker_dies() {
        let mut s = duel();
        let me = PlayerId(0);
        s.diplomacy.as_mut().unwrap().relations[0].state =
            legatum_core::diplomacy::RelationState::War;
        let unit = spawn_unit(&mut s, me, UnitKind::Archer, Hex::new(10, 5));
        let mut r = SeatRecord::default();
        r.observe(me, 1, &s, &[]);
        assert_eq!(
            r.first_opponent_city_pressure_turn, None,
            "in range is not an attack"
        );
        let orders = BTreeMap::from([(
            me,
            vec![Order::RangedAttack {
                unit,
                target: Hex::new(12, 5),
            }],
        )]);
        let (mut next, mut events) = resolve_turn(&s, &orders);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::Battle {
                defender: Defender::City { .. },
                ..
            }
        )));
        next.units.remove(&unit);
        events.push(Event::UnitDestroyed {
            unit,
            owner: me,
            unit_kind: UnitKind::Archer,
            at: Hex::new(10, 5),
            unit_name: None,
        });
        r.observe(me, 2, &next, &events);
        assert_eq!(r.first_opponent_city_pressure_turn, Some(2));
        let mut defender = SeatRecord::default();
        defender.observe(PlayerId(1), 2, &next, &events);
        assert_eq!(defender.first_opponent_city_pressure_turn, None);
    }

    #[test]
    fn identity_counts_occupying_zero_hp_city_without_a_battle() {
        let mut s = duel();
        let me = PlayerId(0);
        s.diplomacy.as_mut().unwrap().relations[0].state =
            legatum_core::diplomacy::RelationState::War;
        let city = s.cities_of(PlayerId(1)).next().unwrap().id;
        s.cities.get_mut(&city).unwrap().hp = 0;
        let unit = spawn_unit(&mut s, me, UnitKind::Spearman, Hex::new(11, 5));
        let orders = BTreeMap::from([(
            me,
            vec![Order::MoveUnit {
                unit,
                to: Hex::new(12, 5),
            }],
        )]);
        let (next, events) = resolve_turn(&s, &orders);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::CityCaptured { .. }))
        );
        assert!(
            !events.iter().any(
                |e| matches!(e, Event::Battle { attacker_owner, .. } if *attacker_owner == me)
            )
        );
        let mut r = SeatRecord::default();
        r.observe(me, 2, &next, &events);
        assert_eq!(r.first_opponent_city_pressure_turn, Some(2));
        assert_eq!(r.cities_captured, 1);
        assert_eq!(r.first_opponent_war_turn, None);
    }

    #[test]
    fn guarded_expansion_excludes_capital_scouts_and_enemy_units() {
        let mut s = duel();
        let me = PlayerId(0);
        let mut r = SeatRecord::default();
        let capital = s.cities_of(me).next().unwrap().clone();
        spawn_unit(&mut s, me, UnitKind::Spearman, capital.pos);
        r.observe(
            me,
            1,
            &s,
            &[Event::CityFounded {
                city: capital.id,
                owner: me,
                name: capital.name,
                at: capital.pos,
                veteran: false,
            }],
        );
        assert!(r.guarded_expansion_turns.is_empty());
        let pos = Hex::new(5, 10);
        let settler = spawn_unit(&mut s, me, UnitKind::Settler, pos);
        let mut events = Vec::new();
        found_city(&mut s, settler, &mut events).unwrap();
        let scout = spawn_unit(&mut s, me, UnitKind::Scout, pos);
        spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, pos);
        r.observe(me, 40, &s, &events);
        assert!(r.guarded_expansion_turns.is_empty());
        s.units.get_mut(&scout).unwrap().kind = UnitKind::Spearman;
        r.observe(me, 41, &s, &events);
        assert_eq!(r.guarded_expansion_turns, vec![41]);
        let json = serde_json::to_value(&r).unwrap();
        assert_eq!(serde_json::from_value::<SeatRecord>(json).unwrap(), r);
        assert_eq!(
            serde_json::from_str::<SeatRecord>("{}").unwrap(),
            SeatRecord::default()
        );
    }
    #[test]
    fn first_walls_tracks_actual_completion_for_this_seat_only() {
        let s = duel();
        let mut record = SeatRecord::default();
        let completion = |owner| Event::ProductionCompleted {
            city: legatum_core::CityId(0),
            owner,
            item: legatum_core::ProductionItem::Building {
                building: legatum_core::BuildingKind::Walls,
            },
        };
        record.observe(PlayerId(0), 12, &s, &[completion(PlayerId(1))]);
        assert_eq!(record.first_walls_turn, None);
        record.observe(PlayerId(0), 19, &s, &[completion(PlayerId(0))]);
        record.observe(PlayerId(0), 24, &s, &[completion(PlayerId(0))]);
        assert_eq!(record.first_walls_turn, Some(19));
    }

    #[test]
    fn seat_report_counts_actual_events_and_missing_checkpoints() {
        let setup = legatum_core::GameSetup::all_ai(4);
        let mut s = legatum_core::new_game(&setup);
        let mut r = SeatRecord::default();
        let mut relation = s.diplomacy.as_ref().unwrap().relations[0].clone();
        relation.declarers = vec![s.team_of(PlayerId(0))];
        let events = vec![
            Event::WarDeclared { relation },
            Event::CityCaptured {
                food: None,
                city: legatum_core::CityId(9),
                from: PlayerId(1),
                to: PlayerId(0),
                bounty: None,
            },
        ];
        r.observe(PlayerId(0), 25, &s, &events);
        assert_eq!(
            (r.wars_declared, r.cities_captured, r.cities_lost),
            (1, 1, 0)
        );
        assert_eq!((r.wars[0].attacks, r.wars[0].captures), (0, 1));
        let stolen = Event::SettlerCaptured {
            unit: legatum_core::UnitId(9),
            from: PlayerId(1),
            to: PlayerId(0),
            at: legatum_core::Hex::new(0, 0),
        };
        r.observe(PlayerId(0), 26, &s, &[stolen]);
        assert_eq!(r.wars[0].attacks, 1);
        assert_eq!(r.cities_at_turns["25"], Some(1));
        assert_eq!(r.cities_at_turns["50"], None);
        let mut other = SeatRecord::default();
        other.observe(PlayerId(1), 25, &s, &events);
        assert_eq!(
            (
                other.wars_declared,
                other.cities_captured,
                other.cities_lost
            ),
            (0, 0, 1)
        );
        s.winner = Some(s.team_of(PlayerId(0)));
        r.finish(PlayerId(0), &s);
        assert_eq!(r.rank, 1);
        assert!(r.won);
    }
}
