//! What an easier AI level costs an AI empire. Every level plays the same AI (`crates/ai`); Very Easy
//! and Easy only make less in their cities and field weaker units. Normal plays by exactly the
//! rules a human does, and no level ever gets a bonus (Principles of AI Empires, principle 2).
//! Barbarians fight with the strength cut of the game's hardest AI empire.

use crate::state::{AiDifficulty, GameState};
use crate::types::{Breakdown, PlayerId};
use crate::view::PlayerView;

/// The cuts an AI empire takes, in percent. A human empire takes none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Handicap {
    /// Taken from the Production, Gold and Science each city makes.
    pub yields: i32,
    /// Taken from the base combat strength of every unit.
    pub strength: i32,
}

impl Handicap {
    pub const NONE: Handicap = Handicap {
        yields: 0,
        strength: 0,
    };

    pub const fn of(level: AiDifficulty) -> Self {
        match level {
            AiDifficulty::VeryEasy => Handicap {
                yields: 25,
                strength: 20,
            },
            AiDifficulty::Easy => Handicap {
                yields: 10,
                strength: 5,
            },
            AiDifficulty::Normal => Self::NONE,
        }
    }

    fn for_seat(is_human: bool, level: AiDifficulty) -> Self {
        if is_human {
            Self::NONE
        } else {
            Self::of(level)
        }
    }

    /// Barbarians in a game with these seats (whether a human plays it, and its level): the
    /// strength cut of the hardest AI empire, eliminated ones included so it never changes during a
    /// game. None without an AI empire. They have no cities, so no yields to cut.
    fn for_barbarians(seats: impl Iterator<Item = (bool, AiDifficulty)>) -> Self {
        let hardest = seats.filter(|(human, _)| !human).map(|(_, level)| level);
        Handicap {
            yields: 0,
            strength: hardest.max().map_or(0, |level| Self::of(level).strength),
        }
    }
}

/// The breakdown label of a cut of `percent`, by the level's name on screen (the app's
/// `lobby.ts::LEVEL_LABEL`). No two levels share a cut, so the cut names its level.
pub fn label(percent: i32) -> String {
    let very_easy = Handicap::of(AiDifficulty::VeryEasy);
    let level = if percent == very_easy.yields || percent == very_easy.strength {
        "Very Easy"
    } else {
        "Easy"
    };
    format!("{level} level (\u{2212}{percent}%)")
}

/// What a cut of `percent` changes a unit's strength by, to the nearest point (zero or negative).
pub fn strength_change(percent: i32, base: i32) -> i32 {
    -((base * percent + 50) / 100)
}

/// A unit's base strength after a cut of `percent`.
pub fn cut_strength(percent: i32, base: i32) -> i32 {
    base + strength_change(percent, base)
}

/// Add a unit's line to its strength; without `PARTS` only the total changes.
pub(crate) fn add_strength<const PARTS: bool>(b: &mut Breakdown, percent: i32, base: i32) {
    let change = strength_change(percent, base);
    if change == 0 {
        return;
    }
    if PARTS {
        b.add(label(percent), change);
    } else {
        b.total += change;
    }
}

/// What `p` pays: human empires nothing, barbarians by the game's AI levels.
pub fn of(state: &GameState, p: PlayerId) -> Handicap {
    if p.is_barbarian() {
        let seats = state.players.iter().zip(&state.setup.players);
        return Handicap::for_barbarians(seats.map(|(x, seat)| (x.is_human, seat.difficulty)));
    }
    let i = p.0 as usize;
    match (state.players.get(i), state.setup.players.get(i)) {
        (Some(player), Some(seat)) => Handicap::for_seat(player.is_human, seat.difficulty),
        _ => Handicap::NONE,
    }
}

