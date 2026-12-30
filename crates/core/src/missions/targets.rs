//! The rival cities a `Deed::Take` names.
//!
//! They are chosen when the mission begins, from what the empire knows, by the rule on its card:
//! the nearest cities of the kind, measured from the mission's city, with `SPARE` more than it
//! needs, so the player chooses which to march on. A name then stays until the
//! city is gone or belongs to somebody else. The next one is chosen by the same rule, and what
//! was done already still counts. Names are public.

use super::*;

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
    /// The empire's own city, held by `owner`'s army.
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

/// Why a mission has a new target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Retarget {
    /// The old one was destroyed.
    Gone,
    /// It belongs to another empire now.
    Changed,
    /// It fell too soon (before the ring closed, or too long before the other city), or somebody
    /// else drove the army out of it.
    Missed,
    /// No city was known before.
    Found,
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

/// The empire `p` would take `c` from: its owner by law, or for a city of `p`'s own the empire
/// whose army holds it.
fn against(state: &GameState, p: PlayerId, c: &City) -> PlayerId {
    match crate::limited_wars::legal_owner(state, c) {
        of if of == p => c.owner,
        of => of,
    }
}

/// Whether `p` could be asked to take `c`: a city it knows, of a rival it has met and is not
/// allied with. An explored city's name and owner are public through the fog, like its place.
fn nameable(state: &GameState, p: PlayerId, c: &City, aim: Aim) -> bool {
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
        && !credited_now(state, p, c.id, of)
}

/// Whether a Peace could still give `c` back. In Limited wars taking Constantinople ends Byzantium,
/// so nobody is left to have it (`buy_city::collapse`).
fn returnable(state: &GameState, c: &City) -> bool {
    !(crate::limited_wars::enabled(state) && crate::buy_city::falls_with(state, c))
}

/// Whether a finished `Take` was already credited with `city` in the War `p` fights with `of` now.
/// Otherwise losing a city and taking it again would pay every time.
fn credited_now(state: &GameState, p: PlayerId, city: CityId, of: PlayerId) -> bool {
    let credited = state.player(p).mission_cities.get(&city);
    credited.is_some_and(|war| state.at_war(p, of) && *war == war_with(state, p, of))
}

/// The number of the War between `p` and `of`, or of their last; 0 without treaties.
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

