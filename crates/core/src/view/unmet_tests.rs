use super::unmet::UNMET_PEOPLE;
use super::{PlayerView, ai_view, player_view};
use crate::diplomacy::RelationState;
use crate::state::GameState;
use crate::{Faction, GameSetup, PlayerId, TeamId, new_game};

const ME: PlayerId = PlayerId(0);
const MET: PlayerId = PlayerId(1);
const UNMET: PlayerId = PlayerId(2);

/// Four empires after one turn: seat 0 has met seat 1 only.
fn game(unmet_people: Faction) -> GameState {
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

#[test]
fn hiding_twice_changes_nothing() {
    let once = ai_view(&game(Faction::Sparta), ME);
    let mut twice = once.clone();
    super::unmet::hide_unmet(&mut twice);
    assert_eq!(once, twice);
}
