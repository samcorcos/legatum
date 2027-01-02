//! The rival cities a `Deed::Take` names.
//!
//! Before a mission begins, its names follow the game: each turn the view shows those it would get,
//! from what the empire knows, by the rule on its card: the nearest cities of the kind by the army's route
//! (`reach`), with `SPARE` more than it needs, so the player chooses which to march
//! on. Only cities its army can get to (`reachable`) are named. Once the mission
//! has begun the names are fixed and public. One that can't be done any more drops off, no other
//! takes its place, and with too few left the mission is cancelled (`tend`).

use super::*;
use std::cmp::Reverse;

/// How many more cities a mission names than it asks for.
pub const SPARE: usize = 2;

/// One named city and how far the empire has come with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub city: CityId,
    /// Kept so a city that is gone can still be named.
    pub name: String,
    /// Whom it has to be taken from: its owner by law when it was named.
    pub owner: PlayerId,
    /// The empire's own city: either named while occupied by `owner`'s army, or bought from
    /// `owner` and now legally ours while `Hold` runs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
    /// The turn the empire's army took it, until it loses it again in the War.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<u32>,
    /// The unit that held it, for `Terms::Triumph`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captor: Option<UnitId>,
    /// A `Deed::Ring` closed around it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ringed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}

/// Why a mission names a city, or no longer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Retarget {
    /// Named as the mission begins.
    Found,
    /// It was destroyed.
    Gone,
    /// It belongs to another empire now.
    Changed,
    /// It is the empire's own now, in a way that does not count.
    Yours,
    /// Its owner is an ally now.
    Allied,
    /// It fell too soon (before the ring closed, or as the mission began), or somebody else drove
    /// the army out of it.
    Missed,
    /// The unit that was to come home in triumph is gone.
    Victor,
    /// The empire that was to pay has fallen (`Deed::Concession`).
    Fallen,
    /// It has lost the land the payment was to come from.
    Barren,
}

/// What `Take` asks for in this mission.
pub fn take(mission: &Mission) -> Option<(usize, Aim, usize, Terms)> {
    mission
        .deeds
        .iter()
        .enumerate()
        .find_map(|(i, d)| match *d {
            Deed::Take { aim, cities, terms } => Some((i, aim, usize::from(cities), terms)),
            _ => None,
        })
}

/// Whether the city `mission` takes counts only through the Peace that ends the War, by going home or
/// by letting its victor go home. A paying Peace counts for one such mission (`demand::counts_for`).
pub(super) fn settled_by_peace(mission: &Mission) -> bool {
    take(mission).is_some_and(|(.., terms)| matches!(terms, Terms::Return | Terms::Triumph))
}

pub(super) fn triumph(mission: &Mission) -> bool {
    take(mission).is_some_and(|(.., terms)| terms == Terms::Triumph)
}

/// Whether somebody can still march home from `t`: the unit that held it, or another that can take
/// its place, as `judge` finds it at the end of the turn. `ours` when the city is `p`'s this turn.
fn victor_stands(state: &GameState, p: PlayerId, t: &Target, ours: bool) -> bool {
    let next = || holder(state, p, state.cities.get(&t.city)?);
    t.captor.is_some_and(|u| state.units.contains_key(&u)) || ours && next().is_some()
}

/// The cities of `payer`'s that the mission in `r` has taken, this turn's captures included, if it
/// only waits for a Peace with it now.
pub(super) fn waiting(
    state: &GameState,
    p: PlayerId,
    r: &MissionRecord,
    mission: &Mission,
    payer: PlayerId,
    events: &[Event],
) -> BTreeSet<CityId> {
    if !settled_by_peace(mission) {
        return BTreeSet::new();
    }
    let ring = ring_of(mission);
    let fell = |t: &Target| {
        let taken = |e: &Event| matches!(e, Event::CityCaptured { city, to, .. } if (*city, *to) == (t.city, p));
        events.iter().any(taken) && (ring.is_none() || t.ringed || ring_closed(state, p, t, ring))
    };
    (r.targets.iter())
        .filter(|t| t.owner == payer && !t.done && (t.taken.is_some() || fell(t)))
        .filter(|t| {
            let held = (state.cities.get(&t.city)).is_some_and(|c| c.owner == p);
            !triumph(mission) || victor_stands(state, p, t, held || fell(t))
        })
        .map(|t| t.city)
        .collect()
}

