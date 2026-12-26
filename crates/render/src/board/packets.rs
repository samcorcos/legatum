//! What the host tells the board: rows from one seat's filtered view, never a save or an engine. Every one is checked
//! here, so the rest of the board can trust it.
use crate::geom;
use legatum_core::types::{Faction, ImprovementKind, PlayerId, Terrain, UnitKind};
use legatum_core::wonders::Wonder;
use serde::Deserialize;

/// The form of all the packets. Whoever changes what one of them holds raises it here and in mapSurface.ts together.
pub const FORMAT: u32 = 4;

/// A hex the seat has explored: its land, whether it is in sight now, and its river edges.
pub type Known = (Terrain, bool, u8);

/// The land, row by row. A hex the seat has not explored is null, and nothing else may tell of it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sight {
    /// The land comes before every other packet, and speaks for all of them. A packet that names no form is form 1.
    #[serde(default = "first")]
    pub format: u32,
    pub seat: PlayerId,
    pub size: [i32; 2],
    pub tiles: Vec<Option<Known>>,
    /// Explored natural wonders and which each is, in order.
    #[serde(default)]
    pub wonders: Vec<(u32, Wonder)>,
}

fn first() -> u32 {
    1
}

impl Sight {
    pub fn read(json: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Form {
            #[serde(default = "first")]
            format: u32,
        }
        // A newer page may send what this renderer cannot read at all, so its number is read alone first.
        if let Ok(Form { format }) = serde_json::from_str(json)
            && format != FORMAT
        {
            return Err(format!(
                "The page sends format {format} and this renderer reads format {FORMAT}: build both from one commit"
            ));
        }
        let sight: Self =
            serde_json::from_str(json).map_err(|e| format!("The land, in format {FORMAT}: {e}"))?;
        let [w, h] = sight.size;
        // The largest map the rules allow (core::validation), down to the tiny ones of history.
        let shaped = (1..=128).contains(&w) && (1..=128).contains(&h);
        if !shaped || (w * h) as usize != sight.tiles.len() {
            return Err("Invalid map size".into());
        }
        if sight.tiles.iter().flatten().any(|t| t.2 > 63) {
            return Err("Invalid river edges".into());
        }
        let ordered = sight.wonders.windows(2).all(|w| w[0].0 < w[1].0);
        if !ordered || sight.wonders.iter().any(|&(t, _)| sight.tile(t).is_none()) {
            return Err("Invalid wonders".into());
        }
        Ok(sight)
    }

    pub fn tile(&self, tile: u32) -> Option<Known> {
        self.tiles.get(tile as usize).copied().flatten()
    }

    /// The middle of the known land, and how far it reaches from there each way.
    pub fn middle(&self) -> [f32; 4] {
        let known = (0..self.tiles.len()).filter(|&i| self.tiles[i].is_some());
        let [x0, y0, x1, y1] = known
            .map(|i| geom::center(i as i32 % self.size[0], i as i32 / self.size[0]))
            .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, [x, y]| {
                [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]
            });
        if x0 > x1 {
            return [0.; 4];
        }
        [x0 + x1, y0 + y1, x1 - x0, y1 - y0].map(|v| 0.5 * v)
    }
}

/// One city, as `[tile, id, tier, era, faction, walls, approaches, burnt]`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct City {
    pub tile: u32,
    pub id: u32,
    pub tier: u8,
    pub era: u8,
    /// Null for an empire the seat has not met.
    pub faction: Option<Faction>,
    /// 0 none, 1 to 4 standing, 5 being built with none standing. The Walls of Constantinople: 6 to 8 the stage they are
    /// built to with no others standing, 9 standing, 10 to 12 the stage with ordinary Walls standing.
    pub walls: u8,
    /// Its six road edges.
    pub approaches: u8,
    /// How far it had burnt when last seen: 0 unhurt, 1 smoke alone, 2 to 4 one to three fires, as the page draws them.
    #[serde(default)]
    pub burnt: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Improvement {
    pub tile: u32,
    pub kind: ImprovementKind,
    pub upgraded: bool,
    pub pillaged: bool,
    #[serde(default)]
    pub occupied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum SiteKind {
    Camp,
    Ruin,
    /// The Royal Tomb as it is built, then whole.
    TombStage1,
    TombStage2,
    TombStage3,
    Tomb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Site {
    pub tile: u32,
    pub kind: SiteKind,
}

/// The siege gear beside a unit that has bought Siege, each a model of the pack `siege-gear`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gear {
    Ladders,
    SiegeTower,
    Catapult,
    Trebuchet,
    Bombard,
}

impl Gear {
    pub fn model(self) -> &'static str {
        match self {
            Self::Ladders => "ladders",
            Self::SiegeTower => "siege-tower",
            Self::Catapult => "catapult",
            Self::Trebuchet => "trebuchet",
            Self::Bombard => "bombard",
        }
    }
}

