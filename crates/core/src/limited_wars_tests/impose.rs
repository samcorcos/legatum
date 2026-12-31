//! Peace imposed on an enemy with no free city (issue 4124).
use super::*;

fn impose(s: &GameState, to: PlayerId, cities: &[CityId]) -> Order {
    Order::ProposeSettlement {
        to: s.team_of(to),
        cities: cities.to_vec(),
        impose: true,
    }
}

/// A holds B's four cities.
fn beaten() -> World {
    let mut w = world();
    for c in w.b.clone() {
        take(&mut w.s, c, A);
    }
    w
}

fn owner(s: &GameState, c: CityId) -> (PlayerId, Option<PlayerId>) {
    (s.cities[&c].owner, s.cities[&c].occupied_from)
}

fn imposed(events: &[Event]) -> usize {
    let dictated = |e: &&Event| {
        matches!(e, Event::ProposalAccepted { proposal, .. }
            if proposal.settlement.as_ref().is_some_and(|s| s.imposed))
    };
    events.iter().filter(dictated).count()
}

fn lapsed(events: &[Event], who: PlayerId) -> bool {
    events.iter().any(|e| {
        matches!(e, Event::OrderFailed { player, reason }
        if *player == who && reason == limited_wars::WAR_MOVED_ON)
    })
}

fn front(s: &GameState, me: PlayerId, enemy: PlayerId) -> limited_wars::WarFront {
    let limited = player_view(s, me).diplomacy.limited.clone().unwrap();
    let enemy = s.team_of(enemy);
    let war = limited.wars.into_iter().find(|w| w.enemy == enemy);
    war.unwrap()
}

#[test]
fn imposed_peace_stops_campaigns_for_both_returned_and_ceded_cities() {
    let mut w = beaten();
    w.s.setup.rule_experiments.campaigns = true;
    let orders = [0, 1].map(|i| {
        let at = Hex::from_offset(13, 4 + 5 * i);
        let unit = spawn_unit(&mut w.s, B, UnitKind::Spearman, at);
        Order::SetCampaign {
            city: w.b[i as usize],
            members: vec![unit],
        }
    });
    let (groups, errors) = crate::campaigns::edited(&player_view(&w.s, B), &orders);
    assert!(errors.is_empty(), "{errors:?}");
    w.s.player_mut(B).campaigns = groups;
    let (s, events) = turn(&w.s, &[(A, impose(&w.s, B, &w.b[1..3]))]);
    assert_eq!(imposed(&events), 1);
    assert_eq!(owner(&s, w.b[0]), (B, None));
    assert_eq!(owner(&s, w.b[1]), (A, None));
    let view = player_view(&s, B);
    assert_eq!(
        view.campaigns[0].stopped.as_deref(),
        Some("The city returned to its owner.")
    );
    assert_eq!(
        view.campaigns[1].stopped.as_deref(),
        Some("The city was ceded under the Peace terms.")
    );
    assert!(crate::campaigns::edited(&view, &[]).0.is_empty());
}

#[test]
fn an_empire_with_no_free_city_cannot_refuse() {
    let w = beaten();
    let (view, theirs) = (front(&w.s, A, B), front(&w.s, B, A));
    assert!(view.impose && !view.imposed_on && theirs.imposed_on && !theirs.impose);
    let (s, events) = turn(&w.s, &[(A, impose(&w.s, B, &w.b[1..3]))]);
    assert!(!at_war(&s, A, B));
    assert_eq!(imposed(&events), 1);
    assert_eq!(
        w.b.iter().map(|c| owner(&s, *c)).collect::<Vec<_>>(),
        [(B, None), (A, None), (A, None), (B, None)]
    );
    assert_eq!(
        limited_wars::conquest_points(&s, s.team_of(A)),
        2,
        "counted once"
    );
    let settled = events
        .iter()
        .filter(|e| matches!(e, Event::WarSettled { .. }));
    assert_eq!(settled.count(), 1);
    // Only the two sides hear of the terms, as of any offer.
    let told = |p| {
        let seen = crate::event_visibility::visible_events(
            &events,
            &player_view(&w.s, p),
            &player_view(&s, p),
        );
        serde_json::to_string(&seen)
            .unwrap()
            .contains("ProposalAccepted")
    };
    assert_eq!([told(A), told(B), told(C)], [true, true, false]);
}

