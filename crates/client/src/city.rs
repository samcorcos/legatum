//! What a tile yields the viewer (`app/src/resources.ts::tileYields`) and the compass direction between two tiles
//! (`app/src/empires.ts::bearing`).

use legatum_core::view::PlayerView;
use legatum_core::{Faction, Hex, Yields};

const COMPASS: [&str; 8] = ["E", "NE", "N", "NW", "W", "SW", "S", "SE"];

/// TS `bearing`: the 8-point compass direction from `from` to `to` on the pointy-top map.
pub fn bearing(from: Hex, to: Hex) -> &'static str {
    let x = |h: Hex| 3f64.sqrt() * (f64::from(h.q) + f64::from(h.r) / 2.0);
    let y = |h: Hex| 1.5 * f64::from(h.r);
    let angle = (y(from) - y(to)).atan2(x(to) - x(from));
    let sector = (angle / std::f64::consts::FRAC_PI_4).round() as i32;
    COMPASS[sector.rem_euclid(8) as usize]
}

/// The same with its improvement, built and not pillaged (TS `resources.ts::tileYields`).
pub fn tile_yields(view: &PlayerView, faction: Faction, at: Hex) -> Yields {
    land_yields(view, faction, at, true)
}

fn land_yields(view: &PlayerView, faction: Faction, at: Hex, improved: bool) -> Yields {
    use legatum_core::{improvements, resources};
    let Some(tile) = view.tile(at) else {
        return Yields::ZERO;
    };
    let Some(terrain) = tile.terrain.filter(|_| tile.landmark.is_none()) else {
        return Yields::ZERO;
    };
    let mut y = legatum_core::data::terrain_yields(faction, terrain);
    if tile.has_river() && terrain.is_land() && terrain.move_cost().is_some() {
        y.food += legatum_core::rivers::RIVER_TILE_FOOD;
    }
    if let Some(built) = tile.improvement.filter(|i| improved && !i.pillaged) {
        match tile
            .resource
            .filter(|r| improvements::kind_for(*r) == built.kind)
        {
            Some(r) => {
                y += resources::stats(r).bonus;
                if built.upgraded {
                    y += improvements::upgrade_yields(r);
                }
                if built.railways && improvements::production_bonus_tech(r).is_some() {
                    y.production += 1;
                }
            }
            None => y += improvements::terrain_base_yields(built.kind),
        }
    }
    nile_yields(view, faction, y)
}

/// TS `resources.ts::nileYields`: a tile's yields under the Nile (Egypt) or the Mit'a (Inca).
pub fn nile_yields(view: &PlayerView, faction: Faction, mut y: Yields) -> Yields {
    let rules = view.rule_experiments;
    if faction == Faction::Egypt && rules.egypt_nile() {
        y.food = y.food * rules.egypt_nile_food_percent() / 100;
        y.production = 0;
    } else if faction == Faction::Inca && rules.inca_mita() {
        y.production += y.production * legatum_core::data::INCA_MITA_PRODUCTION_PERCENT / 100;
        y.gold = 0;
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearings_follow_the_compass() {
        let o = Hex { q: 0, r: 0 };
        assert_eq!(bearing(o, Hex { q: 1, r: 0 }), "E");
        assert_eq!(bearing(o, Hex { q: -1, r: 0 }), "W");
        // Up the screen is north: r grows southward.
        assert_eq!(bearing(o, Hex { q: 1, r: -1 }), "NE");
        assert_eq!(bearing(o, Hex { q: 0, r: -1 }), "NW");
        assert_eq!(bearing(o, Hex { q: -1, r: 1 }), "SW");
        assert_eq!(bearing(o, Hex { q: 0, r: 1 }), "SE");
        assert_eq!(bearing(o, Hex { q: 1, r: -2 }), "N");
        assert_eq!(bearing(o, Hex { q: -1, r: 2 }), "S");
    }
}
