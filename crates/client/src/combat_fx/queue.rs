//! The engagement queue (#2097 Part 2): moves with no fight and other teams' fights play together as before; each
//! engagement of the viewer's team (fights within [`ENGAGEMENT_RADIUS`] of one another, or sharing a unit or city)
//! then plays on its own beat, losses first, then in the order they resolved. No fight is dropped: with many beats
//! each fight shortens, down to [`BEAT_FLOOR_MS`] after its [`BEAT_LEAD_MS`], to fit [`QUEUE_BUDGET_MS`].

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use legatum_core::Event;
use legatum_core::events::{Attacker, Defender};
use legatum_core::hex::Hex;
use legatum_core::types::{CityId, PlayerId, UnitId};
use legatum_core::view::PlayerView;

use super::plan::{Fight, fight_plan, fought, moves_end};
use super::{CAPTURE_MS, CUE_MIN_MS, CombatPlan, DEATH_MS, LOOT_MS, Pt, attacker_unit, world};

const ENGAGEMENT_RADIUS: i32 = 2;
/// Each beat opens with this much quiet, so the camera reaches the fight before its first blow (#2241).
pub(super) const BEAT_LEAD_MS: f64 = 400.0;
/// The longest and the shortest a beat's fight holds the stage after its lead.
pub(super) const BEAT_MAX_MS: f64 = 2500.0;
pub(super) const BEAT_FLOOR_MS: f64 = 600.0;
/// The whole queue's length when beats must shorten to fit; past the floor it runs longer rather than drop a fight.
pub(super) const QUEUE_BUDGET_MS: f64 = 8000.0;

/// One engagement of the viewer's team in the queue.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    /// When it takes the stage on the turn's clock; its own plan starts `lead` ms later, sooner than
    /// [`BEAT_LEAD_MS`] if a march comes before the first blow.
    pub start: f64,
    lead: f64,
    /// How much of the usual quiet its first march already fills.
    early: f64,
    /// How long it holds the stage before the next one starts.
    pub gap: f64,
    /// Where to look (its first blow).
    pub at: Hex,
    pub center: Pt,
    /// The viewer's team lost a unit or city in it.
    pub loss: bool,
    plan: CombatPlan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Queue {
    pub beats: Vec<Beat>,
    /// When the first beat may start (the moves are over) and when the last one has played.
    pub start: f64,
    pub end: f64,
    /// Everything else of the turn, on its own clock.
    background: CombatPlan,
    /// Skipped: what was left played at once.
    pub skipped: bool,
}

impl Queue {
    /// The beat on stage at `t`; None before the first and once the queue is over.
    pub(super) fn beat_at(&self, t: f64) -> Option<usize> {
        if t >= self.end {
            return None;
        }
        self.beats.iter().rposition(|b| b.start <= t)
    }
}

/// When an engagement's outcome has been shown: its last blow, fall or capture.
pub(super) fn decisive_ms(p: &CombatPlan) -> f64 {
    p.shots
        .iter()
        .map(|s| s.launch + s.flight + 400.0)
        .chain(p.clashes.iter().map(|c| c.t + 500.0))
        .chain(p.deaths.iter().map(|d| d.t + DEATH_MS))
        .chain(p.captures.iter().map(|c| c.t + CAPTURE_MS / 2.0))
        .chain(p.loots.iter().map(|l| l.t + LOOT_MS / 2.0))
        .chain(p.intercepts.iter().map(|x| x.t_out + 400.0))
        .fold(0.0, f64::max)
}

/// When a fight's last damage figure has had its least time on show ([`CUE_MIN_MS`]).
pub(super) fn figures_ms(p: &CombatPlan) -> f64 {
    p.cue_delay.values().copied().fold(0.0, f64::max) + CUE_MIN_MS
}