fn ring_of(mission: &Mission) -> Option<i32> {
    mission.deeds.iter().find_map(|d| match *d {
        Deed::Ring(n) => Some(n),
        _ => None,
    })
}

/// The empire `p` would take `c` from: its owner by law, or for a city of `p`'s own the empire
/// whose army holds it.
pub(super) fn against(state: &GameState, p: PlayerId, c: &City) -> PlayerId {
    match crate::limited_wars::legal_owner(state, c) {
        of if of == p => c.owner,
        of => of,
    }
}

/// Whether `c` is a city `p` could be asked to take: one it knows, of a rival it has met and is not
/// allied with. An explored city's name and owner are public through the fog, like its place.
pub(super) fn rival_city(state: &GameState, p: PlayerId, c: &City, aim: Aim) -> bool {
    let of = against(state, p, c);
    !of.is_barbarian()
        && !state.same_team(p, of)
        && state.player(of).alive
        && !state.same_team(p, c.owner)
        && (aim == Aim::Lost || crate::limited_wars::legal_owner(state, c) != p)
        && !state.allied(p, of)
        && !state.overseas(c.pos)
        && state
            .diplomacy
            .as_ref()
            .is_none_or(|d| d.met(state.team_of(p), state.team_of(of)))
        && state
            .map
            .index(c.pos)
            .is_some_and(|i| state.player(p).explored.get(i))
}

/// Whether a mission of `p`'s may name `c` now: a rival city that has not counted in this War.
pub(super) fn nameable(state: &GameState, p: PlayerId, c: &City, aim: Aim) -> bool {
    rival_city(state, p, c, aim) && !credited_now(state, p, c.id, against(state, p, c))
}

/// Whether a mission of the empire may ask it to go to `c`: the one test of it.
pub(super) fn reachable(reach: &Reach, c: &City) -> bool {
    distance(reach, c).is_some()
}

/// Moves to `c`, then steps on water.
pub(super) fn distance(reach: &Reach, c: &City) -> Option<(u32, u32)> {
    let path = reach.path(c, against(reach.state, reach.p, c));
    path.map(|path| path.cost)
}

/// How the army gets to `c` now, or None.
pub(super) fn way(reach: &Reach, c: &City) -> Option<Way> {
    reach.way(c, against(reach.state, reach.p, c))
}

/// Whether a Peace could still give `c` back. Taking Constantinople ends Byzantium, so
/// nobody is left to have it (`buy_city::collapse`).
pub(super) fn returnable(state: &GameState, c: &City) -> bool {
    !crate::buy_city::falls_with(state, c)
}

/// Whether a finished `Take` was already credited with `city` in the War `p` fights with `of` now.
/// Otherwise losing a city and taking it again would pay every time.
fn credited_now(state: &GameState, p: PlayerId, city: CityId, of: PlayerId) -> bool {
    let credited = state.player(p).mission_cities.get(&city);
    credited.is_some_and(|war| state.at_war(p, of) && *war == war_with(state, p, of))
}

/// The number of the War between `p` and `of`; 0 at Peace, which wipes it.
pub(super) fn war_with(state: &GameState, p: PlayerId, of: PlayerId) -> u32 {
    let (a, b) = (state.team_of(p), state.team_of(of));
    let relations = state.diplomacy.iter().flat_map(|d| &d.relations);
    relations
        .filter(|r| r.between(a, b))
        .find_map(|r| r.war_id)
        .unwrap_or(0)
}

/// Whether `p` has seen this tile. The rule never reads land it has not, so a name or a count
/// never gives away what is there.
fn seen(state: &GameState, p: PlayerId, h: Hex) -> bool {
    state
        .map
        .index(h)
        .is_some_and(|i| state.player(p).explored.get(i))
}

fn near(state: &GameState, p: PlayerId, c: &City, test: fn(Terrain) -> bool) -> bool {
    c.pos
        .within_iter(1)
        .filter(|h| seen(state, p, *h))
        .any(|h| state.map.get(h).is_some_and(|t| test(t.terrain)))
}

