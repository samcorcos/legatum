//! Technologies get cheaper only from empires joined by an open trade road (#4756).
use crate::diplomacy::RelationState;
use crate::experiments::RuleExperiments;
use crate::roads::TradeRoads;
use crate::rules::test_support::{city, hex, join_by_road, unit, war_game};
use crate::*;
use std::collections::BTreeMap;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);
const TECH: TechId = TechId::Writing;

/// Athens and Rome joined by a road along row 5, with India's city beside it. India isn't joined.
fn world() -> GameState {
    let seats = [
        (Faction::Athens, 0),
        (Faction::Rome, 1),
        (Faction::India, 2),
    ];
    let mut s = war_game(7, 24, 16, &seats);
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = None;
    for r in &mut d.relations {
        r.state = RelationState::Peace;
    }
    city(&mut s, 0, hex(3, 5), 3);
    city(&mut s, 1, hex(19, 5), 3);
    city(&mut s, 2, hex(11, 12), 3);
    roads::connect(&mut s.map, hex(3, 5), &[hex(19, 5)]);
    for p in [P1, P2] {
        s.player_mut(p).techs.insert(TECH);
    }
    s.player_mut(P0).researching = Some(TECH);
    s
}

fn relate(s: &mut GameState, a: PlayerId, b: PlayerId, to: RelationState) {
    let pair = diplomacy::pair(s.team_of(a), s.team_of(b));
    let relations = &mut s.diplomacy.as_mut().unwrap().relations;
    let r = relations.iter_mut().find(|r| (r.a, r.b) == pair).unwrap();
    r.state = to;
}

fn listed() -> i32 {
    data::tech_stats(RuleExperiments::default(), TECH).cost
}

fn option(s: &GameState, p: PlayerId) -> view::TechOption {
    let view = player_view(s, p);
    let found = view.research.catalog.iter().find(|o| o.tech == TECH);
    found.unwrap().clone()
}

/// Percent off, and who gives it, as `p` is shown.
fn shown(s: &GameState, p: PlayerId) -> (i32, Vec<PlayerId>) {
    let o = option(s, p);
    let off = (0..=55)
        .step_by(5)
        .find(|off| listed() * (100 - off) / 100 == o.cost.total);
    (off.expect("a whole percent"), o.cheaper_from)
}

#[test]
fn only_an_empire_joined_by_road_makes_a_technology_cheaper() {
    let mut s = world();
    assert_eq!(shown(&s, P0), (10, vec![P1]));
    // The public count still has everyone who knows it.
    assert_eq!(option(&s, P0).known_by, 2);
    s.map = {
        let mut bare = s.map.clone();
        bare.tiles.iter_mut().for_each(|t| t.road = 0);
        bare
    };
    assert_eq!(shown(&s, P0), (0, vec![]));
    assert_eq!(option(&s, P0).known_by, 2);
    join_by_road(&mut s);
    assert_eq!(shown(&s, P0), (20, vec![P1, P2]));
}

#[test]
fn an_alliance_or_a_team_gives_nothing_without_a_road() {
    let mut s = world();
    relate(&mut s, P0, P2, RelationState::Alliance);
    assert_eq!(shown(&s, P0), (10, vec![P1]));
    s.players[2].team = s.team_of(P0);
    assert_eq!(shown(&s, P0), (10, vec![P1]));
}

#[test]
fn war_and_hostile_units_close_the_road() {
    let mut s = world();
    relate(&mut s, P0, P1, RelationState::War);
    assert_eq!(shown(&s, P0), (0, vec![]));

    // India's land on the way: open at Peace, closed by a War with either end.
    let mut s = world();
    s.map.get_mut(hex(11, 5)).unwrap().owner = Some(P2);
    assert_eq!(shown(&s, P0), (10, vec![P1]));
    relate(&mut s, P1, P2, RelationState::War);
    assert_eq!(shown(&s, P0), (0, vec![]));
    s.map.get_mut(hex(11, 5)).unwrap().owner = None;
    assert_eq!(shown(&s, P0), (10, vec![P1]));
    unit(&mut s, 2, UnitKind::Spearman, hex(11, 5));
    assert_eq!(shown(&s, P0), (0, vec![]));
}

#[test]
fn an_eliminated_or_unmet_empire_gives_nothing() {
    let mut s = world();
    s.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    assert_eq!(shown(&s, P0), (0, vec![]));
    s.diplomacy.as_mut().unwrap().contacts = None;
    s.player_mut(P1).alive = false;
    assert_eq!(shown(&s, P0), (0, vec![]));
    assert_eq!(option(&s, P0).known_by, 1);
}

#[test]
fn an_empire_that_skipped_a_technology_teaches_nobody() {
    let mut s = world();
    s.player_mut(P1).faction = Faction::Egypt;
    let skipped = TechId::BronzeWorking;
    s.player_mut(P1).techs.insert(skipped);
    let roads = TradeRoads::of(&s);
    assert_eq!(roads.joined(P0), [P1]);
    assert!(economy::tech_teachers(&s, &roads, P0, skipped).is_empty());
}