/// One unit of the seat's own view, with its people when the seat has met them and its owner's colour.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub kind: UnitKind,
    #[serde(default)]
    pub faction: Option<Faction>,
    pub color: [u8; 4],
    #[serde(default)]
    pub gear: Option<Gear>,
    /// A barbarian's.
    #[serde(default)]
    pub raider: bool,
}

/// Rows of one kind for one seat, each on a tile it knows, in order.
pub fn rows<T: serde::de::DeserializeOwned>(
    json: &str,
    sight: &Sight,
    tile: impl Fn(&T) -> u32,
) -> Result<Vec<T>, String> {
    let (seat, rows): (PlayerId, Vec<T>) = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if seat != sight.seat {
        return Err("Another seat's rows".into());
    }
    if rows.windows(2).any(|w| tile(&w[0]) >= tile(&w[1])) {
        return Err("Rows out of order".into());
    }
    if rows.iter().any(|r| sight.tile(tile(r)).is_none()) {
        return Err("A row on unexplored land".into());
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sight() -> Sight {
        Sight::read(r#"{"format":4,"seat":1,"size":[2,2],"tiles":[["Plains",true,0],null,["Hills",false,0],["Coast",true,0]]}"#)
            .unwrap()
    }

    #[test]
    fn land_is_read_and_checked() {
        let s = sight();
        assert_eq!(s.tile(0), Some((Terrain::Plains, true, 0)));
        assert_eq!((s.tile(1), s.tile(9)), (None, None));
        let red = r#"{"format":4,"seat":1,"size":[1,1],"tiles":[["Desert",false,0]],"wonders":[[0,"Uluru"]]}"#;
        assert_eq!(Sight::read(red).unwrap().wonders, [(0, Wonder::Uluru)]);
        let newer = r#"{"format":5,"seat":1,"size":[1,1],"tiles":["new"]}"#;
        let said = Sight::read(newer).unwrap_err();
        assert!(
            said.contains("format 5") && said.contains("format 4"),
            "{said}"
        );
        let odd = r#"{"format":4,"seat":1,"size":[1,1],"tiles":[null],"moon":3}"#;
        let said = Sight::read(odd).unwrap_err();
        assert!(said.contains("moon") && said.contains("format 4"), "{said}");
        for bad in [
            r#"{"format":4,"seat":1,"size":[2,2],"tiles":[null,null]}"#,
            r#"{"format":4,"seat":1,"size":[0,2],"tiles":[]}"#,
            r#"{"format":4,"seat":1,"size":[1,1],"tiles":[["Plains",true,64]]}"#,
            r#"{"format":4,"seat":1,"size":[1,1],"tiles":[null],"wonders":[[0,"Uluru"]]}"#,
            r#"{"format":4,"seat":1,"size":[1,1],"tiles":[["Plains",true,0]],"wonders":[[0,"Atlantis"]]}"#,
            r#"{"format":4,"seat":1,"size":[2,1],"tiles":[["Plains",true,0],["Coast",true,0]],"wonders":[[1,"Uluru"],[0,"Uluru"]]}"#,
        ] {
            assert!(Sight::read(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_lamp_hangs_over_known_land_whatever_size_the_map_is() {
        let known = |w: i32, h: i32| {
            let at = [(1, 1), (2, 1), (2, 3)];
            let mut tiles = vec![None; (w * h) as usize];
            for (c, r) in at {
                tiles[(r * w + c) as usize] = Some((Terrain::Plains, true, 0));
            }
            Sight {
                size: [w, h],
                tiles,
                ..sight()
            }
        };
        let [x, y, wide, high] = known(4, 4).middle();
        assert_eq!(known(40, 30).middle(), [x, y, wide, high]);
        let want = [2. * geom::ROW_H, 0.5 * geom::HEX_W, geom::ROW_H];
        let mut pairs = [y, wide, high].into_iter().zip(want);
        assert!(pairs.all(|(a, b)| (a - b).abs() < 1e-3));
        let none = Sight {
            tiles: vec![None; 4],
            ..sight()
        };
        assert_eq!(none.middle(), [0.; 4]);
    }

    #[test]
    fn rows_are_this_seats_in_order_and_on_known_land() {
        let read = |json: &str| rows(json, &sight(), |s: &Site| s.tile);
        assert!(read(r#"[1,[{"tile":0,"kind":"Camp"},{"tile":2,"kind":"Ruin"}]]"#).is_ok());
        for bad in [
            r#"[2,[{"tile":0,"kind":"Camp"}]]"#,
            r#"[1,[{"tile":1,"kind":"Camp"}]]"#,
            r#"[1,[{"tile":2,"kind":"Camp"},{"tile":0,"kind":"Camp"}]]"#,
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