#[test]
fn one_free_city_or_none_of_your_own_leaves_only_an_offer() {
    let mut w = world();
    for c in &w.b.clone()[..3] {
        take(&mut w.s, *c, A);
    }
    let reason = refused(&w.s, A, impose(&w.s, B, &[]));
    assert!(reason.contains("every city they own"), "{reason}");
    // The same words when an army of a third empire holds the last one: the refusal tells nothing
    // else, and total weariness alone is not enough.
    toll(&mut w.s, A, B).since = 0;
    w.s.turn = 60;
    assert_eq!(refused(&w.s, A, impose(&w.s, B, &[])), reason);
    // B's army is in both of A's cities: neither side can dictate.
    let mut w = beaten();
    for c in w.a.clone() {
        take(&mut w.s, c, B);
    }
    for (me, them) in [(A, B), (B, A)] {
        let view = front(&w.s, me, them);
        assert!(!view.impose && !view.imposed_on);
        assert!(refused(&w.s, me, impose(&w.s, them, &[])).contains("free city of your own"));
    }
}

#[test]
fn a_teammates_free_city_protects_both() {
    let factions = [
        Faction::Switzerland,
        Faction::Germany,
        Faction::Athens,
        Faction::Sparta,
    ];
    let mut w = world_with(factions);
    let haven = add_city(&mut w.s, D, Hex::from_offset(26, 6), 4);
    for c in w.b.clone() {
        take(&mut w.s, c, A);
    }
    refused(&w.s, A, impose(&w.s, B, &[]));
    assert!(!front(&w.s, A, B).impose && !front(&w.s, B, A).imposed_on);
    take(&mut w.s, haven, A);
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, B, &[w.b[1]]))]);
    assert_eq!(
        (owner(&s, w.b[0]), owner(&s, w.b[1]), owner(&s, haven)),
        ((B, None), (A, None), (D, None))
    );
}

#[test]
fn teammates_give_one_order_and_a_teammates_city_is_enough_to_dictate() {
    let mut w = world();
    let setup = &mut w.s;
    // C joins A's team, and only C has a free city.
    setup.players[2].team = setup.players[0].team;
    for c in w.b.clone() {
        take(&mut w.s, c, A);
    }
    for c in w.a.clone() {
        take(&mut w.s, c, B);
    }
    let orders = [(A, impose(&w.s, B, &w.b[1..2])), (C, impose(&w.s, B, &w.b))];
    let (s, events) = turn(&w.s, &orders);
    assert_eq!(imposed(&events), 1);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::OrderSuperseded { .. }))
    );
    assert_eq!(
        (owner(&s, w.b[1]), owner(&s, w.b[2])),
        ((A, None), (B, None))
    );
    assert!(
        w.a.iter().all(|c| owner(&s, *c) == (A, None)),
        "what they hold of ours comes home"
    );
}

#[test]
fn an_imposed_peace_takes_only_what_its_side_holds() {
    let mut w = beaten();
    let mine = w.a[1];
    take(&mut w.s, mine, B);
    let reason = refused(&w.s, A, impose(&w.s, B, &[mine]));
    assert!(reason.contains("cities you occupy"), "{reason}");
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, B, &[]))]);
    assert_eq!(owner(&s, mine), (A, None));
}

#[test]
fn each_occupier_settles_its_own_war() {
    let mut w = world();
    war(&mut w.s, C, B);
    for (i, c) in w.b.clone().into_iter().enumerate() {
        take(&mut w.s, c, if i < 2 { A } else { C });
    }
    refused(&w.s, A, impose(&w.s, B, &w.b[2..3]));
    // A's Peace leaves C's War and C's cities alone.
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, B, &w.b[..1]))]);
    assert!(!at_war(&s, A, B) && at_war(&s, C, B));
    assert_eq!(
        (owner(&s, w.b[1]), owner(&s, w.b[2])),
        ((B, None), (C, Some(B)))
    );
    // Together, both are judged on the same map: neither frees a city before the other counts.
    let both = [
        (A, impose(&w.s, B, &w.b[..1])),
        (C, impose(&w.s, B, &w.b[2..3])),
    ];
    let (s, events) = turn(&w.s, &both);
    assert_eq!(imposed(&events), 2);
    assert!(!at_war(&s, A, B) && !at_war(&s, C, B) && s.player(B).alive);
}

