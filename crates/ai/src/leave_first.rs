//! No War by choice while our units are inside the enemy's land (#4136): the AI walks them
//! out, then declares.
//!
//! The planner chooses its wars as if the units were already out (`as_if_outside`). When it
//! picks one they hold up, `leave_first` takes the declaration back for this turn and sends them
//! out; the same choice next turn declares. One place covers every plan that can start a War.

use crate::plan::PlanKind;
use legatum_core::diplomacy::DiplomaticAction;
use legatum_core::rules::movement::quickest_way;
use legatum_core::rules::units::order_unit;
use legatum_core::view::{PlayerPublic, PlayerView, UnitView};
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

/// Whether `player` may be allied with an empire we haven't met, as far as we can tell. An ally of
/// ours can't: a War on its side is refused. At Peace, the forecast of a War on it says if an
/// unknown empire would defend it, and an Alliance binds both ways.
fn may_defend_unmet(view: &PlayerView, player: &PlayerPublic) -> bool {
    let team = player.team;
    if team == view.team || view.teams_at_war(view.team, team) || view.allied(view.me, player.id) {
        return false;
    }
    let war = (view.diplomacy.actions.iter())
        .find(|a| matches!(a.order, Order::DeclareWar { against, .. } if against == team));
    view.unmet_team(team)
        || war.is_none_or(|a| {
            let mut joins = a.new_wars.iter().filter(|w| w.enemy == view.team);
            joins.any(|w| view.unmet_team(w.team))
        })
}

