//! The caravans a player sees on the 3D map: which road each load follows, and how much it carries.
//!
//! Food is pooled, so no rule says whose Food feeds whom. This picks one answer for the picture: what a city
//! gives up beyond what comes back to it goes to the nearest cities that gain. Every city that gains is sent
//! exactly what it gains (the road bonus included), and no other city is sent anything. Production sent over
//! open roads (Byzantium's capital supply and active Factory corridors) uses the same caravans and sums into
//! the same stream on matching paths. A deal names two empires and no city. Its Food takes the shortest open
//! road between a city of each, only from or to the road network that the forecast says supplies or gets it.
//! From there the viewer's own caravans carry on, unless that city shares in no network and the Food ends there.
//! Nothing in the rules reads this.
use crate::bitset::BitSet;
use crate::food::{Flow, Leg};
use crate::industry::CorridorView;
use crate::roads::{self, CommercialSight};
use crate::state::GameState;
use crate::types::{CityId, PlayerId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caravan {
    /// A directed road, clipped to current sight for other empires’ traffic.
    pub path: Vec<u32>,
    /// Own Food and Production load, or a coarse frequency for passing traffic.
    pub load: i32,
    /// The sender's era, 0-based. Public.
    pub era: u8,
}

/// One stretch in sight of the road that a scholar takes to the viewer from an empire whose knowledge makes the viewer's
/// current research cheaper.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scholar {
    pub from: PlayerId,
    pub path: Vec<u32>,
    /// The sender's era, 0-based. Public.
    pub era: u8,
    /// What everyone who teaches the technology takes off its price together, in percent.
    pub percent: i32,
}

/// The parties are needed to count a shipment once. They never enter a player view.
#[derive(Debug)]
pub(crate) struct Shipment {
    from: PlayerId,
    to: PlayerId,
    pub caravan: Caravan,
}

/// Each empire's picture of its own goods, shared only within this snapshot.
#[derive(Debug)]
pub(crate) struct Traffic(BTreeMap<PlayerId, Vec<Shipment>>);

impl Traffic {
    pub fn new(
        state: &GameState,
        sight: &BTreeMap<crate::types::TeamId, BitSet>,
        me: PlayerId,
        own: Vec<Shipment>,
    ) -> Self {
        let mut pictures = BTreeMap::from([(me, own)]);
        for p in state.players.iter().filter(|p| p.alive && p.id != me) {
            let Some(seen) = sight.get(&p.team) else {
                continue;
            };
            let state = &*crate::deal_start::DealStart::carried(state, p.id);
            let corridors = if state.setup.rule_experiments.industry {
                crate::industry::view_with_vision(state, p.id, seen, None).active_corridors
            } else {
                Vec::new()
            };
            let capital_prod = crate::industry::seen_supply(state, p.id);
            let (food, legs) = crate::food::forecast_flows_and_legs(state, p.id, None);
            let trades = trades(p.id, legs);
            let roads = CommercialSight::with_visible(state, p.id, seen.clone());
            let known = state
                .cities
                .values()
                .filter(|c| {
                    state.map.index(c.pos).is_some_and(|i| {
                        seen.get(i)
                            || p.explored.get(i)
                            || p.tile_memory.get(i).is_some_and(Option::is_some)
                    })
                })
                .map(|c| c.id)
                .collect();
            pictures.insert(
                p.id,
                caravans(
                    state,
                    p.id,
                    &roads,
                    &food,
                    &trades,
                    &capital_prod,
                    &corridors,
                    &known,
                ),
            );
        }
        Self(pictures)
    }

    /// Keep both sides of my own deals as I see them. Everyone else's shipments
    /// come only from the sender. A gap in sight must leave no link between runs.
    pub fn visible(&self, me: PlayerId, sees: impl Fn(usize) -> bool) -> Vec<Caravan> {
        let mut own = Vec::new();
        let mut passing = BTreeMap::new();
        for (&owner, picture) in &self.0 {
            for Shipment { from, to, caravan } in picture {
                if owner == me {
                    own.push(caravan.clone());
                } else if *from == owner && *to != me {
                    let frequency = match caravan.load {
                        ..=4 => 1,
                        5..=14 => 2,
                        _ => 3,
                    };
                    for run in caravan
                        .path
                        .split(|&i| !sees(i as usize))
                        .filter(|r| r.len() >= 2)
                    {
                        let load = passing.entry((run, caravan.era)).or_insert(0);
                        *load = (*load + frequency).min(3);
                    }
                }
            }
        }
        own.extend(passing.into_iter().map(|((path, era), load)| Caravan {
            path: path.to_vec(),
            // The renderer sends loads of 1–4 at the same minimum rate.
            load: [4, 10, 20][load - 1],
            era,
        }));
        own
    }
}