/// The turn's end, straight from a map where `change` happened during the turn.
fn after(
    s: &GameState,
    orders: &[(PlayerId, Order)],
    change: impl Fn(&mut GameState),
) -> (GameState, Vec<Event>) {
    let mut now = s.clone();
    change(&mut now);
    let by: BTreeMap<PlayerId, Vec<Order>> =
        orders.iter().map(|(p, o)| (*p, vec![o.clone()])).collect();
    let by: BTreeMap<PlayerId, &[Order]> = by.iter().map(|(p, o)| (*p, &o[..])).collect();
    let mut events = Vec::new();
    crate::diplomacy::resolve_boundary(s, &mut now, &by, None, &mut events);
    limited_wars::settle(s, &mut now, &mut events);
    (now, events)
}

#[test]
fn a_city_won_back_from_any_army_or_founded_stops_it() {
    let mut w = world();
    war(&mut w.s, C, B);
    for (i, c) in w.b.clone().into_iter().enumerate() {
        take(&mut w.s, c, if i < 3 { A } else { C });
    }
    let order = [(A, impose(&w.s, B, &w.b[..1]))];
    let (from_a, from_c) = (w.b[1], w.b[3]);
    type Change = (&'static str, Box<dyn Fn(&mut GameState)>);
    let changes: [Change; 4] = [
        (
            "from A",
            Box::new(move |s| battle::capture_city(s, from_a, B, &mut Vec::new())),
        ),
        (
            "from C",
            Box::new(move |s| battle::capture_city(s, from_c, B, &mut Vec::new())),
        ),
        (
            "founded",
            Box::new(|s| {
                add_city(s, B, Hex::from_offset(22, 18), 1);
            }),
        ),
        (
            "taken by C",
            Box::new(move |s| battle::capture_city(s, from_a, C, &mut Vec::new())),
        ),
    ];
    for (name, change) in changes {
        let (s, events) = after(&w.s, &order, change);
        assert!(at_war(&s, A, B) && lapsed(&events, A), "{name}");
        assert_eq!(imposed(&events), 0, "{name}");
        assert_eq!(owner(&s, w.b[0]), (A, Some(B)), "{name}");
    }
    let (s, events) = after(&w.s, &order, |_| {});
    assert!(!at_war(&s, A, B) && imposed(&events) == 1);
}

#[test]
fn it_outranks_open_offers_and_a_signature_the_same_turn() {
    // A's own generous offer is open, and B signs it as A imposes.
    let w = beaten();
    let (s, _) = turn(&w.s, &[(A, proposes(&w.s, B, &[]))]);
    assert_eq!(s.diplomacy.as_ref().unwrap().proposals.len(), 1);
    let (s, events) = turn(&s, &[(A, impose(&s, B, &w.b[1..2])), (B, answer(&s, true))]);
    assert_eq!(imposed(&events), 1);
    assert_eq!(owner(&s, w.b[1]), (A, None));
    assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
    // B's offer crosses it.
    let (s, events) = turn(
        &w.s,
        &[
            (A, impose(&w.s, B, &w.b[1..2])),
            (B, proposes(&w.s, A, &[])),
        ],
    );
    assert_eq!((imposed(&events), owner(&s, w.b[1])), (1, (A, None)));
    assert!(s.diplomacy.as_ref().unwrap().proposals.is_empty());
}

#[test]
fn an_ordinary_offer_still_waits_for_an_answer() {
    let w = beaten();
    let (s, events) = turn(&w.s, &[(A, proposes(&w.s, B, &w.b))]);
    assert!(at_war(&s, A, B) && imposed(&events) == 0);
}

#[test]
fn the_last_turn_is_not_too_late_and_the_clock_adds_nothing() {
    let w = beaten();
    let (s, _) = turn(&w.s, &[]);
    let (s, _) = turn(&s, &[]);
    assert_eq!(front(&s, A, B).ends_turn, Some(s.turn));
    refused(&s, A, proposes(&s, B, &[]));
    let (s, events) = turn(&s, &[(A, impose(&s, B, &w.b[1..2]))]);
    assert_eq!(limited_wars::conquest_points(&s, s.team_of(A)), 1);
    assert_eq!(owner(&s, w.b[0]), (B, None));
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::PeaceEstablished { .. }))
            .count(),
        1
    );
}

