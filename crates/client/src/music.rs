//! Which music plays: a port of the choice in `app/src/feel/sound.ts` (`musicPool`, `nextTrack`, `musicForView`,
//! `setMusicForView`, `advanceMusic`). A view gives a choice (the title, or a people at Peace or at War in an era), the
//! choice gives a pool of tracks from the audio manifest (`app/public/audio/manifest.json`), and `next` says which of
//! them plays. The app only plays the file it is told and says when one ends; it brings the random number.
//!
//! The parity test `app/src/music.wasm.test.ts` drives this and the TypeScript player with the same steps.

use legatum_core::PlayerId;
use legatum_core::diplomacy::RelationState;
use legatum_core::view::PlayerView;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MusicMood {
    Title,
    Peace,
    War,
}

/// TS `MusicChoice`: what the music is for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicChoice {
    pub mood: MusicMood,
    /// Whose music ("Rome"); none on the title.
    #[serde(default)]
    pub people: Option<String>,
    /// The listener's era, 1-based.
    pub era: u8,
}

/// A music entry of the audio manifest (TS `SoundManifestEntry` with a mood).
#[derive(Clone, Debug, Deserialize)]
pub struct MusicTrack {
    pub file: String,
    #[serde(default)]
    pub events: Vec<String>,
    /// Peace or War (the title's track is a peace piece too).
    pub mood: MusicMood,
    /// Whose it is, its first people first; empty: every people's.
    #[serde(default)]
    pub peoples: Vec<String>,
    /// The first and last era it plays in; none: every era.
    #[serde(default)]
    pub eras: Option<(u8, u8)>,
}

/// What plays now (TS `choice` and `chosen`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playing {
    pub choice: MusicChoice,
    /// The track, none when the manifest has none for the choice.
    #[serde(default)]
    pub track: Option<String>,
}

/// The soundtrack for a player's view (TS `setMusicForView` with the view of one player at the screen): War music
/// while their team is at War with another living empire, their own people's, their era.
pub fn music_for_view(view: &PlayerView) -> MusicChoice {
    let mut rivals = view
        .players
        .iter()
        // Barbarians have units but are not an empire.
        .filter(|p| p.team != view.team && p.id != PlayerId::BARBARIAN && p.alive);
    let war = if view.diplomacy.legacy {
        rivals.next().is_some()
    } else {
        rivals.any(|p| {
            view.diplomacy
                .relations
                .iter()
                .any(|r| r.state == RelationState::War && r.between(p.team, view.team))
        })
    };
    let me = view.players.iter().find(|p| p.id == view.me);
    MusicChoice {
        mood: if war {
            MusicMood::War
        } else {
            MusicMood::Peace
        },
        people: me.map(|p| format!("{:?}", p.faction)),
        era: me.map_or(1, |p| p.era),
    }
}

/// The tracks a choice draws from, the people's own first (TS `musicPool`): the shelf turns with the era, but a
/// people's opening track stays all game.
pub fn music_pool(tracks: &[MusicTrack], choice: &MusicChoice) -> Vec<String> {
    let now = |t: &MusicTrack| {
        t.eras
            .is_none_or(|(first, last)| (first..=last).contains(&choice.era))
    };
    let of = |mood| tracks.iter().filter(move |t| t.mood == mood);
    let files = |list: Vec<&MusicTrack>| list.into_iter().map(|t| t.file.clone()).collect();
    match choice.mood {
        MusicMood::Title => files(
            tracks
                .iter()
                .filter(|t| t.events.iter().any(|e| e == "music:atlas"))
                .collect(),
        ),
        MusicMood::War => files(of(MusicMood::War).filter(|t| now(t)).collect()),
        MusicMood::Peace => {
            let place = |t: &MusicTrack| {
                let people = choice.people.as_ref()?;
                t.peoples.iter().position(|p| p == people)
            };
            let mut own: Vec<&MusicTrack> = of(MusicMood::Peace)
                .filter(|t| place(t).is_some())
                .collect();
            own.sort_by_key(|t| place(t));
            let shared = of(MusicMood::Peace).filter(|t| t.peoples.is_empty() && now(t));
            let own = own.into_iter().enumerate();
            files(
                own.filter(|(i, t)| *i == 0 || now(t))
                    .map(|(_, t)| t)
                    .chain(shared)
                    .collect(),
            )
        }
    }
}