/// Food between the viewer and another empire each turn, positive for what the viewer gets.
#[derive(Clone, Debug)]
pub(crate) struct Trade {
    pub with: PlayerId,
    pub food: i32,
    /// The viewer's cities that they can leave from or come in at.
    pub cities: Vec<CityId>,
    /// Whether the Food counts in the sharing between the viewer's cities.
    pub pooled: bool,
}

/// The viewer's Food deals.
pub(crate) fn trades(viewer: PlayerId, food: Vec<Leg>) -> Vec<Trade> {
    food.into_iter()
        .map(|leg| {
            let (with, food) = if leg.to == viewer {
                (leg.from, leg.food)
            } else {
                (leg.to, -leg.food)
            };
            Trade {
                with,
                food,
                cities: leg.cities,
                pooled: leg.pooled,
            }
        })
        .collect()
}

type Labels = [Option<usize>];

/// The road tiles that goods can reach from `from`, each with the one before it and how far along it is.
fn reach(state: &GameState, open: &Labels, from: usize) -> Vec<Option<(usize, u32)>> {
    let map = &state.map;
    let mut seen = vec![None; map.len()];
    seen[from] = Some((from, 0));
    let mut next = VecDeque::from([from]);
    while let Some(i) = next.pop_front() {
        let (here, far) = (map.hex_at(i), seen[i].map_or(0, |s| s.1));
        for near in here.neighbors() {
            if let Some(j) = map.index(near)
                && seen[j].is_none()
                && open[j].is_some()
                && open[j] == open[i]
                && roads::linked(map, here, near)
            {
                seen[j] = Some((i, far + 1));
                next.push_back(j);
            }
        }
    }
    seen
}

fn path(seen: &[Option<(usize, u32)>], to: usize) -> Vec<u32> {
    let mut path = vec![to as u32];
    let mut at = to;
    while let Some((before, _)) = seen[at].filter(|s| s.0 != at) {
        path.push(before as u32);
        at = before;
    }
    path.reverse();
    path
}

/// A city as the viewer knows it.
pub(crate) struct KnownCity {
    pub owner: PlayerId,
    pub tile: usize,
    pub is_capital: bool,
}

/// What the viewer knows of the ways of the scholars.
pub(crate) struct Known {
    pub cities: Vec<KnownCity>,
    /// Land that stays closed to them: whether goods may cross it depends on what the viewer isn't told.
    pub unsure: BTreeSet<usize>,
}

/// The way of a scholar from each of the `teachers` (`economy::tech_teachers`), chosen only from what the viewer knows, or the
/// road that lights up would tell where an unseen capital or blocker is. He goes by the roads in `sight` from a capital to a
/// capital, or where one is unknown or not on them, from or to the nearest known city that is. Nobody comes where no such
/// road is known. Only what `sees` covers is told.
pub(crate) fn scholars(
    state: &GameState,
    viewer: PlayerId,
    sight: &CommercialSight,
    known: &Known,
    teachers: &[PlayerId],
    percent: i32,
    sees: impl Fn(usize) -> bool,
) -> Vec<Scholar> {
    let mut out = Vec::new();
    for &from in teachers {
        let mut open = sight.components(state, viewer, from).to_vec();
        known.unsure.iter().for_each(|&i| open[i] = None);
        let ends = |p: PlayerId| {
            (known.cities.iter())
                .filter(move |c| c.owner == p)
                .map(|c| (!c.is_capital, c.tile))
                .filter(|c| open[c.1].is_some())
                .collect::<Vec<_>>()
        };
        let theirs = ends(from);
        // A capital first, theirs before the viewer's, then the shortest way.
        let best = (ends(viewer).into_iter())
            .filter_map(|(minor, to)| {
                let seen = reach(state, &open, to);
                (theirs.iter())
                    .filter_map(|&(theirs, i)| Some((theirs, minor, seen[i]?.1, i, to)))
                    .min()
                    .map(|best| (best, path(&seen, best.3)))
            })
            .min();
        let Some((_, mut road)) = best else {
            continue;
        };
        road.reverse();
        let runs = road.split(|&i| !sees(i as usize)).filter(|r| r.len() > 1);
        out.extend(runs.map(|run| Scholar {
            from,
            path: run.to_vec(),
            era: crate::eras::era_of(state, from),
            percent,
        }));
    }
    out
}

