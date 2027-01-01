use super::*;
use crate::{
    Faction, GameSetup, GameState, UnitKind, game::spawn_unit, new_game, player_view,
    validate_orders, visibility,
};

const ME: PlayerId = PlayerId(0);

/// Two empires at war, three of our Spearmen beside the rival's capital.
fn war() -> (GameState, PlayerId, CityId) {
    let mut s = new_game(&GameSetup::standard(
        7,
        [Faction::India, Faction::Byzantium],
    ));
    s.setup.rule_experiments.campaigns = true;
    s.diplomacy = None;
    s.units.clear();
    let c = s
        .cities
        .values()
        .find(|c| !s.same_team(c.owner, ME))
        .unwrap();
    let (city, foe, at) = (c.id, c.owner, c.pos);
    let land: Vec<_> = at
        .within(2)
        .into_iter()
        .filter(|&h| h != at && s.map.get(h).is_some_and(|t| t.terrain.is_land()))
        .collect();
    for &h in land.iter().take(3) {
        spawn_unit(&mut s, ME, UnitKind::Spearman, h);
    }
    visibility::update_explored(&mut s);
    (s, foe, city)
}

fn take(cities: &[CityId]) -> Order {
    Order::SetWarGoal {
        cities: cities.to_vec(),
    }
}

/// The view next turn, with the goal the host saved.
fn next(s: &GameState, goal: &WarGoal) -> PlayerView {
    let mut v = player_view(s, ME);
    v.war_goal = Some(goal.clone());
    v
}

fn step(s: &GameState, goal: WarGoal) -> WarGoal {
    current(&next(s, &goal), &[]).0.unwrap()
}

#[test]
fn it_needs_the_beta_and_cities_of_one_enemy_at_war() {
    let (mut s, foe, city) = war();
    let errors = |s: &GameState, o: Order| validate_orders(s, ME, &[o]).len();
    let ours = s.cities.values().find(|c| c.owner == ME).unwrap().id;
    assert_eq!(errors(&s, take(&[city])), 0);
    assert_eq!(errors(&s, take(&[])), 0);
    assert_eq!(errors(&s, take(&[city, city])), 1);
    assert_eq!(errors(&s, take(&[ours])), 1);
    assert_eq!(errors(&s, take(&[CityId(999)])), 1);
    assert_eq!(errors(&s, Order::WarGoalReport { goal: None }), 1);
    let goal = current(&player_view(&s, ME), &[take(&[city])]).0.unwrap();
    assert_eq!((goal.enemy, goal.size, goal.ask), (foe, 3, None));
    s.setup.rule_experiments.campaigns = false;
    assert_eq!(errors(&s, take(&[city])), 1);
}

#[test]
fn it_asks_once_after_five_quiet_turns_and_presses_on_when_told() {
    let (s, _, city) = war();
    let mut goal = current(&player_view(&s, ME), &[take(&[city])]).0.unwrap();
    for _ in 1..STALL_TURNS {
        goal = step(&s, goal);
        assert_eq!(goal.ask, None);
        assert_eq!(goal.target(&player_view(&s, ME)), Some(city));
    }
    goal = step(&s, goal);
    assert_eq!(goal.ask, Some(Ask::Stalled));
    assert_eq!(goal.target(&player_view(&s, ME)), None, "the army holds");
    goal = step(&s, goal);
    assert_eq!(goal.ask, Some(Ask::Stalled));
    let pressed = current(&next(&s, &goal), &[take(&[city])]).0.unwrap();
    assert_eq!((pressed.ask, pressed.quiet), (None, 0));
}

#[test]
fn it_asks_after_losing_a_third_and_ends_with_the_war() {
    let (mut s, foe, city) = war();
    let goal = current(&player_view(&s, ME), &[take(&[city])]).0.unwrap();
    let first = goal.army[0];
    s.units.remove(&first);
    let goal = step(&s, goal);
    assert_eq!((goal.lost, goal.ask), (1, Some(Ask::Losses)));
    let mut v = next(&s, &goal);
    v.cities.retain(|c| c.owner != foe);
    assert_eq!(current(&v, &[]).0.unwrap().ask, Some(Ask::Finished));
    s.cities.get_mut(&city).unwrap().owner = ME;
    assert_eq!(step(&s, goal).ask, Some(Ask::Finished));
}

#[test]
fn a_taken_city_stays_on_the_list_and_is_won_back() {
    let (mut s, foe, city) = war();
    let goal = current(&player_view(&s, ME), &[take(&[city])]).0.unwrap();
    s.cities.get_mut(&city).unwrap().owner = ME;
    let goal = step(&s, goal);
    assert!(goal.cities[0].taken);
    assert_eq!(goal.ask, Some(Ask::Finished));
    s.cities.get_mut(&city).unwrap().owner = foe;
    let goal = step(&s, goal);
    assert_eq!(goal.ask, None);
    assert_eq!(goal.target(&player_view(&s, ME)), Some(city));
}

#[test]
fn a_unit_with_an_unfinished_order_rejoins_when_it_is_done() {
    let (mut s, _, city) = war();
    let unit = *s.units.keys().next().unwrap();
    let to = s.units[&unit].pos;
    s.units.get_mut(&unit).unwrap().goto = Some(to);
    let goal = current(&player_view(&s, ME), &[take(&[city])]).0.unwrap();
    assert_eq!(goal.by_hand, [unit]);
    s.units.get_mut(&unit).unwrap().goto = None;
    assert!(step(&s, goal).by_hand.is_empty());
}