/// Take back every declaration in `orders` that our units inside hold up, and send those units
/// out instead. `view` is the real one, not `as_if_outside`.
pub(crate) fn leave_first(view: &PlayerView, plan: Option<&PlanKind>, orders: &mut Vec<Order>) {
    let land_of = |h: Hex| {
        view.tile(h)
            .and_then(|t| t.owner)
            .map(|owner| view.team_of(owner))
    };
    let mut enemy_teams = BTreeSet::new();
    let mut held_teams = BTreeSet::new();
    let mut leaving: BTreeSet<UnitId> = BTreeSet::new();
    // A coalition declares for its members by itself, but not for one with units inside.
    let pledged = view
        .diplomacy
        .pact
        .as_ref()
        .filter(|p| p.members.contains(&view.team) && !view.teams_at_war(view.team, p.target))
        .map(|p| p.target);
    // A pledge made this turn counts too: walk out first, and pledge once we could declare.
    let joining = orders.iter().find_map(|o| match o {
        Order::Coalition {
            against,
            join: true,
        } if !view.teams_at_war(view.team, *against) => Some(*against),
        _ => None,
    });
    let pledged = pledged.or(joining);
    // Nobody walks in before the War, even when nobody is inside now.
    enemy_teams.extend(pledged);
    if let Some(target) = joining {
        let declare = Order::DeclareWar {
            against: target,
            breach: false,
        };
        if held_up(view, &declare).is_some_and(|units| !units.is_empty()) {
            orders.retain(|o| !matches!(o, Order::Coalition { join: true, .. }));
        }
    }
    for action in &view.diplomacy.actions {
        let Some(units) = held_up(view, &action.order) else {
            continue;
        };
        let wanted = orders.contains(&action.order)
            || matches!(action.order, Order::DeclareWar { against, breach: false } if pledged == Some(against));
        if wanted {
            orders.retain(|o| *o != action.order);
            held_teams.extend(enemies(view, action));
            // The forecast doesn't name everyone who defends an empire we haven't met, but a unit
            // that holds the War up always stands in the land of one of its enemies.
            let inside = view.units.iter().filter(|u| units.contains(&u.id));
            held_teams.extend(inside.filter_map(|u| land_of(u.pos)));
            leaving.extend(units);
        }
    }
    enemy_teams.extend(&held_teams);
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
    if leaving.is_empty() && staging.is_none() && pledged.is_none() {
        return;
    }
    // Nothing walks into or through the land, or strikes it, before the War (`MoveUnitPath`
    // checks every step in `path`; `MoveUnit` checks its destination `to`). An army that is only
    // waiting for its moment gathers outside the border, so it never has to walk out again.
    orders.retain(|o| {
        let (steps, moves): (&[Hex], bool) = match o {
            Order::MoveUnit { to, .. } => (std::slice::from_ref(to), true),
            Order::MoveUnitPath { to, path, .. } => (
                if path.is_empty() {
                    std::slice::from_ref(to)
                } else {
                    path.as_slice()
                },
                true,
            ),
            Order::RangedAttack { target, .. } | Order::AirStrike { target, .. } => {
                (std::slice::from_ref(target), false)
            }
            _ => return true,
        };
        let theirs = |t: TeamId| {
            steps.iter().any(|&at| {
                land_of(at) == Some(t)
                    || view
                        .units
                        .iter()
                        .any(|u| u.pos == at && view.team_of(u.owner) == t)
            })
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

    // We can't see who else defends an empire we haven't met, and two defenders would pass a unit
    // back and forth. So the way out avoids whoever might, if it can.
    let mut foreign = enemy_teams.clone();
    if enemy_teams.iter().any(|t| view.unmet_team(*t)) {
        let who = view.players.iter().filter(|p| may_defend_unmet(view, p));
        foreign.extend(who.map(|p| p.team));
    }
    let exit = |u: &UnitView, taken: &BTreeSet<Hex>| {
        way_out(view, u, &foreign, taken).or_else(|| {
            let wider = foreign != enemy_teams;
            wider.then(|| way_out(view, u, &enemy_teams, taken))?
        })
    };
    let ours = |u: &&UnitView| u.owner == view.me;
    // Each unit with its way out if no other unit took a tile.
    let mut waiting: Vec<(&UnitView, Option<WayOut>)> = view
        .units
        .iter()
        .filter(ours)
        .filter(|u| leaving.contains(&u.id))
        .map(|u| (u, exit(u, &BTreeSet::new())))
        .collect();
    // The unit nearest a way out takes it first, so it never stands in another's way.
    waiting.sort_by_key(|(_, w)| w.as_ref().map_or(usize::MAX, |w| w.tiles().count()));
    let army_outside = view
        .units
        .iter()
        .filter(ours)
        .filter(|u| u.military && !leaving.contains(&u.id))
        .count();
    let army_inside = waiting.iter().filter(|(u, _)| u.military).count();
    // Turns until an enemy whose War our units actually hold up is about to win.
    let deadline = held_teams
        .iter()
        .filter_map(|t| crate::hold::rival_hold_of(view, *t))
        .map(|h| h.turns_left as i32)
        .min();
    let mut taken = BTreeSet::new();
    let mut told = leaving.clone();
    let mut queue = std::collections::VecDeque::from(waiting);
    while let Some((u, free)) = queue.pop_front() {
        let sealed = free.is_none();
        // Still the quickest unless another unit took its last tile.
        let route = if (free.as_ref())
            .and_then(|w| w.tiles().next_back())
            .is_some_and(|end| taken.contains(end))
        {
            exit(u, &taken)
        } else {
            free
        };
        if route.is_none() && !leaving.contains(&u.id) {
            continue;
        }
        orders.retain(|o| order_unit(o) != Some(u.id));
        // The only way out needs our own units to make room, or it is never free.
        let on_way = |o: &&UnitView| {
            o.owner == view.me
                && (route.as_ref()).is_some_and(|w| w.needs_room && w.tiles().any(|h| *h == o.pos))
        };
        for o in view.units.iter().filter(on_way) {
            let moving = orders.iter().any(|order| {
                order_unit(order) == Some(o.id)
                    && matches!(order, Order::MoveUnit { .. } | Order::MoveUnitPath { .. })
            });
            if !moving && told.insert(o.id) {
                queue.push_back((o, exit(o, &taken)));
            }
        }
        // Walking out in time beats losing the unit, and losing it beats losing the game to a
        // rival, as long as most of the army is left to fight with. A unit with no way out at all
        // would hold the War up for good, so any soldier outside is enough. One whose way out
        // others take this turn only waits.
        // The War needs a turn of its own once the unit is out.
        let late = (route.as_ref())
            .is_some_and(|w| deadline.is_some_and(|left| w.turns.len() as i32 > left - 1));
        let left_to_fight = if sealed { 0 } else { army_inside };
        let give_up = (sealed || late)
            && leaving.contains(&u.id)
            && (!u.military || army_outside > left_to_fight);
        orders.push(match route {
            _ if give_up => Order::DisbandUnit { unit: u.id },
            Some(way) => {
                taken.extend(way.tiles().next_back());
                way.order(view, u.id)
            }
            None => Order::SkipUnit { unit: u.id },
        });
    }
}

/// A route out of the enemies' land.
struct WayOut {
    /// The tiles it enters on each turn.
    turns: Vec<Vec<Hex>>,
    /// It holds only if our own units standing on it move.
    needs_room: bool,
}

impl WayOut {
    fn tiles(&self) -> impl DoubleEndedIterator<Item = &Hex> {
        self.turns.iter().flatten()
    }

    /// This turn's part of the route.
    fn order(mut self, view: &PlayerView, unit: UnitId) -> Order {
        let mut path = self.turns.swap_remove(0);
        let to = *path.last().expect("a way out has a step");
        // Into unexplored land: first up to its edge, to see it.
        if view.tile(to).is_some_and(|t| t.terrain.is_none()) {
            path.pop();
            let taken = |h: &Hex| {
                view.units.iter().any(|u| u.pos == *h) || view.cities.iter().any(|c| c.pos == *h)
            };
            if path.last().is_none_or(taken) {
                return Order::MoveUnit { unit, to };
            }
        }
        Order::MoveUnitPath {
            unit,
            to: path[path.len() - 1],
            path,
            stop_on_block: true,
        }
    }
}

/// The quickest way to a free tile outside the land of `enemies`, by the movement rules
/// (`quickest_way`): over known tiles if there is one, else into unexplored land, which may be a
/// way out. Our own units are asked to make room only when nothing else works.
fn way_out(
    view: &PlayerView,
    u: &UnitView,
    enemies: &BTreeSet<TeamId>,
    taken: &BTreeSet<Hex>,
) -> Option<WayOut> {
    let free = |h: Hex| {
        !taken.contains(&h) && !(view.units.iter()).any(|o| o.pos == h && o.military == u.military)
    };
    [(false, false), (true, false), (false, true), (true, true)]
        .into_iter()
        .find_map(|(explore, needs_room)| {
            let out = |h: Hex| {
                view.tile(h).is_some_and(|t| {
                    t.terrain.is_none() == explore
                        && t.owner.is_none_or(|o| !enemies.contains(&view.team_of(o)))
                }) && free(h)
            };
            let moves_off = |o: &UnitView| {
                needs_room && o.owner == view.me && !view.cities.iter().any(|c| c.pos == o.pos)
            };
            let turns = quickest_way(view, u, out, moves_off)?;
            Some(WayOut { turns, needs_room })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::Map;
    use legatum_core::{
        GameSetup, GameState, PlayerId, Terrain, UnitKind, VeteranPerk, player_view, resolve_turn,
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

    #[test]
    fn the_brain_orders_the_exit_even_when_it_is_not_planning_a_war() {
        use crate::{Brain, ScriptedBrain};
        let mut s = open_land();
        s.diplomacy.as_mut().unwrap().open_borders.clear();
        let id = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        let view = player_view(&s, ME);
        let mut brain = ScriptedBrain::with_difficulty(
            view.faction_of(ME),
            7,
            ME,
            legatum_core::AiDifficulty::Normal,
        );
        let orders = brain.orders(&view);
        let path = view
            .units
            .iter()
            .find(|u| u.id == id)
            .unwrap()
            .exit_path
            .clone()
            .unwrap();
        assert!(
            orders.contains(&Order::MoveUnitPath {
                unit: id,
                to: *path.last().unwrap(),
                path,
                stop_on_block: true
            }),
            "{orders:?}"
        );
        assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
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

    fn pledge(against: TeamId) -> Order {
        Order::Coalition {
            against,
            join: true,
        }
    }

    /// Three-empire `open_land` variant with a launched coalition pact against `RIVAL` (Team 1)
    /// where Team 2 is already a warring member.
    fn coalition_land() -> GameState {
        let mut setup = GameSetup::all_ai(5);
        setup.width = 24;
        setup.height = 12;
        setup.players.truncate(3);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        setup.rule_experiments.vp_target = Some(5);
        let mut s = blank_game(&setup, Map::new(24, 12, Terrain::Grassland));
        for (p, at) in [(ME, h(2, 5)), (RIVAL, h(9, 5)), (PlayerId(2), h(20, 5))] {
            let settler = spawn_unit(&mut s, p, UnitKind::Settler, at);
            legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        for at in h(9, 5).within(2) {
            s.map.get_mut(at).unwrap().owner = Some(RIVAL);
        }
        legatum_core::missions::fixture::score(&mut s, RIVAL, 4);
        s.vp_holds.insert(TeamId(1), 1);
        s.fought.insert(TeamId(1));
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&[TeamId(0), TeamId(1), TeamId(2)]);
        d.open_borders
            .extend([(TeamId(0), TeamId(1)), (TeamId(1), TeamId(0))]);
        for r in &mut d.relations {
            if r.between(TeamId(1), TeamId(2)) {
                r.state = legatum_core::diplomacy::RelationState::War;
                r.war_id = Some(1);
                r.declarers = vec![TeamId(2)];
            }
        }
        d.pact = Some(legatum_core::diplomacy::pact::CoalitionPact {
            target: TeamId(1),
            members: BTreeMap::from([(TeamId(2), 1)]),
            formed_turn: 1,
            launched: Some(1),
        });
        for r in 2..6 {
            spawn_unit(&mut s, ME, UnitKind::Spearman, h(4, r));
        }
        for i in 0..s.map.len() {
            s.players[0].explored.set(i);
        }
        s.players[0].gold = 500;
        s
    }

    #[test]
    fn coalition_pledge_with_unit_inside_takes_back_pledge_and_moves_unit_out() {
        let mut s = open_land();
        let inside = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        let view = player_view(&s, ME);
        let mut orders = vec![pledge(TeamId(1))];
        leave_first(&view, None, &mut orders);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::Coalition { join: true, .. })),
            "pledge must be taken back while a unit is inside: {orders:?}"
        );
        assert!(
            orders.iter().any(|o| matches!(
                o,
                Order::MoveUnitPath { unit, to, .. }
                    if *unit == inside && s.map.get(*to).unwrap().owner != Some(RIVAL)
            )),
            "unit inside must be ordered out: {orders:?}"
        );
    }

    #[test]
    fn coalition_pledge_with_nobody_inside_keeps_pledge_and_strips_scout_move_in() {
        let mut s = open_land();
        let scout = spawn_unit(&mut s, ME, UnitKind::Scout, h(6, 5));
        assert_eq!(s.map.get(h(6, 5)).unwrap().owner, None);
        assert_eq!(s.map.get(h(7, 5)).unwrap().owner, Some(RIVAL));
        let view = player_view(&s, ME);
        let mut orders = vec![
            pledge(TeamId(1)),
            Order::MoveUnit {
                unit: scout,
                to: h(7, 5),
            },
        ];
        leave_first(&view, None, &mut orders);
        assert_eq!(
            orders,
            [pledge(TeamId(1))],
            "pledge stays and Scout move into target land is stripped"
        );
    }

    #[test]
    fn existing_pledged_member_with_nobody_inside_strips_move_in() {
        let mut s = open_land();
        s.diplomacy.as_mut().unwrap().pact = Some(legatum_core::diplomacy::pact::CoalitionPact {
            target: TeamId(1),
            members: BTreeMap::from([(TeamId(0), 1)]),
            formed_turn: 1,
            launched: None,
        });
        let scout = spawn_unit(&mut s, ME, UnitKind::Scout, h(6, 5));
        let view = player_view(&s, ME);
        let mut orders = vec![Order::MoveUnit {
            unit: scout,
            to: h(7, 5),
        }];
        leave_first(&view, None, &mut orders);
        assert!(
            orders.is_empty(),
            "existing member must not walk into coalition target land: {orders:?}"
        );
    }

    #[test]
    fn coalition_pledge_already_at_war_leaves_pledge_and_moves_untouched() {
        let mut s = open_land();
        for r in &mut s.diplomacy.as_mut().unwrap().relations {
            if r.between(TeamId(0), TeamId(1)) {
                r.state = legatum_core::diplomacy::RelationState::War;
                r.war_id = Some(1);
                r.declarers = vec![TeamId(0)];
            }
        }
        let spear = spawn_unit(&mut s, ME, UnitKind::Spearman, h(6, 5));
        let view = player_view(&s, ME);
        let move_in = Order::MoveUnit {
            unit: spear,
            to: h(7, 5),
        };
        let mut orders = vec![pledge(TeamId(1)), move_in.clone()];
        leave_first(&view, None, &mut orders);
        assert_eq!(
            orders,
            [pledge(TeamId(1)), move_in],
            "already at War with target: pledge and moves stay untouched"
        );
    }

    #[test]
    fn coalition_pledge_with_no_way_out_does_not_pledge_panic_or_emit_exit() {
        let mut s = coalition_land();
        // Keep only one trapped soldier inside RIVAL's land so it cannot walk out or disband.
        s.units.retain(|_, u| u.owner != ME);
        let trapped = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        wall_in(&mut s, &[h(8, 5)]);
        let view = player_view(&s, ME);
        let mut orders = vec![pledge(TeamId(1))];
        leave_first(&view, None, &mut orders);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::Coalition { join: true, .. })),
            "must not pledge while trapped inside: {orders:?}"
        );
        assert_eq!(orders, [Order::SkipUnit { unit: trapped }]);
        assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
        let (next, events) = resolve_turn(&s, &BTreeMap::from([(ME, orders)]));
        assert!(
            !events.iter().any(|e| matches!(
                e,
                legatum_core::Event::Coalition { team, .. } if *team == Some(TeamId(0))
            )),
            "no join or exit event: {events:?}"
        );
        assert!(
            next.diplomacy
                .as_ref()
                .unwrap()
                .pact
                .as_ref()
                .is_none_or(|p| !p.members.contains_key(&TeamId(0)))
        );
    }

    /// Replays three turns matching `2100002` T264–267: a unit inside walks out first, then a
    /// single pledge joins without letting a Scout step back in, and the coalition starts War
    /// with zero `Left` events.
    #[test]
    fn coalition_pledge_resolve_turn_three_turns_joins_once_then_wars_with_no_left() {
        let mut s = coalition_land();
        let inside = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        let scout = spawn_unit(&mut s, ME, UnitKind::Scout, h(6, 5));
        let mut joins = 0u32;
        let mut lefts = 0u32;
        for turn in 0..3 {
            let view = player_view(&s, ME);
            let already_member = view
                .diplomacy
                .pact
                .as_ref()
                .is_some_and(|p| p.members.contains(&TeamId(0)));
            let mut orders = Vec::new();
            if !already_member && !view.teams_at_war(TeamId(0), TeamId(1)) {
                let open = as_if_outside(Cow::Borrowed(&view));
                assert!(
                    open.diplomacy
                        .actions
                        .iter()
                        .any(|a| a.order == declare() && a.blocked_reason.is_none()),
                    "turn {turn}: planner sees declaration open via as_if_outside"
                );
                orders.push(pledge(TeamId(1)));
            }
            if turn >= 1 && !view.teams_at_war(TeamId(0), TeamId(1)) {
                // Attempt to send a Scout back into RIVAL's land on the pledge/launch turn.
                orders.push(Order::MoveUnit {
                    unit: scout,
                    to: h(7, 5),
                });
            }
            leave_first(&view, None, &mut orders);
            assert!(
                validate_orders(&s, ME, &orders).is_empty(),
                "turn {turn}: {orders:?}"
            );
            let (next, events) = resolve_turn(&s, &BTreeMap::from([(ME, orders)]));
            for e in &events {
                if let legatum_core::Event::Coalition { team, change, .. } = e
                    && *team == Some(TeamId(0))
                {
                    match change {
                        legatum_core::diplomacy::pact::PactChange::Joined => joins += 1,
                        legatum_core::diplomacy::pact::PactChange::Left => lefts += 1,
                        _ => {}
                    }
                }
            }
            s = next;
        }
        assert_eq!(joins, 1, "joined once");
        assert_eq!(lefts, 0, "zero coalition Left exits");
        assert!(s.at_war(ME, RIVAL), "coalition started War on RIVAL");
        assert_ne!(
            s.map.get(s.units[&inside].pos).unwrap().owner,
            Some(RIVAL),
            "inside unit walked out"
        );
    }

    #[test]
    fn teammate_unit_inside_keeps_declaration_closed_and_untouched() {
        let mut setup = GameSetup::all_ai(5);
        setup.width = 20;
        setup.height = 12;
        setup.players.truncate(3);
        // Player 0 (ME) and Player 1 (teammate) share Team 0; Player 2 is Team 1 (RIVAL).
        setup.players[0].team = TeamId(0);
        setup.players[1].team = TeamId(0);
        setup.players[2].team = TeamId(1);
        let mut s = blank_game(&setup, Map::new(20, 12, Terrain::Grassland));
        for (p, at) in [
            (ME, h(2, 5)),
            (PlayerId(1), h(2, 10)),
            (PlayerId(2), h(9, 5)),
        ] {
            let settler = spawn_unit(&mut s, p, UnitKind::Settler, at);
            legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        for at in h(9, 5).within(2) {
            s.map.get_mut(at).unwrap().owner = Some(PlayerId(2));
        }
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&[TeamId(0), TeamId(1)]);
        d.open_borders
            .extend([(TeamId(0), TeamId(1)), (TeamId(1), TeamId(0))]);
        let teammate_unit = spawn_unit(&mut s, PlayerId(1), UnitKind::Spearman, h(8, 5));
        for i in 0..s.map.len() {
            s.players[0].explored.set(i);
        }
        let view = player_view(&s, ME);
        // `as_if_outside` must keep the declaration blocked because the unit belongs to a teammate.
        let planned = as_if_outside(Cow::Borrowed(&view));
        let action = planned
            .diplomacy
            .actions
            .iter()
            .find(|a| a.order == declare())
            .expect("DeclareWar action");
        assert!(
            action.blocked_reason.is_some(),
            "teammate unit inside must keep DeclareWar blocked in as_if_outside"
        );
        // `leave_first` drops a same-turn join and never issues an order for the teammate's unit.
        let mut orders = vec![pledge(TeamId(1))];
        leave_first(&view, None, &mut orders);
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::Coalition { join: true, .. })),
            "teammate inside still prevents pledging: {orders:?}"
        );
        assert!(
            !orders.iter().any(|o| order_unit(o) == Some(teammate_unit)),
            "must never order a teammate's unit: {orders:?}"
        );
        assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
    }

    /// Being pledged against a Victory Holder winning in 2 turns (with no units inside its land)
    /// must not impose that holder's deadline on a unit walking out of an unrelated War target.
    #[test]
    fn pledged_holder_deadline_does_not_disband_unit_leaving_unrelated_war_target() {
        let mut setup = GameSetup::all_ai(5);
        setup.width = 24;
        setup.height = 12;
        setup.players.truncate(3);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        setup.rule_experiments.vp_target = Some(5);
        let mut s = blank_game(&setup, Map::new(24, 12, Terrain::Grassland));
        for (p, at) in [(ME, h(2, 5)), (RIVAL, h(20, 5)), (PlayerId(2), h(9, 5))] {
            let settler = spawn_unit(&mut s, p, UnitKind::Settler, at);
            legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
        }
        for at in h(9, 5).within(2) {
            s.map.get_mut(at).unwrap().owner = Some(PlayerId(2));
        }
        // Two Hills out of Team 2's land take 2 turns — too slow for a 2-turn Hold deadline,
        // but completely fine for an ordinary War on Team 2.
        let unit = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        wall_in(&mut s, &[h(8, 5), h(7, 5), h(6, 5)]);
        for at in [h(7, 5), h(6, 5)] {
            s.map.get_mut(at).unwrap().terrain = Terrain::Hills;
        }
        for r in 2..6 {
            spawn_unit(&mut s, ME, UnitKind::Spearman, h(4, r));
        }
        let d = s.diplomacy.as_mut().unwrap();
        d.meet_all(&[TeamId(0), TeamId(1), TeamId(2)]);
        d.open_borders
            .extend([(TeamId(0), TeamId(2)), (TeamId(2), TeamId(0))]);
        d.pact = Some(legatum_core::diplomacy::pact::CoalitionPact {
            target: TeamId(1),
            members: BTreeMap::from([(TeamId(0), 1)]),
            formed_turn: 1,
            launched: None,
        });
        for i in 0..s.map.len() {
            s.players[0].explored.set(i);
        }
        s.players[0].gold = 500;
        let mut view = player_view(&s, ME);
        // Team 1 (pledged target, nobody inside) is winning in 2 turns (`turns_held: 1, needed: 3`).
        about_to_win(&mut view, 3);
        let mut orders = vec![Order::DeclareWar {
            against: TeamId(2),
            breach: false,
        }];
        leave_first(&view, None, &mut orders);
        assert!(
            orders
                .iter()
                .any(|o| matches!(o, Order::MoveUnitPath { unit: id, .. } if *id == unit)),
            "unit leaving unrelated War target must walk out, not be disbanded: {orders:?}"
        );
        assert!(
            !orders
                .iter()
                .any(|o| matches!(o, Order::DisbandUnit { unit: id } if *id == unit)),
            "must not disband under unrelated pledged holder's deadline: {orders:?}"
        );
        assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
    }

    /// `open_land` with a rival ally: empire 2 owns every tile within three of `(9, 5)` and
    /// defends empire 1; empire 3 is our ally. Our Spearman stands beside 2's city.
    fn defended() -> (GameState, UnitId) {
        defended_among(4)
    }

    /// `defended` with `empires` empires, each after the fourth far away and allied with nobody.
    fn defended_among(empires: usize) -> (GameState, UnitId) {
        let mut setup = GameSetup::all_ai(5);
        setup.width = 30;
        setup.height = 14;
        setup.players.truncate(empires);
        for (i, p) in setup.players.iter_mut().enumerate() {
            p.team = TeamId(i as u8);
        }
        let mut s = blank_game(&setup, Map::new(30, 14, Terrain::Grassland));
        let capitals = [h(2, 5), h(20, 5), h(9, 5), h(26, 10), h(26, 2)];
        for (p, at) in (0u8..).zip(capitals).take(empires) {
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

    /// Two empires defend one we haven't met, and let us pass. Our unit must not step from the
    /// land of one into the other's and back. The way out ends on open land, or on that of an
    /// ally or of an empire no unknown one would defend, before that of another defender.
    #[test]
    fn a_unit_leaves_the_land_of_both_defenders_of_an_unmet_empire() {
        use legatum_core::diplomacy::RelationState::{Alliance, Peace};
        // Empire 4 owns the last tile, or nobody does, or there is no such tile.
        for (open, fourth) in [
            (true, None),
            (true, Some(Alliance)),
            (true, Some(Peace)),
            (false, None),
        ] {
            let (mut s, unit) = defended_among(5);
            let road = [h(8, 5), h(7, 5), h(6, 5), h(5, 5)];
            wall_in(&mut s, &road[..if open { 4 } else { 2 }]);
            for (at, owner) in road
                .into_iter()
                .zip([Some(2), Some(3), Some(3), fourth.map(|_| 4)])
            {
                s.map.get_mut(at).unwrap().owner = owner.map(PlayerId);
            }
            // The coalition's target.
            s.setup.rule_experiments.vp_target = Some(5);
            legatum_core::missions::fixture::score(&mut s, RIVAL, 4);
            let d = s.diplomacy.as_mut().unwrap();
            d.contacts = Some(Default::default());
            d.meet_all(&[TeamId(0), TeamId(2), TeamId(3), TeamId(4)]);
            d.meet_all(&[TeamId(1), TeamId(2), TeamId(3)]);
            d.open_borders
                .extend([(TeamId(0), TeamId(3)), (TeamId(0), TeamId(4))]);
            for r in &mut d.relations {
                if r.between(TeamId(0), TeamId(3)) {
                    r.state = Peace;
                }
                if r.between(TeamId(1), TeamId(3)) {
                    r.state = Alliance;
                }
                if r.between(TeamId(0), TeamId(4)) {
                    r.state = fourth.unwrap_or(Peace);
                }
            }
            let fewest = engine_turns_out(&s, unit, &[1, 2, 3]);
            assert_eq!(fewest.is_some(), open);
            for _ in 0..fewest.unwrap_or(1) {
                let view = legatum_core::ai_view(&s, ME);
                assert!(view.unmet_team(TeamId(1)));
                let mut orders = vec![declare()];
                leave_first(&view, None, &mut orders);
                assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
                s = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
            }
            let at = s.units.get(&unit).expect("it is not disbanded").pos;
            if open {
                assert!(outside(&s, at, &[1, 2, 3]), "{:?}", at.to_offset());
            } else {
                assert_eq!(at, h(7, 5));
            }
        }
    }

    /// A step onto our ally's land is out in time, though open land is too far.
    #[test]
    fn an_allys_land_is_a_way_out_in_time_for_a_war_on_an_unmet_empire() {
        let (mut s, unit) = defended();
        s.players[0].faction = legatum_core::Faction::India;
        let road = [h(8, 5), h(7, 5), h(6, 5), h(5, 5)];
        wall_in(&mut s, &road);
        for (at, owner) in road.into_iter().zip([Some(2), Some(3), Some(3), None]) {
            s.map.get_mut(at).unwrap().owner = owner.map(PlayerId);
        }
        s.map.get_mut(h(6, 5)).unwrap().terrain = Terrain::Hills;
        s.setup.rule_experiments.vp_target = Some(5);
        legatum_core::missions::fixture::score(&mut s, RIVAL, 4);
        let d = s.diplomacy.as_mut().unwrap();
        d.contacts = Some(Default::default());
        d.meet_all(&[TeamId(0), TeamId(2), TeamId(3)]);
        let mut view = legatum_core::ai_view(&s, ME);
        assert!(view.unmet_team(TeamId(1)));
        about_to_win(&mut view, 3);
        let mut orders = vec![declare()];
        leave_first(&view, None, &mut orders);
        s = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
        assert_eq!(s.units.get(&unit).map(|u| u.pos), Some(h(7, 5)));
        assert!(validate_orders(&s, ME, &[declare()]).is_empty());
    }

    /// The empire about to win may be one we haven't met, and its ally's land one we have.
    #[test]
    fn a_war_on_an_unmet_empire_waits_only_when_it_may_be_declared() {
        let (mut s, unit) = defended();
        let d = s.diplomacy.as_mut().unwrap();
        d.contacts = Some(Default::default());
        d.meet_all(&[TeamId(0), TeamId(2), TeamId(3)]);
        let held = |v: &PlayerView| {
            v.diplomacy
                .units_inside
                .iter()
                .any(|u| u.order == declare())
        };
        // Not the coalition's target: a planner may not declare on it, units inside or not.
        let view = legatum_core::ai_view(&s, ME);
        assert!(held(&player_view(&s, ME)) && !held(&view));
        let planned = as_if_outside(Cow::Borrowed(&view));
        let action = (planned.diplomacy.actions.iter()).find(|a| a.order == declare());
        assert!(action.unwrap().blocked_reason.is_some());
        // The coalition's target: the unit leaves the defender's land, then the War is open.
        s.diplomacy.as_mut().unwrap().pact = Some(legatum_core::diplomacy::pact::CoalitionPact {
            target: TeamId(1),
            members: BTreeMap::new(),
            formed_turn: s.turn,
            launched: None,
        });
        let view = legatum_core::ai_view(&s, ME);
        assert!(held(&view) && view.unmet_team(TeamId(1)));
        let mut orders = vec![declare()];
        leave_first(&view, None, &mut orders);
        let [Order::MoveUnitPath { unit: moved, .. }] = &orders[..] else {
            panic!("{orders:?}")
        };
        assert_eq!(*moved, unit);
        let turns = engine_turns_out(&s, unit, &[2]).expect("a way out");
        let mut now = s;
        for _ in 0..turns {
            let view = legatum_core::ai_view(&now, ME);
            let mut orders = vec![declare()];
            leave_first(&view, None, &mut orders);
            now = resolve_turn(&now, &BTreeMap::from([(ME, orders)])).0;
        }
        assert!(outside(&now, now.units[&unit].pos, &[2]));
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

    /// While a rival holds its victory target, Normal opens no side war (#3937). Its own unit in the
    /// holder's land doesn't turn it to one: it walks out, then declares on the holder.
    #[test]
    fn normal_leaves_the_holders_land_and_opens_no_side_war_meanwhile() {
        use crate::scripted::Planner;
        use legatum_core::diplomacy::RelationState;
        let (mut s, unit) = defended();
        let (holder, side) = (TeamId(1), TeamId(2));
        let d = s.diplomacy.as_mut().unwrap();
        for r in &mut d.relations {
            r.state = RelationState::Peace;
        }
        d.open_borders.insert((TeamId(0), holder));
        // Beside the holder's city.
        s.units.get_mut(&unit).unwrap().pos = h(19, 5);
        for turn in 0..2 {
            let mut view = player_view(&s, ME);
            about_to_win(&mut view, 10);
            // A capital is worth a side war; an ordinary city isn't.
            for i in 0..view.cities.len() {
                if view.team_of(view.cities[i].owner) == side {
                    let c = &mut view.cities[i];
                    (c.is_capital, c.original_capital, c.original_capital_of) =
                        (false, false, None);
                }
            }
            let open = as_if_outside(Cow::Borrowed(&view));
            let rome = legatum_core::Faction::Rome;
            let mut planner = Planner::new(&open, crate::Knobs::for_faction(rome), rome, 7);
            planner.difficulty = legatum_core::AiDifficulty::Normal;
            assert!(planner.rival_hold_blocks_discretionary_side_war(side));
            planner.plan_diplomacy();
            let mut orders = std::mem::take(&mut planner.orders);
            let wars = |orders: &[Order]| -> Vec<Order> {
                let war = |o: &&Order| matches!(o, Order::DeclareWar { .. });
                orders.iter().filter(war).cloned().collect()
            };
            assert_eq!(wars(&orders), [declare()]);
            leave_first(&view, None, &mut orders);
            let expected = if turn == 0 { vec![] } else { vec![declare()] };
            assert_eq!(wars(&orders), expected);
            orders.retain(|o| order_unit(o) == Some(unit));
            s = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
            let land = s.map.get(s.units[&unit].pos).unwrap().owner;
            assert!(turn == 1 || land != Some(RIVAL), "it walked out");
        }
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
        assert!(
            (orders.iter()).any(|o| matches!(o, Order::MoveUnitPath { unit, .. } if *unit == id)),
            "{orders:?}"
        );
    }

    fn orders_for(s: &GameState) -> Vec<Order> {
        let mut orders = vec![declare()];
        let view = player_view(s, ME);
        leave_first(&view, None, &mut orders);
        crate::plan_exits(&view, &mut orders);
        let errors = validate_orders(s, ME, &orders);
        assert!(errors.is_empty(), "{errors:?} for {orders:?}");
        orders
    }

    /// An ally's soldier in the only way out is walked past, as the movement rules allow, unless
    /// the unit can't pay for the whole crossing in one turn.
    #[test]
    fn a_way_out_past_an_allied_soldier_is_walked() {
        for hills in [false, true] {
            let (mut s, unit) = defended();
            let d = s.diplomacy.as_mut().unwrap();
            d.open_borders
                .extend([(TeamId(2), TeamId(3)), (TeamId(3), TeamId(2))]);
            wall_in(&mut s, &[h(8, 5), h(7, 5), h(6, 5)]);
            s.map.get_mut(h(6, 5)).unwrap().owner = None;
            if hills {
                for at in [h(7, 5), h(6, 5)] {
                    s.map.get_mut(at).unwrap().terrain = Terrain::Hills;
                }
            }
            spawn_unit(&mut s, PlayerId(3), UnitKind::Spearman, h(7, 5));
            let orders = orders_for(&s);
            assert_eq!(engine_turns_out(&s, unit, &[1, 2]).is_some(), !hills);
            if hills {
                assert_eq!(orders, [Order::DisbandUnit { unit }]);
                continue;
            }
            let next = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
            assert_eq!(next.units[&unit].pos, h(6, 5));
        }
    }

    #[test]
    fn a_way_out_through_an_allied_city_is_walked() {
        let (mut s, unit) = defended();
        s.units.get_mut(&unit).unwrap().pos = h(25, 10);
        for i in 0..s.map.len() {
            let at = s.map.hex_at(i);
            if at.distance(h(25, 10)) == 1 && at != h(26, 10) {
                s.map.get_mut(at).unwrap().terrain = Terrain::Mountains;
            }
        }
        s.map.get_mut(h(25, 10)).unwrap().owner = Some(PlayerId(2));
        let orders = orders_for(&s);
        let next = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
        let at = next.units[&unit].pos;
        assert_eq!(at.distance(h(26, 10)), 1);
        assert_ne!(at, h(25, 10));
    }

    /// The soldier that freed an ally's city guards it. It walks out of the city, then the War starts.
    #[test]
    fn a_guard_leaves_the_city_it_freed_before_a_betrayal() {
        let mut s = open_land();
        let relation = &mut s.diplomacy.as_mut().unwrap().relations[0];
        relation.state = legatum_core::diplomacy::RelationState::Alliance;
        relation.security = Some(legatum_core::diplomacy::SecurityTreaty {
            id: 1,
            started_turn: 0,
            protected_until: 0,
            coalition_target: None,
        });
        let guard = spawn_unit(&mut s, ME, UnitKind::Spearman, h(9, 5));
        let betray = Order::DeclareWar {
            against: TeamId(1),
            breach: true,
        };
        for _ in 0..6 {
            if s.at_war(ME, RIVAL) {
                break;
            }
            let mut orders = vec![betray.clone()];
            leave_first(&player_view(&s, ME), None, &mut orders);
            assert!(validate_orders(&s, ME, &orders).is_empty(), "{orders:?}");
            // Until it declares, it is still an ally that has betrayed nobody.
            let d = s.diplomacy.as_ref().unwrap();
            assert!(d.relations[0].security.is_some() && d.betrayals.is_empty());
            s = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
        }
        assert!(s.at_war(ME, RIVAL));
        assert_eq!(s.diplomacy.as_ref().unwrap().betrayals.len(), 1);
        assert_ne!(s.map.get(s.units[&guard].pos).unwrap().owner, Some(RIVAL));
    }

    /// Two Hills take a Spearman two turns, and the War needs a turn of its own after that.
    #[test]
    fn a_way_out_that_leaves_no_turn_for_the_war_is_not_walked() {
        let mut s = open_land();
        let unit = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        wall_in(&mut s, &[h(8, 5), h(7, 5), h(6, 5)]);
        for at in [h(7, 5), h(6, 5)] {
            s.map.get_mut(at).unwrap().terrain = Terrain::Hills;
        }
        for (turns_needed, walks) in [(3, false), (4, true)] {
            let mut view = player_view(&s, ME);
            about_to_win(&mut view, turns_needed);
            let mut orders = vec![declare()];
            leave_first(&view, None, &mut orders);
            let gives_up = orders == [Order::DisbandUnit { unit }];
            assert_eq!(gives_up, !walks, "{turns_needed}: {orders:?}");
        }
    }

    /// A road gives a unit that starts on it one more move, so three tiles take one turn.
    #[test]
    fn a_way_out_along_a_road_is_walked_in_a_hold() {
        let mut s = open_land();
        s.players[0].faction = legatum_core::Faction::India;
        let unit = spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        wall_in(&mut s, &[h(8, 5), h(7, 5), h(6, 5), h(5, 5)]);
        s.map.get_mut(h(6, 5)).unwrap().owner = Some(RIVAL);
        legatum_core::roads::connect(&mut s.map, h(8, 5), &[h(5, 5)]);
        legatum_core::rules::units::reset_turn(&mut s);
        let mut view = player_view(&s, ME);
        about_to_win(&mut view, 3);
        let mut orders = vec![declare()];
        leave_first(&view, None, &mut orders);
        let next = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
        assert_eq!(next.units.get(&unit).map(|u| u.pos), Some(h(5, 5)));
    }

    /// With Railways a unit has moves to spare after leaving the road, but passing a friend may
    /// cost only its base moves: the longer way round gets out this turn, the short one doesn't.
    #[test]
    fn a_way_out_does_not_pass_an_ally_on_a_railways_extra_moves() {
        let (mut s, unit) = defended();
        s.players[0].faction = legatum_core::Faction::India;
        (s.players[0].techs).insert(legatum_core::TechId::Railways);
        s.diplomacy
            .as_mut()
            .unwrap()
            .open_borders
            .extend([(TeamId(2), TeamId(3)), (TeamId(3), TeamId(2))]);
        let (near, far) = (h(7, 4), h(6, 4));
        wall_in(&mut s, &[h(8, 5), h(7, 5), h(6, 5), h(5, 5), near, far]);
        for at in [near, far] {
            let tile = s.map.get_mut(at).unwrap();
            (tile.terrain, tile.owner) = (Terrain::Grassland, Some(PlayerId(2)));
        }
        s.map.get_mut(h(5, 5)).unwrap().owner = None;
        s.map.get_mut(h(6, 5)).unwrap().terrain = Terrain::Hills;
        spawn_unit(&mut s, PlayerId(3), UnitKind::Spearman, h(6, 5));
        legatum_core::roads::connect(&mut s.map, h(8, 5), &[h(9, 5)]);
        legatum_core::rules::units::reset_turn(&mut s);
        let mut view = player_view(&s, ME);
        about_to_win(&mut view, 3);
        let mut orders = vec![declare()];
        leave_first(&view, None, &mut orders);
        let next = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
        assert_eq!(next.units.get(&unit).map(|u| u.pos), Some(h(5, 5)));
    }

    /// A Settler of an empire we fight, alone on the only way out, is captured on the way; a
    /// guarded one is an enemy army in the way.
    #[test]
    fn a_soldier_leaves_by_capturing_a_lone_enemy_settler() {
        for guarded in [false, true] {
            let (mut s, unit) = defended();
            for r in &mut s.diplomacy.as_mut().unwrap().relations {
                if r.between(TeamId(0), TeamId(3)) {
                    r.state = legatum_core::diplomacy::RelationState::War;
                }
            }
            wall_in(&mut s, &[h(8, 5), h(7, 5)]);
            s.map.get_mut(h(7, 5)).unwrap().owner = None;
            spawn_unit(&mut s, PlayerId(3), UnitKind::Settler, h(7, 5));
            if guarded {
                spawn_unit(&mut s, PlayerId(3), UnitKind::Spearman, h(7, 5));
            }
            let orders = orders_for(&s);
            if guarded {
                assert_eq!(orders, [Order::DisbandUnit { unit }]);
                continue;
            }
            let next = resolve_turn(&s, &BTreeMap::from([(ME, orders)])).0;
            assert_eq!(next.units.get(&unit).map(|u| u.pos), Some(h(7, 5)));
        }
    }

    /// Starting on a road, the extra moves pay for passing a friendly unit too (#4376).
    #[test]
    fn a_way_out_passes_an_ally_on_a_roads_extra_moves() {
        for road in [false, true] {
            let (mut s, unit) = defended();
            s.players[0].faction = legatum_core::Faction::India;
            wall_in(&mut s, &[h(8, 5), h(7, 5), h(6, 5)]);
            for at in [h(7, 5), h(6, 5)] {
                s.map.get_mut(at).unwrap().owner = None;
            }
            s.map.get_mut(h(6, 5)).unwrap().terrain = Terrain::Hills;
            // It can't end on the friend's tile, so it needs three moves in one turn.
            spawn_unit(&mut s, ME, UnitKind::Spearman, h(7, 5));
            if road {
                legatum_core::roads::connect(&mut s.map, h(8, 5), &[h(9, 5)]);
            }
            legatum_core::rules::units::reset_turn(&mut s);
            let view = player_view(&s, ME);
            let u = view.units.iter().find(|u| u.id == unit).unwrap();
            let teams = BTreeSet::from([TeamId(1), TeamId(2)]);
            let way = way_out(&view, u, &teams, &BTreeSet::new()).filter(|w| !w.needs_room);
            assert_eq!(way.is_some(), road);
            assert_eq!(engine_turns_out(&s, unit, &[1, 2]), road.then_some(1));
        }
    }

    /// The route search assumes the other pieces stand still. Freeze their
    /// automatic withdrawals too, then run the ordinary movement phase.
    fn move_one(mut s: GameState, unit: UnitId, order: &[Order]) -> GameState {
        use legatum_core::rules::{movement, units};
        let mut events = vec![];
        units::reset_turn(&mut s);
        units::apply_unit_orders(&mut s, &BTreeMap::from([(ME, order)]), &mut events);
        for other in s.units.values_mut().filter(|o| o.id != unit) {
            other.goto = None;
            other.path.clear();
            other.path_stop_on_block = false;
        }
        movement::resolve_movement(&mut s, &mut events);
        s
    }

    /// The fewest turns after which the engine has `unit` outside the land of `enemies`, over every
    /// row of legal confirmed routes that attacks nobody, while everyone else stands still.
    fn engine_turns_out(s: &GameState, unit: UnitId, enemies: &[u8]) -> Option<usize> {
        let mut seen = BTreeSet::from([s.units[&unit].pos]);
        let mut next: Vec<Hex> = seen.iter().copied().collect();
        for turn in 1.. {
            for from in std::mem::take(&mut next) {
                let mut at_from = s.clone();
                // Whoever stood there was captured on the way in.
                at_from
                    .units
                    .retain(|_, u| u.pos != from || u.owner == ME || !s.at_war(ME, u.owner));
                at_from.units.get_mut(&unit).unwrap().pos = from;
                let u = &at_from.units[&unit];
                // No turn starts with more than two moves over the unit's own.
                let budget = s.unit_moves_of(u) + 2;
                let mut routes = vec![(vec![], 0)];
                while let Some((path, spent)) = routes.pop() {
                    let end = path.last().copied().unwrap_or(from);
                    for to in end.neighbors() {
                        let Some(cost) = s.unit_edge_cost(u, end, to) else {
                            continue;
                        };
                        if to != from && spent < budget && !path.contains(&to) {
                            let longer = path.iter().copied().chain([to]).collect();
                            routes.push((longer, spent + cost));
                        }
                    }
                    let guarded = |o: &legatum_core::state::Unit| {
                        o.pos == end
                            && s.at_war(ME, o.owner)
                            && legatum_core::rules::is_military(o.kind)
                    };
                    let order = [Order::MoveUnitPath {
                        unit,
                        to: end,
                        path,
                        stop_on_block: true,
                    }];
                    if seen.contains(&end)
                        || at_from.units.values().any(guarded)
                        || s.city_at(end).is_some_and(|c| s.at_war(ME, c.owner))
                        || !validate_orders(&at_from, ME, &order).is_empty()
                    {
                        continue;
                    }
                    let moved = move_one(at_from.clone(), unit, &order);
                    let at = moved.units[&unit].pos;
                    if at != from && outside(s, at, enemies) {
                        return Some(turn);
                    }
                    if seen.insert(at) {
                        next.push(at);
                    }
                }
            }
            if next.is_empty() {
                return None;
            }
        }
        None
    }

    /// Whether `path` passes friendly units from a road at more than the unit's own moves (#4376).
    fn crosses_on_road_moves(s: &GameState, unit: UnitId, path: &[Hex]) -> bool {
        let u = &s.units[&unit];
        let military = legatum_core::rules::is_military(u.kind);
        let friend = |h: Hex| {
            s.units.values().any(|o| {
                o.pos == h
                    && [ME, PlayerId(3)].contains(&o.owner)
                    && legatum_core::rules::is_military(o.kind) == military
            })
        };
        let (mut from, mut price, mut on_road) = (u.pos, 0, false);
        for (i, &h) in path.iter().enumerate() {
            if price == 0 {
                on_road = s.map.is_road(from);
            }
            price += s.unit_edge_cost(u, from, h).unwrap();
            if !friend(h) {
                let crossed = i > 0 && friend(from);
                if crossed && on_road && price > s.unit_moves_of(u) {
                    return true;
                }
                price = 0;
            }
            from = h;
        }
        false
    }

    fn outside(s: &GameState, at: Hex, enemies: &[u8]) -> bool {
        (s.map.get(at).unwrap().owner).is_none_or(|o| !enemies.contains(&o.0))
    }

    /// Small random maps, with mountains, water, roads, borders, and allied, neutral, rival and
    /// enemy units in the way, for every people, with the technologies and promotions that add
    /// moves: the engine has the unit outside when the AI's route says so and never sooner, and
    /// whenever the AI gives a unit up, the engine has no legal way out for it either.
    #[test]
    fn the_way_out_is_the_engines_own() {
        let (mut given_up, mut walked, mut timed, mut slow) = (0, 0, 0, 0);
        let mut road_crossings = 0;
        for seed in 0..2_000u64 {
            let mut rng = legatum_core::rng::Rng::new(seed);
            let mut roll = |n: i64| rng.range(0, n - 1);
            let mut setup = GameSetup::all_ai(seed);
            setup.width = 9;
            setup.height = 7;
            setup.players.truncate(4);
            for (i, p) in setup.players.iter_mut().enumerate() {
                p.team = TeamId(i as u8);
            }
            let mut map = Map::new(9, 7, Terrain::Grassland);
            for t in &mut map.tiles {
                t.terrain = match roll(10) {
                    0..=3 => Terrain::Mountains,
                    4 => Terrain::Hills,
                    5 => Terrain::Forest,
                    6 if roll(2) == 0 => Terrain::Coast,
                    _ => Terrain::Grassland,
                };
            }
            let mut s = blank_game(&setup, map);
            let cities = [
                h(0, 0),
                h(4, 3),
                h(8, 6),
                [h(8, 0), h(0, 6)][roll(2) as usize],
            ];
            for (p, at) in cities.into_iter().enumerate() {
                s.map.get_mut(at).unwrap().terrain = Terrain::Grassland;
                let settler = spawn_unit(&mut s, PlayerId(p as u8), UnitKind::Settler, at);
                legatum_core::rules::cities::found_city(&mut s, settler, &mut vec![]).unwrap();
            }
            for i in 0..s.map.len() {
                let (at, t) = (s.map.hex_at(i), roll(10));
                let tile = s.map.get_mut(at).unwrap();
                if tile.city.is_none() {
                    tile.owner = match t {
                        0..=4 => Some(RIVAL),
                        5 => Some(PlayerId(2)),
                        6 => Some(PlayerId(3)),
                        _ => None,
                    };
                }
                if roll(5) == 0 && s.map.get(at).unwrap().terrain.is_land() {
                    s.map.get_mut(at).unwrap().road = 1;
                    s.map.roaded = true;
                }
                s.players[0].explored.set(i);
            }
            let teams = s.teams();
            let d = s.diplomacy.as_mut().unwrap();
            d.meet_all(&teams);
            for other in [1, 2] {
                if roll(3) > 0 {
                    d.open_borders
                        .extend([(TeamId(0), TeamId(other)), (TeamId(other), TeamId(0))]);
                }
            }
            for r in &mut d.relations {
                // Half the time 2 defends the target; 3 is our ally or our enemy.
                if r.between(TeamId(0), TeamId(3)) && seed % 3 == 0 {
                    r.state = legatum_core::diplomacy::RelationState::War;
                } else if r.between(TeamId(0), TeamId(3))
                    || r.between(TeamId(1), TeamId(2)) && seed % 2 == 0
                {
                    r.state = legatum_core::diplomacy::RelationState::Alliance;
                }
            }
            s.players[0].gold = 900;
            s.players[0].faction = legatum_core::Faction::ALL[roll(13) as usize];
            for tech in [
                legatum_core::TechId::Railways,
                legatum_core::TechId::Sailing,
            ] {
                if roll(2) == 0 {
                    s.players[0].techs.insert(tech);
                }
            }
            spawn_unit(&mut s, ME, UnitKind::Spearman, h(0, 0));
            for _ in 0..14 {
                let at = s.map.hex_at(roll(63) as usize);
                let (kind, perk) = [
                    (UnitKind::Spearman, Some(VeteranPerk::Vanguard)),
                    (UnitKind::Horseman, Some(VeteranPerk::Raider)),
                    (UnitKind::Archer, Some(VeteranPerk::FieldBattery)),
                    (UnitKind::Settler, None),
                ][roll(4) as usize];
                let owner = [0, 0, 0, 3, 3, 1, 2][roll(7) as usize];
                let open = s.map.get(at).unwrap().terrain.move_cost().is_some();
                if open && s.city_at(at).is_none() && !s.units.values().any(|u| u.pos == at) {
                    let id = spawn_unit(&mut s, PlayerId(owner), kind, at);
                    let perk = perk.filter(|_| roll(3) == 0);
                    s.units.get_mut(&id).unwrap().promotions.extend(perk);
                }
            }
            // A unit on a road whose only way on is past a friend on hills, which only the road's
            // extra moves pay for (#4376).
            let inside = |u: &&legatum_core::state::Unit| {
                u.owner == ME && s.map.get(u.pos).unwrap().owner == Some(RIVAL)
            };
            if let Some((from, kind)) = (s.units.values().find(inside))
                .map(|u| (u.pos, u.kind))
                .filter(|_| seed % 16 == 0)
            {
                let free = |at: &Hex| s.map.get(*at).is_some_and(|t| t.city.is_none());
                let beside: Vec<Hex> = from.neighbors().into_iter().filter(free).collect();
                let friend = beside[roll(beside.len() as i64) as usize];
                s.units.retain(|_, u| !beside.contains(&u.pos));
                for at in beside {
                    let t = s.map.get_mut(at).unwrap();
                    (t.terrain, t.road) = (Terrain::Mountains, 0);
                }
                s.map.get_mut(friend).unwrap().terrain = Terrain::Hills;
                spawn_unit(&mut s, ME, kind, friend);
                s.map.get_mut(from).unwrap().road = 1;
                s.map.roaded = true;
            }
            let blocked = player_view(&s, ME)
                .diplomacy
                .units_inside
                .iter()
                .any(|u| u.order == declare());
            if !blocked {
                continue;
            }
            let enemies: &[u8] = if seed % 2 == 0 { &[1, 2] } else { &[1] };
            if seed % 8 == 0 {
                let view = player_view(&s, ME);
                // Nobody can plan around a unit hidden by the fog.
                let mut known = s.clone();
                (known.units).retain(|id, _| view.units.iter().any(|u| u.id == *id));
                let teams = enemies.iter().map(|e| TeamId(*e)).collect();
                for u in view.units.iter().filter(|u| u.owner == ME) {
                    if outside(&s, u.pos, enemies) {
                        continue;
                    }
                    let ours = way_out(&view, u, &teams, &BTreeSet::new())
                        .filter(|w| !w.needs_room)
                        .map(|w| w.turns);
                    let engine = engine_turns_out(&known, u.id, enemies);
                    let what = format!("seed {seed}: {:?} at {:?}", u.kind, u.pos);
                    let Some(turns) = ours else {
                        assert_eq!(engine, None, "{what}");
                        continue;
                    };
                    assert!(engine.is_none_or(|e| turns.len() <= e), "{what}");
                    let mut walk = known.clone();
                    for path in &turns {
                        road_crossings += usize::from(crosses_on_road_moves(&walk, u.id, path));
                        let order = [Order::MoveUnitPath {
                            unit: u.id,
                            to: path[path.len() - 1],
                            path: path.clone(),
                            stop_on_block: true,
                        }];
                        assert!(validate_orders(&walk, ME, &order).is_empty(), "{what}");
                        walk = move_one(walk, u.id, &order);
                        assert_eq!(walk.units[&u.id].pos, path[path.len() - 1], "{what}");
                    }
                    assert!(outside(&s, walk.units[&u.id].pos, enemies), "{what}");
                    timed += 1;
                    slow += usize::from(turns.len() > 1);
                }
            }
            for o in orders_for(&s) {
                match o {
                    Order::DisbandUnit { unit } => {
                        given_up += 1;
                        assert!(
                            engine_turns_out(&s, unit, enemies).is_none(),
                            "seed {seed}: {:?} at {:?} could walk out",
                            s.units[&unit].kind,
                            s.units[&unit].pos
                        );
                    }
                    Order::MoveUnitPath { .. } => walked += 1,
                    _ => {}
                }
            }
        }
        assert!(
            given_up > 50 && walked > 200 && timed > 100 && slow > 20 && road_crossings > 5,
            "{given_up} given up, {walked} walked, {timed} timed, {slow} over a turn, \
             {road_crossings} crossings on a road's extra moves"
        );
    }

    #[test]
    fn leave_first_drops_move_unit_path_crossing_held_enemy_land() {
        let mut s = open_land();
        // Unit inside RIVAL land holds up the War declaration.
        spawn_unit(&mut s, ME, UnitKind::Spearman, h(8, 5));
        // Second unit outside RIVAL land with a MoveUnitPath that steps through RIVAL land
        // (`h(8, 4)`) to an unowned destination (`h(7, 4)`): once DeclareWar is retracted,
        // crossing closed RIVAL borders must be dropped even though `to` is outside RIVAL land.
        s.diplomacy.as_mut().unwrap().open_borders.clear();
        let crosser = spawn_unit(&mut s, ME, UnitKind::Horseman, h(9, 4));
        s.map.get_mut(h(9, 4)).unwrap().owner = None;
        s.map.get_mut(h(8, 4)).unwrap().owner = Some(RIVAL);
        s.map.get_mut(h(7, 4)).unwrap().owner = None;
        let view = player_view(&s, ME);
        let mut orders = vec![
            declare(),
            Order::MoveUnitPath {
                unit: crosser,
                to: h(7, 4),
                path: vec![h(8, 4), h(7, 4)],
                stop_on_block: true,
            },
        ];
        leave_first(&view, None, &mut orders);
        assert!(
            !orders.iter().any(|o| order_unit(o) == Some(crosser)),
            "MoveUnitPath stepping through held enemy land must be dropped: {orders:?}"
        );
        assert!(
            validate_orders(&s, ME, &orders).is_empty(),
            "surviving orders must validate cleanly: {:?}",
            validate_orders(&s, ME, &orders)
        );
    }
}
