use super::unmet::UNMET_PEOPLE;
use super::{PlayerView, ai_view, player_view};
use crate::diplomacy::RelationState;
use crate::state::GameState;
use crate::{Faction, GameSetup, PlayerId, TeamId, new_game};

const ME: PlayerId = PlayerId(0);
const MET: PlayerId = PlayerId(1);
const UNMET: PlayerId = PlayerId(2);

/// Four empires after one turn: seat 0 has met seat 1 only.
pub(super) fn game(unmet_people: Faction) -> GameState {
    let mut setup = GameSetup::standard(7, [Faction::Athens, Faction::Rome]);
    setup.players.truncate(4);
    setup.players[2].faction = unmet_people;
    setup.players[3].faction = Faction::Egypt;
    for (i, p) in setup.players.iter_mut().enumerate() {
        p.team = TeamId(i as u8);
    }
    let mut s = new_game(&setup);
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = Some(Default::default());
    d.meet(TeamId(0), TeamId(1));
    s
}

/// The public record of `p` in `v`.
fn public(v: &PlayerView, p: PlayerId) -> &super::PlayerPublic {
    v.players.iter().find(|q| q.id == p).unwrap()
}

#[test]
fn a_brain_sees_only_the_vp_of_an_empire_it_has_not_met() {
    let mut a = game(Faction::Sparta);
    a.player_mut(ME).gold = 100;
    a.player_mut(MET).gold = 300;
    a.player_mut(UNMET).gold = 9_000;
    let v = ai_view(&a, ME);
    let hidden = public(&v, UNMET);
    assert!(hidden.unmet);
    assert_eq!(hidden.faction, UNMET_PEOPLE);
    assert_eq!(hidden.gold, 200, "the average of the empires we know");
    assert!(hidden.name.is_empty() && hidden.vp_sources.is_empty());
    assert_eq!(hidden.vp, public(&player_view(&a, ME), UNMET).vp);
    // The met empire is as public as before.
    assert_eq!(public(&v, MET), public(&player_view(&a, ME), MET));
}

#[test]
fn an_unmet_empires_level_is_guessed_from_the_ai_empires_we_know() {
    use crate::AiDifficulty::{Easy, Normal, VeryEasy};
    let level = |me, met, person| {
        let mut s = game(Faction::Sparta);
        for (p, level) in s
            .setup
            .players
            .iter_mut()
            .zip([me, met, VeryEasy, VeryEasy])
        {
            p.difficulty = level;
        }
        for id in [ME, MET] {
            s.player_mut(id).is_human = person;
        }
        s.player_mut(UNMET).is_human = false;
        public(&ai_view(&s, ME), UNMET).difficulty
    };
    // In a game with one level for every AI empire, the guess is right.
    assert_eq!(level(Easy, Easy, false), Easy);
    assert_eq!(level(VeryEasy, VeryEasy, false), VeryEasy);
    assert_eq!(level(VeryEasy, Easy, false), Easy);
    // Nothing known: no handicap is assumed.
    assert_eq!(level(VeryEasy, VeryEasy, true), Normal);
}

/// Seat 2 plays at `level`, and its only unit, a `kind`, stands in its grey city.
pub(super) fn one_unit(level: crate::AiDifficulty, kind: crate::UnitKind) -> GameState {
    let mut s = two_grey_cities(2, 3);
    s.setup.players[2].difficulty = level;
    // The Spearmen in its city would show the level by their strength.
    s.units.retain(|_, u| u.owner != UNMET);
    crate::game::spawn_unit(&mut s, UNMET, kind, crate::Hex::from_offset(28, 5));
    s
}

#[test]
fn a_unit_tells_the_level_of_an_unmet_empire_only_where_its_strength_does() {
    use crate::AiDifficulty::{Easy, Normal, VeryEasy};
    use crate::{Hex, UnitKind};
    let views = |level, kind| brain_views(&one_unit(level, kind));
    for v in views(VeryEasy, UnitKind::Settler) {
        assert!(v.units.iter().any(|u| u.kind == UnitKind::Settler));
    }
    assert_eq!(
        views(VeryEasy, UnitKind::Settler),
        views(Normal, UnitKind::Settler)
    );
    // 5% off 5 strength rounds to nothing.
    assert_eq!(views(Easy, UnitKind::Scout), views(Normal, UnitKind::Scout));
    let handicaps = |level| {
        let [v, _] = views(level, UnitKind::Spearman);
        let spear =
            |u: &&super::UnitView| u.kind == UnitKind::Spearman && u.pos == Hex::from_offset(28, 5);
        v.units.iter().find(spear).unwrap().handicap
    };
    assert_eq!(
        (handicaps(VeryEasy), handicaps(Normal)),
        (20, 0),
        "on its card"
    );
}

/// Barbarians take the cut of the hardest AI empire, which can be one we have not met.
/// One barbarian unit in sight, in a game whose AI empires all play at `level`.
pub(super) fn one_barbarian(level: crate::AiDifficulty, kind: crate::UnitKind) -> GameState {
    let mut s = two_grey_cities(2, 3);
    for p in &mut s.setup.players {
        p.difficulty = level;
    }
    let at = crate::Hex::from_offset(28, 5);
    s.units.retain(|_, u| u.pos != at);
    crate::game::spawn_unit(&mut s, PlayerId::BARBARIAN, kind, at);
    s
}

pub(super) fn barbarian_handicap(v: &PlayerView) -> i32 {
    let unit = v.units.iter().find(|u| u.owner.is_barbarian());
    unit.expect("in sight").handicap
}

#[test]
fn a_barbarian_tells_the_level_of_an_unmet_empire_only_where_its_strength_does() {
    use crate::AiDifficulty::{Easy, Normal, VeryEasy};
    use crate::UnitKind;
    let handicaps =
        |level, kind| brain_views(&one_barbarian(level, kind)).map(|v| barbarian_handicap(&v));
    assert_eq!(handicaps(VeryEasy, UnitKind::Settler), [0, 0]);
    // 5% off 5 strength rounds to nothing.
    assert_eq!(handicaps(Easy, UnitKind::Scout), [0, 0]);
    assert_eq!(
        handicaps(VeryEasy, UnitKind::Spearman),
        [20, 20],
        "on its card"
    );
    assert_eq!(handicaps(Normal, UnitKind::Spearman), [0, 0]);
}

#[test]
fn an_unmet_empire_is_not_the_only_one_with_a_capital_in_an_old_save() {
    let mut s = game(Faction::Sparta);
    assert!(public(&ai_view(&s, ME), UNMET).capital_stands);
    // A save from before original capitals were recorded.
    for c in s.cities.values_mut() {
        c.original_capital = false;
    }
    for v in brain_views(&s) {
        assert!(v.players.iter().all(|p| !p.capital_stands));
    }
}