/// Each beat's hold: its lead, then its fight clamped to [floor, max], the fights shortened to fit the budget but never
/// below the floor. What the budget has left lets a fight stay until its last figure has been `seen`, before the camera
/// leaves. Each item is a fight's own length and when its figures have been seen.
pub(super) fn beat_gaps(fights: &[(f64, f64)]) -> Vec<f64> {
    let hold = |n: f64| n.clamp(BEAT_FLOOR_MS, BEAT_MAX_MS);
    let wait = |&(n, seen): &(f64, f64)| (hold(seen) - hold(n)).max(0.0);
    let sum: f64 = fights.iter().map(|f| hold(f.0)).sum();
    let room = QUEUE_BUDGET_MS - BEAT_LEAD_MS * fights.len() as f64;
    if sum > room {
        let k = room / sum;
        return fights
            .iter()
            .map(|f| BEAT_LEAD_MS + (hold(f.0) * k).max(BEAT_FLOOR_MS))
            .collect();
    }
    let waits: f64 = fights.iter().map(wait).sum();
    let k = ((room - sum) / waits.max(1.0)).min(1.0);
    fights
        .iter()
        .map(|f| BEAT_LEAD_MS + hold(f.0) + wait(f) * k)
        .collect()
}

struct Engagement {
    members: HashSet<usize>,
    units: HashSet<UnitId>,
    at: Hex,
    mine: bool,
    loss: bool,
    first: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    Unit(UnitId),
    City(CityId),
}

/// Fights joined by what they share.
#[derive(Default)]
struct Groups {
    parent: HashMap<usize, usize>,
    by_side: HashMap<Side, usize>,
    places: Vec<(usize, Hex)>,
}

impl Groups {
    fn find(&self, mut i: usize) -> usize {
        while self.parent[&i] != i {
            i = self.parent[&i];
        }
        i
    }

    fn union(&mut self, a: usize, b: usize) {
        let (x, y) = (self.find(a), self.find(b));
        if x != y {
            self.parent.insert(x.max(y), x.min(y));
        }
    }

    /// Joined to what shares a unit or city with it, else to a fight close by, else on its own.
    fn attach(&mut self, i: usize, sides: &[Side], at: Option<Hex>, battle: bool) {
        self.parent.insert(i, i);
        let mut joined = false;
        for &s in sides {
            match self.by_side.get(&s).copied() {
                Some(j) => {
                    self.union(i, j);
                    joined = true;
                }
                None => {
                    self.by_side.insert(s, i);
                }
            }
        }
        let Some(at) = at else { return };
        if battle || !joined {
            for k in 0..self.places.len() {
                let (j, h) = self.places[k];
                if h.distance(at) <= ENGAGEMENT_RADIUS {
                    self.union(i, j);
                }
            }
        }
        if battle {
            self.places.push((i, at));
        }
    }
}