fn push_shipment(
    out: &mut Vec<Shipment>,
    from: PlayerId,
    to: PlayerId,
    path: Vec<u32>,
    load: i32,
    era: u8,
) {
    if load <= 0 || path.len() < 2 {
        return;
    }
    if let Some(same) = out
        .iter_mut()
        .find(|s| s.from == from && s.to == to && s.caravan.era == era && s.caravan.path == path)
    {
        same.caravan.load += load;
    } else {
        out.push(Shipment {
            from,
            to,
            caravan: Caravan { path, load, era },
        });
    }
}

/// `flows` are the viewer's own cities on the roads, `capital_prod` is Production sent to
/// Byzantium's capital, `corridors` are active Factory road corridors, and `known` every city it knows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn caravans(
    state: &GameState,
    viewer: PlayerId,
    sight: &CommercialSight,
    flows: &BTreeMap<CityId, Flow>,
    trades: &[Trade],
    capital_prod: &BTreeMap<CityId, i32>,
    corridors: &[CorridorView],
    known: &BTreeSet<CityId>,
) -> Vec<Shipment> {
    let place = |id: &CityId| state.map.index(state.cities[id].pos);
    let mut gains: BTreeMap<CityId, i32> = flows.iter().map(|(&id, f)| (id, f.net())).collect();
    let mut out: Vec<Shipment> = Vec::new();

    for trade in trades {
        let open = sight.components(state, viewer, trade.with);
        let ends = |p: PlayerId| {
            state
                .cities_of(p)
                .filter(|c| known.contains(&c.id))
                .filter_map(|c| Some((c.id, state.map.index(c.pos)?)))
                .filter(|&(id, i)| {
                    open[i].is_some() && sight.endpoint(state, &state.cities[&id], i)
                })
                .collect::<Vec<_>>()
        };
        let theirs = ends(trade.with);
        let shortest = ends(viewer)
            .into_iter()
            .filter(|(id, _)| trade.cities.contains(id))
            .filter_map(|(own, from)| {
                let seen = reach(state, &open, from);
                let far = |&(id, i): &(CityId, usize)| seen[i].map(|s| (s.1, id, i));
                let (far, _, to) = theirs.iter().filter_map(far).min()?;
                Some((far, own, path(&seen, to)))
            })
            .min();
        let Some((_, own, mut road)) = shortest else {
            continue;
        };
        let load = trade.food;
        // What the nearest city hands on, or has to gather first. One that breaks even has no flow of its own.
        if trade.pooled {
            *gains.entry(own).or_default() -= trade.food;
        }
        if load > 0 {
            road.reverse();
        }
        let sender = if load > 0 { trade.with } else { viewer };
        let to = if load > 0 { viewer } else { trade.with };
        push_shipment(
            &mut out,
            sender,
            to,
            road,
            load.abs(),
            crate::eras::era_of(state, sender),
        );
    }

    // The viewer's own cities, one road network at a time.
    let open = sight.components(state, viewer, viewer);
    let mut networks: BTreeMap<usize, Vec<(CityId, usize, i32)>> = BTreeMap::new();
    for (id, gain) in gains.into_iter().filter(|g| g.1 != 0) {
        if let Some(i) = place(&id)
            && let Some(label) = open[i]
        {
            networks.entry(label).or_default().push((id, i, gain));
        }
    }
    let era = crate::eras::era_of(state, viewer);
    for cities in networks.into_values() {
        let (from, to): (Vec<_>, Vec<_>) = cities.into_iter().partition(|c| c.2 < 0);
        let (given, wanted) = (
            from.iter().map(|c| c.2.abs()).sum::<i32>(),
            to.iter().map(|c| c.2).sum::<i32>(),
        );
        // The bonus is made on the road: share it among the senders by what each gives.
        let mut before = 0;
        let mut left: Vec<i32> = (from.iter())
            .map(|c| {
                let first = before * wanted / given;
                before -= c.2;
                before * wanted / given - first
            })
            .collect();
        let mut wants: Vec<i32> = to.iter().map(|c| c.2).collect();
        let roads: Vec<_> = from.iter().map(|c| reach(state, &open, c.1)).collect();
        let mut pairs: Vec<_> = (0..from.len())
            .flat_map(|a| (0..to.len()).map(move |b| (a, b)))
            .filter_map(|(a, b)| Some((roads[a][to[b].1]?.1, a, b)))
            .collect();
        pairs.sort_unstable();
        for (_, a, b) in pairs {
            let load = left[a].min(wants[b]);
            if load > 0 {
                left[a] -= load;
                wants[b] -= load;
                push_shipment(
                    &mut out,
                    viewer,
                    viewer,
                    path(&roads[a], to[b].1),
                    load,
                    era,
                );
            }
        }
    }
    // Production sent to Byzantium's capital over open commercial roads sums into the same stream.
    if let Some(capital) = crate::capital_supply::capital(state, viewer)
        && let Some(cap_tile) = place(&capital)
        && let Some(cap_net) = open[cap_tile]
    {
        for (&id, &sent) in capital_prod {
            if id == capital || sent <= 0 {
                continue;
            }
            let Some(from_tile) = place(&id) else {
                continue;
            };
            if open[from_tile] != Some(cap_net) {
                continue;
            }
            let seen = reach(state, &open, from_tile);
            if seen[cap_tile].is_some() {
                push_shipment(&mut out, viewer, viewer, path(&seen, cap_tile), sent, era);
            }
        }
    }
    // Active Factory road corridors use the same caravans and merge on matching paths.
    for corridor in corridors {
        if corridor.blocked_at.is_some() || corridor.production <= 0 || corridor.path.len() < 2 {
            continue;
        }
        let Some(road): Option<Vec<u32>> = corridor
            .path
            .iter()
            .map(|&h| state.map.index(h).map(|i| i as u32))
            .collect()
        else {
            continue;
        };
        push_shipment(&mut out, viewer, viewer, road, corridor.production, era);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{blank_game, spawn_unit};
    use crate::hex::Hex;
    use crate::rules::test_support::bare_city;
    use crate::state::{GameSetup, Map};
    use crate::types::{Terrain, UnitKind};

    const A: PlayerId = PlayerId(0);
    const B: PlayerId = PlayerId(1);

    /// A hub with an arm of road to each of three cities. The hub's city is 1.
    fn fork(owners: [PlayerId; 4]) -> (GameState, CommercialSight) {
        let mut setup = GameSetup::all_ai(12);
        setup.players.truncate(2);
        let mut s = blank_game(&setup, Map::new(24, 16, Terrain::Grassland));
        let places = [(4, 8), (18, 3), (18, 13), (10, 1)].map(|(x, y)| Hex::from_offset(x, y));
        for (k, (pos, owner)) in places.into_iter().zip(owners).enumerate() {
            let id = CityId(k as u32 + 1);
            s.cities.insert(id, bare_city(id, owner, pos, k == 0));
        }
        roads::connect(&mut s.map, places[0], &places[1..]);
        (s, CommercialSight::default())
    }

    fn flows(net: impl IntoIterator<Item = i32>) -> BTreeMap<CityId, Flow> {
        let flow = |n: i32| Flow {
            sent: 50,
            received: 50 + n,
            shares: true,
            ..Flow::default()
        };
        // As in the forecast, a city that breaks even has none.
        (1..)
            .map(CityId)
            .zip(net)
            .filter(|c| c.1 != 0)
            .map(|(id, n)| (id, flow(n)))
            .collect()
    }

    fn see(
        s: &GameState,
        sight: &CommercialSight,
        net: impl IntoIterator<Item = i32>,
        trades: &[Trade],
    ) -> Vec<(usize, usize, i32)> {
        let known = s.cities.keys().copied().collect();
        let rows: Vec<_> = caravans(
            s,
            A,
            sight,
            &flows(net),
            trades,
            &BTreeMap::new(),
            &[],
            &known,
        )
        .into_iter()
        .map(|s| s.caravan)
        .collect();
        for row in &rows {
            let hex = |i: u32| s.map.hex_at(i as usize);
            assert!(
                row.path
                    .windows(2)
                    .all(|w| roads::linked(&s.map, hex(w[0]), hex(w[1])))
            );
        }
        let city = |i: u32| {
            let at = s.map.hex_at(i as usize);
            s.cities.values().find(|c| c.pos == at).unwrap().id.0 as usize
        };
        rows.iter()
            .map(|r| (city(r.path[0]), city(*r.path.last().unwrap()), r.load))
            .collect()
    }

    #[test]
    fn each_city_is_sent_what_it_gains_and_no_other_sees_a_load() {
        let (s, sight) = fork([A; 4]);
        // 37 leave the hub and the bonus makes 40 of them: three loads to one, and none to the city that gains nothing.
        let mut rows = see(&s, &sight, [-37, 30, 10, 0], &[]);
        rows.sort_unstable();
        assert_eq!(rows, [(1, 2, 30), (1, 3, 10)]);
        assert!(
            see(&s, &sight, [1, 1, 1, 0], &[]).is_empty(),
            "nobody gives up any"
        );
    }

    #[test]
    fn two_senders_share_the_bonus_and_send_to_the_nearest() {
        let (s, sight) = fork([A; 4]);
        let rows = see(&s, &sight, [-10, 11, 11, -10], &[]);
        for to in [2, 3] {
            assert_eq!(
                rows.iter().filter(|r| r.1 == to).map(|r| r.2).sum::<i32>(),
                11
            );
        }
        for from in [1, 4] {
            assert_eq!(
                rows.iter()
                    .filter(|r| r.0 == from)
                    .map(|r| r.2)
                    .sum::<i32>(),
                11
            );
        }
    }

    #[test]
    fn four_senders_share_the_road_bonus() {
        let (mut s, sight) = fork([A; 4]);
        let pos = Hex::from_offset(4, 3);
        s.cities
            .insert(CityId(5), bare_city(CityId(5), A, pos, false));
        roads::connect(&mut s.map, s.cities[&CityId(1)].pos, &[pos]);
        // Seed 4138 turn 139 and Colonies seed 42 turn 150, each reduced to one receiver.
        for (net, [a, b, c, d]) in [
            ([-1, -1, -1, -1, 7], [1, 2, 2, 2]),
            ([-1, -2, -3, -2, 10], [1, 2, 4, 3]),
        ] {
            let mut rows = see(&s, &sight, net, &[]);
            rows.sort_unstable();
            assert_eq!(rows, [(1, 5, a), (2, 5, b), (3, 5, c), (4, 5, d)]);
        }
    }

    #[test]
    fn a_cut_branch_loses_its_loads_until_the_road_is_clear() {
        let (mut s, sight) = fork([A; 4]);
        let teams = [s.team_of(A), s.team_of(B)];
        for r in s.diplomacy.iter_mut().flat_map(|d| &mut d.relations) {
            if teams.contains(&r.a) && teams.contains(&r.b) {
                r.state = crate::diplomacy::RelationState::War;
            }
        }
        let road = caravans(
            &s,
            A,
            &sight,
            &flows([-20, 0, 20, 0]),
            &[],
            &BTreeMap::new(),
            &[],
            &s.cities.keys().copied().collect(),
        );
        let path = &road[0].caravan.path;
        let on = s.map.hex_at(path[path.len() - 2] as usize);
        let raider = spawn_unit(&mut s, B, UnitKind::Spearman, on);
        assert!(see(&s, &sight, [-20, 0, 20, 0], &[]).is_empty());
        assert_eq!(
            see(&s, &sight, [-20, 20, 0, 0], &[]),
            [(1, 2, 20)],
            "the other branch goes on"
        );
        s.units.remove(&raider);
        assert_eq!(see(&s, &sight, [-20, 0, 20, 0], &[]), [(1, 3, 20)]);
    }

    #[test]
    fn a_deal_runs_between_the_nearest_cities_and_goes_on_from_there() {
        let (s, sight) = fork([A, B, A, A]);
        let trade = |food| Trade {
            with: B,
            food,
            cities: s.cities_of(A).map(|c| c.id).collect(),
            pooled: true,
        };
        let sold = see(&s, &sight, [0; 4], &[trade(-10)]);
        assert_eq!((sold.len(), sold[0].1, sold[0].2), (1, 2, 10));
        let gate = sold[0].0;
        // 12 Food come in at that city, and 8 of them are for city 3.
        let mut net = [0; 4];
        net[gate - 1] += 4;
        net[2] += 8;
        let mut rows = see(&s, &sight, net, &[trade(12)]);
        rows.sort_unstable();
        let mut want = vec![(2, gate, 12)];
        if gate != 3 {
            want.push((gate, 3, 8));
        }
        want.sort_unstable();
        assert_eq!(rows, want);
    }

    /// The city by the border breaks even: what is bought goes through it to the one inland, and what is sold comes from there.
    #[test]
    fn goods_go_through_a_city_that_breaks_even() {
        let (s, sight) = fork([A, B, A, A]);
        let trade = |food| Trade {
            with: B,
            food,
            cities: s.cities_of(A).map(|c| c.id).collect(),
            pooled: true,
        };
        let gate = see(&s, &sight, [0; 4], &[trade(1)])[0].1;
        let inland = if gate == 3 { 4 } else { 3 };
        for food in [10, -10] {
            let mut net = [0; 4];
            net[inland - 1] = food;
            let mut rows = see(&s, &sight, net, &[trade(food)]);
            rows.sort_unstable();
            let mut want = if food > 0 {
                [(2, gate, 10), (gate, inland, 10)]
            } else {
                [(gate, 2, 10), (inland, gate, 10)]
            };
            want.sort_unstable();
            assert_eq!(rows, want);
        }
    }

    #[test]
    fn a_city_the_viewer_does_not_know_of_is_never_named() {
        let (s, sight) = fork([A, B, A, A]);
        let known = BTreeSet::from([CityId(1), CityId(3), CityId(4)]);
        let trades = [Trade {
            with: B,
            food: 1,
            cities: s.cities_of(A).map(|c| c.id).collect(),
            pooled: true,
        }];
        assert!(
            caravans(
                &s,
                A,
                &sight,
                &BTreeMap::new(),
                &trades,
                &BTreeMap::new(),
                &[],
                &known,
            )
            .is_empty()
        );
    }

    #[test]
    fn production_to_byzantine_capital_and_factory_corridors_merge_into_one_caravan_stream() {
        let (mut s, sight) = fork([A; 4]);
        s.setup.rule_experiments.peoples_test = true;
        s.player_mut(A).faction = crate::types::Faction::Byzantium;
        // City 2 sends 6 Food + 8 Production to capital (City 1): summed into one stream of load 14.
        // City 3 sends 0 Food + 5 Production to capital: emits its own Production caravan of load 5.
        let capital_prod = BTreeMap::from([(CityId(1), -13), (CityId(2), 8), (CityId(3), 5)]);
        let known = s.cities.keys().copied().collect();
        let rows = |flows_in: BTreeMap<CityId, Flow>, corridors: &[CorridorView]| {
            let city = |i: u32| {
                let at = s.map.hex_at(i as usize);
                s.cities.values().find(|c| c.pos == at).unwrap().id.0 as usize
            };
            let mut out: Vec<_> = caravans(
                &s,
                A,
                &sight,
                &flows_in,
                &[],
                &capital_prod,
                corridors,
                &known,
            )
            .into_iter()
            .map(|r| {
                (
                    city(r.caravan.path[0]),
                    city(*r.caravan.path.last().unwrap()),
                    r.caravan.load,
                )
            })
            .collect();
            out.sort_unstable();
            out
        };
        assert_eq!(rows(flows([6, -6, 0, 0]), &[]), [(2, 1, 14), (3, 1, 5)]);

        // Active Factory corridor from City 4 to City 1 merges with Food sharing on the same road.
        let open = sight.components(&s, A, A);
        let c4 = s.map.index(s.cities[&CityId(4)].pos).unwrap();
        let c1 = s.map.index(s.cities[&CityId(1)].pos).unwrap();
        let corridor_hexes: Vec<_> = path(&reach(&s, &open, c4), c1)
            .into_iter()
            .map(|i| s.map.hex_at(i as usize))
            .collect();
        let active = CorridorView {
            from: CityId(4),
            to: CityId(1),
            production: 12,
            path: corridor_hexes.clone(),
            blocked_at: None,
        };
        let blocked = CorridorView {
            from: CityId(4),
            to: CityId(1),
            production: 0,
            path: Vec::new(),
            blocked_at: Some(corridor_hexes[1]),
        };
        assert_eq!(
            rows(flows([10, -6, 0, -4]), &[active]),
            [(2, 1, 14), (3, 1, 5), (4, 1, 16)]
        );
        assert_eq!(
            rows(flows([10, -6, 0, -4]), &[blocked]),
            [(2, 1, 14), (3, 1, 5), (4, 1, 4)]
        );

        // Unconnected city sending Production to capital emits no off-road caravan.
        let off_road = Hex::from_offset(1, 1);
        s.cities
            .insert(CityId(5), bare_city(CityId(5), A, off_road, false));
        let prod_with_isolated = BTreeMap::from([(CityId(1), -10), (CityId(5), 10)]);
        assert!(
            caravans(
                &s,
                A,
                &sight,
                &BTreeMap::new(),
                &[],
                &prod_with_isolated,
                &[],
                &s.cities.keys().copied().collect(),
            )
            .is_empty()
        );
    }
}