/// Else a seat that retakes its own capital would think it holds the last one, and so wins.
#[test]
fn an_unmet_empire_keeps_its_capital_when_every_empire_we_know_lost_its_own() {
    let mut s = game(Faction::Sparta);
    // The two empires we know hold each other's capital.
    for c in s.cities.values_mut() {
        c.owner = match c.owner {
            ME => MET,
            MET => ME,
            other => other,
        };
    }
    for v in brain_views(&s) {
        assert!(!public(&v, ME).capital_stands && !public(&v, MET).capital_stands);
        assert!(public(&v, UNMET).capital_stands);
    }
}

#[test]
fn nothing_private_to_an_unmet_empire_changes_the_view() {
    let a = game(Faction::Sparta);
    let mut b = game(Faction::Sparta);
    b.player_mut(UNMET).gold += 777;
    b.player_mut(UNMET).faction = Faction::Mongols;
    b.player_mut(UNMET).name = "Someone".into();
    b.player_mut(UNMET).faction_goal_done = true;
    let d = b.diplomacy.as_mut().unwrap();
    let war = d
        .relations
        .iter_mut()
        .find(|r| r.between(TeamId(2), TeamId(3)))
        .unwrap();
    war.state = RelationState::War;
    war.effective_turn = 7;
    war.war_id = Some(1);
    war.declarers = vec![TeamId(2)];
    assert_ne!(
        player_view(&a, ME),
        player_view(&b, ME),
        "the leak it guards"
    );
    assert_eq!(ai_view(&a, ME), ai_view(&b, ME));
}

/// The view through every door a brain uses.
fn brain_views(s: &GameState) -> [PlayerView; 2] {
    let cached = super::player_view_cached(
        s,
        ME,
        &super::public_view(s),
        super::ViewDetail::Decisions,
        &mut Default::default(),
    );
    [ai_view(s, ME), cached]
}

/// The unmet empire leads the race, so a coalition may form against it.
#[test]
fn a_race_led_by_an_unmet_empire_shows_no_army_alliance_or_landmark() {
    let mut a = game(Faction::Mongols);
    // We have met nobody. A met empire's allies are no secret: declaring War on it forecasts them.
    a.diplomacy.as_mut().unwrap().contacts = Some(Default::default());
    // 4 of 5 VP: near enough to winning for a coalition.
    a.setup.rule_experiments.vp_target = Some(5);
    crate::missions::fixture::score(&mut a, UNMET, 4);
    let mut b = a.clone();

    // Its army.
    let home = b.units.values().find(|u| u.owner == UNMET).unwrap().pos;
    crate::game::spawn_unit(&mut b, UNMET, crate::UnitKind::Spearman, home);
    // An Alliance against it, and that ally's war with it.
    let d = b.diplomacy.as_mut().unwrap();
    for r in &mut d.relations {
        if r.between(TeamId(1), TeamId(3)) {
            r.state = RelationState::Alliance;
            r.security = Some(crate::diplomacy::SecurityTreaty {
                id: 1,
                started_turn: 1,
                protected_until: 9,
                coalition_target: Some(TeamId(2)),
            });
        }
        if r.between(TeamId(2), TeamId(3)) {
            r.state = RelationState::War;
        }
    }
    // A Yam Relay Station of its own, on land we see and don't own.
    let seen = player_view(&a, ME);
    let i = (seen.tiles.iter())
        .position(|t| t.visible && t.owner.is_none())
        .unwrap();
    b.map.tiles[i].landmark = Some(crate::landmarks::Landmark {
        building: crate::BuildingKind::YamRelayStation,
        city: crate::CityId(99),
        of: UNMET,
    });

    let (seen_a, seen_b) = (player_view(&a, ME), player_view(&b, ME));
    let pact = |v: &PlayerView| v.diplomacy.pact.as_ref().unwrap().target_strength;
    assert_ne!(pact(&seen_a), pact(&seen_b), "the army leak it guards");
    let members = |v: &PlayerView| v.diplomacy.coalition.as_ref().map(|c| c.members.clone());
    assert_ne!(members(&seen_a), members(&seen_b), "the Alliance leak");
    assert_ne!(seen_a.tiles, seen_b.tiles, "the landmark leak");
    assert_eq!(brain_views(&a), brain_views(&b));
}

#[test]
fn contact_or_war_reveals_the_empire() {
    let mut s = game(Faction::Sparta);
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    let met = ai_view(&s, ME);
    assert_eq!(public(&met, UNMET), public(&player_view(&s, ME), UNMET));

    let mut s = game(Faction::Sparta);
    let d = s.diplomacy.as_mut().unwrap();
    d.relations
        .iter_mut()
        .find(|r| r.between(TeamId(0), TeamId(2)))
        .unwrap()
        .state = RelationState::War;
    assert_eq!(public(&ai_view(&s, ME), UNMET).faction, Faction::Sparta);
}

/// What taking Constantinople would bring is public, but not to a brain that has not met Byzantium.
#[test]
fn an_unmet_byzantium_has_no_capital_to_take() {
    let mut s = game(Faction::Byzantium);
    assert_eq!(player_view(&s, ME).byzantine_capitals.len(), 1);
    for v in brain_views(&s) {
        assert!(v.byzantine_capitals.is_empty());
    }
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    for v in brain_views(&s) {
        assert_eq!(v.byzantine_capitals.len(), 1);
    }
}

#[test]
fn hiding_twice_changes_nothing() {
    let once = ai_view(&game(Faction::Sparta), ME);
    let mut twice = once.clone();
    super::unmet::hide_unmet(&mut twice);
    assert_eq!(once, twice);
}

pub(super) fn set_state(s: &mut GameState, a: u8, b: u8, state: RelationState) {
    let d = s.diplomacy.as_mut().unwrap();
    let r = (d.relations.iter_mut())
        .find(|r| r.between(TeamId(a), TeamId(b)))
        .unwrap();
    r.state = state;
    if state == RelationState::Alliance {
        r.security = Some(crate::diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 1,
            protected_until: 9,
            coalition_target: None,
        });
    }
}

/// What treaties and wars with the empire we know, seat 1, would bring.
fn forecasts(v: &PlayerView) -> Vec<crate::diplomacy::NewWar> {
    use crate::Order;
    let with_met = |o: &Order| {
        matches!(o, Order::ProposeTreaty { to: TeamId(1), .. })
            || matches!(
                o,
                Order::DeclareWar {
                    against: TeamId(1),
                    ..
                }
            )
    };
    (v.diplomacy.actions.iter())
        .filter(|a| with_met(&a.order))
        .flat_map(|a| a.new_wars.iter().chain(&a.calls).copied())
        .collect()
}

