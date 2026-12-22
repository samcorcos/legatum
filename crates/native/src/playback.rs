//! The last turn's fights on the map: the session publishes what the player saw of them after each End turn, and the
//! map plays it over its next frames (`legatum_client::combat_fx` says what is where, `legatum_render::effects` and
//! `pieces` draw it). The camera follows the player's team's fights as the web's queue does (`map/queueCamera.ts`): only
//! to a fight outside the middle of the screen, and never again once the player takes the map.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use legatum_client::combat_fx::{
    CUE_FADE_MS, CUE_HOLD_MS, CombatPlan, Cue, Pt, battle_cues, build_combat_plan, cues_at,
    fx_live, seen_events, world,
};
use legatum_core::hex::Hex;
use legatum_core::view::PlayerView;

/// One resolved turn's fights, as the player saw them.
#[derive(Default)]
pub struct Playback {
    plan: Option<CombatPlan>,
    cues: Vec<Cue>,
}

impl Playback {
    /// From the player's own report of the turn (`events_by_player`, already cut to what their team could see) and
    /// their views before and after it.
    pub fn of(report: &serde_json::Value, before: &PlayerView, after: &PlayerView) -> Playback {
        let events = seen_events(report);
        Playback {
            plan: build_combat_plan(&events, Some(before), after, true),
            cues: battle_cues(&events, after),
        }
    }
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
            .filter(|t| t.plan.is_some() || !t.cues.is_empty())
            .map(|turn| Showing {
                plan: turn.plan.clone().filter(|_| !self.still),
                turn,
                start: now,
                taken: false,
                beat: None,
            });
        let on = self.on.as_ref()?;
        Some((on.plan.as_ref(), &on.turn.cues))
    }

    /// The map is asked to go to `hex`. True: go now. False: it waits for the fights, because the turn that asks is
    /// not on screen yet; the player asking while they play takes the map.
    pub fn go_now(&mut self, hex: Hex) -> bool {
        let new_turn = self.seen.is_some_and(|(h, n)| turn_of(h) > n);
        if new_turn {
            self.held = Some(hex);
        } else {
            self.take();
        }
        !new_turn
    }

    /// The player moves the map (a pinch, say): the camera is theirs, and the fights play on.
    pub fn take(&mut self) {
        self.held = None;
        if let Some(s) = &mut self.on {
            s.taken = true;
        }
    }

    /// The player touches the map (a tap or a drag): every fight still waiting its turn plays now.
    pub fn skip(&mut self, now: f64) {
        self.take();
        if let Some(s) = &mut self.on
            && let Some(plan) = &s.plan
            && let Some(rest) = plan.skipped_at((now - s.start) * 1000.0)
        {
            s.plan = Some(rest);
        }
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
        self.held.take().map(|h| Look::Unit(world(h)))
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
    Unit(Pt),
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_client::combat_fx::fx_units;
    use legatum_core::game::{blank_game, spawn_unit};
    use legatum_core::state::{GameSetup, Map};
    use legatum_core::{Faction, PlayerId, Terrain, UnitKind};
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
        assert_eq!(looks[2], Look::Unit(world(Hex::new(1, 1))));
        // In sight already: the map stays where it is.
        let mut s = stage(2, false);
        s.sync(Some(2), 10.0);
        assert_eq!(s.look(10.0, |_| true), None);
    }

    #[test]
    fn a_touch_plays_every_fight_at_once_and_keeps_the_camera_still() {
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
        for i in 0..400 {
            assert_eq!(s.look(10.1 + i as f64 * 0.016, |_| false), None);
        }
        // A pinch only takes the camera; asking for a place goes there at once.
        let mut s = stage(3, false);
        s.sync(Some(3), 10.0);
        s.take();
        assert_eq!((waiting(&s), s.look(10.0, |_| false)), (before, None));
        assert!(s.go_now(HERE));
    }

    #[test]
    fn reduce_motion_shows_the_end_at_once() {
        let mut s = stage(4, true);
        s.go_now(HERE);
        s.sync(Some(4), 10.0);
        assert!(!s.moving(10.0));
        assert_eq!(s.look(10.0, |_| false), Some(Look::Unit(world(HERE))));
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