/// The turn's fights grouped into engagements (event indices), in resolution order.
fn engagements(
    events: &[Event],
    before: Option<&PlayerView>,
    after: &PlayerView,
) -> Vec<Engagement> {
    let team: HashSet<PlayerId> = after
        .players
        .iter()
        .filter(|p| p.team == after.team)
        .map(|p| p.id)
        .collect();
    let city_pos = |id: CityId| {
        after
            .cities
            .iter()
            .chain(before.into_iter().flat_map(|b| &b.cities))
            .find(|c| c.id == id)
            .map(|c| c.pos)
    };
    let place = |e: &Event| match e {
        Event::Battle { at, .. }
        | Event::UnitDestroyed { at, .. }
        | Event::CityRazed { at, .. }
        | Event::CityLiberated { at, .. }
        | Event::CityLooted { at, .. } => Some(*at),
        Event::CityCaptured { city, .. } => city_pos(*city),
        _ => None,
    };
    let mut groups = Groups::default();
    let mut members: BTreeSet<usize> = BTreeSet::new();
    for (i, e) in events.iter().enumerate() {
        if let Event::Battle {
            attacker, defender, ..
        } = e
        {
            let a = match attacker {
                Attacker::Unit(u) => Side::Unit(*u),
                Attacker::City { city } => Side::City(*city),
            };
            let d = match defender {
                Defender::Unit { unit, .. } => Side::Unit(*unit),
                Defender::City { city, .. } => Side::City(*city),
            };
            groups.attach(i, &[a, d], place(e), true);
            members.insert(i);
        }
    }
    for (i, e) in events.iter().enumerate() {
        let side = match e {
            Event::UnitDestroyed { unit, .. } => Side::Unit(*unit),
            Event::CityCaptured { city, .. }
            | Event::CityRazed { city, .. }
            | Event::CityLiberated { city, .. }
            | Event::CityLooted { city, .. } => Side::City(*city),
            _ => continue,
        };
        groups.attach(i, &[side], place(e), false);
        members.insert(i);
    }
    let mut out: BTreeMap<usize, Engagement> = BTreeMap::new();
    for &i in &members {
        let e = &events[i];
        let at = place(e);
        let g = out.entry(groups.find(i)).or_insert_with(|| Engagement {
            members: HashSet::new(),
            units: HashSet::new(),
            at: at.unwrap_or(Hex::new(0, 0)),
            mine: false,
            loss: false,
            first: i,
        });
        g.members.insert(i);
        match e {
            Event::Battle {
                attacker,
                attacker_owner,
                defender,
                ..
            } => {
                g.units.extend(attacker_unit(attacker));
                let owner = match defender {
                    Defender::Unit { unit, owner, .. } => {
                        g.units.insert(*unit);
                        owner
                    }
                    Defender::City { owner, .. } => owner,
                };
                g.mine |= team.contains(attacker_owner) || team.contains(owner);
            }
            Event::UnitDestroyed { unit, owner, .. } => {
                g.units.insert(*unit);
                if team.contains(owner) {
                    g.mine = true;
                    g.loss = true;
                }
            }
            Event::CityCaptured { from, to: by, .. }
            | Event::CityLiberated {
                from, by: Some(by), ..
            }
            | Event::CityLiberated {
                from,
                to: by,
                by: None,
                ..
            }
            | Event::CityRazed { from, by, .. } => {
                g.mine |= team.contains(from) || team.contains(by);
                g.mine |= matches!(e, Event::CityLiberated { to, .. } if team.contains(to));
                g.loss |= team.contains(from) && !team.contains(by);
                // The unit that walks in to take it plays in its beat.
                g.units.extend(events.iter().filter_map(|m| match m {
                    Event::UnitMoved {
                        unit, owner, to, ..
                    } if owner == by && Some(*to) == at => Some(*unit),
                    _ => None,
                }));
            }
            Event::CityLooted { owner, .. } => g.mine |= team.contains(owner),
            _ => {}
        }
    }
    out.into_values().collect()
}

/// The events of one part of the turn: its fights and its units' moves, with everything only looked up.
fn part_of(
    events: &[Event],
    member: impl Fn(usize) -> bool,
    moves: impl Fn(UnitId) -> bool,
) -> Vec<&Event> {
    events
        .iter()
        .enumerate()
        .filter(|(i, e)| match e {
            Event::UnitMoved { unit, .. } => moves(*unit),
            e if fought(e) => member(*i),
            _ => true,
        })
        .map(|(_, e)| e)
        .collect()
}

/// The turn with the viewer's team's engagements queued after the rest; None when the team fought nothing.
pub(super) fn queued_plan(
    events: &[Event],
    before: Option<&PlayerView>,
    after: &PlayerView,
) -> Option<CombatPlan> {
    let mut mine: Vec<Engagement> = engagements(events, before, after)
        .into_iter()
        .filter(|g| g.mine)
        .collect();
    if mine.is_empty() {
        return None;
    }
    mine.sort_by_key(|g| (!g.loss, g.first));
    let fights: HashSet<usize> = mine
        .iter()
        .flat_map(|g| g.members.iter().copied())
        .collect();
    let units: HashSet<UnitId> = mine.iter().flat_map(|g| g.units.iter().copied()).collect();
    let background = fight_plan(
        &part_of(events, |i| !fights.contains(&i), |u| !units.contains(&u)),
        before,
        after,
        0.0,
    )
    .plan;
    let start = moves_end(&background);
    let plans: Vec<Fight> = mine
        .iter()
        .map(|g| {
            let part = part_of(events, |i| g.members.contains(&i), |u| g.units.contains(&u));
            fight_plan(&part, before, after, BEAT_LEAD_MS)
        })
        .collect();
    // Each fight keeps the slot its shorter rounds would have: time saved in one must not lengthen another.
    let gaps = beat_gaps(
        &plans
            .iter()
            .map(|p| (decisive_ms(&p.short), figures_ms(&p.short)))
            .collect::<Vec<_>>(),
    );
    let mut t = start;
    let beats: Vec<Beat> = mine
        .iter()
        .zip(plans)
        .zip(gaps)
        .map(|((g, Fight { plan, lead, .. }), gap)| {
            let beat = Beat {
                start: t,
                lead,
                early: BEAT_LEAD_MS - lead,
                gap,
                at: g.at,
                center: world(g.at),
                loss: g.loss,
                plan,
            };
            t += gap;
            beat
        })
        .collect();
    // The last beat also waits for its last figure: then the turn's cards may cover the map.
    let end = beats
        .iter()
        .map(|b| {
            let seen = decisive_ms(&b.plan).max(figures_ms(&b.plan));
            b.start + b.lead + b.early + (seen - b.early).clamp(BEAT_FLOOR_MS, BEAT_MAX_MS)
        })
        .fold(0.0, f64::max);
    Some(with_queue(Queue {
        beats,
        start,
        end,
        background,
        skipped: false,
    }))
}