/// The empires at War or allied with a people we know: a forecast says there is one, not which.
#[test]
fn a_treaty_forecast_does_not_say_which_unmet_empire_it_means() {
    for state in [RelationState::War, RelationState::Alliance] {
        for attacker_first in [true, false] {
            let with = |other: u8| {
                let mut s = game(Faction::Sparta);
                s.setup.rule_experiments.vp_target = Some(9);
                // The race table differs by seat, so a wrong seat shows.
                crate::missions::fixture::score(&mut s, PlayerId(3), 2);
                set_state(&mut s, 1, other, state);
                let d = s.diplomacy.as_mut().unwrap();
                let r = (d.relations.iter_mut())
                    .find(|r| r.between(TeamId(1), TeamId(other)))
                    .unwrap();
                r.declarers = vec![TeamId(if attacker_first { other } else { 1 })];
                s
            };
            let (a, b) = (with(2), with(3));
            let (seen_a, seen_b) = (player_view(&a, ME), player_view(&b, ME));
            assert_ne!(forecasts(&seen_a), forecasts(&seen_b), "the leak it guards");
            assert_eq!(brain_views(&a), brain_views(&b));
            assert_eq!(
                forecasts(&brain_views(&a)[0]).len(),
                forecasts(&seen_a).len(),
                "a player sees that an unknown empire would come"
            );
        }
    }
}

/// Seats 2 and 3 are close to winning (4 of 5 VP) and seat 1, the empire we know, fights `enemies`.
pub(super) fn friend_fights_leaders(enemies: &[u8]) -> GameState {
    let mut s = game(Faction::Sparta);
    s.setup.rule_experiments.vp_target = Some(5);
    for seat in [2, 3] {
        crate::missions::fixture::score(&mut s, PlayerId(seat), 4);
    }
    set_state(&mut s, 0, 1, RelationState::Peace);
    for enemy in enemies {
        let d = s.diplomacy.as_mut().unwrap();
        d.meet(TeamId(1), TeamId(*enemy));
        set_state(&mut s, 1, *enemy, RelationState::War);
    }
    s
}

/// An Alliance is free while our friend fights an empire close to winning (#4775). When we have not met that empire,
/// every view says that the Alliance is free, and none says who the enemy is.
#[test]
fn an_unmet_enemy_waives_the_upkeep_without_a_name() {
    let friend = TeamId(1);
    let unnamed = vec![(friend, None)];
    for enemy in [2, 3] {
        let s = friend_fights_leaders(&[enemy]);
        assert_eq!(
            crate::diplomacy::upkeep_waived_by(&s, TeamId(0), friend),
            Some(TeamId(enemy)),
            "the engine charges nothing"
        );
        assert_eq!(player_view(&s, ME).diplomacy.upkeep_waivers, unnamed);
        for v in brain_views(&s) {
            assert_eq!(v.diplomacy.upkeep_waivers, unnamed);
            assert!(v.alliance_upkeep_waived(friend));
            assert!(!v.teams_at_war(friend, TeamId(enemy)));
        }
        let mut over = s.clone();
        set_state(&mut over, 1, enemy, RelationState::Peace);
        for v in brain_views(&over) {
            assert!(v.diplomacy.upkeep_waivers.is_empty());
            assert!(!v.alliance_upkeep_waived(friend), "the War is over");
        }
        let mut behind = s.clone();
        behind.setup.rule_experiments.vp_target = Some(9);
        assert!(behind.teams_at_war(friend, TeamId(enemy)));
        for v in brain_views(&behind) {
            assert!(v.diplomacy.upkeep_waivers.is_empty());
            assert!(
                !v.alliance_upkeep_waived(friend),
                "no longer close to winning"
            );
        }
    }
    let [a, b] = [2, 3].map(|enemy| brain_views(&friend_fights_leaders(&[enemy])));
    let sent = |v: &PlayerView| serde_json::to_string(v).unwrap();
    assert_eq!(a.each_ref().map(sent), b.each_ref().map(sent));
}

/// Where no screen shows us a price, the War that waives it stays unknown: the Inca use no Gold, and no Alliance can be
/// made with an empire we fight. Only seat 2 is close to winning, so the list would say whether our friend fights it.
#[test]
fn an_unmet_enemy_stays_unknown_where_no_price_is_shown() {
    let with = |enemy: u8, inca: bool, relation: RelationState| {
        let mut s = friend_fights_leaders(&[enemy]);
        s.player_mut(PlayerId(3)).missions.clear();
        if inca {
            s.player_mut(ME).faction = Faction::Inca;
        }
        set_state(&mut s, 0, 1, relation);
        s
    };
    for (inca, relation) in [
        (true, RelationState::Peace),
        (true, RelationState::Alliance),
        (false, RelationState::War),
    ] {
        let [a, b] = [2, 3].map(|enemy| with(enemy, inca, relation));
        let waived = |s| crate::diplomacy::upkeep_waived_by(s, TeamId(0), TeamId(1)).is_some();
        assert_eq!((waived(&a), waived(&b)), (true, false));
        for s in [&a, &b] {
            assert!(player_view(s, ME).diplomacy.upkeep_waivers.is_empty());
        }
        assert_eq!(
            brain_views(&a),
            brain_views(&b),
            "Inca {inca}, {relation:?}"
        );
    }
    // The same War is told where the price is.
    let told = with(2, false, RelationState::Peace);
    assert_eq!(ai_view(&told, ME).diplomacy.upkeep_waivers.len(), 1);
}

/// A view from before #4775 named the enemy, met or not.
#[test]
fn an_older_view_that_names_an_unmet_enemy_is_cleaned() {
    let mut v = player_view(&friend_fights_leaders(&[2]), ME);
    v.diplomacy.upkeep_waivers = serde_json::from_str("[[1,2]]").unwrap();
    super::unmet::hide_unmet(&mut v);
    assert!(v.diplomacy.upkeep_waivers.is_empty());
}

/// A known enemy is named as before, whichever seat an unknown one beside it has.
#[test]
fn a_known_enemy_that_waives_the_upkeep_is_named() {
    for known in [2, 3] {
        for enemies in [vec![known], vec![2, 3]] {
            let mut s = friend_fights_leaders(&enemies);
            s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(known));
            for v in brain_views(&s) {
                let named = vec![(TeamId(1), Some(TeamId(known)))];
                assert_eq!(v.diplomacy.upkeep_waivers, named, "{enemies:?}");
                assert!(v.alliance_upkeep_waived(TeamId(1)));
            }
        }
    }
}

/// With one unknown empire left, a player can work out which it is.
#[test]
fn the_last_unmet_empire_is_named_in_a_forecast() {
    let mut s = game(Faction::Sparta);
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(3));
    set_state(&mut s, 1, 2, RelationState::Alliance);
    let seen = forecasts(&player_view(&s, ME));
    assert!(!seen.is_empty());
    assert_eq!(forecasts(&ai_view(&s, ME)), seen);
}

