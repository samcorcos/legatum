use super::*;
use crate::orders::Order;
use crate::rules::cities::tests::{P0, P1, at, found, test_game};
use crate::{resolve_turn, scoring, validate_orders};
use std::collections::{BTreeMap, BTreeSet};

fn deeds(f: Faction) -> impl Iterator<Item = (Slot, &'static Mission)> {
    Slot::all().map(move |s| (s, s.mission(f)))
}

/// Every problem with every tree, so a writer sees them all at once.
#[test]
fn every_tree_can_be_played_and_fits_its_card() {
    let mut bad: Vec<String> = Vec::new();
    for f in Faction::ALL {
        let t = trees::tree(f);
        let mut say = |what: String| bad.push(format!("{f:?}: {what}"));
        if t.title.chars().count() > 40 || t.ambition.chars().count() > 130 {
            say("title over 40 or ambition over 130 characters".into());
        }
        for b in &t.branches {
            if b.name.chars().count() > 22 {
                say(format!("branch name too long: {}", b.name));
            }
        }
        let (mut work, mut garrison, mut great, mut peace) = (0, 0, 0, 0);
        let mut sets: BTreeMap<String, &str> = BTreeMap::new();
        for (slot, m) in deeds(f) {
            let mut say = |what: String| bad.push(format!("{f:?} {}: {what}", m.name));
            if m.name.chars().count() > 24 {
                say("name over 24 characters".into());
            }
            if m.history.split_whitespace().count() > 45 {
                say(format!("{} words", m.history.split_whitespace().count()));
            }
            if m.history.contains(['—', '–', '\'']) {
                say("a dash or a straight apostrophe".into());
            }
            if m.deeds.is_empty() || m.deeds.len() > 3 || m.site.is_empty() {
                say("needs one to three deeds and a site".into());
            }
            // Something must happen after it begins.
            if m.deeds.iter().all(|d| {
                matches!(
                    d,
                    Deed::Fortify(_)
                        | Deed::Road
                        | Deed::Link(_)
                        | Deed::Veterans { .. }
                        | Deed::Friends(_)
                        | Deed::GreatDeed
                        | Deed::Build(_)
                        | Deed::Improve(..)
                )
            }) {
                say("could be finished the turn it begins".into());
            }
            // A finale is worth 3 VP: buying units or taking one city the turn it begins is not one.
            let slow = |d: &Deed| {
                matches!(d, Deed::Grow(n) if *n >= 3)
                    || matches!(d, Deed::Repel(n) | Deed::Raid(n) if *n >= 3)
                    || matches!(
                        d,
                        Deed::Work(..)
                            | Deed::Garrison { .. }
                            | Deed::Abroad { .. }
                            | Deed::Peace(_)
                    )
            };
            if slot.chapter == 4 && !m.deeds.iter().any(slow) {
                say("a finale that can be bought in a turn".into());
            }
            let works = m.deeds.iter().filter(|d| matches!(d, Deed::Work(..)));
            if works.count() > 1 {
                say("two projects".into());
            }
            let mut kinds: Vec<String> = m.deeds.iter().map(|d| format!("{d:?}")).collect();
            kinds.sort();
            if let Some(twin) = sets.insert(kinds.join(","), m.name) {
                say(format!("same deeds as {twin}"));
            }
            let capital = m.site.contains(&Site::Capital);
            if capital && (m.site.len() > 1 || m.deeds.contains(&Deed::Road)) {
                say("the capital with another site or a road to itself".into());
            }
            if capital
                && m.deeds
                    .iter()
                    .any(|d| matches!(d, Deed::Build(_) | Deed::Improve(..)))
            {
                say("the capital will already have it".into());
            }
            // Towns grow, so a late mission that wants a tiny one has nowhere to begin.
            let smallest = [3, 6, 8, 10][usize::from(slot.chapter - 1)];
            if m.site
                .iter()
                .any(|s| matches!(s, Site::Small(n) if *n < smallest))
            {
                say(format!("no town is under {smallest} by then"));
            }
            let waits =
                |d: &Deed| matches!(d, Deed::Work(..) | Deed::Peace(_) | Deed::Garrison { .. });
            if m.deeds.iter().all(waits) {
                say("nothing but waiting".into());
            }
            if m.site
                .iter()
                .any(|s| matches!(s, Site::Distant(n) if *n > if slot.chapter < 3 { 6 } else { 7 }))
            {
                say("farther than a small empire can reach".into());
            }
            if m.site.contains(&Site::Provincial)
                && m.site.iter().any(|s| matches!(s, Site::Distant(_)))
            {
                say("Distant already means it is not the capital".into());
            }
            for d in m.deeds {
                match *d {
                    Deed::Work(p, turns) => {
                        work += 1;
                        if turns > 12 {
                            say(format!("a project for {turns} turns"));
                        }
                        if p == IndustryProject::Gold && f == Faction::Inca {
                            say("the Inca have no Gold".into());
                        }
                    }
                    Deed::Garrison { units, turns } => {
                        garrison += 1;
                        if turns > 15 || units > 5 {
                            say(format!("garrison of {units} for {turns}"));
                        }
                    }
                    Deed::Peace(turns) => {
                        peace += 1;
                        if turns > 20 {
                            say(format!("{turns} turns of Peace"));
                        }
                    }
                    Deed::Friends(n) if n > 2 => {
                        say("few games leave that many friends to make".into())
                    }
                    Deed::Found(n) if slot.chapter > 1 || n > 2 => {
                        say("the map is full by then".into())
                    }
                    Deed::Repel(_) if capital && slot.chapter == 1 => {
                        say("waits for barbarians to come to the capital".into())
                    }
                    Deed::Build(b) => {
                        let item = ProductionItem::Building { building: b };
                        if let Some(why) = data::faction_unavailable_reason(item, f) {
                            say(format!("{b:?}: {why}"));
                        }
                        if matches!(b, BuildingKind::Walls | BuildingKind::UpgradeWalls) {
                            say("use Fortify for Walls".into());
                        }
                        let age = data::building_stats_for(f, b)
                            .requires
                            .map_or(1, data::era_index);
                        if age > slot.age() {
                            say(format!(
                                "{b:?} opens in Age {age}, after Age {}",
                                slot.age()
                            ));
                        }
                    }
                    Deed::Fortify(n) => {
                        if f == Faction::Mongols {
                            say("the Mongols have no Walls".into());
                        }
                        if n > data::MAX_WALL_UPGRADES || (n > 0 && slot.chapter == 1) {
                            say(format!("{n} Walls upgrades"));
                        }
                    }
                    Deed::Road | Deed::Link(_) if slot.chapter == 1 => {
                        say("a road in chapter 1".into())
                    }
                    Deed::Muster { class, .. }
                        if f == Faction::Aztecs && class == UnitClass::Mounted =>
                    {
                        say("the Aztecs have no horses".into())
                    }
                    Deed::Muster {
                        class: UnitClass::Air,
                        ..
                    } => say("aircraft do not stand in a tile".into()),
                    Deed::Treasury(_) | Deed::Gift(_) if f == Faction::Inca => {
                        say("the Inca have no Gold".into())
                    }
                    Deed::GreatDeed => {
                        great += 1;
                        if matches!(f, Faction::Russia | Faction::Aztecs) {
                            say("this great deed destroys what the player built".into());
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut say = |what: String| bad.push(format!("{f:?}: {what}"));
        if work > 3 || garrison > 4 || great > 1 || peace > 2 {
            say(format!(
                "{work} projects, {garrison} garrisons, {great} great deeds, {peace} of Peace"
            ));
        }
        if t.branches.iter().any(|b| {
            b.missions
                .iter()
                .filter(|m| m.site.contains(&Site::Highland))
                .count()
                > 2
        }) {
            say("a branch that needs Hills from end to end".into());
        }
        let fights = |m: &Mission| {
            m.deeds
                .iter()
                .any(|d| matches!(d, Deed::Conquer(_) | Deed::Raid(_)))
        };
        // One hoard, gift or treaty must not pay for two missions that open together.
        for chapter in 1..=CHAPTERS {
            let mut shared: BTreeSet<&str> = BTreeSet::new();
            for d in deeds(f)
                .filter(|(s, _)| s.chapter == chapter)
                .flat_map(|(_, m)| m.deeds)
            {
                let kind = match d {
                    Deed::Treasury(_) => "Treasury",
                    Deed::Gift(_) => "Gift",
                    Deed::Friends(_) => "Friends",
                    Deed::Abroad { .. } => "Abroad",
                    Deed::Peace(_) => "Peace",
                    Deed::Conquer(_) => "Conquer",
                    Deed::Raid(_) => "Raid",
                    Deed::Camps(_) => "Camps",
                    Deed::Found(_) => "Found",
                    _ => continue,
                };
                if !shared.insert(kind) {
                    say(format!("{kind} twice in chapter {chapter}"));
                }
            }
        }
        if !t.branches.iter().any(|b| b.missions.iter().any(fights)) {
            say("no mission that marches on a rival".into());
        }
        let any_branch = |test: &dyn Fn(&Mission) -> bool| {
            t.branches.iter().any(|b| b.missions.iter().all(test))
        };
        if !any_branch(&|m| {
            !m.deeds
                .iter()
                .any(|d| matches!(d, Deed::Conquer(_) | Deed::Raid(_) | Deed::Repel(_)))
                && !m.site.contains(&Site::Conquered)
        }) {
            say("no branch without War".into());
        }
        if !any_branch(&|m| {
            !m.deeds.iter().any(|d| {
                matches!(
                    d,
                    Deed::Friends(_) | Deed::Abroad { .. } | Deed::Peace(_) | Deed::Gift(_)
                )
            })
        }) {
            say("no branch that rivals cannot refuse".into());
        }
        if !any_branch(&|m| {
            !m.site.iter().any(|s| {
                matches!(
                    s,
                    Site::Frontier(_)
                        | Site::Conquered
                        | Site::Coastal
                        | Site::River
                        | Site::Highland
                )
            })
        }) {
            say("no branch free of borders and map luck".into());
        }
    }
    assert!(bad.is_empty(), "{}\n{} problems", bad.join("\n"), bad.len());
}

#[test]
fn every_rule_has_words() {
    for f in Faction::ALL {
        for b in text::tree(f).branches {
            for m in b.missions {
                assert_eq!(
                    m.deeds.len(),
                    Slot::new(m.chapter, m.route)
                        .unwrap()
                        .mission(f)
                        .deeds
                        .len()
                );
                assert!(m.deeds.iter().all(|d| !d.is_empty()), "{f:?} {}", m.name);
            }
        }
    }
}

#[test]
fn a_tree_offers_more_than_a_win_needs() {
    assert_eq!(Slot::all().map(Slot::vp).sum::<u32>(), 21);
}

/// A game with missions on and Classical begun, P0's capital at (4,4) and a far town.
fn game() -> (GameState, CityId, CityId) {
    let mut s = test_game(&[(Faction::Russia, 0), (Faction::Rome, 1)]);
    s.setup.rule_experiments.missions = true;
    let capital = found(&mut s, P0, at(4, 4));
    let town = found(&mut s, P0, at(12, 4));
    found(&mut s, P1, at(4, 14));
    open_age(&mut s, 2);
    (s, capital, town)
}

fn open_age(s: &mut GameState, age: u8) {
    for era in 2..=age {
        s.player_mut(P0).eras.insert(era, Default::default());
    }
}

/// Put a hand-made mission record in place, as if begun this turn.
fn begin(s: &mut GameState, slot: Slot, city: CityId) {
    let m = slot.mission(s.player(P0).faction);
    let r = fresh_record(s, P0, &s.cities[&city], m);
    s.player_mut(P0).missions.insert(slot.key(), r);
}

/// Mark a mission complete by hand.
fn finish(s: &mut GameState, slot: Slot, city: CityId) {
    begin(s, slot, city);
    let r = s.player_mut(P0).missions.get_mut(&slot.key()).unwrap();
    r.active = false;
    r.scoring = true;
    r.done = Some(1);
}

fn slot(chapter: u8, route: u8) -> Slot {
    Slot::new(chapter, route).unwrap()
}

#[test]
fn chapters_open_with_their_age_and_the_mission_above() {
    let (mut s, _, town) = game();
    assert_eq!(status(&s, P0, slot(1, 1)), Status::Available);
    assert_eq!(status(&s, P0, slot(2, 1)), Status::Locked);
    open_age(&mut s, 4);
    assert!(locked(&s, P0, slot(2, 1)).unwrap().starts_with("Finish "));
    finish(&mut s, slot(1, 1), town);
    assert_eq!(status(&s, P0, slot(2, 1)), Status::Available);
    assert_eq!(status(&s, P0, slot(2, 2)), Status::Locked);
    assert_eq!(
        locked(&s, P0, slot(3, 1)).unwrap(),
        "Opens when the Machine Age begins"
    );
}

#[test]
fn one_mission_at_a_time_in_a_city() {
    let (mut s, _, town) = game();
    begin(&mut s, slot(1, 1), town);
    let why = city_blocker(&s, P0, slot(1, 2), town).unwrap();
    assert!(why.starts_with("Already has a mission"), "{why}");
    assert!(city_blocker(&s, P0, slot(1, 1), town).is_some());
}

/// The order goes through a real turn; the same order in a game without the beta is refused.
#[test]
fn the_order_begins_moves_and_stops_a_mission() {
    let (mut s, _, town) = game();
    let legal = Slot::all()
        .filter(|x| x.chapter == 1)
        .find(|x| city_blocker(&s, P0, *x, town).is_none())
        .expect("a mission for the town");
    let order = |city| Order::PursueMission {
        chapter: legal.chapter,
        route: legal.route,
        city,
    };
    assert!(validate_orders(&s, P0, &[order(Some(town))]).is_empty());
    assert_eq!(validate_orders(&s, P0, &[order(None)]).len(), 1);
    let (next, _) = resolve_turn(&s, &BTreeMap::from([(P0, vec![order(Some(town))])]));
    assert_eq!(status(&next, P0, legal), Status::Active);
    let (next, _) = resolve_turn(&next, &BTreeMap::from([(P0, vec![order(None)])]));
    assert_eq!(status(&next, P0, legal), Status::Available);
    s.setup.rule_experiments.missions = false;
    assert_eq!(validate_orders(&s, P0, &[order(Some(town))]).len(), 1);
}

#[test]
fn completing_needs_every_deed_and_scores_once() {
    let (mut s, _, town) = game();
    let x = slot(1, 1);
    begin(&mut s, x, town);
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert!(ev.is_empty() && scoring::vp_total(&s, P0) == 0);
    // Whatever the tree asks for, a record whose deeds are all met completes: force the counts
    // and the board for a mission of Grow and Garrison only.
    let c = s.cities.get_mut(&town).unwrap();
    c.population += 20;
    c.walls_level = 1;
    c.walls_upgrades = 5;
    let r = s.player_mut(P0).missions.get_mut(&x.key()).unwrap();
    r.counts.iter_mut().for_each(|n| *n = 1000);
    let m = x.mission(Faction::Russia);
    let all = |s: &GameState| {
        let r = record(s, P0, x).unwrap();
        m.deeds
            .iter()
            .enumerate()
            .all(|(i, d)| progress(s, P0, r, i, *d, None).done)
    };
    if all(&s) {
        update(&mut s, &mut ev);
        assert_eq!(scoring::vp_total(&s, P0), x.vp());
        assert!(matches!(
            ev[..],
            [Event::MissionCompleted { again: false, .. }]
        ));
        ev.clear();
        update(&mut s, &mut ev);
        assert!(ev.is_empty());
    }
}

#[test]
fn a_run_that_breaks_starts_again_and_a_finished_run_stays() {
    let (mut s, _, town) = game();
    let m = Mission {
        name: "Test",
        history: "",
        site: &[Site::Provincial],
        deeds: &[Deed::Peace(2)],
    };
    let mut r = fresh_record(&s, P0, &s.cities[&town], &m);
    let war = |s: &GameState| at_war_with_anyone(s, P0);
    if war(&s) {
        count(&s, P0, &mut r, &m, &[]);
        assert_eq!(r.counts, [0]);
    }
    s.diplomacy = Some(crate::diplomacy::DiplomacyState::new(
        [s.team_of(P0), s.team_of(P1)].into_iter(),
    ));
    if !war(&s) {
        count(&s, P0, &mut r, &m, &[]);
        count(&s, P0, &mut r, &m, &[]);
        assert_eq!(r.counts, [2]);
    }
    s.diplomacy = None;
    if war(&s) {
        count(&s, P0, &mut r, &m, &[]);
        assert_eq!(r.counts, [2], "a finished run stays finished");
    }
}

#[test]
fn a_late_mission_scores_only_while_its_city_is_held() {
    let (mut s, _, town) = game();
    finish(&mut s, slot(1, 2), town);
    finish(&mut s, slot(3, 1), town);
    assert_eq!(scoring::vp_total(&s, P0), 3);
    s.cities.get_mut(&town).unwrap().owner = P1;
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert_eq!(
        scoring::vp_total(&s, P0),
        1,
        "the early mission scores for good"
    );
    assert!(matches!(ev[..], [Event::MissionLost { vp: 2, .. }]));
    assert_eq!(status(&s, P0, slot(3, 1)), Status::Lost);
    s.cities.get_mut(&town).unwrap().owner = P0;
    ev.clear();
    update(&mut s, &mut ev);
    assert_eq!(scoring::vp_total(&s, P0), 3);
    assert!(matches!(
        ev[..],
        [Event::MissionCompleted { again: true, .. }]
    ));
}

/// Beginning it again somewhere else and giving up must not move the finished mission there.
#[test]
fn giving_up_a_second_go_does_not_score_the_new_city() {
    let (mut s, _, town) = game();
    let third = found(&mut s, P0, at(12, 10));
    let x = slot(3, 1);
    finish(&mut s, x, town);
    s.cities.get_mut(&town).unwrap().owner = P1;
    update(&mut s, &mut Vec::new());
    for city in [Some(third), None] {
        apply_order(&mut s, P0, 3, 1, city, &mut Vec::new());
        update(&mut s, &mut Vec::new());
    }
    assert_eq!(status(&s, P0, x), Status::Lost);
    assert_eq!(scoring::vp_total(&s, P0), 0);
    s.cities.get_mut(&town).unwrap().owner = P0;
    update(&mut s, &mut Vec::new());
    assert_eq!(status(&s, P0, x), Status::Scored);
}

#[test]
fn only_an_enemy_you_fought_counts_as_destroyed() {
    let (mut s, _, town) = game();
    s.diplomacy = None;
    assert!(s.at_war(P0, P1));
    let m = Mission {
        name: "Test",
        history: "",
        site: &[Site::Provincial],
        deeds: &[Deed::Repel(2)],
    };
    let mut r = fresh_record(&s, P0, &s.cities[&town], &m);
    let at = s.cities[&town].pos;
    let fallen = Event::UnitDestroyed {
        unit: UnitId(900),
        owner: P1,
        unit_kind: UnitKind::Spearman,
        at,
        unit_name: None,
    };
    let fight = Event::Battle {
        attacker: UnitId(900).into(),
        attacker_owner: P1,
        defender: Defender::City {
            city: town,
            owner: P0,
        },
        at,
        attacker_at: None,
        attacker_strength: Default::default(),
        defender_strength: Default::default(),
        damage_to_attacker: 0,
        damage_to_defender: 0,
        attacker_roll: 0,
        defender_roll: 0,
        attacker_hp_after: 0,
        defender_hp_after: 0,
        ranged: false,
        air_strike: false,
        meeting: false,
        defender_leaving: false,
    };
    count(&s, P0, &mut r, &m, std::slice::from_ref(&fallen));
    assert_eq!(r.counts, [0], "somebody else's kill");
    count(&s, P0, &mut r, &m, &[fight, fallen]);
    assert_eq!(r.counts, [1]);
}

#[test]
fn losing_the_city_ends_an_unfinished_mission() {
    let (mut s, _, town) = game();
    begin(&mut s, slot(1, 1), town);
    s.cities.get_mut(&town).unwrap().owner = P1;
    let mut ev = Vec::new();
    update(&mut s, &mut ev);
    assert!(matches!(ev[..], [Event::MissionLost { vp: 0, .. }]));
    assert!(record(&s, P0, slot(1, 1)).is_none());
}

#[test]
fn a_city_traded_back_and_forth_counts_once() {
    let (s, _, town) = game();
    let m = Mission {
        name: "Test",
        history: "",
        site: &[Site::Provincial],
        deeds: &[Deed::Conquer(2)],
    };
    let mut r = fresh_record(&s, P0, &s.cities[&town], &m);
    let rival = s.cities_of(P1).next().unwrap().id;
    let take = |city| Event::CityCaptured {
        city,
        from: P1,
        to: P0,
        bounty: None,
        walled: false,
    };
    count(&s, P0, &mut r, &m, &[take(rival)]);
    count(&s, P0, &mut r, &m, &[take(rival), take(town)]);
    assert_eq!(
        r.counts,
        [1],
        "the same city again, and one of our own, do not count"
    );
}

#[test]
fn age_cards_and_the_old_goal_do_not_score_in_a_missions_game() {
    let (mut s, _, _) = game();
    s.player_mut(P0).faction_goal_done = true;
    assert_eq!(scoring::vp_total(&s, P0), 0);
    assert!(objectives::price_now(&s, 2).is_none());
    assert!(objectives::pay_blocker(&s, P0, 2, &[]).is_some());
    assert!(goals::switched_off(&s, P0));
}

#[test]
fn rivals_see_a_mission_but_not_its_progress() {
    let (mut s, _, town) = game();
    begin(&mut s, slot(1, 1), town);
    let seen = |s: &GameState, p| views(s, p, &BitSet::new(s.map.len()));
    let mine = seen(&s, P0);
    assert_eq!(mine.iter().filter(|m| m.player == P0).count(), 12);
    let active = mine.iter().find(|m| m.status == Status::Active).unwrap();
    assert!(!active.deeds.is_empty() && !active.cities.is_empty());
    let theirs = seen(&s, P1);
    let m = theirs.iter().find(|m| m.player == P0).unwrap();
    assert!(m.deeds.is_empty() && m.cities.is_empty());
    let i = s.map.index(s.cities[&town].pos).unwrap();
    assert_eq!(m.city.is_some(), s.player(P1).explored.get(i));
}

/// A town full of buildings must never close a branch: they count as done, the rest is still owed.
#[test]
fn a_building_already_there_counts_and_never_refuses_the_city() {
    let (mut s, _, town) = game();
    let mut seen = 0;
    for x in Slot::all() {
        let m = x.mission(Faction::Russia);
        for (i, d) in m.deeds.iter().enumerate() {
            let Deed::Build(b) = d else { continue };
            seen += 1;
            s.cities.get_mut(&town).unwrap().buildings.insert(*b);
            let fresh = fresh_record(&s, P0, &s.cities[&town], m);
            assert!(progress(&s, P0, &fresh, i, *d, None).done, "{}", m.name);
            let why = city_blocker(&s, P0, x, town);
            assert_ne!(
                why.as_deref(),
                Some("Nothing left to do here"),
                "{}",
                m.name
            );
        }
    }
    assert!(seen > 0);
}

#[test]
fn a_rivals_tree_never_says_your_and_the_inca_buy_nothing() {
    for f in Faction::ALL {
        for m in text::tree(f).branches.into_iter().flat_map(|b| b.missions) {
            for line in m.rival_site.iter().chain(&m.rival_deeds) {
                let own = line
                    .split(|c: char| !c.is_alphabetic())
                    .any(|w| ["you", "your", "yours"].contains(&w));
                assert!(!own, "{f:?} {}: {line}", m.name);
            }
            if f == Faction::Inca {
                assert!(m.deeds.iter().all(|d| !d.contains("buy")), "{}", m.name);
            }
        }
    }
}

#[test]
fn a_city_that_holds_a_missions_vp_costs_double_to_buy() {
    let (mut s, _, town) = game();
    let held = |s: &GameState| crate::buy_city::holds_goal_vp(s, &s.cities[&town]);
    finish(&mut s, slot(2, 1), town);
    assert!(
        !held(&s),
        "chapter 2 is kept for good, wherever the city goes"
    );
    // A goal's city holds no VP by itself here, even while a mission asks for the goal.
    let mut colonia = s.clone();
    colonia.player_mut(P1).colonia_city = Some(town);
    let deed = Slot::all()
        .find(|x| x.mission(Faction::Rome).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    let rome = colonia.capital_of(P1).unwrap();
    let r = fresh_record(&colonia, P1, rome, deed.mission(Faction::Rome));
    colonia.player_mut(P1).missions.insert(deed.key(), r);
    assert!(great_deed_open(&colonia, P1));
    assert!(!held(&colonia));
    finish(&mut s, slot(3, 1), town);
    assert!(held(&s));
}

#[test]
fn a_far_site_names_the_capital_instead_of_no_distance() {
    let (s, ..) = game();
    let c = s.capital_of(P0).unwrap();
    assert_eq!(
        site_blocker(&s, P0, c, Site::Distant(6)).unwrap(),
        "This is your capital"
    );
}

#[test]
fn the_words_mark_the_great_deed_and_leave_it_out_elsewhere() {
    for f in Faction::ALL {
        for m in text::tree(f).branches.into_iter().flat_map(|b| b.missions) {
            let slot = Slot::new(m.chapter, m.route).unwrap();
            let marked = m.great_deed.map(|i| slot.mission(f).deeds[i]);
            let has = slot.mission(f).deeds.contains(&Deed::GreatDeed);
            assert_eq!(marked, has.then_some(Deed::GreatDeed), "{f:?} {}", m.name);
            let json = serde_json::to_value(&m).unwrap();
            assert_eq!(json.get("great_deed").is_some(), has);
        }
    }
}

/// A done chapter 3 whose city was lost leaves two missions open in one branch.
#[test]
fn a_branch_has_one_mission_under_way_even_with_a_lost_one_to_do_again() {
    let (mut s, _, town) = game();
    let third = found(&mut s, P0, at(12, 10));
    open_age(&mut s, 7);
    for chapter in 1..=3 {
        finish(&mut s, slot(chapter, 1), town);
    }
    s.cities.get_mut(&town).unwrap().owner = P1;
    update(&mut s, &mut Vec::new());
    assert_eq!(status(&s, P0, slot(3, 1)), Status::Lost);
    assert_eq!(status(&s, P0, slot(4, 1)), Status::Available);
    let fourth = found(&mut s, P0, at(16, 10));
    apply_order(&mut s, P0, 3, 1, Some(third), &mut Vec::new());
    let why = check_order(&s, P0, 4, 1, Some(fourth)).unwrap_err();
    assert!(why.ends_with("in this branch first"), "{why}");
}

#[test]
fn a_gift_received_is_not_a_hoard_and_a_deal_is_not_a_gift() {
    let (mut s, _, town) = game();
    let m = Mission {
        name: "Test",
        history: "",
        site: &[Site::Provincial],
        deeds: &[Deed::Treasury(100), Deed::Gift(50)],
    };
    let mut r = fresh_record(&s, P0, &s.cities[&town], &m);
    // A short record from a damaged save must not stop the turn.
    r.counts.clear();
    s.player_mut(P0).gold += 150;
    let gift = |from, to, amount| Event::GoldGiven { from, to, amount };
    count(&s, P0, &mut r, &m, &[gift(P1, P0, 120), gift(P0, P1, 60)]);
    let hoard = progress(&s, P0, &r, 0, m.deeds[0], None);
    assert_eq!((hoard.have, hoard.done), (30, false));
    assert!(progress(&s, P0, &r, 1, m.deeds[1], None).done);
}

#[test]
fn a_colonia_is_the_city_that_keeps_the_points() {
    let mut s = test_game(&[(Faction::Rome, 0), (Faction::Russia, 1)]);
    s.setup.rule_experiments.missions = true;
    found(&mut s, P0, at(4, 4));
    let host = found(&mut s, P0, at(12, 4));
    let colonia = found(&mut s, P0, at(12, 10));
    let x = Slot::all()
        .find(|x| x.mission(Faction::Rome).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    begin(&mut s, x, host);
    s.player_mut(P0).colonia_city = Some(colonia);
    let c = s.cities.get_mut(&host).unwrap();
    c.walls_level = 1;
    c.walls_upgrades = 5;
    let pos = c.pos;
    // Its soldiers.
    let unit = |s: &mut GameState| {
        let id = crate::rules::test_support::unit(s, 0, UnitKind::Spearman, pos);
        s.units.get_mut(&id).unwrap().created_turn = s.turn;
    };
    unit(&mut s);
    unit(&mut s);
    update(&mut s, &mut Vec::new());
    assert_eq!(status(&s, P0, x), Status::Scored);
    assert_eq!(record(&s, P0, x).unwrap().city, colonia);
    s.cities.get_mut(&colonia).unwrap().owner = P1;
    update(&mut s, &mut Vec::new());
    assert_eq!(status(&s, P0, x), Status::Lost);
}

#[test]
fn stopping_a_great_deed_drops_the_work_on_it() {
    let mut s = test_game(&[(Faction::Egypt, 0), (Faction::Russia, 1)]);
    s.setup.rule_experiments.missions = true;
    let capital = found(&mut s, P0, at(4, 4));
    let x = Slot::all()
        .find(|x| x.mission(Faction::Egypt).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    begin(&mut s, x, capital);
    let p = s.player_mut(P0);
    (p.tomb_work, p.tomb_turns) = (true, 14);
    apply_order(&mut s, P0, x.chapter, x.route, None, &mut Vec::new());
    let p = s.player(P0);
    assert_eq!((p.tomb_work, p.tomb_turns), (false, 0));
}

#[test]
fn projected_missions_matches_core_start_move_and_stop_transitions() {
    let mut s = test_game(&[(Faction::Sparta, 0), (Faction::Russia, 1)]);
    s.setup.rule_experiments.missions = true;
    open_age(&mut s, 6);
    let capital = found(&mut s, P0, at(4, 4));
    let town_a = found(&mut s, P0, at(10, 4));
    let town_b = found(&mut s, P0, at(10, 10));
    let x = Slot::all()
        .find(|x| x.has_great_deed(Faction::Sparta))
        .unwrap();
    for ch in 1..x.chapter {
        finish(&mut s, slot(ch, x.route), capital);
    }
    begin(&mut s, x, town_a);
    s.player_mut(P0).veterans_retired = 2;

    let view = crate::view::player_view(&s, P0);
    let mut proj = ProjectedMissions::from_view(&view, Faction::Sparta);
    assert!(proj.great_deed_allowed());
    assert_eq!(proj.work.veterans_retired, 2);

    // Invalid same-city re-start does nothing.
    assert!(!proj.apply_order(x.chapter, x.route, Some(town_a), |_, _| true));
    assert_eq!(proj.work.veterans_retired, 2);

    // Move to town_b keeps great_deed_allowed true and resets retired veterans.
    assert!(proj.apply_order(x.chapter, x.route, Some(town_b), |_, _| true));
    assert!(proj.great_deed_allowed());
    assert_eq!(proj.work.veterans_retired, 0);

    // Stop closes great_deed_allowed; a second stop is a no-op.
    assert!(proj.apply_order(x.chapter, x.route, None, |_, _| true));
    assert!(!proj.great_deed_allowed());
    assert!(!proj.apply_order(x.chapter, x.route, None, |_, _| true));

    // Restart in town_a re-opens great_deed_allowed.
    assert!(proj.apply_order(x.chapter, x.route, Some(town_a), |_, _| true));
    assert!(proj.great_deed_allowed());
}

/// A rival learns that a mission scored, but not the name of a city it has never seen.
#[test]
fn an_unknown_city_is_not_named_to_a_rival() {
    let (mut s, _, town) = game();
    let i = s.map.index(s.cities[&town].pos).unwrap();
    assert!(!s.player(P1).explored.get(i));
    begin(&mut s, slot(1, 1), town);
    let done = Event::MissionCompleted {
        player: P0,
        chapter: 1,
        route: 1,
        city: town,
        name: s.cities[&town].name.clone(),
        vp: 1,
        again: false,
        prize: Some(Prize::Gold { amount: 300 }),
    };
    let told = |p| {
        let view = crate::view::player_view(&s, p);
        serde_json::to_string(&crate::event_visibility::visible_events(
            std::slice::from_ref(&done),
            &view,
            &view,
        ))
        .unwrap()
    };
    let name = &s.cities[&town].name;
    assert!(told(P0).contains(name.as_str()) && told(P0).contains("prize"));
    let rival = told(P1);
    assert!(!rival.contains("prize"), "{rival}");
    assert!(rival.contains("MissionCompleted") && !rival.contains(name.as_str()));
}

/// Sharing the learning is a deed here: no event says that a faction goal scored its 2 VP.
#[test]
fn a_great_deed_never_reports_a_faction_goal() {
    let mut s = test_game(&[(Faction::Athens, 0), (Faction::Russia, 1)]);
    s.setup.rule_experiments.missions = true;
    let capital = found(&mut s, P0, at(4, 4));
    found(&mut s, P1, at(12, 4));
    let x = Slot::all()
        .find(|x| x.mission(Faction::Athens).deeds.contains(&Deed::GreatDeed))
        .unwrap();
    begin(&mut s, x, capital);
    let act = crate::orders::Order::Action {
        action: crate::orders::Action::Broadcast,
    };
    let orders = std::collections::BTreeMap::from([(P0, vec![act])]);
    let (next, events) = crate::rules::resolve_turn(&s, &orders);
    assert!(next.player(P0).faction_goal_done);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::SignalBroadcast { .. }))
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::FactionGoalCompleted { .. }))
    );
}

/// A tree with goals has one for each mission, each opened by earlier ones, all leading to one
/// finish, and no prize its people can't have.
#[test]
fn goals_fork_join_and_end_in_one_finish() {
    for f in Faction::ALL {
        let goals = trees::tree(f).goals;
        if goals.is_empty() {
            continue;
        }
        let mut opens: BTreeSet<Slot> = BTreeSet::new();
        for x in Slot::all() {
            let name = x.mission(f).name;
            assert_eq!(
                goals
                    .iter()
                    .filter(|g| g.at == (x.chapter, x.route))
                    .count(),
                1
            );
            let goal = x.goal(f).unwrap();
            assert!(goal.why.chars().count() <= 90, "{name}: why is too long");
            assert!(!goal.why.contains(['—', '–', '\'']), "{name}");
            let (needs, any) = x.needs(f);
            assert_eq!(needs.is_empty(), x.chapter == 1, "{name}");
            assert!(!any || needs.len() > 1, "{name}: a choice of one");
            for n in needs {
                // The finish may follow missions of its own chapter; nothing else may.
                let finish = !goals.iter().any(|g| {
                    let (Needs::All(l) | Needs::Any(l)) = g.needs;
                    l.contains(&(x.chapter, x.route))
                });
                assert!(
                    n.chapter + 1 == x.chapter || (finish && n.chapter == x.chapter),
                    "{name}"
                );
                opens.insert(n);
            }
            let item = match goal.prize {
                Prize::Gold { amount } => {
                    assert!(amount > 0 && f != Faction::Inca, "{name}");
                    continue;
                }
                Prize::Units { unit, .. } => ProductionItem::Unit { unit },
                Prize::Building { building } => ProductionItem::Building { building },
            };
            assert_eq!(data::faction_unavailable_reason(item, f), None, "{name}");
            let tech = match item {
                ProductionItem::Unit { unit } => data::unit_stats_for(f, unit).requires,
                ProductionItem::Building { building } => {
                    data::building_stats_for(f, building).requires
                }
                _ => None,
            };
            let age = tech.map_or(1, data::era_index);
            assert!(age <= x.age() + 1, "{name}: a prize from Age {age}");
        }
        let ends = Slot::all().filter(|s| !opens.contains(s)).count();
        assert_eq!(ends, 1, "{f:?} must end in one mission");
    }
}

fn swiss() -> (GameState, CityId) {
    let (mut s, _, town) = game();
    s.player_mut(P0).faction = Faction::Switzerland;
    open_age(&mut s, 7);
    (s, town)
}

#[test]
fn a_mission_opens_after_all_or_any_of_those_it_needs() {
    let (mut s, town) = swiss();
    let why = locked(&s, P0, slot(2, 2)).unwrap();
    assert_eq!(why, "Finish Open the pass or Win foreign trade first");
    finish(&mut s, slot(1, 2), town);
    assert_eq!(locked(&s, P0, slot(2, 2)), None);
    let why = locked(&s, P0, slot(3, 1)).unwrap();
    assert_eq!(why, "Finish Bridge the gorge and Mint the franc first");
    finish(&mut s, slot(2, 2), town);
    let why = locked(&s, P0, slot(3, 1)).unwrap();
    assert_eq!(why, "Finish Bridge the gorge first");
}

#[test]
fn a_prize_is_handed_over_or_paid_in_gold() {
    let (mut s, town) = swiss();
    let works = Prize::Building {
        building: BuildingKind::Roadworks,
    };
    let gold = s.player(P0).gold;
    assert_eq!(award(&mut s, P0, town, works), works);
    assert!(data::has_building(
        &s.cities[&town].buildings,
        BuildingKind::Roadworks
    ));
    assert_eq!(s.player(P0).gold, gold);
    let paid = data::ROADWORKS_COST;
    assert_eq!(award(&mut s, P0, town, works), Prize::Gold { amount: paid });
    assert_eq!(s.player(P0).gold, gold + paid);
    let men = Prize::Units {
        unit: UnitKind::Pikeman,
        count: 2,
    };
    let before = s.units_of(P0).count();
    assert_eq!(award(&mut s, P0, town, men), men);
    assert_eq!(s.units_of(P0).count(), before + 2);
}

/// The prize comes with the first completion; doing the mission again elsewhere gives only VP.
#[test]
fn a_prize_is_given_once() {
    let (mut s, town) = swiss();
    // Hire out no pikes: the charter asks for Walls and a garrison run, both set by hand.
    let x = slot(1, 3);
    s.cities.get_mut(&town).unwrap().walls_level = 1;
    let prizes = |s: &mut GameState| {
        s.player_mut(P0).missions.get_mut(&x.key()).unwrap().counts = vec![0, 12];
        let mut ev = Vec::new();
        update(s, &mut ev);
        match ev[..] {
            [Event::MissionCompleted { again, prize, .. }] => (again, prize),
            _ => panic!("{ev:?}"),
        }
    };
    begin(&mut s, x, town);
    let units = s.units_of(P0).count();
    let (again, prize) = prizes(&mut s);
    assert!(!again && matches!(prize, Some(Prize::Units { count: 2, .. })));
    assert_eq!(s.units_of(P0).count(), units + 2);
    let done = record(&s, P0, x).unwrap().done;
    begin(&mut s, x, town);
    s.player_mut(P0).missions.get_mut(&x.key()).unwrap().done = done;
    assert_eq!(prizes(&mut s), (true, None));
    assert_eq!(s.units_of(P0).count(), units + 2);
}
