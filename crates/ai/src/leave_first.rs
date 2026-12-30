//! No War by choice while our units are inside the enemy's land (rules 200): the AI walks them
//! out, then declares.
//!
//! The planner chooses its wars as if the units were already out (`as_if_outside`). When it
//! picks one they hold up, `leave_first` takes the declaration back for this turn and sends them
//! out; the same choice next turn declares. One place covers every plan that can start a War.

use crate::plan::PlanKind;
use legatum_core::diplomacy::DiplomaticAction;
use legatum_core::rules::units::order_unit;
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Hex, Order, TeamId, UnitId};
use std::borrow::Cow;
use std::collections::BTreeSet;

/// Declaring War or answering a call to arms: the choices the planner may make early. An
/// Alliance that would start a War stays blocked, as its other side can't wait for us.
fn starts_war(order: &Order) -> bool {
    matches!(
        order,
        Order::DeclareWar { .. } | Order::RespondToProposal { accept: true, .. }
    )
}

fn held_up<'a>(view: &'a PlayerView, order: &Order) -> Option<&'a [UnitId]> {
    view.diplomacy
        .units_inside
        .iter()
        .find(|u| u.order == *order && starts_war(order))
        .map(|u| u.units.as_slice())
}

/// The view with the wars only our own units hold up shown as open.
pub(crate) fn as_if_outside(view: Cow<'_, PlayerView>) -> Cow<'_, PlayerView> {
    let is_call = |o: &Order| match o {
        Order::RespondToProposal { proposal, .. } => {
            view.diplomacy.calls.iter().any(|c| c.id == *proposal)
        }
        _ => true,
    };
    let open: Vec<usize> = view
        .diplomacy
        .actions
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            held_up(&view, &a.order).is_some_and(ours_only(&view)) && is_call(&a.order)
        })
        .map(|(i, _)| i)
        .collect();
    if open.is_empty() {
        return view;
    }
    let mut view = view.into_owned();
    for i in open {
        view.diplomacy.actions[i].blocked_reason = None;
    }
    Cow::Owned(view)
}

/// A teammate's units are not ours to move, so a war they hold up stays closed to us.
fn ours_only(view: &PlayerView) -> impl Fn(&[UnitId]) -> bool + '_ {
    |units| {
        units
            .iter()
            .all(|id| view.units.iter().any(|u| u.id == *id && u.owner == view.me))
    }
}

/// The empires `action` would put us at War with, by its own forecast.
fn enemies(view: &PlayerView, action: &DiplomaticAction) -> BTreeSet<TeamId> {
    let target = match action.order {
        Order::DeclareWar { against, .. } => Some(against),
        Order::RespondToProposal { proposal, .. } => view
            .diplomacy
            .calls
            .iter()
            .find(|c| c.id == proposal)
            .map(|c| c.target),
        _ => None,
    };
    action
        .new_wars
        .iter()
        // Whoever defends the target joins against us, so its land is no way out either.
        .filter(|w| w.enemy == view.team)
        .map(|w| w.team)
        .chain(target)
        .collect()
}