#[test]
fn a_brain_reads_only_the_announced_conquests_of_an_unmet_empire() {
    let with = |vp: u32, conquests: &[(u32, i32)]| {
        let mut s = game(Faction::Sparta);
        s.turn = 40;
        s.setup.rule_experiments.vp_target = Some(5);
        if vp > 0 {
            crate::missions::fixture::score(&mut s, UNMET, vp);
        }
        let d = s.diplomacy.as_mut().unwrap();
        for &(turn, points) in conquests {
            d.limited
                .conquests
                .push(crate::limited_wars::Conquest::plain(
                    TeamId(2),
                    turn,
                    points,
                ));
        }
        s
    };
    // Near victory it is the target whatever it conquered, and nothing announces the point.
    let (none, one) = (with(4, &[]), with(4, &[(39, 400)]));
    assert_ne!(player_view(&none, ME), player_view(&one, ME));
    assert_eq!(brain_views(&none), brain_views(&one));
    // An announced conqueror shows its points, not when they are forgotten.
    let (old, new) = (with(0, &[(21, 1200)]), with(0, &[(39, 1200)]));
    assert_ne!(player_view(&old, ME), player_view(&new, ME));
    assert_eq!(brain_views(&old), brain_views(&new));
    let pact = brain_views(&new)[0].diplomacy.pact.clone().unwrap();
    assert_eq!((pact.target, pact.conquest), (TeamId(2), Some(1200)));
}

/// Seat 1 is in a coalition against seat 2, whose first city is `x` columns along.
pub(super) fn coalition(x: i32, members: &[u8], launched: Option<u32>) -> GameState {
    use crate::{Hex, UnitKind};
    let mut setup = GameSetup::all_ai(7);
    setup.players.truncate(5);
    setup.rule_experiments.vp_target = Some(6);
    let map = crate::state::Map::new(60, 12, crate::Terrain::Grassland);
    let mut s = crate::game::blank_game(&setup, map);
    for (owner, x) in [(0, 2), (1, 20), (2, x), (3, 50), (4, 56)] {
        let at = Hex::from_offset(x, 5);
        let unit = crate::game::spawn_unit(&mut s, PlayerId(owner), UnitKind::Settler, at);
        crate::rules::cities::found_city(&mut s, unit, &mut Vec::new()).unwrap();
        crate::game::spawn_unit(&mut s, PlayerId(owner), UnitKind::Spearman, at);
    }
    crate::missions::fixture::score(&mut s, UNMET, 5);
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = Some(Default::default());
    d.meet(TeamId(0), TeamId(1));
    d.pact = Some(crate::diplomacy::pact::CoalitionPact {
        target: TeamId(2),
        members: members.iter().map(|t| (TeamId(*t), 1)).collect(),
        formed_turn: 1,
        launched,
    });
    s
}

#[test]
fn a_launched_coalition_does_not_say_how_far_away_an_unmet_target_is() {
    let (near, far) = (coalition(28, &[1], Some(1)), coalition(35, &[1], Some(1)));
    let strength = |s: &GameState| player_view(s, ME).diplomacy.pact.as_ref().unwrap().strength;
    assert_ne!(strength(&near), strength(&far), "the leak it guards");
    assert_eq!(
        brain_views(&near).map(|v| v.diplomacy.pact.clone()),
        brain_views(&far).map(|v| v.diplomacy.pact.clone())
    );
}

#[test]
fn a_coalition_does_not_say_which_unmet_empire_joined() {
    let pact = |member: u8| {
        let s = coalition(28, &[1, member], Some(1));
        let seen = player_view(&s, ME).diplomacy.pact.clone().unwrap();
        assert!(seen.members.contains(&TeamId(member)), "the leak it guards");
        brain_views(&s).map(|v| v.diplomacy.pact.clone().unwrap())
    };
    assert_eq!(pact(3), pact(4));
    assert_eq!(pact(4)[0].members.len(), 2);
}

#[test]
fn a_forming_pact_counts_only_members_we_have_met() {
    let mut s = coalition(46, &[3, 4], None);
    let d = s.diplomacy.as_mut().unwrap();
    d.meet(TeamId(0), TeamId(2));
    d.meet(TeamId(0), TeamId(3));
    let full = player_view(&s, ME).diplomacy.pact.clone().unwrap();
    let known = full.parts.iter().find(|p| p.team == TeamId(3)).unwrap();
    assert!(known.points > 0 && full.strength > known.points);
    for v in brain_views(&s) {
        let pact = v.diplomacy.pact.as_ref().unwrap();
        assert_eq!(pact.strength, known.points);
        assert_eq!(pact.target_strength, full.target_strength);
        assert!(pact.parts.is_empty());
    }
}

#[test]
fn a_forming_pact_estimates_an_unmet_leader_like_any_other_unmet_army() {
    let mut s = coalition(28, &[1], None);
    s.units.retain(|_, u| u.owner != UNMET);
    let full = player_view(&s, ME).diplomacy.pact.clone().unwrap();
    for v in brain_views(&s) {
        let pact = v.diplomacy.pact.as_ref().unwrap();
        assert_ne!(pact.target_strength, full.target_strength);
        assert_eq!(pact.target_strength, public(&v, UNMET).army);
        assert_eq!(pact.strength, full.strength);
        assert!(pact.parts.is_empty());
    }
}

#[test]
fn a_forming_pact_keeps_its_figures_when_we_know_every_team_in_it() {
    let mut s = coalition(28, &[0, 1], None);
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    let full = player_view(&s, ME).diplomacy.pact.clone().unwrap();
    for v in brain_views(&s) {
        assert_eq!(v.diplomacy.pact.as_ref(), Some(&full));
    }
}

/// Two unmet empires no screen can tell apart, seats 2 and 3, change places in everything that ties one of them to
/// the empire we know. Nothing a brain reads may change.
#[test]
fn swapping_two_unmet_empires_changes_nothing() {
    use RelationState::{Alliance, Peace, War};
    let with = |ours: RelationState, theirs: &str, vp: u32, other: u8| {
        let mut s = game(Faction::Sparta);
        s.turn = 40;
        s.setup.rule_experiments.vp_target = Some(8);
        for seat in [2, 3] {
            if vp > 0 {
                crate::missions::fixture::score(&mut s, PlayerId(seat), vp);
            }
        }
        set_state(&mut s, 0, 1, ours);
        let (one, x) = (TeamId(1), TeamId(other));
        match theirs {
            "war" => set_state(&mut s, 1, other, War),
            "alliance" => set_state(&mut s, 1, other, Alliance),
            _ => {}
        }
        let d = s.diplomacy.as_mut().unwrap();
        d.meet(one, x);
        let r = (d.relations.iter_mut())
            .find(|r| r.between(one, x))
            .unwrap();
        match theirs {
            "war" => {
                r.declarers = vec![one];
                if ours == Alliance {
                    d.calls.push(crate::diplomacy::WarCall {
                        id: crate::diplomacy::ProposalId(900),
                        team: TeamId(0),
                        ally: one,
                        target: x,
                        created_turn: 40,
                        respond_by: 45,
                        alliance_version: 0,
                        war_version: 0,
                    });
                }
            }
            "truce" => r.guarantee_until = 60,
            "borders" => {
                d.open_borders.insert((one, x));
            }
            "betrayal" => d.betrayals.push(crate::diplomacy::Betrayal {
                by: one,
                against: x,
                turn: 35,
                until: 60,
            }),
            _ => {}
        }
        s
    };
    for ours in [Peace, War, Alliance] {
        for theirs in ["war", "alliance", "truce", "borders", "betrayal"] {
            // 6 of 8 is close to winning. Then seat 2 is the coalition's target in both games, and whether we may
            // declare War on it is on screen.
            for vp in [0, 6] {
                let [mut a, mut b] = [2, 3].map(|x| brain_views(&with(ours, theirs, vp, x)));
                if vp > 0 {
                    for v in a.iter_mut().chain(&mut b) {
                        let d = &mut *v.diplomacy;
                        assert_eq!(d.pact.as_ref().unwrap().target, TeamId(2));
                        d.pact.as_mut().unwrap().join_blocked = None;
                        d.actions.retain(|a| {
                            !matches!(
                                a.order,
                                crate::Order::DeclareWar {
                                    against: TeamId(2),
                                    ..
                                }
                            )
                        });
                    }
                }
                for (a, b) in a.iter().zip(&b) {
                    let case = format!("{ours:?} with us, {theirs}, {vp} VP");
                    assert_eq!(a.diplomacy, b.diplomacy, "{case}");
                    assert_eq!(a, b, "{case}");
                }
            }
        }
    }
}

