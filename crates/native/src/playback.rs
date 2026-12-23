//! The last turn's fights on the map: the session publishes what the player saw of them after each End turn, and the
//! map plays it over its next frames (`legatum_client::combat_fx` says what is where, `legatum_render::effects` and
//! `pieces` draw it). The camera follows the player's team's fights as the web's queue does (`map/queueCamera.ts`): only
//! to a fight outside the middle of the part of the map no panel covers, and never again once the player takes the
//! map. The turn's summary and game moments wait for the fights ([`Stage::ahead`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use legatum_client::combat_fx::{
    CUE_FADE_MS, CUE_HOLD_MS, CombatPlan, Cue, Pt, battle_cues, build_combat_plan, cues_at,
    fx_live, seen_events, world,
};
use legatum_core::events::{Attacker, Defender};
use legatum_core::hex::Hex;
use legatum_core::view::PlayerView;
use legatum_core::{Event, PlayerId};

/// One resolved turn's fights, as the player saw them.
#[derive(Default)]
pub struct Playback {
    plan: Option<CombatPlan>,
    cues: Vec<Cue>,
    /// Where the map goes once the fights are over, when the session knows it already.
    next: Option<Hex>,
}

impl Playback {
    /// From the player's own report of the turn (`events_by_player`, already cut to what their team could see) and
    /// their views before and after it.
    pub fn of(report: &serde_json::Value, before: &PlayerView, after: &PlayerView) -> Playback {
        let events = seen_events(report);
        Playback {
            plan: build_combat_plan(&events, Some(before), after, true),
            cues: battle_cues(&events, after),
            next: None,
        }
    }

    /// How long its fights play one after another, in ms (0 when none do).
    pub fn length_ms(&self) -> f64 {
        self.plan.as_ref().map_or(0.0, CombatPlan::queue_end)
    }

    /// Then show the new turn's first unit. An online game's new turn is drawn as soon as it arrives, which may be
    /// before the screens ask for that unit.
    pub fn then_go_to(self, next: Option<Hex>) -> Playback {
        Playback { next, ..self }
    }
}

/// The battle haptics of a turn (`feedbackForTurn` in `app/src/feel/turnFeedback.ts`), in the order they were earned.
pub fn battle_feel(events: &[Event], me: PlayerId) -> Vec<&'static str> {
    let mut calls = Vec::new();
    for e in events {
        let call = match e {
            Event::Battle {
                attacker,
                attacker_owner,
                defender,
                damage_to_attacker,
                damage_to_defender,
                attacker_hp_after,
                defender_hp_after,
                ..
            } => {
                // A city's routine shot only counts when it destroys the unit.
                let struck = *attacker_owner == me
                    && *attacker_hp_after > 0
                    && (*defender_hp_after <= 0
                        || (*damage_to_attacker == 0 && matches!(attacker, Attacker::Unit(_))));
                let held = matches!(defender, Defender::Unit { owner, .. } if *owner == me)
                    && *defender_hp_after > 0
                    && (*attacker_hp_after <= 0 || *damage_to_defender == 0);
                (struck || held).then_some("battleWon")
            }
            Event::UnitDestroyed { owner, .. } => (*owner == me).then_some("battleLost"),
            _ => None,
        };
        calls.extend(call.filter(|c| !calls.contains(c)));
    }
    calls
}

thread_local! {
    /// Each session's last resolved turn, by game handle, with a number that goes up by one a turn.
    static TURNS: RefCell<HashMap<u32, (u64, Rc<Playback>)>> = RefCell::new(HashMap::new());
}

pub fn publish(handle: u32, playback: Playback) {
    TURNS.with(|t| {
        let mut turns = t.borrow_mut();
        let n = turns.get(&handle).map_or(1, |t| t.0 + 1);
        turns.insert(handle, (n, Rc::new(playback)));
    });
}

pub fn forget(handle: u32) {
    TURNS.with(|t| t.borrow_mut().remove(&handle));
}

/// How many turns session `handle` has published.
fn turn_of(handle: u32) -> u64 {
    TURNS.with(|t| t.borrow().get(&handle).map_or(0, |t| t.0))
}

/// The tiles whose fights session `handle` last published.
#[cfg(test)]
pub fn fights(handle: u32) -> Vec<Hex> {
    TURNS.with(|t| {
        let turns = t.borrow();
        let plan = turns.get(&handle).and_then(|t| t.1.plan.as_ref());
        plan.map_or(Vec::new(), |p| p.cue_delay.keys().copied().collect())
    })
}