/// Any track of the pool but the last one played (TS `nextTrack`); `random` is from 0 up to 1.
fn next_track(pool: Vec<String>, last: Option<&str>, random: f64) -> Option<String> {
    let mut rest = pool;
    if rest.len() > 1 {
        rest.retain(|f| Some(f.as_str()) != last);
    }
    let i = ((random * rest.len() as f64) as usize).min(rest.len().saturating_sub(1));
    (i < rest.len()).then(|| rest.swap_remove(i))
}

/// What plays next (TS `setMusicForView` with a choice, `advanceMusic` with none: the track ran out). The same people and
/// mood keep their track: a new era changes only what plays after it. A new people opens on its first track; War, and
/// Peace again, pick any of theirs.
pub fn next(
    tracks: &[MusicTrack],
    playing: Option<Playing>,
    choose: Option<MusicChoice>,
    random: f64,
) -> Option<Playing> {
    let Some(choice) = choose else {
        return playing.map(|now| Playing {
            track: next_track(
                music_pool(tracks, &now.choice),
                now.track.as_deref(),
                random,
            ),
            choice: now.choice,
        });
    };
    let pool = music_pool(tracks, &choice);
    let track = match playing.filter(|now| now.choice.people == choice.people) {
        Some(now) if now.choice.mood == choice.mood => now.track,
        Some(now) if now.choice.mood != MusicMood::Title && choice.mood != MusicMood::Title => {
            next_track(pool, now.track.as_deref(), random)
        }
        _ => pool.into_iter().next(),
    };
    Some(Playing { choice, track })
}

#[derive(Deserialize)]
struct Call {
    /// The manifest's music entries the app has files for.
    tracks: Vec<MusicTrack>,
    #[serde(default)]
    playing: Option<Playing>,
    /// The view (or the title) asks for this music; none: the track ran out, and the silence after it is over.
    #[serde(default)]
    choose: Option<MusicChoice>,
    random: f64,
}