#[test]
fn an_unmet_empire_can_be_attacked_only_as_the_coalition_target() {
    use crate::Order;
    let open = |s: &GameState| {
        (ai_view(s, ME).diplomacy.actions.iter())
            .filter(|a| a.blocked_reason.is_none())
            .filter_map(|a| match a.order {
                Order::DeclareWar { against, .. } => Some(against),
                _ => None,
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    let mut s = game(Faction::Sparta);
    assert_eq!(open(&s), [TeamId(1)].into());
    s.setup.rule_experiments.vp_target = Some(5);
    crate::missions::fixture::score(&mut s, UNMET, 4);
    assert_eq!(open(&s), [TeamId(1), TeamId(2)].into());
}

/// `coalition` without the coalition, with our Scout in sight of the first city of `seen`.
pub(super) fn in_sight_of(seen: PlayerId) -> GameState {
    let mut s = coalition(28, &[], None);
    s.diplomacy.as_mut().unwrap().pact = None;
    let pos = s.cities.values().find(|c| c.owner == seen).unwrap().pos;
    let beside = pos.neighbors()[0];
    crate::game::spawn_unit(&mut s, ME, crate::UnitKind::Scout, beside);
    crate::visibility::update_explored(&mut s);
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = Some(Default::default());
    d.meet(TeamId(0), TeamId(1));
    s
}

/// Seat 1's city in sight, founded by and taken from seat `x`, which was also the first into an era.
pub(super) fn taken_from(x: u8) -> GameState {
    let mut s = in_sight_of(MET);
    let x = PlayerId(x);
    let c = (s.cities.values_mut()).find(|c| c.owner == MET).unwrap();
    c.founder = x;
    c.occupied_from = Some(x);
    set_state(&mut s, 1, x.0, RelationState::War);
    s.era_firsts.insert(1, x);
    s
}

#[test]
fn the_past_of_a_city_does_not_say_which_unmet_empire_it_was() {
    let (a, b) = (taken_from(3), taken_from(4));
    let past = |v: &PlayerView| {
        let c = v.cities.iter().find(|c| c.owner == MET).unwrap();
        let lock = (v.units.iter()).find_map(|u| u.occupation_lock);
        (
            c.founder,
            c.occupied_from,
            lock,
            v.research.era_firsts.clone(),
        )
    };
    let (seen_a, seen_b) = (past(&player_view(&a, ME)), past(&player_view(&b, ME)));
    assert_ne!(seen_a.0, seen_b.0, "the founder");
    assert_ne!(seen_a.1, seen_b.1, "the owner it was taken from");
    assert_ne!(
        seen_a.2, seen_b.2,
        "the enemy its garrison is locked against"
    );
    assert_ne!(seen_a.3, seen_b.3, "the first into an era");
    for (a, b) in brain_views(&a).iter().zip(&brain_views(&b)) {
        assert_eq!(past(a), past(b));
        assert!(
            past(a).0.is_some_and(|p| p != MET),
            "someone else founded it"
        );
        assert_eq!(a.cities, b.cities);
        assert_eq!(a, b);
    }
}

#[test]
fn a_byzantine_brain_gets_no_price_for_the_city_of_an_unmet_empire() {
    let mut s = in_sight_of(UNMET);
    s.player_mut(ME).faction = Faction::Byzantium;
    let quotes = |v: &PlayerView| {
        let city = v.cities.iter().find(|c| c.owner == UNMET).unwrap().id;
        let own = v
            .city_buys
            .iter()
            .filter(|b| b.city == city && b.buyer == ME);
        own.cloned().collect::<Vec<_>>()
    };
    let mut renamed = s.clone();
    renamed.player_mut(UNMET).name = "Someone".into();
    let raw = quotes(&player_view(&s, ME));
    assert_eq!(raw.len(), 1);
    assert_ne!(
        raw,
        quotes(&player_view(&renamed, ME)),
        "the name it guards"
    );
    assert_eq!(brain_views(&s), brain_views(&renamed));
    assert!(brain_views(&s).iter().all(|v| quotes(v).is_empty()));
    // Met empires' prices stay.
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    assert!(brain_views(&s).iter().all(|v| quotes(v).len() == 1));
}

/// Two unmet empires' cities at x = 28 and 35, explored without contact: `west` and `east` own them. An ally's
/// scouts see both. Whoever holds which, seat 2 has 5 VP and seat 3 has 2.
pub(super) fn two_grey_cities(west: u8, east: u8) -> GameState {
    use crate::{Hex, UnitKind};
    let mut setup = GameSetup::all_ai(7);
    setup.players.truncate(5);
    setup.players[2].faction = Faction::Athens;
    setup.players[3].faction = Faction::Athens;
    let map = crate::state::Map::new(60, 12, crate::Terrain::Grassland);
    let mut s = crate::game::blank_game(&setup, map);
    for (owner, x) in [(0, 2), (1, 20), (west, 28), (east, 35), (4, 56)] {
        let at = Hex::from_offset(x, 5);
        let settler = crate::game::spawn_unit(&mut s, PlayerId(owner), UnitKind::Settler, at);
        crate::rules::cities::found_city(&mut s, settler, &mut Vec::new()).unwrap();
        crate::game::spawn_unit(&mut s, PlayerId(owner), UnitKind::Spearman, at);
    }
    for x in [28, 35] {
        let at = Hex::from_offset(x, 7);
        crate::game::spawn_unit(&mut s, MET, UnitKind::Scout, at);
        crate::visibility::reveal_map(&mut s, ME, Hex::from_offset(x, 5), 3);
    }
    set_state(&mut s, 0, 1, RelationState::Alliance);
    crate::visibility::update_explored(&mut s);
    // A Great Work of the western empire on its own land, a unit of its we lost sight of, its aircraft, and a
    // city it founded that the empire we know holds.
    let at = Hex::from_offset(28, 5);
    let (home, city) = (s.map.index(at).unwrap(), s.city_at(at).unwrap().id);
    s.map.tiles[home].landmark = Some(crate::landmarks::Landmark {
        building: crate::BuildingKind::GreatLibrary,
        city,
        of: PlayerId(west),
    });
    let turn = s.turn;
    (s.player_mut(ME).observed_threats).push(crate::state::ThreatObservation {
        unit: crate::UnitId(900),
        owner: PlayerId(west),
        kind: UnitKind::Archer,
        pos: Hex::from_offset(12, 5),
        seen_turn: turn,
    });
    let contact = crate::state::AirContact {
        owner: PlayerId(east),
        kind: None,
        turn,
        city: None,
    };
    s.air_contacts.insert(ME, vec![contact]);
    (s.cities.values_mut().find(|c| c.owner == MET).unwrap()).founder = PlayerId(west);
    crate::missions::fixture::score(&mut s, PlayerId(2), 5);
    crate::missions::fixture::score(&mut s, PlayerId(3), 2);
    let d = s.diplomacy.as_mut().unwrap();
    d.contacts = Some(Default::default());
    d.meet(TeamId(0), TeamId(1));
    s
}

/// The owners of what a view shows of the western and eastern empire.
fn owners(v: &PlayerView) -> [Vec<PlayerId>; 2] {
    let of = |x: i32| {
        let at = crate::Hex::from_offset(x, 5);
        let city = v.cities.iter().find(|c| c.pos == at).unwrap().owner;
        let tile = v.tiles[(5 * v.width + x) as usize].owner.unwrap();
        let unit = v.units.iter().find(|u| u.pos == at && u.owner != ME);
        vec![city, tile, unit.unwrap().owner]
    };
    let (mut west, mut east) = (of(28), of(35));
    west.push(
        v.tiles[(5 * v.width + 28) as usize]
            .landmark
            .as_ref()
            .unwrap()
            .of,
    );
    west.push(
        v.observed_threats
            .iter()
            .find(|t| t.unit.0 == 900)
            .unwrap()
            .owner,
    );
    east.push(v.air_contacts[0].owner);
    [west, east]
}

/// The screens draw both cities grey and list the VP of two unknown empires. They never say which is whose.
#[test]
fn the_map_does_not_say_which_unmet_empire_holds_a_city() {
    let (a, b) = (two_grey_cities(2, 3), two_grey_cities(3, 2));
    let (two, three) = (PlayerId(2), PlayerId(3));
    let raw = player_view(&a, ME);
    assert_eq!(owners(&raw), [vec![two; 5], vec![three; 4]]);
    assert_eq!(
        owners(&player_view(&b, ME)),
        [vec![three; 5], vec![two; 4]],
        "the leak it guards"
    );
    assert_eq!([public(&raw, two).vp, public(&raw, three).vp], [5, 2]);
    for (a, b) in brain_views(&a).iter().zip(&brain_views(&b)) {
        assert_eq!(owners(a), owners(b));
        assert_eq!(a.cities, b.cities);
        assert!(a == b, "something else tells them apart");
        // One empire's land, city and units stay one empire's, and the two stay apart.
        let [west, east] = owners(a);
        assert!(west.iter().all(|p| *p == west[0]) && east.iter().all(|p| *p == east[0]));
        assert_ne!(west[0], east[0]);
        assert_eq!([public(a, two).vp, public(a, three).vp], [5, 2]);
        let mut again = a.clone();
        super::unmet::hide_unmet(&mut again);
        assert!(*a == again, "hiding twice changed something");
    }
    // Contact gives each its own seat back.
    for mut s in [a, b] {
        s.diplomacy
            .as_mut()
            .unwrap()
            .meet_all(&[TeamId(0), TeamId(2), TeamId(3)]);
        let real = owners(&player_view(&s, ME));
        assert!(brain_views(&s).iter().all(|v| owners(v) == real));
    }
}

#[test]
fn the_free_technology_does_not_mark_an_unmet_athenian_city() {
    let mut s = two_grey_cities(2, 3);
    let extra = (crate::TechId::ALL.into_iter()).find(|t| !s.player(ME).techs.contains(t));
    s.player_mut(UNMET).techs.insert(extra.unwrap());
    let marked = |v: &PlayerView| v.cities.iter().filter(|c| c.greece_captive_tech).count();
    assert_eq!(marked(&player_view(&s, ME)), 1, "the leak it guards");
    assert!(brain_views(&s).iter().all(|v| marked(v) == 0));
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    assert!(brain_views(&s).iter().all(|v| marked(v) == 1));
}

#[test]
fn a_city_does_not_say_it_is_the_only_one_of_an_unmet_empire() {
    let mut s = two_grey_cities(2, 3);
    let marked = |v: &PlayerView| {
        let only = v.cities.iter().filter(|c| c.last_city);
        only.filter(|c| c.pos.to_offset().0 >= 28).count()
    };
    assert_eq!(marked(&player_view(&s, ME)), 2, "the leak it guards");
    assert!(brain_views(&s).iter().all(|v| marked(v) == 0));
    s.diplomacy.as_mut().unwrap().meet(TeamId(0), TeamId(2));
    assert!(brain_views(&s).iter().all(|v| marked(v) == 1));
}

#[test]
fn a_shared_learning_does_not_say_which_unmet_empire_sent_it() {
    let with = |x: u8| {
        let mut s = game(Faction::Sparta);
        let p = s.player_mut(ME);
        (p.free_techs_pending, p.free_techs_from) = (2, Some(PlayerId(x)));
        s
    };
    let from = |v: &PlayerView| v.actions.free_techs.as_ref().unwrap().from;
    let (a, b) = (with(2), with(3));
    assert_ne!(from(&player_view(&a, ME)), from(&player_view(&b, ME)));
    assert_eq!(brain_views(&a), brain_views(&b));
    // An empire we know is still named.
    assert!((brain_views(&with(1)).iter()).all(|v| from(v) == Some(MET)));
}

/// Our Alliance with seat 1 names seat `x` as the largest empire when it was signed.
pub(super) fn feared(x: u8) -> GameState {
    let mut s = game(Faction::Sparta);
    s.setup.rule_experiments.expansion_coalitions = true;
    set_state(&mut s, 0, 1, RelationState::Alliance);
    let d = s.diplomacy.as_mut().unwrap();
    let ours = (d.relations.iter_mut()).find(|r| r.between(TeamId(0), TeamId(1)));
    ours.unwrap().security = Some(crate::diplomacy::SecurityTreaty {
        id: 1,
        started_turn: 1,
        protected_until: 11,
        coalition_target: Some(TeamId(x)),
    });
    s
}

#[test]
fn an_alliance_does_not_say_which_unmet_empire_had_the_most_cities() {
    let (a, b) = (feared(2), feared(3));
    assert_ne!(player_view(&a, ME), player_view(&b, ME));
    assert_eq!(brain_views(&a), brain_views(&b));
}

/// We bought or were ceded a city that an empire we never met founded, so no capture of ours is on record.
#[test]
fn a_city_we_own_does_not_say_which_unmet_empire_founded_it() {
    let with = |x: u8| {
        let mut s = game(Faction::Sparta);
        let c = s.cities.values_mut().find(|c| c.owner == ME).unwrap();
        (c.founder, c.original_capital) = (PlayerId(x), false);
        s
    };
    let past = |v: &PlayerView| {
        let c = v.cities.iter().find(|c| c.owner == ME).unwrap();
        (c.founder, c.detail.as_ref().unwrap().former_owner)
    };
    let (a, b) = (with(2), with(3));
    assert_eq!(past(&player_view(&a, ME)).1, Some(PlayerId(2)));
    assert_eq!(past(&player_view(&b, ME)).1, Some(PlayerId(3)));
    assert_eq!(brain_views(&a), brain_views(&b));
    // It is still a city somebody else founded.
    assert!((brain_views(&a).iter()).all(|v| past(v).1.is_some_and(|p| p != ME && p != MET)));
}

/// Two unmet empires known only from an air battle an ally saw: one struck, one intercepted with a Fighter.
#[test]
fn two_air_reports_of_one_turn_do_not_say_whose_they_are() {
    let with = |striker: u8, fighter: u8| {
        let mut s = coalition(28, &[], None);
        s.diplomacy.as_mut().unwrap().pact = None;
        let report = |owner: u8, kind| crate::state::AirContact {
            owner: PlayerId(owner),
            kind,
            turn: 1,
            city: None,
        };
        let seen = vec![
            report(striker, None),
            report(fighter, Some(crate::UnitKind::Fighter)),
        ];
        s.air_contacts.insert(ME, seen);
        s
    };
    let (a, b) = (with(2, 3), with(3, 2));
    let owners = |v: &PlayerView| v.air_contacts.iter().map(|c| c.owner.0).collect::<Vec<_>>();
    let raw = player_view(&a, ME);
    assert_ne!(public(&raw, PlayerId(2)).vp, public(&raw, PlayerId(3)).vp);
    assert_eq!(owners(&raw), [2, 3]);
    assert_eq!(owners(&player_view(&b, ME)), [3, 2], "the leak it guards");
    for (a, b) in brain_views(&a).iter().zip(&brain_views(&b)) {
        assert_eq!(owners(a), owners(b));
        assert!(a == b, "something else tells them apart");
        let mut again = a.clone();
        super::unmet::hide_unmet(&mut again);
        assert!(*a == again, "hiding twice changed something");
    }
    for (mut s, real) in [(a, [2, 3]), (b, [3, 2])] {
        s.diplomacy
            .as_mut()
            .unwrap()
            .meet_all(&[TeamId(0), TeamId(2), TeamId(3)]);
        assert!(brain_views(&s).iter().all(|v| owners(v) == real));
    }
}

/// Out of sight a screen shows a city's Walls and their level only. Its strength and Walls bar hold its owner's era
/// and the Walls of Constantinople.
#[test]
fn a_fogged_city_does_not_show_the_era_or_special_walls_of_an_unmet_empire() {
    // The two cities, with nobody of ours or our ally's in sight of them.
    let fogged = || {
        let mut s = two_grey_cities(2, 3);
        s.units.retain(|_, u| u.kind != crate::UnitKind::Scout);
        crate::visibility::update_explored(&mut s);
        s
    };
    let ahead = |seat: u8| {
        let mut s = fogged();
        let classical = (crate::TechId::ALL.into_iter())
            .filter(|t| crate::eras::era_of_tech(*t) <= 1)
            .collect::<Vec<_>>();
        s.player_mut(PlayerId(seat)).techs.extend(classical);
        s
    };
    let walled = |special: bool| {
        let mut s = fogged();
        let city = s.cities.values_mut().find(|c| c.owner == UNMET).unwrap();
        city.buildings.insert(crate::BuildingKind::Walls);
        if special {
            city.buildings
                .insert(crate::BuildingKind::WallsOfConstantinople);
        }
        s
    };
    let front = |v: &PlayerView| {
        let of = v.cities.iter().filter(|c| c.owner != ME && c.owner != MET);
        of.map(|c| (c.visible, c.strength, c.walls_hp, c.walls_max_hp))
            .collect::<Vec<_>>()
    };
    for (mut a, mut b) in [(ahead(2), ahead(3)), (walled(false), walled(true))] {
        let raw = front(&player_view(&a, ME));
        assert!(raw.iter().all(|(visible, ..)| !visible));
        assert_ne!(raw, front(&player_view(&b, ME)), "the leak it guards");
        for (a, b) in brain_views(&a).iter().zip(&brain_views(&b)) {
            assert_eq!(front(a), front(b));
            assert!(a == b, "something else tells them apart");
            let mut again = a.clone();
            super::unmet::hide_unmet(&mut again);
            assert!(*a == again, "hiding twice changed something");
        }
        // In sight, the numbers are on screen.
        for s in [&mut a, &mut b] {
            for x in [28, 35] {
                let at = crate::Hex::from_offset(x, 7);
                crate::game::spawn_unit(s, MET, crate::UnitKind::Scout, at);
            }
            let real = front(&player_view(s, ME));
            assert!(real.iter().all(|(visible, ..)| *visible));
            assert!(brain_views(s).iter().all(|v| front(v) == real));
        }
    }
}

/// The Mongols we know built a Yam Relay Station that an unknown empire now holds. Everyone may cross its holder's
/// land, and only that.
#[test]
fn a_captured_station_does_not_say_which_unmet_empire_holds_it() {
    use crate::BuildingKind::YamRelayStation;
    let with = |west: u8, east: u8| {
        let mut s = two_grey_cities(west, east);
        s.player_mut(MET).faction = Faction::Mongols;
        let city = s.cities.values_mut().find(|c| c.owner.0 == east).unwrap();
        city.buildings.insert(YamRelayStation);
        let (id, beside) = (city.id, city.pos.neighbors()[0]);
        s.player_mut(MET).hall_city = Some(id);
        let tile = s.map.index(beside).unwrap();
        s.map.tiles[tile].landmark = Some(crate::landmarks::Landmark {
            building: YamRelayStation,
            city: id,
            of: MET,
        });
        s
    };
    let (a, b) = (with(2, 3), with(3, 2));
    let holder = |v: &PlayerView| v.courier_halls[0].holder;
    assert_ne!(
        holder(&player_view(&a, ME)),
        holder(&player_view(&b, ME)),
        "the leak it guards"
    );
    let open = |v: &PlayerView| {
        let [west, east] = owners(v);
        [west[0], east[0]].map(|o| v.passage_allowed(ME, crate::UnitKind::Scout, Some(o)))
    };
    assert_eq!(open(&player_view(&a, ME)), [false, true]);
    for (a, b) in brain_views(&a).iter().zip(&brain_views(&b)) {
        assert_eq!(holder(a), owners(a)[1][0]);
        assert_eq!(open(a), [false, true]);
        assert!(a == b, "something else tells them apart");
        let mut again = a.clone();
        super::unmet::hide_unmet(&mut again);
        assert!(*a == again, "hiding twice changed something");
    }
    for (mut s, real) in [(a, 3), (b, 2)] {
        s.diplomacy
            .as_mut()
            .unwrap()
            .meet_all(&[TeamId(0), TeamId(2), TeamId(3)]);
        assert!(brain_views(&s).iter().all(|v| holder(v) == PlayerId(real)));
    }
}

/// A new game numbers cities and units in seat order, so the first number belongs to the first seat. The seat we are
/// shown goes by place.
#[test]
fn the_numbers_of_a_new_game_do_not_say_who_holds_a_capital() {
    use crate::{Hex, UnitKind};
    // Every seat founds in turn, as in `new_game`. Only the places of seats 2 and 3 differ.
    let start = |two: i32, three: i32, seen: &[i32]| {
        let mut setup = GameSetup::all_ai(7);
        setup.players.truncate(5);
        setup.players[3].faction = setup.players[2].faction;
        let map = crate::state::Map::new(60, 12, crate::Terrain::Grassland);
        let mut s = crate::game::blank_game(&setup, map);
        for (seat, x) in [2, 20, two, three, 56].into_iter().enumerate() {
            let (at, seat) = (Hex::from_offset(x, 5), PlayerId(seat as u8));
            let settler = crate::game::spawn_unit(&mut s, seat, UnitKind::Settler, at);
            crate::rules::cities::found_city(&mut s, settler, &mut Vec::new()).unwrap();
            crate::game::spawn_unit(&mut s, seat, UnitKind::Spearman, at);
        }
        for x in seen {
            crate::game::spawn_unit(&mut s, MET, UnitKind::Scout, Hex::from_offset(*x, 7));
        }
        set_state(&mut s, 0, 1, RelationState::Alliance);
        crate::visibility::update_explored(&mut s);
        crate::missions::fixture::score(&mut s, PlayerId(2), 5);
        let d = s.diplomacy.as_mut().unwrap();
        d.contacts = Some(Default::default());
        d.meet(TeamId(0), TeamId(1));
        s
    };
    let shown = |v: &PlayerView, x: i32| {
        let at = Hex::from_offset(x, 5);
        let city = v.cities.iter().find(|c| c.pos == at).unwrap().owner;
        let guard = v.units.iter().find(|u| u.pos == at).unwrap().owner;
        assert_eq!(city, guard);
        city
    };
    // Both capitals in sight, then only one.
    for seen in [vec![28, 35], vec![28]] {
        let (a, b) = (start(28, 35, &seen), start(35, 28, &seen));
        for x in &seen {
            assert_ne!(
                shown(&player_view(&a, ME), *x),
                shown(&player_view(&b, ME), *x)
            );
            for (a, b) in brain_views(&a).iter().zip(&brain_views(&b)) {
                assert_eq!(shown(a, *x), shown(b, *x));
            }
        }
        for (mut s, real) in [(a, PlayerId(2)), (b, PlayerId(3))] {
            s.diplomacy
                .as_mut()
                .unwrap()
                .meet_all(&[TeamId(0), TeamId(2), TeamId(3)]);
            assert!(brain_views(&s).iter().all(|v| shown(v, 28) == real));
        }
    }
}

/// A game without and with seat 2's Yam Relay Station on seat 3's unexplored land, and the tile it is on.
pub(super) fn hidden_station() -> (GameState, GameState, usize) {
    let a = game(Faction::Mongols);
    let seen = player_view(&a, ME);
    let at = (seen.tiles.iter().zip(&a.map.tiles))
        .position(|(seen, real)| !seen.explored && real.owner == Some(PlayerId(3)))
        .or_else(|| seen.tiles.iter().position(|t| !t.explored))
        .unwrap();
    let mut b = a.clone();
    b.map.tiles[at].owner = Some(PlayerId(3));
    b.map.tiles[at].landmark = Some(crate::landmarks::Landmark {
        building: crate::BuildingKind::YamRelayStation,
        city: crate::CityId(99),
        of: UNMET,
    });
    (a, b, at)
}

/// An unexplored tile has an owner in the view only because a landmark stands there.
#[test]
fn a_hidden_station_leaves_no_trace_on_unexplored_land() {
    let (a, b, at) = hidden_station();
    assert_eq!(
        player_view(&b, ME).tiles[at].owner,
        Some(PlayerId(3)),
        "the leak it guards"
    );
    for (a, b) in brain_views(&a).iter().zip(&brain_views(&b)) {
        assert_eq!(b.tiles[at].owner, None);
        assert_eq!(a.tiles.packed_owners(), b.tiles.packed_owners());
        assert!(a == b, "something else tells them apart");
        let mut again = b.clone();
        super::unmet::hide_unmet(&mut again);
        assert!(*b == again, "hiding twice changed something");
    }
}

/// Seat 1, Byzantium, has a price for seat 2's grey city, with or without an unseen guard beside it.
pub(super) fn quoted(guard: bool) -> GameState {
    let mut s = two_grey_cities(2, 3);
    s.units.retain(|_, u| u.kind != crate::UnitKind::Scout);
    s.player_mut(MET).faction = Faction::Byzantium;
    s.player_mut(MET).gold = 100_000;
    s.cities
        .values_mut()
        .find(|c| c.owner == UNMET)
        .unwrap()
        .is_capital = false;
    s.cities
        .values_mut()
        .find(|c| c.owner == UNMET)
        .unwrap()
        .original_capital = false;
    let near = s.cities.values().find(|c| c.owner == MET).unwrap().id;
    for x in 21..27 {
        let tile = &mut s.map.tiles[(5 * 60 + x) as usize];
        tile.owner = Some(MET);
        tile.city = Some(near);
    }
    if guard {
        let beside = crate::Hex::from_offset(29, 5);
        crate::game::spawn_unit(&mut s, UNMET, crate::UnitKind::Spearman, beside);
    }
    crate::visibility::update_explored(&mut s);
    s
}

/// A Byzantium we know could buy a grey city. The screen shows its price at most, and the row counts guards we can't
/// see.
#[test]
fn a_price_offered_by_another_empire_shows_no_hidden_guards() {
    let (a, b) = (quoted(false), quoted(true));
    let raw = |s: &GameState| player_view(s, ME).city_buys;
    assert!(raw(&a).iter().any(|r| r.buyer == MET));
    assert_ne!(raw(&a), raw(&b), "the leak it guards");
    for (a, b) in brain_views(&a).iter().zip(&brain_views(&b)) {
        assert!(a.city_buys.is_empty());
        assert!(a == b, "something else tells them apart");
    }
}

#[test]
fn a_unit_of_an_unmet_empire_does_not_show_the_moves_it_has_left() {
    let a = two_grey_cities(2, 3);
    let mut b = a.clone();
    for u in b.units.values_mut().filter(|u| u.owner == UNMET) {
        u.moves_left = 0;
    }
    assert_ne!(
        player_view(&a, ME).units,
        player_view(&b, ME).units,
        "the leak it guards"
    );
    assert_eq!(
        brain_views(&a).map(|v| v.units),
        brain_views(&b).map(|v| v.units)
    );
}