struct Showing {
    turn: Rc<Playback>,
    /// The turn's plan, or what is left of it after a skip. None with Reduce Motion on (the map shows how it ended), or
    /// when only damage figures came of the turn.
    plan: Option<CombatPlan>,
    /// Seconds on the map's clock at the first frame drawn from the new turn.
    start: f64,
    /// The player moved the map: the camera stays with them.
    taken: bool,
    /// The fight the camera last looked at.
    beat: Option<usize>,
}

/// One frame of a playback.
pub struct Moment<'a> {
    pub plan: Option<(&'a CombatPlan, f64)>,
    pub cues: Vec<Cue>,
}

/// What the map is playing. Times are seconds on any one clock.
#[derive(Default)]
pub struct Stage {
    /// The game shown and the last of its turns taken up.
    seen: Option<(u32, u64)>,
    on: Option<Showing>,
    /// Where the map goes once the fights are over: the new turn's first unit.
    held: Option<Hex>,
    /// Reduce Motion.
    still: bool,
    /// The map has not shown its first units yet: a turn taken up now is over.
    blank: bool,
}

impl Stage {
    /// Reduce Motion, from now on: a playback under way shows its outcome.
    pub fn set_still(&mut self, still: bool) {
        self.still = still;
        if let Some(s) = self.on.as_mut().filter(|_| still) {
            s.plan = None;
        }
    }

    pub fn still(&self) -> bool {
        self.still
    }

    /// Whether the map's first units are still being painted: nothing waits for fights nobody can see. Set it after
    /// [`Stage::sync`], once a frame: a turn [`Stage::ahead`] did not wait for must not play behind its report.
    pub fn set_blank(&mut self, blank: bool) {
        self.blank = blank;
    }

    /// Take up a turn game `handle` has resolved since the last frame: what it will play, if there is one. A game
    /// just opened has nothing to play.
    pub fn sync(&mut self, handle: Option<u32>, now: f64) -> Option<(Option<&CombatPlan>, &[Cue])> {
        let next = handle.map(|h| (h, turn_of(h)));
        if next == self.seen {
            return None;
        }
        let same_game = next.map(|n| n.0) == self.seen.map(|s| s.0);
        self.seen = next;
        self.on = None;
        let Some((handle, _)) = next.filter(|_| same_game) else {
            self.held = None;
            return None;
        };
        let turn = TURNS.with(|t| t.borrow().get(&handle).map(|t| t.1.clone()));
        self.on = turn
            .filter(|t| !self.blank && (t.plan.is_some() || !t.cues.is_empty()))
            .map(|turn| Showing {
                plan: turn.plan.clone().filter(|_| !self.still),
                turn,
                start: now,
                taken: false,
                beat: None,
            });
        let on = self.on.as_ref()?;
        self.held = self.held.or(on.turn.next);
        Some((on.plan.as_ref(), &on.turn.cues))
    }

    /// The map is asked to go to `hex`. True: go now. False: it waits for the fights, because the turn that asks is
    /// not on screen yet, or it was to go there after them anyway; the player asking while they play takes the map.
    pub fn go_now(&mut self, hex: Hex) -> bool {
        let new_turn = self.seen.is_some_and(|(h, n)| turn_of(h) > n);
        let waiting = self.held == Some(hex) && self.on.as_ref().is_some_and(|s| !s.taken);
        if new_turn || waiting {
            self.held = Some(hex);
            return false;
        }
        self.take();
        true
    }

    /// The player moves the map (a pinch or a drag): the camera is theirs, and the fights play on.
    pub fn take(&mut self) {
        self.held = None;
        if let Some(s) = &mut self.on {
            s.taken = true;
        }
    }

    /// The player taps the map: every fight still waiting its turn plays now. The camera stays with them, but for the
    /// new turn's first unit, whose tray is open.
    pub fn skip(&mut self, now: f64) {
        if let Some(s) = &mut self.on {
            s.taken = true;
        }
        if let Some(s) = &mut self.on
            && let Some(plan) = &s.plan
            && let Some(rest) = plan.skipped_at((now - s.start) * 1000.0)
        {
            s.plan = Some(rest);
        }
    }

    /// A panel has just covered more of the map: the fight on stage may be behind it now.
    pub fn look_again(&mut self) {
        if let Some(s) = &mut self.on {
            s.beat = None;
        }
    }

