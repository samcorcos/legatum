//! Watching a game in which every empire is AI (`app/src/observer.ts`; the phone's bar is
//! `app/src/mobile/shell/PlaybackBar.tsx`, the clean HUD's leaders `app/src/ui/ObserverBar.tsx`): the playback speeds
//! and how long each turn stays on screen, whose eyes the map is seen through, the leaders shown over the map, and
//! the line that says how the game ended. The native observer session (`crates/native/src/observer.rs`) uses it.

use legatum_core::history::Chronicle;
use legatum_core::view::PlayerView;
use legatum_core::{Faction, PlayerId};
use serde::{Deserialize, Serialize};

use crate::founding::empire_of_player;

/// A playback speed (`ObserverSpeed`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speed {
    Half,
    #[default]
    One,
    Two,
    Four,
    Eight,
}

/// Every speed, slowest first (`OBSERVER_SPEEDS`).
pub const SPEEDS: [Speed; 5] = [
    Speed::Half,
    Speed::One,
    Speed::Two,
    Speed::Four,
    Speed::Eight,
];

/// Added to the fights' length before the next turn, so their smoke clears (`observerStepDelayMs`'s pad).
fn pad_ms(speed: Speed) -> f64 {
    if matches!(speed, Speed::Half | Speed::One) {
        80.0
    } else {
        30.0
    }
}

impl Speed {
    /// The least time a turn stays on screen while playing (`OBSERVER_INTERVAL_MS`).
    pub fn interval_ms(self) -> u32 {
        match self {
            Speed::Half => 1800,
            Speed::One => 900,
            Speed::Two => 400,
            Speed::Four => 120,
            Speed::Eight => 16,
        }
    }

    /// "½×", "1×" … "8×" (`speedWords`).
    pub fn label(self) -> &'static str {
        match self {
            Speed::Half => "½×",
            Speed::One => "1×",
            Speed::Two => "2×",
            Speed::Four => "4×",
            Speed::Eight => "8×",
        }
    }

    /// The speed a tap on the speed button steps to: the next, round to the slowest.
    pub fn next(self) -> Speed {
        let i = SPEEDS.iter().position(|s| *s == self).unwrap_or(1);
        SPEEDS[(i + 1) % SPEEDS.len()]
    }

    /// 8×: turns snap from one to the next with no fights drawn (`isTimelapseSpeed`).
    pub fn timelapse(self) -> bool {
        self == Speed::Eight
    }
}

/// How long a turn stays on screen while playing, in ms: the speed's interval, or longer while the turn's fights
/// (`fights_ms`, 0 when none play) still have to finish (`observerStepDelayMs`). The web also plays the fights faster
/// at 2× and 4×; the native map plays them at their own pace, so those turns wait for them.
pub fn step_delay_ms(speed: Speed, fights_ms: f64) -> u32 {
    let base = speed.interval_ms();
    if speed.timelapse() || fights_ms <= 0.0 {
        return base;
    }
    base.max((fights_ms + pad_ms(speed)).ceil() as u32)
}

/// One choice of whose eyes the map is seen through (`PerspectiveSheet`'s rows).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PerspectiveRow {
    /// The empire; none for God view.
    pub who: Option<PlayerId>,
    pub name: String,
    /// "The whole map, no fog", "12 VP" or "Eliminated".
    pub sub: String,
    /// Whose portrait the row shows; none for God view.
    pub faction: Option<Faction>,
    /// The map is seen this way now.
    pub on: bool,
}

/// God view first, then every empire in seat order (`PerspectiveSheet`).
pub fn perspective_rows(view: &PlayerView, current: Option<PlayerId>) -> Vec<PerspectiveRow> {
    let mut rows = vec![PerspectiveRow {
        who: None,
        name: "God view".into(),
        sub: "The whole map, no fog".into(),
        faction: None,
        on: current.is_none(),
    }];
    rows.extend(view.players.iter().map(|p| PerspectiveRow {
        who: Some(p.id),
        name: empire_of_player(view, p.id),
        sub: if p.alive {
            format!("{} VP", p.vp)
        } else {
            "Eliminated".into()
        },
        faction: Some(p.faction),
        on: current == Some(p.id),
    }));
    rows
}

/// An empire among the leaders shown over the map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Leader {
    pub id: PlayerId,
    pub name: String,
    pub faction: Faction,
    pub vp: u32,
}

/// How many leaders the clean HUD lists.
pub const LEADERS: usize = 4;

/// The empires still in the game with the most VP, ties to the lower seat (`ObserverBar`'s clean-HUD standings).
pub fn leaders(view: &PlayerView) -> Vec<Leader> {
    let mut alive: Vec<_> = view.players.iter().filter(|p| p.alive).collect();
    alive.sort_by(|a, b| b.vp.cmp(&a.vp).then(a.id.cmp(&b.id)));
    alive
        .into_iter()
        .take(LEADERS)
        .map(|p| Leader {
            id: p.id,
            name: empire_of_player(view, p.id),
            faction: p.faction,
            vp: p.vp,
        })
        .collect()
}

/// The turn a finished game ended on (`endTurn`): a game played on past its victory keeps counting.
pub fn end_turn(view: &PlayerView) -> u32 {
    if !view.finished || view.continued_after_victory {
        return view.turn;
    }
    view.history
        .iter()
        .flat_map(|h| &h.chronicle)
        .find_map(|c| match c {
            Chronicle::Won { turn, .. } | Chronicle::Drawn { turn } => Some(*turn),
            _ => None,
        })
        .unwrap_or_else(|| view.turn_limit.map_or(view.turn, |l| view.turn.min(l)))
}

/// How a finished game ended, in one line for the watcher ("Rome won on turn 212."); none while it goes on.
pub fn end_line(view: &PlayerView) -> Option<String> {
    if !view.finished {
        return None;
    }
    let turn = end_turn(view);
    if view.ended_early {
        return Some(format!("The game was ended on turn {turn}."));
    }
    Some(match view.winner {
        Some(team) => format!(
            "{} won on turn {turn}.",
            crate::diplomacy::empire_name(view, team)
        ),
        None => format!("The game ended in a draw on turn {turn}."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_step_round_and_keep_the_webs_intervals() {
        let mut s = Speed::default();
        let mut seen = Vec::new();
        for _ in 0..SPEEDS.len() {
            seen.push((s.label(), s.interval_ms()));
            s = s.next();
        }
        assert_eq!(s, Speed::One, "five taps come back round");
        assert_eq!(
            seen,
            vec![
                ("1×", 900),
                ("2×", 400),
                ("4×", 120),
                ("8×", 16),
                ("½×", 1800)
            ]
        );
    }

    #[test]
    fn a_turn_waits_for_its_fights_but_never_at_timelapse() {
        assert_eq!(step_delay_ms(Speed::One, 0.0), 900);
        assert_eq!(step_delay_ms(Speed::One, 500.0), 900);
        assert_eq!(step_delay_ms(Speed::One, 2000.0), 2080);
        assert_eq!(step_delay_ms(Speed::Four, 2000.0), 2030);
        assert_eq!(step_delay_ms(Speed::Eight, 2000.0), 16);
    }
}