/// `next` over JSON, for the app and the parity test:
/// `{"tracks":[…],"playing":null,"choose":{"mood":"title","era":1},"random":0.5}`.
pub fn music_call(request: &str) -> Result<String, String> {
    let call: Call = serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))?;
    let playing = next(&call.tracks, call.playing, call.choose, call.random);
    serde_json::to_string(&playing).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use MusicMood::{Peace, Title, War};

    /// The shipped manifest's music.
    fn shipped() -> Vec<MusicTrack> {
        let entries: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../app/public/audio/manifest.json")).unwrap();
        entries
            .into_iter()
            .filter(|e| e.get("mood").is_some())
            .map(|e| serde_json::from_value(e).unwrap())
            .collect()
    }

    fn choice(mood: MusicMood, people: &str, era: u8) -> MusicChoice {
        MusicChoice {
            mood,
            people: (!people.is_empty()).then(|| people.to_string()),
            era,
        }
    }

    fn choose(tracks: &[MusicTrack], playing: Option<Playing>, c: MusicChoice, r: f64) -> Playing {
        next(tracks, playing, Some(c), r).unwrap()
    }

    #[test]
    fn every_people_mood_and_era_has_music_and_every_file_ships() {
        let tracks = shipped();
        let audio = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public/audio");
        let mut heard = std::collections::BTreeSet::new();
        for faction in legatum_core::Faction::ALL {
            let people = format!("{faction:?}");
            for era in 1..=9 {
                for mood in [Peace, War] {
                    let pool = music_pool(&tracks, &choice(mood, &people, era));
                    assert!(pool.len() >= 2, "{people} {mood:?} {era}: {pool:?}");
                    heard.extend(pool);
                }
            }
        }
        heard.extend(music_pool(&tracks, &choice(Title, "", 1)));
        for file in &heard {
            assert!(audio.join(file).is_file(), "{file} is not in the build");
        }
        let all: std::collections::BTreeSet<String> =
            tracks.iter().map(|t| t.file.clone()).collect();
        assert_eq!(heard, all, "every track is heard somewhere");
    }

    #[test]
    fn the_shelf_turns_with_the_era_and_keeps_the_opening_track() {
        let tracks = shipped();
        let rome = |mood, era| music_pool(&tracks, &choice(mood, "Rome", era));
        assert_eq!(
            rome(Peace, 1),
            [
                "music/juno-protect-you.m4a",
                "music/atlas.m4a",
                "music/tale-of-warriors.m4a"
            ]
        );
        assert_eq!(
            rome(War, 3),
            ["music/war.m4a", "music/taiko-1.m4a", "music/taiko-2.m4a"]
        );
        assert_eq!(
            rome(War, 4),
            ["music/war.m4a", "music/battle.m4a", "music/sea-fight.m4a"]
        );
        let modern = rome(Peace, 8);
        assert_eq!(modern[0], "music/juno-protect-you.m4a");
        assert!(!modern.contains(&"music/tale-of-warriors.m4a".to_string()));
        assert!(modern.contains(&"music/new-dawn.m4a".to_string()));
    }

    #[test]
    fn a_new_view_with_nothing_changed_keeps_the_track_and_a_new_era_waits_for_its_end() {
        let tracks = shipped();
        let title = choose(&tracks, None, choice(Title, "", 1), 0.9);
        assert_eq!(title.track.as_deref(), Some("music/atlas.m4a"));
        let game = choose(&tracks, Some(title), choice(Peace, "Rome", 1), 0.9);
        assert_eq!(game.track.as_deref(), Some("music/juno-protect-you.m4a"));
        for r in [0.0, 0.5, 0.99] {
            let same = choose(&tracks, Some(game.clone()), choice(Peace, "Rome", 1), r);
            assert_eq!(same, game);
        }
        let later = choose(&tracks, Some(game.clone()), choice(Peace, "Rome", 4), 0.99);
        assert_eq!(later.track, game.track);
        let after = next(&tracks, Some(later), None, 0.99).unwrap();
        assert_eq!(
            after.track.as_deref(),
            Some("music/beware-the-ships-kobold.m4a")
        );
    }

    #[test]
    fn war_and_the_return_to_peace_pick_from_their_own_pools_and_the_last_track_never_repeats() {
        let tracks = shipped();
        let mut now = choose(&tracks, None, choice(Peace, "Sparta", 1), 0.0);
        for i in 0..200 {
            let r = f64::from(i * 37 % 100) / 100.0;
            let mood = if i % 3 == 0 { War } else { Peace };
            let last = now.track.clone();
            let turned = mood != now.choice.mood;
            now = choose(&tracks, Some(now), choice(mood, "Sparta", 2), r);
            assert_eq!(turned, now.track != last);
            assert!(music_pool(&tracks, &now.choice).contains(now.track.as_ref().unwrap()));
            let ended = next(&tracks, Some(now.clone()), None, r).unwrap();
            assert_ne!(ended.track, now.track);
        }
        // Leaving for the title, and a pool of one plays again.
        now = choose(&tracks, Some(now), choice(Title, "", 1), 0.7);
        let again = next(&tracks, Some(now.clone()), None, 0.7).unwrap();
        assert_eq!(again, now);
    }

    #[test]
    fn a_track_the_app_has_no_file_for_is_never_named() {
        let mut tracks = shipped();
        tracks.retain(|t| t.file != "music/juno-protect-you.m4a" && t.mood != War);
        let now = choose(&tracks, None, choice(Peace, "Rome", 1), 0.0);
        assert_eq!(now.track.as_deref(), Some("music/atlas.m4a"));
        let war = choose(&tracks, Some(now), choice(War, "Rome", 1), 0.0);
        assert_eq!(war.track, None);
        let ended = next(&tracks, Some(war.clone()), None, 0.0);
        assert_eq!(ended, Some(war));
    }

    #[test]
    fn the_json_call_answers_what_plays() {
        let ask = r#"{"tracks":[{"file":"a.m4a","events":["music:atlas"],"mood":"peace","eras":null}],
            "playing":null,"choose":{"mood":"title","era":1},"random":0.5}"#;
        assert_eq!(
            music_call(ask).unwrap(),
            r#"{"choice":{"mood":"title","people":null,"era":1},"track":"a.m4a"}"#
        );
        assert!(music_call("{}").is_err());
    }
}