/// Whether `c` is of the kind `aim` asks for. `largest` is the rival with the most known cities.
fn fits(state: &GameState, p: PlayerId, c: &City, aim: Aim, largest: Option<PlayerId>) -> bool {
    match aim {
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

/// Up to `n` cities for a mission in `from`, the best first, besides those in `not`, and up to
/// `SPARE` more to choose from. A city this empire has already been credited for is named again
/// only when no other is known. A spare is always as good a match as the card asks for, unless no
/// city is.
pub fn choose(
    state: &GameState,
    p: PlayerId,
    from: Hex,
    aim: Aim,
    terms: Terms,
    n: usize,
    not: &[CityId],
) -> Vec<Target> {
    let known: Vec<&City> = state
        .cities
        .values()
        .filter(|c| nameable(state, p, c, aim))
        .filter(|c| terms != Terms::Return || returnable(state, c))
        .collect();
    let mut size: BTreeMap<PlayerId, (i32, i32)> = BTreeMap::new();
    for c in &known {
        let near = size.entry(against(state, p, c)).or_insert((0, i32::MIN));
        near.0 += 1;
        near.1 = near.1.max(-c.pos.distance(from));
    }
    let largest = size
        .iter()
        .max_by_key(|(id, size)| (**size, std::cmp::Reverse(**id)))
        .map(|(id, _)| *id);
    let used = &state.player(p).mission_cities;
    let mut out: Vec<Target> = Vec::new();
    let some_fit = known.iter().any(|c| fits(state, p, c, aim, largest));
    while out.len() < n + SPARE {
        let spare = out.len() >= n;
        let next = known
            .iter()
            .filter(|c| !not.contains(&c.id) && !out.iter().any(|t| t.city == c.id))
            .filter(|c| {
                !spare
                    || (!some_fit && n > 0 || fits(state, p, c, aim, largest))
                        && !used.contains_key(&c.id)
                        && !(terms == Terms::Keep && aim != Aim::Capital && c.original_capital)
            })
            .min_by_key(|c| {
                (
                    // A city the empire really lost comes before any other.
                    aim == Aim::Lost && c.founder != p,
                    used.contains_key(&c.id),
                    // A capital costs twice the conquest points to keep.
                    terms == Terms::Keep && aim != Aim::Capital && c.original_capital,
                    !fits(state, p, c, aim, largest),
                    // A second city comes from the same empire if it can.
                    !spare && out.first().is_some_and(|t| t.owner != against(state, p, c)),
                    c.pos.distance(from),
                    c.id,
                )
            });
        let Some(c) = next else { break };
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
    Replace(Target, Retarget),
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
    // Judged when the turn ends, so the ring may also close as the city falls.
    if t.taken.is_none() && !t.ringed {
        t.ringed = ring_closed(state, p, &t, ring);
    }
    // The Celts sack the cities they take, and that is a capture. A raze or a bombardment is not.
    let sacked = events.iter().any(|e| {
        matches!(e, Event::CityRazed { city, by, ordered: false, bombed: false, .. }
            if *city == t.city && *by == p)
    });
    let mut captured = sacked
        || events.iter().any(
            |e| matches!(e, Event::CityCaptured { city, to, .. } if *city == t.city && *to == p),
        );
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
        return Turn::Replace(t, why);
    };
    let of = crate::limited_wars::legal_owner(state, c);
    if t.own {
        // Destroying the garrison frees a city as surely as marching in, if this empire fought
        // it that turn. A Peace or somebody else's army earns nothing.
        let fought = events.iter().any(|e| {
            matches!(e, Event::Battle { attacker_owner, at, .. } if *attacker_owner == p && *at == c.pos)
        });
        // Whose army marched in to free it: None when its garrison just fell.
        let freed = events.iter().find_map(|e| match e {
            Event::CityLiberated { city, to, by, .. } if *city == t.city && *to == p => Some(*by),
            _ => None,
        });
        captured |= freed == Some(None) && fought;
        if t.taken.is_none() && !captured && !(c.owner == t.owner && of == p) {
            let why = if freed.is_some() {
                Retarget::Missed
            } else {
                Retarget::Changed
            };
            return Turn::Replace(t, why);
        }
    }
    let foe = |state: &GameState| state.player(t.owner).alive && state.at_war(p, t.owner);
    if captured && begun_now {
        // Named the very turn it falls: its owner never had a turn to answer.
        return Turn::Replace(t, Retarget::Missed);
    }
    if captured {
        if ring.is_some() && !t.ringed {
            return Turn::Replace(t, Retarget::Missed);
        }
        t.taken = Some(state.turn);
        // Read now: a Peace this very turn may hand the city back.
        t.captor = holder(state, p, c);
    }
    if t.taken.is_some() && c.owner != p && foe(state) {
        // Lost again in the War: take it once more.
        t.taken = None;
        t.captor = None;
    }
    // A friend's army in it leaves nobody to take it from.
    if t.taken.is_none()
        && c.owner != t.owner
        && (state.same_team(p, c.owner) || state.allied(p, c.owner))
        && c.owner != p
    {
        return Turn::Replace(t, Retarget::Changed);
    }
    let kept = of == p && (t.own || t.taken.is_some());
    if of != t.owner && !kept {
        return Turn::Replace(t, Retarget::Changed);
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
            if of == p && !foe(state) && crate::limited_wars::owns(state, p, c) {
                t.done = true;
            } else if of != p && !foe(state) {
                // Peace gave it back.
                t.taken = None;
            }
        }
        Terms::Return => {
            if !foe(state) {
                let back = of == t.owner && c.owner == t.owner;
                // Without Limited wars a Peace returns nothing, so the Peace is enough.
                if back || !crate::limited_wars::enabled(state) {
                    t.done = true;
                } else if of == p {
                    return Turn::Replace(t, Retarget::Changed);
                }
            }
        }
        Terms::Triumph => {
            if !foe(state) {
                let at = t.captor.and_then(|u| state.units.get(&u)).map(|u| u.pos);
                match at {
                    Some(at) if home.is_some_and(|h| h.distance(at) <= 1) => t.done = true,
                    Some(_) => {}
                    // The victor fell and nobody stands in the city to take the place.
                    None if c.owner != p => return Turn::Replace(t, Retarget::Missed),
                    None => {}
                }
            }
        }
    }
    Turn::Keep(t)
}

/// A new name for the log and the notice.
pub(super) struct News {
    pub old: Option<(String, Retarget)>,
    pub new: Option<Target>,
}

/// End of turn: judge every named city, replace those that are gone, and name a city where none
/// was known.
pub(super) fn tend(
    state: &GameState,
    p: PlayerId,
    r: &mut MissionRecord,
    mission: &Mission,
    events: &[Event],
) -> Vec<News> {
    let Some((_, aim, n, terms)) = take(mission) else {
        return Vec::new();
    };
    let ring = mission.deeds.iter().find_map(|d| match *d {
        Deed::Ring(n) => Some(n),
        _ => None,
    });
    let home = home(state, p).map(|c| c.pos);
    let Some(from) = state.cities.get(&r.city).map(|c| c.pos) else {
        return Vec::new();
    };
    let mut lost: Vec<(Target, Retarget)> = Vec::new();
    let mut kept: Vec<Target> = Vec::new();
    for t in std::mem::take(&mut r.targets) {
        if t.done {
            kept.push(t);
            continue;
        }
        match judge(
            state,
            p,
            t,
            terms,
            ring,
            home,
            r.started == state.turn,
            events,
        ) {
            Turn::Keep(t) => kept.push(t),
            Turn::Replace(t, why) => lost.push((t, why)),
        }
    }
    // A city that was only missed may be named again if nothing else is known, but never in the
    // turn it fell.
    let not: Vec<CityId> = kept
        .iter()
        .map(|t| t.city)
        .chain(
            lost.iter()
                .filter(|(_, why)| *why != Retarget::Changed)
                .map(|(t, _)| t.city),
        )
        .chain(elsewhere(state, p, mission))
        .collect();
    let fresh = if kept.iter().filter(|t| t.done).count() >= n {
        // Enough of them: nobody has to fear for the rest.
        kept.retain(|t| t.done);
        Vec::new()
    } else {
        let mut more = choose(
            state,
            p,
            from,
            aim,
            terms,
            n.saturating_sub(kept.len()),
            &not,
        );
        more.truncate((n + SPARE).saturating_sub(kept.len()));
        more
    };
    let mut news = Vec::new();
    let mut lost = lost.into_iter();
    for t in &fresh {
        news.push(News {
            old: lost.next().map(|(t, why)| (t.name, why)),
            new: Some(t.clone()),
        });
    }
    news.extend(lost.map(|(t, why)| News {
        old: Some((t.name, why)),
        new: None,
    }));
    kept.extend(fresh);
    r.targets = kept;
    news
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

/// The named cities `viewer` may read. A rival reads a name only when it knows the city and has
/// met its owner and the empire that wants it; nobody but the mission's own team sees how far it is.
pub(super) fn views(
    state: &GameState,
    viewer: PlayerId,
    of: PlayerId,
    aim: Aim,
    targets: &[Target],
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
            stand_in: aim != Aim::Largest
                && ours
                && state
                    .cities
                    .get(&t.city)
                    .is_some_and(|c| !fits(state, of, c, aim, None)),
            taken: t.taken.filter(|_| ours),
            captor: t.captor.filter(|_| ours),
            ringed: ours && t.ringed,
            done: ours && t.done,
        })
        .collect()
}