/// A garrison killed and not replaced frees its city before the terms are read (rules 198).
#[test]
fn a_slain_garrison_stops_it() {
    let mut w = beaten();
    let at = w.s.cities[&w.b[1]].pos;
    // Shots hit the city until it has no health left.
    w.s.cities.get_mut(&w.b[1]).unwrap().hp = 0;
    let guard = w.s.units_at(at).next().unwrap().id;
    w.s.units.get_mut(&guard).unwrap().hp = 1;
    let archer = spawn_unit(&mut w.s, B, UnitKind::Archer, at.neighbor(2));
    let shot = Order::RangedAttack {
        unit: archer,
        target: at,
    };
    let (s, events) = turn(&w.s, &[(A, impose(&w.s, B, &w.b[2..3])), (B, shot)]);
    assert_eq!(owner(&s, w.b[1]), (B, None));
    assert!(at_war(&s, A, B) && lapsed(&events, A) && imposed(&events) == 0);
}

/// Terms stopped on the War's last turn leave the deadline to end it, with the deadline's own terms.
#[test]
fn stopped_on_the_last_turn_the_deadline_still_brings_peace() {
    let w = beaten();
    let (s, _) = turn(&w.s, &[]);
    let (s, _) = turn(&s, &[]);
    assert_eq!(front(&s, A, B).ends_turn, Some(s.turn));
    let back = w.b[1];
    let order = [(A, impose(&s, B, &w.b[2..3]))];
    let (s, events) = after(&s, &order, |s| {
        battle::capture_city(s, back, B, &mut Vec::new());
    });
    assert!(lapsed(&events, A) && imposed(&events) == 0);
    assert!(!at_war(&s, A, B));
    assert_eq!(
        w.b.iter().map(|c| owner(&s, *c).0).collect::<Vec<_>>(),
        [A, B, A, A]
    );
}

#[test]
fn a_victory_hold_on_either_side_forbids_it() {
    for holder in [A, B] {
        let mut w = beaten();
        let team = w.s.team_of(holder);
        w.s.vp_holds.insert(team, 1);
        assert!(!front(&w.s, A, B).impose && !front(&w.s, B, A).imposed_on);
        assert!(refused(&w.s, A, impose(&w.s, B, &[])).contains("victory target"));
        w.s.continued_after_victory = true;
        assert!(front(&w.s, A, B).impose);
    }
}

/// Terms are nobody's final blow. Byzantium without its capital ends like anyone else.
#[test]
fn keeping_every_city_ends_the_empire() {
    for faction in [Faction::Germany, Faction::Byzantium] {
        let mut w = beaten();
        w.s.players[1].faction = faction;
        let (s, events) = turn(&w.s, &[(A, impose(&w.s, B, &w.b))]);
        assert!(!s.player(B).alive);
        assert!(w.b.iter().all(|c| owner(&s, *c) == (A, None)));
        assert_eq!(limited_wars::conquest_points(&s, s.team_of(A)), 5);
        assert_eq!(crate::event_visibility::final_blow(&events, B, false), None);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::CapitalFell { .. }))
        );
    }
}

/// `WarFront::last_cities` names an empire exactly when taking every city on the table ends it.
#[test]
fn the_table_says_whose_last_cities_are_on_it() {
    let w = beaten();
    assert_eq!(front(&w.s, A, B).last_cities, [B]);
    assert!(front(&w.s, B, A).last_cities.is_empty());
    // Signed terms end it as surely as imposed ones.
    let (s, _) = turn(&w.s, &[(A, proposes(&w.s, B, &w.b))]);
    let (s, _) = turn(&s, &[(B, answer(&s, true))]);
    assert!(!s.player(B).alive);
    // C's army holds one: A may impose, but B lives on.
    let mut w = world();
    war(&mut w.s, C, B);
    for (i, c) in w.b.clone().into_iter().enumerate() {
        take(&mut w.s, c, if i < 3 { A } else { C });
    }
    let view = front(&w.s, A, B);
    assert!(view.impose && view.last_cities.is_empty());
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, B, &w.b[..3]))]);
    assert!(s.player(B).alive);
}

#[test]
fn it_is_refused_at_peace() {
    let w = beaten();
    let (s, _) = turn(&w.s, &[(A, impose(&w.s, B, &[]))]);
    refused(&s, A, impose(&s, B, &[]));
}

#[test]
fn neither_signer_is_named_as_a_neighbour_who_could_join() {
    let mut w = beaten();
    add_city(&mut w.s, C, Hex::from_offset(8, 14), 4);
    // B, whose cities are all held by A, is near nobody: only a team with a city can be reached.
    let near = |s: &GameState, me, enemy| front(s, me, enemy).joiners;
    assert_eq!(near(&w.s, A, B), [w.s.team_of(C)]);
    assert_eq!(front(&w.s, B, A).enemy_joiners, [w.s.team_of(C)]);
    let w = world();
    assert_eq!(near(&w.s, A, B), []);
}