/// Take back every declaration in `orders` that our units inside hold up, and send those units
/// out instead. `view` is the real one, not `as_if_outside`.
pub(crate) fn leave_first(view: &PlayerView, plan: Option<&PlanKind>, orders: &mut Vec<Order>) {
    let mut enemy_teams = BTreeSet::new();
    let mut leaving: BTreeSet<UnitId> = BTreeSet::new();
    // A coalition declares for its members by itself, but not for one with units inside.
    let pledged = view
        .diplomacy
        .pact
        .as_ref()
        .filter(|p| p.members.contains(&view.team) && !view.teams_at_war(view.team, p.target))
        .map(|p| p.target);
    for action in &view.diplomacy.actions {
        let Some(units) = held_up(view, &action.order) else {
            continue;
        };
        let wanted = orders.contains(&action.order)
            || matches!(action.order, Order::DeclareWar { against, breach: false } if pledged == Some(against));
        if wanted {
            orders.retain(|o| *o != action.order);
            enemy_teams.extend(enemies(view, action));
            leaving.extend(units);
        }
    }
    let staging = match plan {
        Some(PlanKind::Campaign { against, .. } | PlanKind::Snipe { against, .. }) => {
            Some(*against)
        }
        _ => None,
    }
    .filter(|t| {
        !view.teams_at_war(view.team, *t)
            && !orders
                .iter()
                .any(|o| matches!(o, Order::DeclareWar { against, .. } if against == t))
    });
    if leaving.is_empty() && staging.is_none() {
        return;
    }
    let land_of = |h: Hex| {
        view.tile(h)
            .and_then(|t| t.owner)
            .map(|owner| view.team_of(owner))
    };
    // Nothing walks into the land, or strikes it, before the War. An army that is only waiting
    // for its moment gathers outside the border, so it never has to walk out again.
    orders.retain(|o| {
        let (at, moves) = match o {
            Order::MoveUnit { to, .. } | Order::MoveUnitPath { to, .. } => (*to, true),
            Order::RangedAttack { target, .. } | Order::AirStrike { target, .. } => {
                (*target, false)
            }
            _ => return true,
        };
        let theirs = |t: TeamId| {
            land_of(at) == Some(t)
                || view
                    .units
                    .iter()
                    .any(|u| u.pos == at && view.team_of(u.owner) == t)
        };
        let army = || {
            order_unit(o).is_some_and(|id| {
                view.units
                    .iter()
                    .any(|u| u.id == id && u.military && land_of(u.pos) != staging)
            })
        };
        !(enemy_teams.iter().any(|t| theirs(*t)) || moves && staging.is_some_and(theirs) && army())
    });

    let ours = |u: &&UnitView| u.owner == view.me;
    let mut waiting: Vec<&UnitView> = view
        .units
        .iter()
        .filter(ours)
        .filter(|u| leaving.contains(&u.id))
        .collect();
    // The unit nearest a way out takes it first, so it never stands in another's way.
    let nobody = BTreeSet::new();
    let steps = |u: &UnitView| way_out(view, u, &enemy_teams, &nobody).map(|p| p.len());
    waiting.sort_by_cached_key(|u| steps(u).unwrap_or(usize::MAX));
    let army_outside = view
        .units
        .iter()
        .filter(ours)
        .filter(|u| u.military && !leaving.contains(&u.id))
        .count();
    let army_inside = waiting.iter().filter(|u| u.military).count();
    // Turns until an enemy that is about to win has won.
    let deadline = enemy_teams
        .iter()
        .filter_map(|t| crate::hold::rival_hold_of(view, *t))
        .map(|h| h.turns_left as i32)
        .min();
    let mut taken = BTreeSet::new();
    let mut told = leaving.clone();
    let mut queue = std::collections::VecDeque::from(waiting);
    while let Some(u) = queue.pop_front() {
        let route = way_out(view, u, &enemy_teams, &taken);
        if route.is_none() && !leaving.contains(&u.id) {
            continue;
        }
        orders.retain(|o| order_unit(o) != Some(u.id));
        // The only way out leads through our own units: they make room, or it is never free.
        let on_way = |h: Hex| route.as_ref().is_some_and(|p| p.contains(&h));
        for o in view.units.iter().filter(|o| on_way(o.pos)) {
            let moving = orders.iter().any(|order| {
                order_unit(order) == Some(o.id)
                    && matches!(order, Order::MoveUnit { .. } | Order::MoveUnitPath { .. })
            });
            if !moving && told.insert(o.id) {
                queue.push_back(o);
            }
        }
        // Walking out in time beats losing the unit, and losing it beats losing the game to a
        // rival, as long as most of the army is left to fight with. A unit with no way out at all
        // would hold the War up for good, so any soldier outside is enough. One whose way out
        // others take this turn only waits.
        let sealed = route.is_none() && way_out(view, u, &enemy_teams, &nobody).is_none();
        let late = (route.as_ref()).is_some_and(|p| {
            deadline.is_some_and(|left| p.len() as i32 > (left - 1).max(0) * u.max_moves.max(1))
        });
        let left_to_fight = if sealed { 0 } else { army_inside };
        let give_up = (sealed || late)
            && leaving.contains(&u.id)
            && (!u.military || army_outside > left_to_fight);
        orders.push(match route {
            _ if give_up => Order::DisbandUnit { unit: u.id },
            Some(path) => {
                let to = *path.last().expect("a way out has a step");
                taken.insert(to);
                Order::MoveUnitPath {
                    unit: u.id,
                    to,
                    path,
                    stop_on_block: true,
                }
            }
            None => Order::SkipUnit { unit: u.id },
        });
    }
}