/// The background with each beat's plan shifted to its start, as one plan on one clock.
fn with_queue(q: Queue) -> CombatPlan {
    let mut out = q.background.clone();
    for b in &q.beats {
        let dt = b.start + b.lead;
        let mut p = b.plan.clone();
        p.shots.iter_mut().for_each(|s| s.launch += dt);
        p.clashes.iter_mut().for_each(|c| c.t += dt);
        p.deaths.iter_mut().for_each(|d| d.t += dt);
        p.captures.iter_mut().for_each(|c| c.t += dt);
        p.loots.iter_mut().for_each(|l| l.t += dt);
        p.breaches.iter_mut().for_each(|b| b.t += dt);
        for x in &mut p.intercepts {
            x.t0 += dt;
            x.t_meet += dt;
            x.t_out += dt;
        }
        out.shots.append(&mut p.shots);
        out.clashes.append(&mut p.clashes);
        out.deaths.append(&mut p.deaths);
        out.captures.append(&mut p.captures);
        out.loots.append(&mut p.loots);
        out.breaches.append(&mut p.breaches);
        out.intercepts.append(&mut p.intercepts);
        out.wall_max.append(&mut p.wall_max);
        for (id, steps) in p.moves {
            out.moves
                .entry(id)
                .or_default()
                .extend(steps.into_iter().map(|s| super::Step {
                    t0: s.t0 + dt,
                    t1: s.t1 + dt,
                    ..s
                }));
        }
        for (h, d) in p.cue_delay {
            let d = d + dt;
            out.cue_delay
                .entry(h)
                .and_modify(|x| *x = x.min(d))
                .or_insert(d);
        }
        for (key, mut track) in p.hp {
            track.blows.iter_mut().for_each(|b| b.0 += dt);
            match out.hp.get_mut(&key) {
                Some(old) => {
                    old.blows.append(&mut track.blows);
                    old.blows.sort_by(|a, b| a.0.total_cmp(&b.0));
                }
                None => {
                    out.hp.insert(key, track);
                }
            }
        }
        out.total = out.total.max(dt + p.total);
    }
    out.queue = Some(Box::new(q));
    out
}

/// When the beat after this tile's starts; None without one (`CombatPlan::cue_leave`).
pub(super) fn cue_leave(plan: &CombatPlan, hex: Hex) -> Option<f64> {
    let q = plan.queue.as_deref()?;
    let k = q
        .beats
        .iter()
        .position(|b| b.plan.cue_delay.contains_key(&hex))?;
    // Skipped: what is left plays together, so only a figure whose next fight had already taken the stage still
    // goes then.
    let next = q.beats.get(k + 1)?.start;
    (!q.skipped || next < q.end).then_some(next)
}

pub(super) fn skip_queue(plan: &CombatPlan, t: f64) -> Option<CombatPlan> {
    let mut q = plan.queue.as_deref().filter(|q| !q.skipped)?.clone();
    for b in &mut q.beats {
        if b.start + b.lead > t {
            // A beat already on stage keeps its start (its fight begins now): the figures it sent off stay gone.
            (b.start, b.lead) = (b.start.min(t), (t - b.start).max(0.0));
        }
    }
    q.end = t;
    q.skipped = true;
    Some(with_queue(q))
}