/// C, B's ally and at War with A, stands beside `city`, whose garrison is about to fall.
fn relief(s: &mut GameState, city: CityId) -> Order {
    war(s, C, A);
    let pair = pair(s.team_of(B), s.team_of(C));
    let d = s.diplomacy.as_mut().unwrap();
    let r = d.relations.iter_mut().find(|r| (r.a, r.b) == pair);
    r.unwrap().state = RelationState::Alliance;
    let at = s.cities[&city].pos;
    s.cities.get_mut(&city).unwrap().hp = 0;
    let garrison = s.units_at(at).next().unwrap().id;
    s.units.get_mut(&garrison).unwrap().hp = 1;
    let unit = spawn_unit(s, C, UnitKind::Spearman, at.neighbor(2));
    Order::MoveUnit { unit, to: at }
}

/// An ally that frees one city (rules 204) gives its friend a free city before any terms are
/// read, imposed or signed: nobody is annexed, and freeing it is no conquest.
#[test]
fn an_ally_that_frees_a_city_stops_the_terms() {
    for signed in [false, true] {
        let mut w = beaten();
        let mut orders = vec![(A, impose(&w.s, B, &w.b))];
        if signed {
            (w.s, _) = turn(&w.s, &[(A, proposes(&w.s, B, &w.b))]);
            orders = vec![(B, answer(&w.s, true))];
        }
        let walk = relief(&mut w.s, w.b[1]);
        orders.push((C, walk));
        let (s, events) = turn(&w.s, &orders);
        assert!(at_war(&s, A, B) && s.player(B).alive, "signed {signed}");
        assert_eq!(imposed(&events), 0);
        assert!(lapsed(&events, A) || signed);
        assert_eq!(
            w.b.iter().map(|c| owner(&s, *c)).collect::<Vec<_>>(),
            [(A, Some(B)), (B, None), (A, Some(B)), (A, Some(B))]
        );
        for p in [A, B, C] {
            assert_eq!(limited_wars::conquest_points(&s, s.team_of(p)), 0);
        }
        assert!(!front(&s, A, B).impose);
    }
}

/// On the War's last turn the freed city is B's, and only the others are kept and counted.
#[test]
fn a_city_freed_on_the_last_turn_is_not_kept() {
    let w = beaten();
    let (s, _) = turn(&w.s, &[]);
    let (mut s, _) = turn(&s, &[]);
    assert_eq!(front(&s, A, B).ends_turn, Some(s.turn));
    let walk = relief(&mut s, w.b[1]);
    let (s, events) = turn(&s, &[(A, impose(&s, B, &w.b)), (C, walk)]);
    assert!(lapsed(&events, A) && !at_war(&s, A, B) && s.player(B).alive);
    assert_eq!(
        w.b.iter().map(|c| owner(&s, *c)).collect::<Vec<_>>(),
        [(A, None), (B, None), (A, None), (A, None)]
    );
    assert_eq!(limited_wars::conquest_points(&s, s.team_of(A)), 4);
    assert_eq!(limited_wars::conquest_points(&s, s.team_of(C)), 0);
    let at = s.cities[&w.b[1]].pos;
    assert!(s.units_at(at).any(|u| u.owner == C), "the guard stays");
}

/// An ally's guns neither free an occupied city nor destroy it: they stop at its last population.
#[test]
fn an_allys_guns_leave_its_last_population() {
    let mut w = beaten();
    let city = w.b[1];
    let _ = relief(&mut w.s, city);
    let at = w.s.cities[&city].pos;
    let gone: Vec<_> = w.s.units_at(at).map(|u| u.id).collect();
    for u in gone {
        w.s.units.remove(&u);
    }
    w.s.cities.get_mut(&city).unwrap().population = 1;
    let archer = spawn_unit(&mut w.s, C, UnitKind::Archer, at.neighbor(4));
    let shot = Order::RangedAttack {
        unit: archer,
        target: at,
    };
    let (s, _) = turn(&w.s, &[(C, shot)]);
    assert_eq!(s.cities[&city].population, 1);
    assert_eq!(limited_wars::conquest_points(&s, s.team_of(C)), 0);
}