/// Whether `c` is of the kind `aim` asks for. `largest` is the rival with the most cities near by.
fn fits(state: &GameState, p: PlayerId, c: &City, aim: Aim, largest: Option<PlayerId>) -> bool {
    match aim {
        Aim::Forge => state
            .map
            .index(c.pos)
            .and_then(|i| state.player(p).tile_memory.get(i)?.as_ref()?.city.as_ref())
            .is_some_and(|memory| memory.id == c.id && memory.has_forge),
        Aim::Nearest => true,
        Aim::Port => near(state, p, c, |t| {
            matches!(t, Terrain::Coast | Terrain::Ocean)
        }),
        Aim::River => state.map.get(c.pos).is_some_and(|t| t.river != 0),
        Aim::Heights => near(state, p, c, |t| {
            matches!(t, Terrain::Hills | Terrain::Mountains)
        }),
        Aim::Largest => Some(against(state, p, c)) == largest,
        Aim::Capital => c.is_capital,
        Aim::Lost => c.founder == p,
    }
}

/// The cities `p`'s other missions under way name: one capture never pays for two.
pub(super) fn elsewhere(state: &GameState, p: PlayerId, mission: &Mission) -> Vec<CityId> {
    let player = state.player(p);
    Slot::all()
        // By name: a `const` tree has no fixed address, so comparing pointers gave another answer
        // in an optimized build (#4317).
        .filter(|s| s.mission(player.faction).name != mission.name)
        .filter_map(|s| player.missions.get(&s.key()))
        .filter(|r| r.active)
        .flat_map(|r| r.targets.iter().map(|t| t.city))
        .collect()
}

/// The rival cities `mission` would name if it began now, or why it can't name enough.
pub(super) fn preview(reach: &Reach, mission: &Mission) -> Result<Vec<Target>, String> {
    let Some((_, aim, n, terms)) = take(mission) else {
        return Ok(Vec::new());
    };
    let found = reach.names.borrow().get(mission.name).cloned();
    found.unwrap_or_else(|| {
        let names = find(reach, mission, aim, n, terms);
        reach.names.borrow_mut().insert(mission.name, names.clone());
        names
    })
}

fn find(
    reach: &Reach,
    mission: &Mission,
    aim: Aim,
    n: usize,
    terms: Terms,
) -> Result<Vec<Target>, String> {
    let (state, p) = (reach.state, reach.p);
    let out = choose(reach, aim, terms, n, &elsewhere(state, p, mission));
    if out.len() >= n {
        return Ok(out);
    }
    if aim == Aim::Forge {
        return Err("Find a rival city with a Forge that your army can reach".into());
    }
    let known: Vec<&City> = (state.cities.values())
        .filter(|c| rival_city(state, p, c, aim))
        .collect();
    let need = if n == 1 {
        "a rival city"
    } else {
        "2 rival cities"
    };
    Err(
        if known.iter().filter(|c| reachable(reach, c)).count() >= n {
            "Every rival city you can reach is already named or counted".into()
        } else if known.len() >= n {
            format!("No known route to {need} it can name")
        } else {
            format!("Needs {need} you have found. Explore to find one")
        },
    )
}

/// Why names shown when the turn began can't be given to a mission begun now, or None.
pub(super) fn stale(
    state: &GameState,
    p: PlayerId,
    mission: &Mission,
    names: &[Target],
) -> Option<String> {
    let (_, aim, ..) = take(mission)?;
    let taken = elsewhere(state, p, mission);
    names.iter().find_map(|t| {
        if taken.contains(&t.city) {
            return Some(format!(
                "{} is named by a mission you begin this turn. Begin this one next turn",
                t.name
            ));
        }
        let still = state
            .cities
            .get(&t.city)
            .is_some_and(|c| nameable(state, p, c, aim) && against(state, p, c) == t.owner);
        (!still).then(|| format!("{} can’t be named any more. Look again next turn", t.name))
    })
}