    /// How many seconds more the fights of the turn game `handle` has just resolved will play one after another: what
    /// tells how the turn went waits that long. 0 with Reduce Motion on, before the map has shown its first units,
    /// and once the player has taken the map.
    pub fn ahead(&self, handle: u32, now: f64) -> f64 {
        let Some((_, n)) = self
            .seen
            .filter(|s| s.0 == handle && !self.still && !self.blank)
        else {
            return 0.0;
        };
        if turn_of(handle) == n {
            let on = self.on.as_ref().filter(|s| !s.taken);
            let end = on.and_then(|s| Some(s.start + s.plan.as_ref()?.queue_end() / 1000.0));
            return end.map_or(0.0, |end| (end - now).max(0.0));
        }
        TURNS.with(|t| {
            let turns = t.borrow();
            let plan = turns.get(&handle).and_then(|t| t.1.plan.as_ref());
            plan.map_or(0.0, |p| p.queue_end() / 1000.0)
        })
    }

    /// Where the camera should glide to at this moment, if anywhere: a fight of their team's that is not `in_sight`,
    /// or after the last one the new turn's first unit.
    pub fn look(&mut self, now: f64, in_sight: impl Fn(Pt) -> bool) -> Option<Look> {
        if let Some(s) = &mut self.on
            && let Some(plan) = &s.plan
        {
            let t = (now - s.start) * 1000.0;
            if let Some((beat, center)) = plan.beat(t) {
                let new = s.beat.replace(beat) != Some(beat);
                return (new && !s.taken && !in_sight(center)).then_some(Look::Fight(center));
            }
            if t < plan.queue_end() {
                return None;
            }
        }
        // A player who tapped keeps the view they have if the unit is in it.
        let taken = self.on.as_ref().is_some_and(|s| s.taken);
        let held = self.held.take()?;
        (!taken || !in_sight(world(held))).then_some(Look::Unit(held))
    }

    /// Whether units are on their way: the selected unit's reach waits, as on the web.
    pub fn moving(&self, now: f64) -> bool {
        let plan = self.on.as_ref().and_then(|s| Some((s.plan.as_ref()?, s)));
        plan.is_some_and(|(p, s)| !p.moves.is_empty() && fx_live(p, (now - s.start) * 1000.0))
    }

    /// What to draw now; None when nothing plays.
    pub fn moment(&mut self, now: f64) -> Option<Moment<'_>> {
        let over = self.on.as_ref().is_some_and(|s| {
            let t = (now - s.start) * 1000.0;
            let last = s.plan.iter().flat_map(|p| p.cue_delay.values().copied());
            let cues = CUE_HOLD_MS + CUE_FADE_MS + last.fold(0.0, f64::max);
            t > cues && !s.plan.as_ref().is_some_and(|p| fx_live(p, t))
        });
        if over {
            self.on = None;
        }
        let s = self.on.as_ref()?;
        let t = (now - s.start) * 1000.0;
        let cues = &s.turn.cues;
        Some(match &s.plan {
            Some(plan) => {
                let delay = |h: Hex| plan.cue_delay.get(&h).copied().unwrap_or(0.0);
                Moment {
                    plan: fx_live(plan, t).then_some((plan, t)),
                    // The slip over an interception already says it.
                    cues: cues_at(cues, t, false, Some(&delay))
                        .into_iter()
                        .filter(|c| !c.air || plan.intercepts.is_empty())
                        .collect(),
                }
            }
            None => Moment {
                plan: None,
                // A turn of damage figures alone (a city's bombardment) lets them rise, as on the web.
                cues: cues_at(cues, t, self.still, None),
            },
        })
    }
}