/// `of`, from the levels the public view shows.
pub fn in_view(view: &PlayerView, p: PlayerId) -> Handicap {
    if p.is_barbarian() {
        return Handicap::for_barbarians(view.players.iter().map(|x| (x.is_human, x.difficulty)));
    }
    view.players
        .iter()
        .find(|x| x.id == p)
        .map_or(Handicap::NONE, |x| {
            Handicap::for_seat(x.is_human, x.difficulty)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::player_view;
    use crate::{GameSetup, economy, new_game};

    fn with_seat(seat: impl Fn(&mut crate::PlayerSetup)) -> GameState {
        let mut setup = GameSetup::all_ai(930001);
        seat(&mut setup.players[0]);
        new_game(&setup)
    }

    /// Saves, tapes and online rooms from before the levels were renamed say these words.
    #[test]
    fn levels_are_stored_under_their_old_names() {
        for (level, stored) in [
            (AiDifficulty::VeryEasy, "\"Easy\""),
            (AiDifficulty::Easy, "\"Normal\""),
            (AiDifficulty::Normal, "\"Hard\""),
        ] {
            assert_eq!(serde_json::to_string(&level).unwrap(), stored);
        }
    }

    #[test]
    fn normal_and_humans_pay_nothing_and_very_easy_pays_more_than_easy() {
        assert_eq!(Handicap::of(AiDifficulty::Normal), Handicap::NONE);
        let (very_easy, easy) = (
            Handicap::of(AiDifficulty::VeryEasy),
            Handicap::of(AiDifficulty::Easy),
        );
        assert!(very_easy.yields > easy.yields && easy.yields > 0);
        assert!(very_easy.strength > easy.strength && easy.strength > 0);
        let me = PlayerId(0);
        for level in [
            AiDifficulty::VeryEasy,
            AiDifficulty::Easy,
            AiDifficulty::Normal,
        ] {
            for is_human in [false, true] {
                let s = with_seat(|p| (p.is_human, p.difficulty) = (is_human, level));
                let expected = if is_human {
                    Handicap::NONE
                } else {
                    Handicap::of(level)
                };
                assert_eq!(of(&s, me), expected);
                // A rival reads the same cut off the public view.
                assert_eq!(in_view(&player_view(&s, PlayerId(1)), me), expected);
            }
        }
    }

    #[test]
    fn barbarians_take_the_strength_cut_of_the_hardest_ai_empire() {
        use AiDifficulty::{Easy, Normal, VeryEasy};
        // The second level is the human seat's, which never counts.
        for (levels, expected) in [
            ([VeryEasy, Normal, VeryEasy], VeryEasy),
            ([VeryEasy, Normal, Easy], Easy),
            ([Normal, VeryEasy, VeryEasy], Normal),
        ] {
            let mut setup = GameSetup::all_ai(930001);
            setup.players.truncate(3);
            for (p, level) in setup.players.iter_mut().zip(levels) {
                p.difficulty = level;
            }
            setup.players[1].is_human = true;
            let mut s = new_game(&setup);
            let cut = Handicap {
                yields: 0,
                strength: Handicap::of(expected).strength,
            };
            assert_eq!(of(&s, PlayerId::BARBARIAN), cut, "{levels:?}");
            let view = player_view(&s, PlayerId(1));
            assert_eq!(in_view(&view, PlayerId::BARBARIAN), cut, "{levels:?}");
            // Beating the empires doesn't change the barbarians.
            for p in &mut s.players {
                p.alive = p.is_human;
            }
            assert_eq!(of(&s, PlayerId::BARBARIAN), cut);
            // Humans alone face full strength.
            for p in &mut s.players {
                p.is_human = true;
            }
            assert_eq!(of(&s, PlayerId::BARBARIAN), Handicap::NONE);
        }
    }

    #[test]
    fn an_easier_ai_makes_less_and_its_breakdown_says_so() {
        let city = |level| {
            let s = with_seat(|p| p.difficulty = level);
            let c = s.cities_of(PlayerId(0)).next().unwrap();
            economy::city_yields(&s, c)
        };
        let normal = city(AiDifficulty::Normal);
        for level in [AiDifficulty::VeryEasy, AiDifficulty::Easy] {
            let y = city(level);
            let pct = Handicap::of(level).yields;
            let cut = economy::decadence_cut(normal.total, pct);
            assert!(cut.production > 0);
            assert_eq!(y.total, normal.total - cut, "{level:?}");
            assert_eq!(y.total.food, normal.total.food);
            assert!(y.sources.iter().any(|x| x.label == label(pct)));
        }
        assert!(!normal.sources.iter().any(|x| x.label.contains(" level (")));
    }

    #[test]
    fn a_cut_is_labelled_with_its_levels_name_on_screen() {
        for (level, name) in [
            (AiDifficulty::VeryEasy, "Very Easy"),
            (AiDifficulty::Easy, "Easy"),
        ] {
            let h = Handicap::of(level);
            for cut in [h.yields, h.strength] {
                assert_eq!(label(cut), format!("{name} level (\u{2212}{cut}%)"));
            }
        }
    }

    #[test]
    fn an_easier_ais_army_counts_its_weaker_units() {
        let me = PlayerId(0);
        let army = |level| {
            let s = with_seat(|p| p.difficulty = level);
            let parts = crate::army::breakdown(&s, me);
            let total = crate::scoring::army_strength(&s, me);
            assert_eq!(parts.iter().map(|c| c.value).sum::<i32>(), total);
            let c = &parts[0];
            let base = c.strength.max(c.ranged);
            assert_eq!(
                c.handicap,
                strength_change(Handicap::of(level).strength, base)
            );
            assert_eq!(c.combat_strength, base + c.promotion_bonus + c.handicap);
            total
        };
        assert!(army(AiDifficulty::VeryEasy) < army(AiDifficulty::Normal));
    }
}