/// Up to `n` cities for a mission, the best first, besides those in `not`, and up to
/// `SPARE` more to choose from. A city this empire has already been credited for is named again
/// only when no other is known. A spare is always as good a match as the card asks for, unless no
/// city is.
pub fn choose(reach: &Reach, aim: Aim, terms: Terms, n: usize, not: &[CityId]) -> Vec<Target> {
    let (state, p) = (reach.state, reach.p);
    let known: Vec<(&City, (u32, u32))> = (state.cities.values())
        .filter(|c| nameable(state, p, c, aim))
        .filter(|c| aim != Aim::Forge || fits(state, p, c, aim, None))
        .filter(|c| terms != Terms::Return || returnable(state, c))
        .filter_map(|c| Some((c, distance(reach, c)?)))
        .collect();
    let largest = (aim == Aim::Largest)
        .then(|| largest(state, p, &known))
        .flatten();
    let used = &state.player(p).mission_cities;
    let mut out: Vec<Target> = Vec::new();
    let some_fit = known.iter().any(|(c, _)| fits(state, p, c, aim, largest));
    while out.len() < n + SPARE {
        let spare = out.len() >= n;
        let next = known
            .iter()
            .filter(|(c, _)| !not.contains(&c.id) && !out.iter().any(|t| t.city == c.id))
            .filter(|(c, _)| {
                !spare
                    || (!some_fit && n > 0 || fits(state, p, c, aim, largest))
                        && !used.contains_key(&c.id)
                        && !(terms == Terms::Keep && aim != Aim::Capital && c.original_capital)
            })
            .min_by_key(|(c, far)| {
                (
                    // A city the empire really lost comes before any other.
                    aim == Aim::Lost && c.founder != p,
                    used.contains_key(&c.id),
                    // A capital costs twice the conquest points to keep.
                    terms == Terms::Keep && aim != Aim::Capital && c.original_capital,
                    !fits(state, p, c, aim, largest),
                    // A second city comes from the same empire if it can.
                    !spare && out.first().is_some_and(|t| t.owner != against(state, p, c)),
                    *far,
                    c.id,
                )
            });
        let Some((c, _)) = next else { break };
        out.push(Target {
            city: c.id,
            name: c.name.clone(),
            owner: against(state, p, c),
            own: crate::limited_wars::legal_owner(state, c) == p,
            taken: None,
            captor: None,
            ringed: false,
            done: false,
        });
    }
    out
}

/// The rival with the most cities `p` knows, whether an army can get to them all or not, among those
/// with one it can get to. The nearer comes first.
fn largest(state: &GameState, p: PlayerId, known: &[(&City, (u32, u32))]) -> Option<PlayerId> {
    let mut size: BTreeMap<PlayerId, (usize, Reverse<(u32, u32)>)> = BTreeMap::new();
    for (c, far) in known {
        let near = size
            .entry(against(state, p, c))
            .or_insert((0, Reverse(*far)));
        near.1 = near.1.max(Reverse(*far));
    }
    for c in state.cities.values() {
        if let Some(size) = size.get_mut(&against(state, p, c))
            && rival_city(state, p, c, Aim::Largest)
        {
            size.0 += 1;
        }
    }
    size.into_iter()
        .max_by_key(|(id, size)| (*size, Reverse(*id)))
        .map(|(id, _)| id)
}

/// The unit of `p` that stands in the city, or beside it when a Peace has just sent it out.
fn holder(state: &GameState, p: PlayerId, c: &City) -> Option<UnitId> {
    state
        .units_of(p)
        .filter(|u| rules::is_military(u.kind) && u.pos.distance(c.pos) <= 1)
        .map(|u| (u.pos.distance(c.pos), u.id))
        .min()
        .map(|(_, id)| id)
}

/// How many land tiles beside `c` an army can stand on. Tiles `p` has not explored count too.
pub(super) fn open_sides(state: &GameState, p: PlayerId, c: &City) -> i32 {
    c.pos
        .neighbors()
        .into_iter()
        .filter(|h| {
            let unknown = state.map.index(*h).is_some() && !seen(state, p, *h);
            unknown
                || state.map.get(*h).is_some_and(|t| {
                    !matches!(
                        t.terrain,
                        Terrain::Coast | Terrain::Ocean | Terrain::Mountains
                    )
                })
        })
        .count() as i32
}

/// How many of them `p` holds with military units. Units on Mountains or water count too.
pub(super) fn sides_held(state: &GameState, p: PlayerId, c: &City) -> i32 {
    let held: BTreeSet<Hex> = state
        .units_of(p)
        .filter(|u| rules::is_military(u.kind) && u.pos.distance(c.pos) == 1)
        .map(|u| u.pos)
        .collect();
    held.len() as i32
}

/// The sides a ring of `n` needs around `c`.
pub(super) fn ring_need(state: &GameState, p: PlayerId, c: &City, n: i32) -> i32 {
    n.min(open_sides(state, p, c)).max(1)
}

/// The most of a ring that stands now around a named city not yet taken: (held, needed).
pub(super) fn ring_now(state: &GameState, p: PlayerId, r: &MissionRecord, n: i32) -> (i32, i32) {
    r.targets
        .iter()
        .filter(|t| t.taken.is_none())
        .filter_map(|t| state.cities.get(&t.city))
        .map(|c| (sides_held(state, p, c), ring_need(state, p, c, n)))
        .max_by_key(|(have, need)| (have - need, *have))
        .unwrap_or((0, n))
}