/// The shortest route to a free tile outside the land of `enemies` where the unit may stand,
/// around our own units if it can be, else through those that can make room.
fn way_out(
    view: &PlayerView,
    u: &UnitView,
    enemies: &BTreeSet<TeamId>,
    taken: &BTreeSet<Hex>,
) -> Option<Vec<Hex>> {
    let garrison = |h: Hex| view.cities.iter().any(|c| c.pos == h);
    let closed: BTreeSet<Hex> = view
        .units
        .iter()
        .filter(|o| o.id != u.id && (o.owner != view.me || garrison(o.pos)))
        .map(|o| o.pos)
        // A foreign city lets nobody stop in it, so a route through one can stall for good.
        .chain(
            view.cities
                .iter()
                .filter(|c| !view.same_team(view.me, c.owner))
                .map(|c| c.pos),
        )
        .collect();
    let mut around = closed.clone();
    around.extend(view.units.iter().filter(|o| o.id != u.id).map(|o| o.pos));
    let out = |h: Hex| {
        view.tile(h).is_some_and(|t| {
            t.terrain.is_some()
                && view.passage_allowed(view.me, u.kind, t.owner)
                && t.owner.is_none_or(|o| !enemies.contains(&view.team_of(o)))
        }) && !taken.contains(&h)
            && !closed.contains(&h)
            && !view.units.iter().any(|o| o.pos == h)
    };
    crate::path_to_nearest(view, u.kind, u.pos, &around, out)
        .or_else(|| crate::path_to_nearest(view, u.kind, u.pos, &closed, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::Map;
    use legatum_core::{
        GameSetup, GameState, PlayerId, Terrain, UnitKind, player_view, resolve_turn,
        validate_orders,
    };
    use std::collections::BTreeMap;

    const ME: PlayerId = PlayerId(0);
    const RIVAL: PlayerId = PlayerId(1);

    fn h(c: i32, r: i32) -> Hex {
        Hex::from_offset(c, r)
    }
    fn declare() -> Order {
        Order::DeclareWar {
            against: TeamId(1),
            breach: false,
        }
    }

    /// Two empires at Peace with Open Borders; the rival owns every tile within two of `(9, 5)`.
    fn open_land() -> GameState {
        let mut setup = GameSetup::all_ai(5);
        setup.width = 20;
        setup.height = 12;
        setup.players.truncate(2);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        let mut s = blank_game(&setup, Map::new(20, 12, Terrain::Grassland));
        for (p, at) in [(ME, h(2, 5)), (RIVAL, h(9, 5))] {
            let settler = spawn_unit(&mut s, p, UnitKind::Settler, at);
            legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        for at in h(9, 5).within(2) {
            s.map.get_mut(at).unwrap().owner = Some(RIVAL);
        }
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&[TeamId(0), TeamId(1)]);
        d.open_borders
            .extend([(TeamId(0), TeamId(1)), (TeamId(1), TeamId(0))]);
        // Armies at home, so the units inside are not the whole army.
        for r in 2..6 {
            spawn_unit(&mut s, ME, UnitKind::Spearman, h(4, r));
        }
        for i in 0..s.map.len() {
            s.players[0].explored.set(i);
        }
        // Enough to pay every unit: a bankrupt empire disbands them by itself.
        s.players[0].gold = 500;
        s
    }

    /// Plays turns on which the planner wants the War, and returns the turns until it starts.
    fn turns_to_war(mut s: GameState) -> (u32, GameState) {
        for turn in 0..12 {
            if s.at_war(ME, RIVAL) {
                return (turn, s);
            }
            let view = player_view(&s, ME);
            let planned = as_if_outside(Cow::Borrowed(&view));
            assert!(
                planned
                    .diplomacy
                    .actions
                    .iter()
                    .any(|a| a.order == declare() && a.blocked_reason.is_none()),
                "the planner may choose the War"
            );
            let mut orders = vec![declare()];
            leave_first(&view, None, &mut orders);
            assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
            s = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
        }
        panic!("the War never started");
    }

    #[test]
    fn units_walk_out_through_open_borders_and_then_the_war_starts() {
        let mut s = open_land();
        let ids = [
            spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5)),
            spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 4)),
        ];
        let (turns, s) = turns_to_war(s);
        assert!((2..=4).contains(&turns), "{turns}");
        for id in ids {
            assert_ne!(s.map.get(s.units[&id].pos).unwrap().owner, Some(RIVAL));
        }
    }

    #[test]
    fn a_war_from_outside_is_left_alone() {
        let s = open_land();
        let view = player_view(&s, ME);
        assert!(matches!(
            as_if_outside(Cow::Borrowed(&view)),
            Cow::Borrowed(_)
        ));
        let mut orders = vec![declare()];
        leave_first(&view, None, &mut orders);
        assert_eq!(orders, [declare()]);
    }

    /// Mountains all around, or the rival's own units on every way out: Disband ends the wait.
    #[test]
    fn a_unit_with_no_way_out_is_disbanded() {
        for foreign in [false, true] {
            let mut s = open_land();
            let id = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
            for at in h(8, 5).within(1).into_iter().filter(|t| *t != h(8, 5)) {
                if at == h(9, 5) {
                    continue;
                }
                if foreign {
                    spawn_unit(&mut s, RIVAL, UnitKind::Spearman, at);
                } else {
                    s.map.get_mut(at).unwrap().terrain = Terrain::Mountains;
                }
            }
            let (turns, s) = turns_to_war(s);
            assert_eq!(turns, 2);
            assert!(!s.units.contains_key(&id));
        }
    }

    /// Our own parked unit on the way is walked around, or told to make room when there is no
    /// other way; asking for its tile every turn would never end.
    #[test]
    fn our_own_unit_on_the_way_out_does_not_hold_the_war_up() {
        for shut_in in [false, true] {
            let mut s = open_land();
            let at = h(8, 5);
            spawn_unit(&mut s, ME, UnitKind::Spearman, at);
            let step = h(7, 5);
            assert_eq!(at.distance(step), 1);
            let parked = spawn_unit(&mut s, ME, UnitKind::Spearman, step);
            (s.diplomacy.as_mut().unwrap().grown_over).insert(parked, step);
            if shut_in {
                for t in at.neighbors() {
                    if t != step && t != h(9, 5) {
                        s.map.get_mut(t).unwrap().terrain = Terrain::Mountains;
                    }
                }
            }
            let units = s.units.len();
            let (turns, s) = turns_to_war(s);
            assert!(turns <= 5, "{shut_in}: {turns}");
            assert_eq!(s.units.len(), units, "nobody was disbanded");
        }
    }

    /// A long walk is fine in peace, but not while the rival is about to win.
    #[test]
    fn a_victory_hold_does_not_wait_for_a_long_walk() {
        let mut s = open_land();
        for at in h(9, 5).within(5) {
            if let Some(t) = s.map.get_mut(at) {
                t.owner = Some(RIVAL);
            }
        }
        let id = spawn_unit(&mut s, ME, UnitKind::Spearman, h(10, 5));
        let mut view = player_view(&s, ME);
        let leaves = |view: &PlayerView| {
            let mut orders = vec![declare()];
            leave_first(view, None, &mut orders);
            orders
                .iter()
                .any(|o| matches!(o, Order::MoveUnitPath { unit, .. } if *unit == id))
        };
        assert!(leaves(&view));
        view.standings = view
            .standings
            .iter()
            .cloned()
            .map(|mut t| {
                if t.team == TeamId(1) {
                    t.vp = t.target;
                    t.victory_hold = Some(legatum_core::view::VictoryHold {
                        turns_held: 1,
                        turns_needed: 1,
                    });
                }
                t
            })
            .collect::<Vec<_>>()
            .into();
        assert!(!leaves(&view), "it is disbanded instead");
    }

    #[test]
    fn a_pledged_member_leaves_and_an_army_gathers_outside() {
        let mut s = open_land();
        let near = spawn_unit(&mut s, ME, UnitKind::Spearman, h(6, 5));
        let view = player_view(&s, ME);
        let march = Order::MoveUnit {
            unit: near,
            to: h(7, 5),
        };
        let plan = PlanKind::Campaign {
            against: TeamId(1),
            target: *s.cities.iter().find(|(_, c)| c.owner == RIVAL).unwrap().0,
        };
        let mut orders = vec![march.clone()];
        leave_first(&view, Some(&plan), &mut orders);
        assert!(orders.is_empty(), "it waits at the border until the War");
        let mut orders = vec![declare(), march.clone()];
        leave_first(&view, Some(&plan), &mut orders);
        assert_eq!(orders, [declare(), march], "and marches with it");
    }

    /// `open_land` with a rival ally: empire 2 owns every tile within three of `(9, 5)` and
    /// defends empire 1; empire 3 is our ally. Our Spearman stands beside 2's city.
    fn defended() -> (GameState, UnitId) {
        let mut setup = GameSetup::all_ai(5);
        setup.width = 30;
        setup.height = 14;
        setup.players.truncate(4);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        let mut s = blank_game(&setup, Map::new(30, 14, Terrain::Grassland));
        for (p, at) in [(0, h(2, 5)), (1, h(20, 5)), (2, h(9, 5)), (3, h(26, 10))] {
            let settler = spawn_unit(&mut s, PlayerId(p), UnitKind::Settler, at);
            legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        for at in h(9, 5).within(3) {
            s.map.get_mut(at).unwrap().owner = Some(PlayerId(2));
        }
        let teams = s.teams();
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&teams);
        d.open_borders
            .extend([(TeamId(0), TeamId(2)), (TeamId(2), TeamId(0))]);
        for r in &mut d.relations {
            if r.between(TeamId(1), TeamId(2)) || r.between(TeamId(0), TeamId(3)) {
                r.state = legatum_core::diplomacy::RelationState::Alliance;
            }
        }
        for r in 2..6 {
            spawn_unit(&mut s, ME, UnitKind::Spearman, h(4, r));
        }
        for i in 0..s.map.len() {
            s.players[0].explored.set(i);
        }
        s.players[0].gold = 500;
        let unit = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        (s, unit)
    }

    /// The way out leads clear of every empire the War would bring in, not only its target.
    #[test]
    fn a_withdrawal_leaves_the_land_of_the_targets_defenders_too() {
        for call in [false, true] {
            let (mut s, unit) = defended();
            let mut order = declare();
            if call {
                s = resolve_turn(&s, &BTreeMap::from([(PlayerId(3), vec![declare()])])).0;
                let calls = player_view(&s, ME).diplomacy.calls.clone();
                let call = calls.iter().find(|c| c.target == TeamId(1)).unwrap();
                order = Order::RespondToProposal {
                    proposal: call.id,
                    accept: true,
                    explanation: None,
                };
            }
            for turn in 0.. {
                assert!(turn < 4, "call {call}: still held up");
                let view = player_view(&s, ME);
                let mut orders = vec![order.clone()];
                leave_first(&view, None, &mut orders);
                assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
                for o in &orders {
                    if let Order::MoveUnitPath { to, .. } = o {
                        assert_eq!(s.map.get(*to).unwrap().owner, None, "call {call}");
                    }
                }
                let goes = orders.contains(&order);
                s = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
                if goes {
                    break;
                }
            }
            assert!(s.at_war(ME, RIVAL) && s.at_war(ME, PlayerId(2)));
            assert_ne!(
                s.map.get(s.units[&unit].pos).unwrap().owner,
                Some(PlayerId(2))
            );
        }
    }

    /// Mountains on every tile within one of `open` except `open` itself and the rival's city.
    fn wall_in(s: &mut GameState, open: &[Hex]) {
        for at in open.iter().flat_map(|h| h.neighbors()) {
            if !open.contains(&at) && at != h(9, 5) {
                s.map.get_mut(at).unwrap().terrain = Terrain::Mountains;
            }
        }
    }

    fn keep_one_at_home(s: &mut GameState) {
        let home: Vec<UnitId> = s.units.keys().copied().skip(1).collect();
        for id in home {
            s.units.remove(&id);
        }
        assert_eq!(s.units.len(), 1);
    }

    fn about_to_win(view: &mut PlayerView, turns_needed: u32) {
        view.standings = view
            .standings
            .iter()
            .cloned()
            .map(|mut t| {
                if t.team == TeamId(1) {
                    t.vp = t.target;
                    t.victory_hold = Some(legatum_core::view::VictoryHold {
                        turns_held: 1,
                        turns_needed,
                    });
                }
                t
            })
            .collect::<Vec<_>>()
            .into();
    }

    /// One soldier outside is enough to give up a sealed-in one for; with none, it waits.
    #[test]
    fn a_sealed_unit_is_given_up_while_any_soldier_stands_outside() {
        let mut s = open_land();
        keep_one_at_home(&mut s);
        let id = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        wall_in(&mut s, &[h(8, 5)]);
        let mut held = player_view(&s, ME);
        about_to_win(&mut held, 9);
        let mut orders = vec![declare()];
        leave_first(&held, None, &mut orders);
        assert_eq!(orders, [Order::DisbandUnit { unit: id }], "in a hold too");
        let (turns, after) = turns_to_war(s.clone());
        assert_eq!(turns, 2);
        assert!(!after.units.contains_key(&id));

        s.units.retain(|u, _| *u == id);
        let mut orders = vec![declare()];
        leave_first(&player_view(&s, ME), None, &mut orders);
        assert_eq!(orders, [Order::SkipUnit { unit: id }], "the last soldier");
    }

    /// Another unit taking the only free tile this turn is not a reason to give one up.
    #[test]
    fn a_unit_whose_exit_another_takes_this_turn_waits() {
        let mut s = open_land();
        let (inner, outer, exit) = (h(8, 5), h(7, 5), h(6, 5));
        let back = spawn_unit(&mut s, ME, UnitKind::Spearman, inner);
        let front = spawn_unit(&mut s, ME, UnitKind::Spearman, outer);
        wall_in(&mut s, &[inner, outer, exit]);
        let mut orders = vec![declare()];
        leave_first(&player_view(&s, ME), None, &mut orders);
        assert!(
            orders.contains(&Order::SkipUnit { unit: back }),
            "{orders:?}"
        );
        assert!(orders.iter().any(
            |o| matches!(o, Order::MoveUnitPath { unit, to, .. } if *unit == front && *to == exit)
        ));
        // With open ground past the exit, both walk out and nobody is lost.
        s.map.get_mut(h(5, 5)).unwrap().terrain = Terrain::Grassland;
        let (_, s) = turns_to_war(s);
        assert!(s.units.contains_key(&back) && s.units.contains_key(&front));
    }

    /// A way out farther than a dozen tiles is slow, not sealed.
    #[test]
    fn a_far_way_out_is_walked() {
        let mut s = open_land();
        for i in 0..s.map.len() {
            let at = s.map.hex_at(i);
            if at.distance(h(2, 5)) > 1 {
                s.map.get_mut(at).unwrap().owner = Some(RIVAL);
            }
        }
        let far = h(18, 5);
        let id = spawn_unit(&mut s, ME, UnitKind::Spearman, far);
        let mut orders = vec![declare()];
        leave_first(&player_view(&s, ME), None, &mut orders);
        let path = orders.iter().find_map(|o| match o {
            Order::MoveUnitPath { unit, path, .. } if *unit == id => Some(path.len()),
            _ => None,
        });
        assert!(path.is_some_and(|steps| steps > 12), "{orders:?}");
    }
}