/// Where the camera goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Fight(Pt),
    Unit(Hex),
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_client::combat_fx::fx_units;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::{GameSetup, Map};
    use legatum_core::{Faction, Terrain, UnitKind};
    use serde_json::json;

    const HERE: Hex = Hex { q: 5, r: 5 };
    const THERE: Hex = Hex { q: 20, r: 12 };

    /// Our Archers shoot in two places, and a unit of ours walks.
    fn turn() -> Playback {
        let mut setup = GameSetup::standard(1, [Faction::Switzerland, Faction::Mongols]);
        (setup.width, setup.height) = (40, 24);
        let mut state = blank_game(&setup, Map::new(40, 24, Terrain::Grassland));
        let (me, foe) = (PlayerId(0), PlayerId(2));
        let mut events = Vec::new();
        for at in [HERE, THERE] {
            let from = Hex::new(at.q - 2, at.r);
            let archer = spawn_unit(&mut state, me, UnitKind::Archer, from);
            let target = spawn_unit(&mut state, foe, UnitKind::Spearman, at);
            let sides = json!({ "total": 10, "parts": [] });
            events.push(json!({
                "type": "Battle", "attacker": archer, "attacker_owner": me, "attacker_at": from, "at": at,
                "defender": { "kind": "Unit", "unit": target, "owner": foe, "unit_kind": "Spearman" },
                "damage_to_attacker": 0, "damage_to_defender": 30, "attacker_hp_after": 100, "defender_hp_after": 70,
                "attacker_roll": 100, "defender_roll": 100, "ranged": true, "meeting": false,
                "attacker_strength": sides, "defender_strength": sides,
            }));
        }
        let (from, to) = (Hex::new(3, 9), Hex::new(4, 9));
        let walker = spawn_unit(&mut state, me, UnitKind::Spearman, to);
        events.push(
            json!({ "type": "UnitMoved", "unit": walker, "owner": me, "from": from, "to": to }),
        );
        legatum_core::visibility::update_explored(&mut state);
        let view = legatum_core::view::player_view(&state, me);
        let playback = Playback::of(&json!(events), &view, &view);
        assert_eq!(playback.plan.as_ref().unwrap().shots.len(), 2);
        assert_eq!(playback.cues.len(), 2);
        playback
    }

    /// A map already showing game `handle` that takes up its next turn at second 10.
    fn stage(handle: u32, still: bool) -> Stage {
        forget(handle);
        let mut stage = Stage {
            still,
            ..Stage::default()
        };
        stage.sync(Some(handle), 9.0);
        publish(handle, turn());
        stage
    }

    fn end_of(stage: &Stage) -> f64 {
        let plan = stage.on.as_ref().unwrap().plan.as_ref().unwrap();
        10.0 + plan.queue_end() / 1000.0
    }

    #[test]
    fn a_turn_plays_once_from_its_first_frame_and_then_costs_nothing() {
        let mut s = stage(1, false);
        assert!(
            s.moment(9.5).is_none(),
            "nothing before the new turn is taken up"
        );
        s.sync(Some(1), 10.0);
        let (_, t) = s.moment(10.0).unwrap().plan.unwrap();
        assert_eq!(t, 0.0);
        assert!(s.moving(10.0));
        s.sync(Some(1), 11.0);
        let (_, t) = s.moment(11.0).unwrap().plan.unwrap();
        assert_eq!(t, 1000.0, "a later frame does not start it again");
        assert!(s.moment(60.0).is_none());
        assert!(s.on.is_none() && !s.moving(60.0));
        // A map that opens the game later has nothing to play.
        let mut late = Stage::default();
        late.sync(Some(1), 70.0);
        assert!(late.moment(70.0).is_none());
    }

    #[test]
    fn the_camera_visits_each_fight_out_of_sight_then_the_next_unit() {
        let mut s = stage(2, false);
        assert!(
            !s.go_now(Hex::new(1, 1)),
            "the new turn's unit waits for the fights"
        );
        s.sync(Some(2), 10.0);
        let end = end_of(&s);
        let mut looks = Vec::new();
        let mut now = 10.0;
        while now < end + 0.1 {
            looks.extend(s.look(now, |_| false));
            now += 0.016;
        }
        let fights = [Look::Fight(world(HERE)), Look::Fight(world(THERE))];
        assert_eq!(looks.len(), 3, "{looks:?}");
        assert!(fights.iter().all(|f| looks[..2].contains(f)), "{looks:?}");
        assert_eq!(looks[2], Look::Unit(Hex::new(1, 1)));
        // In sight already: the map stays where it is.
        let mut s = stage(2, false);
        s.sync(Some(2), 10.0);
        assert_eq!(s.look(10.0, |_| true), None);
    }

    #[test]
    fn a_tap_plays_every_fight_at_once_and_then_only_shows_the_unit() {
        let mut s = stage(3, false);
        s.go_now(Hex::new(1, 1));
        s.sync(Some(3), 10.0);
        let waiting = |s: &Stage| {
            let shots = &s.on.as_ref().unwrap().plan.as_ref().unwrap().shots;
            shots.iter().map(|s| s.launch).fold(0.0, f64::max)
        };
        let before = waiting(&s);
        s.skip(10.1);
        assert!(waiting(&s) < before);
        assert!(s.moment(10.1).unwrap().plan.is_some(), "they still play");
        let end = end_of(&s);
        assert_eq!(s.look(end - 0.01, |_| false), None);
        assert_eq!(
            s.look(end, |_| false),
            Some(Look::Unit(Hex::new(1, 1))),
            "its tray is open, so it is not left out of sight"
        );
        // In sight already: the player's view stays.
        let mut s = stage(3, false);
        s.go_now(Hex::new(1, 1));
        s.sync(Some(3), 10.0);
        s.skip(10.1);
        assert_eq!(s.look(end_of(&s), |_| true), None);
        // A pinch only takes the camera; asking for a place goes there at once.
        let mut s = stage(3, false);
        s.sync(Some(3), 10.0);
        s.take();
        assert_eq!((waiting(&s), s.look(10.0, |_| false)), (before, None));
        assert!(s.go_now(HERE));
    }

    #[test]
    fn a_panel_over_the_fight_on_stage_sends_the_camera_to_it() {
        let mut s = stage(7, false);
        s.sync(Some(7), 10.0);
        let beat = s.on.as_ref().unwrap().plan.as_ref().unwrap().queue.as_ref();
        let now = 10.01 + beat.unwrap().beats[0].start / 1000.0;
        assert_eq!(s.look(now, |_| true), None, "in sight");
        assert_eq!(
            s.on.as_ref().unwrap().beat,
            Some(0),
            "the fight is on stage"
        );
        assert_eq!(s.look(now, |_| false), None, "looked at once a fight");
        s.look_again();
        assert!(matches!(s.look(now, |_| false), Some(Look::Fight(_))));
    }

    #[test]
    fn the_report_waits_for_the_fights_of_the_turn_just_resolved() {
        let s = stage(8, false);
        let wait = s.ahead(8, 9.5);
        assert!(wait > 1.0, "two fights one after the other: {wait}");
        assert_eq!(s.ahead(9, 9.5), 0.0, "another game");
        assert_eq!(stage(8, true).ahead(8, 9.5), 0.0, "Reduce Motion");
        let mut s = stage(8, false);
        s.sync(Some(8), 10.0);
        let left = s.ahead(8, 10.5);
        assert!(
            (left - (wait - 0.5)).abs() < 1e-6,
            "on screen already: {left}"
        );
        assert_eq!(s.ahead(8, 60.0), 0.0, "over");
        s.skip(10.6);
        assert_eq!(s.ahead(8, 10.6), 0.0, "skipped");
    }

    #[test]
    fn a_turn_resolved_before_the_first_units_are_in_is_over_at_once() {
        let mut s = stage(21, false);
        s.set_blank(true);
        assert_eq!(s.ahead(21, 9.5), 0.0, "its report does not wait");
        assert!(!s.go_now(HERE));
        s.sync(Some(21), 10.0);
        assert!(s.moment(10.0).is_none(), "nothing plays");
        assert_eq!(s.look(10.0, |_| false), Some(Look::Unit(HERE)));
        s.set_blank(false);
        s.sync(Some(21), 11.0);
        assert!(s.moment(11.0).is_none(), "nor once they are in");
        publish(21, turn());
        assert!(s.ahead(21, 12.0) > 0.0, "the next turn's fights play");
        s.sync(Some(21), 12.0);
        assert!(s.moment(12.0).is_some());
    }

    #[test]
    fn an_online_turn_drawn_before_its_unit_is_asked_for_still_shows_its_fights_first() {
        let mut s = stage(9, false);
        let first = Hex::new(1, 1);
        publish(9, turn().then_go_to(Some(first)));
        s.sync(Some(9), 10.0);
        assert!(!s.go_now(first), "the screens ask a frame late");
        let plan = s.on.as_ref().unwrap().plan.as_ref().unwrap();
        let fight = 10.01 + plan.queue.as_ref().unwrap().beats[0].start / 1000.0;
        assert!(matches!(s.look(fight, |_| false), Some(Look::Fight(_))));
        assert_eq!(s.look(end_of(&s), |_| false), Some(Look::Unit(first)));
        // The player asking for it by its button, which skips the fights first, goes there now.
        let mut s = stage(9, false);
        publish(9, turn().then_go_to(Some(first)));
        s.sync(Some(9), 10.0);
        s.skip(10.1);
        assert!(s.go_now(first));
    }

    #[test]
    fn a_turn_s_battle_haptics_are_the_webs() {
        let (me, foe) = (PlayerId(0), PlayerId(2));
        let sides = json!({ "total": 10, "parts": [] });
        let battle = |by: PlayerId,
                      attacker: serde_json::Value,
                      dealt: i32,
                      taken: i32,
                      left: i32| {
            json!({
                "type": "Battle", "attacker": attacker, "attacker_owner": by, "at": HERE,
                "defender": { "kind": "Unit", "unit": 9, "owner": if by == me { foe } else { me }, "unit_kind": "Spearman" },
                "damage_to_attacker": taken, "damage_to_defender": dealt, "attacker_hp_after": 100 - taken,
                "defender_hp_after": left, "attacker_roll": 100, "defender_roll": 100, "ranged": true,
                "meeting": false, "attacker_strength": sides, "defender_strength": sides,
            })
        };
        let lost = |owner: PlayerId| json!({ "type": "UnitDestroyed", "unit": 9, "owner": owner, "unit_kind": "Spearman", "at": HERE });
        let feel = |events: &[serde_json::Value]| {
            let events = events
                .iter()
                .map(|e| serde_json::from_value(e.clone()).unwrap());
            battle_feel(&events.collect::<Vec<_>>(), me)
        };
        assert_eq!(
            feel(&[battle(me, json!(1), 30, 0, 70)]),
            ["battleWon"],
            "a free shot"
        );
        assert_eq!(
            feel(&[battle(me, json!(1), 30, 20, 70)]),
            [""; 0],
            "a trade"
        );
        assert_eq!(
            feel(&[battle(me, json!({ "city": 1 }), 30, 0, 70)]),
            [""; 0],
            "a city's routine shot"
        );
        assert_eq!(
            feel(&[battle(me, json!({ "city": 1 }), 30, 0, 0)]),
            ["battleWon"],
            "a city's kill"
        );
        assert_eq!(
            feel(&[battle(foe, json!(1), 0, 0, 100)]),
            ["battleWon"],
            "stood unhurt"
        );
        assert_eq!(
            feel(&[
                lost(me),
                battle(me, json!(1), 30, 0, 0),
                lost(foe),
                lost(me)
            ]),
            ["battleLost", "battleWon"]
        );
    }

    #[test]
    fn reduce_motion_shows_the_end_at_once() {
        let mut s = stage(4, true);
        s.go_now(HERE);
        s.sync(Some(4), 10.0);
        assert!(!s.moving(10.0));
        assert_eq!(s.look(10.0, |_| false), Some(Look::Unit(HERE)));
        let m = s.moment(10.0).unwrap();
        assert!(m.plan.is_none());
        assert_eq!(m.cues.len(), 2);
        assert!(m.cues.iter().all(|c| c.alpha == 1.0 && c.rise == 0.0));
        assert!(
            s.moment(10.0 + (CUE_HOLD_MS + CUE_FADE_MS) / 1000.0 + 0.1)
                .is_none()
        );
    }

    #[test]
    fn reduce_motion_turned_on_mid_playback_shows_the_end() {
        let mut s = stage(5, false);
        s.sync(Some(5), 10.0);
        assert!(s.moving(10.1));
        s.set_still(true);
        assert!(!s.moving(10.1));
        assert!(s.moment(10.1).unwrap().plan.is_none());
    }

    #[test]
    fn damage_figures_with_no_fight_rise_as_on_the_web() {
        for still in [false, true] {
            let mut s = stage(6, still);
            forget(6);
            let bombarded = Playback {
                plan: None,
                ..turn()
            };
            publish(6, bombarded);
            s.seen = Some((6, 0));
            s.sync(Some(6), 10.0);
            let m = s.moment(10.3).unwrap();
            assert!(m.plan.is_none() && !m.cues.is_empty());
            let rise = if still { 0.0 } else { 5.0 };
            assert!(m.cues.iter().all(|c| (c.rise - rise).abs() < 1e-6));
        }
    }

    #[test]
    fn units_end_where_the_new_turn_has_them() {
        let playback = turn();
        let plan = playback.plan.unwrap();
        let end = fx_units(&plan, plan.total);
        assert!(end.pos.values().all(|&p| p == world(Hex::new(4, 9))));
        assert!(end.ghosts.is_empty());
    }
}