fn ring_closed(state: &GameState, p: PlayerId, t: &Target, ring: Option<i32>) -> bool {
    ring.zip(state.cities.get(&t.city))
        .is_some_and(|(n, c)| sides_held(state, p, c) >= ring_need(state, p, c, n))
}

/// What the end of a turn changed for one named city.
enum Turn {
    Keep(Target),
    Drop(Target, Retarget),
}

/// Whether `events` record `p` buying `t`'s city from `t.owner` for buyable terms.
fn bought_event(events: &[Event], p: PlayerId, t: &Target, terms: Terms) -> bool {
    terms.buyable()
        && events.iter().any(|e| {
            matches!(e, Event::CityBought { city, buyer, seller, .. }
                if *city == t.city && *buyer == p && *seller == t.owner)
        })
}

/// Cities bought this turn that an active `Take` mission of `p` will credit (`judge`). One
/// purchase counts for one mission: `Deed::Buy` skips any city claimed here.
pub(super) fn buy_claims(
    state: &GameState,
    p: PlayerId,
    faction: Faction,
    events: &[Event],
) -> BTreeSet<CityId> {
    let mut claimed = BTreeSet::new();
    for slot in Slot::all() {
        let Some(r) = record(state, p, slot) else {
            continue;
        };
        if !r.active
            || r.started == state.turn
            || recovered(state, p, r)
            || !owned(state, p, r.city)
        {
            continue;
        }
        let mission = slot.mission(faction);
        let Some((_, _, _, terms)) = take(mission) else {
            continue;
        };
        if !terms.buyable() {
            continue;
        }
        let ring = ring_of(mission);
        for t in &r.targets {
            if !t.done
                && t.taken.is_none()
                && state.cities.contains_key(&t.city)
                && bought_event(events, p, t, terms)
                && (ring.is_none() || t.ringed || ring_closed(state, p, t, ring))
            {
                claimed.insert(t.city);
            }
        }
    }
    claimed
}