#[test]
fn education_needs_a_road_too() {
    let mut s = world();
    s.player_mut(P0).techs.insert(TechId::Education);
    assert_eq!(shown(&s, P0), (15, vec![P1]));
    // India still knows it, but no road joins it.
    s.player_mut(P1).techs.remove(&TECH);
    assert_eq!(shown(&s, P0), (0, vec![]));
}

/// The AI's view and a player's say the same, and so does each seat's.
#[test]
fn the_ai_reads_the_same_price() {
    let s = world();
    let public = public_view(&s);
    for p in [P0, P1, P2] {
        let ai = player_view_detail(&s, p, &public, ViewDetail::Decisions).research;
        let full = player_view(&s, p).research;
        for (a, f) in ai.catalog.iter().zip(&full.catalog) {
            assert_eq!(
                (a.cost.total, &a.cheaper_from),
                (f.cost.total, &f.cheaper_from)
            );
        }
        assert_eq!(ai.cost, full.cost);
    }
}

/// Whatever happens during the turn, the price is the one the player was shown.
#[test]
fn the_price_shown_is_the_price_charged() {
    let science = |s: &GameState| player_view(s, P0).economy.science_per_turn.total;
    let resolve = |s: &GameState, orders| resolve_turn(s, &orders).0;
    // War declared this turn: the road was open when it began.
    let mut open = world();
    open.player_mut(P0).science_stored = option(&open, P0).cost.total - science(&open);
    let war = Order::DeclareWar {
        against: open.team_of(P1),
        breach: false,
    };
    let after = resolve(&open, BTreeMap::from([(P0, vec![war])]));
    assert!(after.at_war(P0, P1));
    assert!(after.player(P0).techs.contains(&TECH));
    assert_eq!(after.player(P0).science_stored, 0);
    // One Science short of the full price: a unit that leaves the road this turn opens it for the next.
    let mut shut = world();
    relate(&mut shut, P0, P2, RelationState::War);
    let blocker = unit(&mut shut, 2, UnitKind::Spearman, hex(11, 5));
    assert_eq!(option(&shut, P0).cost.total, listed());
    shut.player_mut(P0).science_stored = listed() - science(&shut) - 1;
    let away = Order::MoveUnit {
        unit: blocker,
        to: hex(11, 7),
    };
    let after = resolve(&shut, BTreeMap::from([(P2, vec![away])]));
    assert!(!after.player(P0).techs.contains(&TECH));
    assert_eq!(option(&after, P0).cost.total, listed() * 90 / 100);
}

/// The view an online guest is sent says nothing about roads or rivals through a technology the
/// guest already has or skips: only the public count moves.
#[test]
fn a_known_or_skipped_technology_tells_a_guest_nothing_about_roads() {
    let sent = |s: &GameState| serde_json::to_value(player_view(s, P0).research).unwrap();
    let skipped = TechId::BronzeWorking;
    let mut open = world();
    relate(&mut open, P1, P2, RelationState::War);
    open.player_mut(P0).faction = Faction::Egypt;
    assert!(data::tech_skipped(
        RuleExperiments::default(),
        Faction::Egypt,
        skipped
    ));
    open.player_mut(P1).techs.insert(skipped);
    open.player_mut(P0).techs.remove(&skipped);
    let block = |s: &GameState| {
        let mut shut = s.clone();
        let blocker = unit(&mut shut, 2, UnitKind::Spearman, hex(11, 5));
        assert!(player_view(&shut, P0).units.iter().all(|u| u.id != blocker));
        shut
    };
    // Still to research: the price tells that the road is shut.
    assert_ne!(sent(&open), sent(&block(&open)));

    open.player_mut(P0).techs.insert(TECH);
    let before = sent(&open);
    assert_eq!(before, sent(&block(&open)));
    assert!(!before.to_string().contains("cheaper_from"));
    for tech in [TECH, skipped] {
        let view = player_view(&open, P0);
        let option = view.research.catalog.iter().find(|o| o.tech == tech);
        let option = option.unwrap();
        let price = data::tech_stats(RuleExperiments::default(), tech).cost;
        assert_eq!(option.cost.total, price);
        assert!(option.known_by > 0);
    }
}

/// A road shut by something out of sight changes the price, as it does a deal's deliveries, and
/// nothing else the player sees says why.
#[test]
fn a_hidden_blocker_shows_only_in_the_price() {
    let mut s = world();
    relate(&mut s, P1, P2, RelationState::War);
    let before = player_view(&s, P0);
    unit(&mut s, 2, UnitKind::Spearman, hex(11, 5));
    let after = player_view(&s, P0);
    assert_eq!(shown(&s, P0), (0, vec![]));
    assert_eq!(before.units, after.units);
    assert_eq!(before.tiles, after.tiles);
    // Orders tried out are checked, never priced, so none can move the discount this turn.
    let queue = Order::SetResearchQueue { techs: vec![TECH] };
    assert!(validate_orders(&s, P0, &[queue]).is_empty());
}
