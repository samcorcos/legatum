//! The wonders empires build, and the Yam Relay Station. Each is one solid model about the middle of its hex, in a pack of its
//! own, so only those somebody has built are loaded. One that is being built stands as one of two building sites. The hex
//! lies level under it, and a road goes round it by the back.
//!
//! Everyone is told where a finished one stands, also on land he has not explored. There it stands on a plain plot of its
//! own, the same on every hex, which tells nothing of the land under it.
use super::packets::Sight;
use legatum_core::landmarks::is_landmark;
use legatum_core::types::{BuildingKind, PlayerId};
use serde::Deserialize;

/// Those whose building site is one of steel and concrete. The others share an older one.
const MODERN: [BuildingKind; 4] = [
    BuildingKind::HighlandParkFordPlant,
    BuildingKind::BletchleyPark,
    BuildingKind::KennedySpaceCenter,
    BuildingKind::Fab18,
];

/// Its place among the natural wonders in the ground's list of hexes: `BUILT` in ground.wgsl.
pub const GROUND: u8 = 15;

/// What one on a plain plot has in the place of fires: `PLOT` in models.wgsl. The plot fades into the fog of war, and what
/// is built on it stands whole.
pub const PLOT: u16 = 8;

/// What one with water has there where the seat knows the land: `BASIN` in models.wgsl. Its second row is 1 while the
/// water stirs.
pub const WATER: u16 = 14;

/// Frames a second the water asks of the page's slow clock: the sea's own.
pub const RATE: u8 = 8;

/// Whether that water can be seen to move where a map unit is so many device pixels.
pub fn stirs(pixels: f32) -> bool {
    pixels > 0.6
}

/// One of them, as `[tile, building]`, or `[tile, building, stage]` while it is being built: 1 to 3, as
/// `constructionStage` in the page counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Landmark(pub u32, pub BuildingKind, #[serde(default)] pub u8);

impl Landmark {
    /// The folder of its pack. All that are being built share one.
    pub fn pack(&self) -> String {
        match self.2 {
            0 => format!("landmark-{:?}", self.1).to_lowercase(),
            _ => "landmark-site".into(),
        }
    }

    /// Whether it has water that stirs: `WATER` in landmark_water.py. One that is being built has none.
    pub fn wet(&self) -> bool {
        use BuildingKind::*;
        let kinds = [
            MaribDam,
            GrandCanal,
            SuezCanal,
            VenetianArsenal,
            BletchleyPark,
            GreatLibrary,
            KennedySpaceCenter,
        ];
        self.2 == 0 && kinds.contains(&self.1)
    }

    /// Its model there: on land the seat knows, or on a plain plot.
    pub fn model(&self, known: bool) -> String {
        let on = if known { "land" } else { "plot" };
        match (self.2, MODERN.contains(&self.1)) {
            (0, _) => on.into(),
            (stage, true) => format!("modern-{stage}-{on}"),
            (stage, false) => format!("early-{stage}-{on}"),
        }
    }
}

/// Those one seat is told of, in order.
pub fn read(json: &str, sight: &Sight) -> Result<Vec<Landmark>, String> {
    let (seat, rows): (PlayerId, Vec<Landmark>) =
        serde_json::from_str(json).map_err(|e| e.to_string())?;
    if seat != sight.seat {
        return Err("Another seat's rows".into());
    }
    let on = |l: &Landmark| (l.0 as usize) < sight.tiles.len();
    if !rows.iter().all(|l| on(l) && is_landmark(l.1) && l.2 < 4)
        || !rows.windows(2).all(|w| w[0].0 < w[1].0)
    {
        return Err("Wrong rows".into());
    }
    Ok(rows)
}

/// Where a piece stands on one, from its hex's middle, and how high over the ground.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Place(pub [f32; 2], pub f32);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::pack::Pack;

    #[test]
    fn a_landmark_may_stand_on_land_nobody_has_explored() {
        let sight =
            r#"{"format":5,"seat":1,"size":[2,1],"tiles":[["Plains",true,0],null],"wonders":[]}"#;
        let sight = Sight::read(sight).unwrap();
        let read = |json| read(json, &sight);
        let two = read(r#"[1,[[0,"MaribDam"],[1,"GrandCanal"]]]"#).unwrap();
        assert_eq!(two[1], Landmark(1, BuildingKind::GrandCanal, 0));
        for wrong in [
            r#"[2,[[0,"MaribDam"]]]"#,
            r#"[1,[[2,"MaribDam"]]]"#,
            r#"[1,[[1,"MaribDam"],[0,"GrandCanal"]]]"#,
            r#"[1,[[0,"Atlantis"]]]"#,
            r#"[1,[[0,"Granary"]]]"#,
            r#"[1,[[0,"MaribDam",4]]]"#,
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        assert_eq!(two[0].pack(), "landmark-maribdam");
        assert_eq!(two[0].model(false), "plot");
        let begun = read(r#"[1,[[0,"MaribDam",1],[1,"Fab18",3]]]"#).unwrap();
        assert_eq!(begun[1].pack(), "landmark-site");
        assert_eq!(begun[0].model(true), "early-1-land");
        assert_eq!(begun[1].model(false), "modern-3-plot");
        assert!(two[0].wet() && !begun[0].wet());
    }

    /// The shader moves what is marked, water by the first byte and boats by the last, so what must hold still must have no mark.
    #[test]
    fn only_the_wonders_with_water_are_marked_and_never_their_plots() {
        for kind in [
            BuildingKind::MaribDam,
            BuildingKind::GreatLibrary,
            BuildingKind::GrandCanal,
            BuildingKind::VenetianArsenal,
            BuildingKind::BletchleyPark,
            BuildingKind::Fab18,
            BuildingKind::SuezCanal,
            BuildingKind::HighlandParkFordPlant,
            BuildingKind::KennedySpaceCenter,
            BuildingKind::YamRelayStation,
        ] {
            let mark = Landmark(0, kind, 0);
            let pack = Pack::named(&mark.pack(), &crate::board::pack::files(&mark.pack())).unwrap();
            for (name, model) in &pack.models {
                for level in &model.levels {
                    let corners =
                        &pack.corners[level.corners.start as usize..][..level.corners.len()];
                    let marks: std::collections::BTreeSet<_> =
                        corners.iter().map(|c| c.extra[0]).collect();
                    let wet = marks.iter().any(|&m| m > 0);
                    let rides = corners.iter().any(|c| c.extra[3] > 0) && pack.round.is_some();
                    use BuildingKind::*;
                    let boats = matches!(kind, GrandCanal | VenetianArsenal) && name == "land";
                    assert_eq!(rides, boats, "{kind:?} {name}");
                    assert_eq!(wet, mark.wet() && name == "land", "{kind:?} {name}");
                    // A mark that changed inside a triangle would turn the water round.
                    let own =
                        &pack.indices[level.indices.start as usize..level.indices.end as usize];
                    let whole = own.as_chunks::<3>().0.iter().all(|t| {
                        let [a, b, c] = t.map(|i| corners[usize::from(i)].extra[0]);
                        a == b && b == c
                    });
                    assert!(whole, "{kind:?} {name}");
                }
            }
        }
    }
}