/// Judge one named city at the end of the turn.
#[allow(clippy::too_many_arguments)]
fn judge(
    state: &GameState,
    p: PlayerId,
    mut t: Target,
    terms: Terms,
    ring: Option<i32>,
    home: Option<Hex>,
    begun_now: bool,
    events: &[Event],
) -> Turn {
    let foe = |owner| state.player(owner).alive && state.at_war(p, owner);
    // Once Peace is made only the march home is left, whatever becomes of the city or its owner.
    if terms == Terms::Triumph && t.taken.is_some() && !foe(t.owner) {
        return march(state, p, t, home);
    }
    // Judged when the turn ends, so the ring may also close as the city falls.
    if t.taken.is_none() && !t.ringed {
        t.ringed = ring_closed(state, p, &t, ring);
    }
    // The Celts sack the cities they take, and that is a capture. A raze is not.
    let sacked = events.iter().any(|e| {
        matches!(e, Event::CityRazed { city, by, ordered: false, .. }
            if *city == t.city && *by == p)
    });
    // Byzantium's Buy a city takes control of a named rival city when the mission does not ask
    // for a War settlement that returns it (`Return`, `Triumph`).
    let bought = bought_event(events, p, &t, terms);
    let mut captured = sacked
        || bought
        || events.iter().any(
            |e| matches!(e, Event::CityCaptured { city, to, .. } if *city == t.city && *to == p),
        );
    if captured && begun_now {
        // Named the very turn it falls: its owner never had a turn to answer.
        return Turn::Drop(t, Retarget::Missed);
    }
    let Some(c) = state.cities.get(&t.city) else {
        if sacked && terms == Terms::Taken && (ring.is_none() || t.ringed) {
            t.done = true;
            return Turn::Keep(t);
        }
        let why = if sacked && ring.is_some() && !t.ringed {
            Retarget::Missed
        } else {
            Retarget::Gone
        };
        return Turn::Drop(t, why);
    };
    let of = crate::limited_wars::legal_owner(state, c);
    if t.own {
        // Destroying the garrison frees a city as surely as marching in, if this empire fought
        // it that turn. A Peace or somebody else's army earns nothing.
        let fought = events.iter().any(|e| {
            matches!(e, Event::Battle { attacker_owner, at, .. } if *attacker_owner == p && *at == c.pos)
        });
        // Another empire's army in it is who it has to be taken from now.
        if t.taken.is_none() && of == p && c.owner != p && !c.owner.is_barbarian() {
            t.owner = c.owner;
        }
        // Whose army marched in to free it: None when its garrison just fell.
        let freed = events.iter().find_map(|e| match e {
            Event::CityLiberated { city, to, by, .. } if *city == t.city && *to == p => Some(*by),
            _ => None,
        });
        captured |= freed == Some(None) && fought;
        if captured && begun_now {
            return Turn::Drop(t, Retarget::Missed);
        }
        if t.taken.is_none() && !captured && !(c.owner == t.owner && of == p) {
            let why = match (freed.is_some(), of == p) {
                (true, _) => Retarget::Missed,
                (false, true) => Retarget::Yours,
                (false, false) => Retarget::Changed,
            };
            return Turn::Drop(t, why);
        }
    }
    if captured {
        if ring.is_some() && !t.ringed {
            return Turn::Drop(t, Retarget::Missed);
        }
        t.taken = Some(state.turn);
        if bought {
            t.own = true;
        }
        // Read now: a Peace this very turn may hand the city back.
        t.captor = holder(state, p, c);
    }
    if t.taken.is_some() && c.owner != p && (foe(t.owner) || t.own) {
        // Lost again in the War (or a bought/owned city was lost): take it once more.
        t.taken = None;
        t.captor = None;
        if t.own {
            if of == p && !c.owner.is_barbarian() {
                t.owner = c.owner;
            } else if of != p {
                t.own = false;
            }
        }
    }
    let kept = of == p && (t.own || t.taken.is_some());
    if of != t.owner && !kept {
        let why = if of == p {
            Retarget::Yours
        } else {
            Retarget::Changed
        };
        return Turn::Drop(t, why);
    }
    let Some(since) = t.taken else {
        return Turn::Keep(t);
    };
    if c.owner == p && t.captor.is_none_or(|u| !state.units.contains_key(&u)) {
        t.captor = holder(state, p, c);
    }
    match terms {
        Terms::Taken => t.done = true,
        Terms::Hold(n) => {
            if c.owner == p {
                t.done = state.turn - since + 1 >= n;
            } else {
                t.taken = None;
            }
        }
        Terms::Keep => {
            if of == p && !foe(t.owner) && crate::limited_wars::owns(state, p, c) {
                t.done = true;
            } else if of != p && !foe(t.owner) {
                // Peace gave it back.
                t.taken = None;
            }
        }
        Terms::Return => {
            if !foe(t.owner) {
                let back = of == t.owner && c.owner == t.owner;
                if back {
                    t.done = true;
                } else if of == p {
                    return Turn::Drop(t, Retarget::Yours);
                }
            }
        }
        Terms::Triumph => {
            if !foe(t.owner) {
                return march(state, p, t, home);
            }
        }
    }
    Turn::Keep(t)
}

/// `Terms::Triumph` after the Peace: the unit that held the city comes home.
fn march(state: &GameState, p: PlayerId, mut t: Target, home: Option<Hex>) -> Turn {
    let holds = state.cities.get(&t.city).filter(|c| c.owner == p);
    if t.captor.is_none_or(|u| !state.units.contains_key(&u)) {
        t.captor = holds.and_then(|c| holder(state, p, c));
    }
    match t.captor.and_then(|u| state.units.get(&u)).map(|u| u.pos) {
        Some(at) => t.done = home.is_some_and(|h| h.distance(at) <= 1),
        // The victor fell and nobody stands in the city to take the place.
        None if holds.is_none() => return Turn::Drop(t, Retarget::Victor),
        None => {}
    }
    Turn::Keep(t)
}