/// An imposed Peace moves no units. Its truce comes first, and after it neither side can start the
/// War again from the other's land, the ceded city's included (#4136).
#[test]
fn after_an_imposed_peace_units_left_inside_hold_up_the_next_war() {
    let mut w = beaten();
    let near = |s: &GameState, c: CityId| s.cities[&c].pos.neighbor(0);
    let (returned, ceded) = (near(&w.s, w.b[0]), near(&w.s, w.b[1]));
    let ours = spawn_unit(&mut w.s, A, UnitKind::Spearman, returned);
    let theirs = spawn_unit(&mut w.s, B, UnitKind::Spearman, ceded);
    // Every soldier is paid, and this one lives through the War's last turn.
    w.s.player_mut(A).gold = 500;
    w.s.player_mut(B).gold = 500;
    w.s.units.get_mut(&theirs).unwrap().hp = 10_000;
    let (mut s, events) = turn(&w.s, &[(A, impose(&w.s, B, &w.b[1..2]))]);
    assert_eq!(imposed(&events), 1);
    let at = |id| s.units.get(&id).map(|u: &crate::state::Unit| u.pos);
    let now = (at(ours), at(theirs));
    assert_eq!(now, (Some(returned), Some(ceded)), "{events:#?}");
    let sides = [(A, B, ours), (B, A, theirs)];
    let until = w.s.turn + 1 + crate::diplomacy::PEACE_TRUCE_TURNS;
    for (me, enemy, name) in [(A, B, "Germany"), (B, A, "Switzerland")] {
        let truce = format!(
            "Peace with {name} holds through turn {}; earliest War: turn {until}",
            until - 1
        );
        assert_eq!(war_refused(&s, me, enemy), Some(truce));
    }
    let teams = pair(s.team_of(A), s.team_of(B));
    let relations = &mut s.diplomacy.as_mut().unwrap().relations;
    let relation = relations.iter_mut().find(|r| (r.a, r.b) == teams).unwrap();
    assert_eq!(relation.guarantee_until, until);
    s.turn = until;
    // The soldiers who held the other cities walked out of them, but not out of B's land.
    s.units.retain(|id, _| *id == ours || *id == theirs);
    for (me, enemy, unit) in sides {
        assert_eq!(war_refused(&s, me, enemy).as_deref(), Some(INSIDE));
        let mut out = s.clone();
        out.units.remove(&unit);
        assert_eq!(war_refused(&out, me, enemy), None);
    }
}

/// Two empires left, A in every city of B, each with an original capital.
fn duel(fought: bool) -> World {
    let mut w = beaten();
    w.s.cities.retain(|_, c| c.founder != C);
    w.s.player_mut(C).alive = false;
    for c in [w.a[0], w.b[0]] {
        w.s.cities.get_mut(&c).unwrap().original_capital = true;
    }
    if fought {
        w.s.fought = [w.s.team_of(A), w.s.team_of(B)].into();
    }
    w
}

/// Occupying every city wins nothing. The Peace that keeps them ends the game that turn: a win for
/// an empire that has fought, a draw for one that never did (#4191).
#[test]
fn occupation_ends_nothing_and_the_imposed_peace_that_ends_the_last_rival_needs_a_fight() {
    for fought in [false, true] {
        let w = duel(fought);
        let team = w.s.team_of(A);
        let (s, _) = turn(&w.s, &[]);
        assert!(!s.finished && s.player(B).alive, "{fought}");
        assert_eq!(crate::scoring::team_vp(&s, team), 0, "{fought}");
        let (s, _) = turn(&s, &[(A, impose(&s, B, &w.b))]);
        assert!(!s.player(B).alive && s.finished, "{fought}");
        assert_eq!(s.winner, fought.then_some(team));
        assert_eq!(s.fought.is_empty(), !fought, "a Peace is no fight");
    }
}

/// The rival lives on without its capital: that is a victory by capitals, for a team that fought.
#[test]
fn a_capital_kept_in_an_imposed_peace_wins_only_for_a_team_that_fought() {
    for fought in [false, true] {
        let w = duel(fought);
        let (s, _) = turn(&w.s, &[(A, impose(&w.s, B, &w.b[..1]))]);
        assert_eq!(owner(&s, w.b[0]), (A, None));
        assert!(s.player(B).alive);
        assert_eq!(
            (s.finished, s.winner),
            (fought, fought.then_some(s.team_of(A)))
        );
    }
}