/// End of turn: judge every named city. Names that can't be done any more drop off for good, and
/// the caller cancels the mission when too few are left (`short`). Achievements come first, so a
/// name that is done never drops. The cities in `spent` counted for another mission in this turn's
/// Peace (`demand::spent`), so this one has to take them again.
pub(super) fn tend(
    state: &GameState,
    p: PlayerId,
    r: &mut MissionRecord,
    mission: &Mission,
    events: &[Event],
    spent: &[CityId],
) -> Vec<(Target, Retarget)> {
    let Some((_, _, n, terms)) = take(mission) else {
        return Vec::new();
    };
    let ring = ring_of(mission);
    let home = home(state, p).map(|c| c.pos);
    let again = |t: Target| Target {
        taken: None,
        captor: None,
        done: false,
        ..t
    };
    let begun_now = r.started == state.turn;
    let mut lost = Vec::new();
    let mut kept: Vec<Target> = Vec::new();
    for t in std::mem::take(&mut r.targets) {
        if t.done {
            kept.push(t);
            continue;
        }
        // One whose victor fell didn't wait for this Peace, and is judged as after any other.
        let marches = !triumph(mission) || t.taken.is_none() || victor_stands(state, p, &t, false);
        if spent.contains(&t.city) && settled_by_peace(mission) && !begun_now && marches {
            kept.push(again(t));
            continue;
        }
        match judge(state, p, t, terms, ring, home, begun_now, events) {
            Turn::Keep(t) if t.done && spent.contains(&t.city) => kept.push(again(t)),
            // Nobody takes a city from an ally. A victor already marching home, or a city already
            // legally yours and being held, may finish.
            Turn::Keep(t)
                if !t.done
                    && state.allied(p, t.owner)
                    && !(t.taken.is_some() && (terms == Terms::Triumph || t.own)) =>
            {
                lost.push((t, Retarget::Allied));
            }
            Turn::Keep(t) => kept.push(t),
            Turn::Drop(t, why) => lost.push((t, why)),
        }
    }
    if kept.iter().filter(|t| t.done).count() >= n {
        // Enough of them: nobody has to fear for the rest.
        kept.retain(|t| t.done);
        lost.clear();
    }
    r.targets = kept;
    lost
}

/// Whether the army has no way now to as many of the named cities as the mission needs. One taken
/// already counts as reached.
pub(super) fn cut_off(reach: &Reach, r: &MissionRecord, mission: &Mission) -> bool {
    take(mission).is_some_and(|(_, _, n, _)| {
        let there = |t: &&Target| {
            t.done
                || t.taken.is_some()
                || (reach.state.cities.get(&t.city)).is_some_and(|c| reachable(reach, c))
        };
        r.targets.iter().filter(there).count() < n
    })
}

/// Whether a mission under way names too few cities to be finished.
pub(super) fn short(r: &MissionRecord, mission: &Mission) -> bool {
    take(mission).is_some_and(|(_, _, n, _)| r.targets.len() < n)
}

/// A named city as a player sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetView {
    pub city: CityId,
    pub name: String,
    pub owner: PlayerId,
    /// Your own city, held by that empire's army.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
    /// No city of the kind is known, so this is the nearest of any.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stand_in: bool,
    /// How your army gets there now. None when no way is open: only on your own missions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<Way>,
    /// The turn your army took it, while the terms are not met yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<u32>,
    /// The unit to bring home, for a triumph.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captor: Option<UnitId>,
    /// Your army closed the ring the mission asks for around it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ringed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
}

/// The named cities `viewer` may read. `reach` gives the way to each, on its own missions.
/// A rival reads a name only when it knows the city and has
/// met its owner and the empire that wants it; nobody but the mission's own team sees how far it is.
pub(super) fn views(
    state: &GameState,
    viewer: PlayerId,
    of: PlayerId,
    aim: Aim,
    targets: &[Target],
    reach: Option<&Reach>,
) -> Vec<TargetView> {
    let ours = state.same_team(viewer, of);
    let met = |other| {
        let teams = (state.team_of(viewer), state.team_of(other));
        (state.diplomacy.as_ref()).is_none_or(|d| d.met(teams.0, teams.1))
    };
    targets
        .iter()
        .filter(|t| {
            ours || state.same_team(viewer, t.owner)
                || (state
                    .cities
                    .get(&t.city)
                    .is_some_and(|c| crate::limited_wars::knows_city(state, viewer, c))
                    && met(t.owner)
                    && met(of))
        })
        .map(|t| TargetView {
            city: t.city,
            name: t.name.clone(),
            owner: t.owner,
            own: t.own,
            stand_in: !matches!(aim, Aim::Largest | Aim::Forge)
                && ours
                && state
                    .cities
                    .get(&t.city)
                    .is_some_and(|c| !fits(state, of, c, aim, None)),
            way: reach
                .filter(|_| !t.done)
                .and_then(|r| way(r, state.cities.get(&t.city)?)),
            taken: t.taken.filter(|_| ours),
            captor: t.captor.filter(|_| ours),
            ringed: ours && t.ringed,
            done: ours && t.done,
        })
        .collect()
}
