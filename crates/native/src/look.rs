//! What a tap or a long press on the map shows of a place that is not the player's to order (`legatum_client::look`):
//! the tile card, a rival's or teammate's city, and another player's unit. A child module of the session, so it reads
//! its state without widening it.
//!
//! As on the web's phone (`app/src/map/MapCanvas.tsx`): a tap goes round what stands on the tile, yours first, and
//! opens the look of a city or a unit that is not yours; a tap on empty land only puts the selection down. A long
//! press opens the tile card, whatever is in hand, and with a unit in hand previews the move or attack a tap there
//! would, so the card can carry its forecast. A long press never gives an order and never asks about War.

use super::*;
use crate::art::{Picture, barbarian_picture, production_art, unit_picture};
use legatum_client::look::{
    self as client, CityLook, Occupant, TileLook, TilePicture, UnitLook, city_choice,
};

/// The look requests: `{"m": "look", "hex": {"q": 3, "r": 4}}`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
pub enum LookRequest {
    /// A long press on a tile: its card.
    Look {
        hex: Hex,
    },
    /// The rows of the tile card: yours is selected, anything else opens its look.
    LookCity {
        city: CityId,
    },
    LookUnit {
        unit: UnitId,
    },
    /// The city tray's Attack with the unit that was in hand: the first tap of the attack, so its forecast (or the
    /// Declare War prompt) comes before any order. Each of these names the city on screen.
    LookAttack {
        city: CityId,
    },
    /// The same with its shot, for a unit that can do both.
    LookShoot {
        city: CityId,
    },
    /// The city tray's Declare War…: the prompt, with no attack.
    LookWar {
        city: CityId,
    },
    /// The card's ×: a tile card takes the preview it made with it, and a unit in hand stays in hand.
    CloseLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LookAt {
    Tile(Hex),
    City(CityId),
    Unit(UnitId),
}

/// The open look, and the unit that was in hand when a rival city's was opened (the web's `attacker`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LookUi {
    at: Option<LookAt>,
    attacker: Option<UnitId>,
}

impl LookUi {
    /// Where a repeat tap on the tile goes on from.
    pub(super) fn entry(&self) -> Option<CycleEntry> {
        match self.at? {
            LookAt::Tile(_) => None,
            LookAt::City(c) => Some(CycleEntry::City(c)),
            LookAt::Unit(u) => Some(CycleEntry::Unit(u)),
        }
    }

    pub(super) fn city(&self) -> Option<CityId> {
        match self.at {
            Some(LookAt::City(c)) => Some(c),
            _ => None,
        }
    }

    /// The open card and the buttons on it (`Snapshot::place`).
    pub(super) fn place(&self, shown: &LookSnapshot) -> impl std::fmt::Debug + use<> {
        let buttons = shown.city.as_ref().map(|c| {
            (
                (c.look.attack.clone(), c.look.shoot.clone()),
                (c.look.declare_war, c.look.buy.as_ref().map(|b| b.queued)),
            )
        });
        (self.at, buttons)
    }

    /// A tap on the map puts the tile card away, then does what it always does.
    pub(super) fn close_tile(&mut self) {
        if matches!(self.at, Some(LookAt::Tile(_))) {
            self.at = None;
        }
    }
}

/// The open look: at most one of the three.
#[derive(Debug, Default, Serialize)]
pub struct LookSnapshot {
    pub tile: Option<TileCard>,
    pub city: Option<CityCard>,
    pub unit: Option<UnitCard>,
}

impl LookSnapshot {
    pub(crate) fn is_open(&self) -> bool {
        self.tile.is_some() || self.city.is_some() || self.unit.is_some()
    }
}

#[derive(Debug, Serialize)]
pub struct TileCard {
    #[serde(flatten)]
    pub look: TileLook,
    pub picture: Option<Picture>,
    /// The painting of each row of `here`: a unit's miniature, or the people whose portrait a city wears.
    pub rows: Vec<RowPicture>,
}

#[derive(Debug, Serialize)]
pub struct RowPicture {
    pub picture: Option<Picture>,
    pub faction: Option<Faction>,
}

#[derive(Debug, Serialize)]
pub struct CityCard {
    #[serde(flatten)]
    pub look: CityLook,
    pub rows: Vec<RowPicture>,
    /// The owner's colour round its portrait, "#rrggbb"; None for an empire not met.
    pub ink: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct UnitCard {
    #[serde(flatten)]
    pub look: UnitLook,
    pub picture: Picture,
}

fn owner_ink(view: &PlayerView, city: CityId) -> String {
    let owner = view.cities.iter().find(|c| c.id == city).map(|c| c.owner);
    let [r, g, b] = legatum_render::pieces::Seats::of(view)
        .ink(owner.unwrap_or(view.me))
        .rgb;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The painting that leads the tile card, under the app's `terrain/`.
fn tile_picture(picture: TilePicture) -> Picture {
    match picture {
        TilePicture::Resource(r) => {
            let slug = format!("{r:?}").to_lowercase();
            Picture {
                art: Some(format!("resources/{slug}-256.png")),
                // Never seen: every resource is painted, and its engraved glyph is retired (`NativeIcons.swift`).
                icon: "improvement-quarry".into(),
            }
        }
        // The web's own files, beside `terrain/` (`app/public/wonders`).
        TilePicture::Wonder(w) => Picture {
            art: Some(format!(
                "../wonders/{}-a-512.png",
                w.name().to_lowercase().replace('\'', "").replace(' ', "-")
            )),
            icon: "vp".into(),
        },
        TilePicture::Landmark(building) => {
            production_art(
                &ProductionItem::Building { building },
                0,
                Faction::Switzerland,
            )
            .picture
        }
    }
}

impl ClientSession {
    /// Answer a look request; false when `request` is not one.
    pub(super) fn look_call(&mut self, request: &str) -> Result<bool, String> {
        let Ok(request) = serde_json::from_str::<LookRequest>(request) else {
            return Ok(false);
        };
        // What covers the map is dealt with first; watching, the map is only looked at.
        if !self.moments.is_empty()
            || self.watching()
            || self.page.is_some()
            || self.economy.page.is_some()
            || self.picker.is_some()
            || self.air_aiming()
            || self.unit_orders.war_prompt_open()
        {
            return Ok(true);
        }
        self.notice = None;
        match request {
            LookRequest::CloseLook => {
                self.look = LookUi::default();
                self.tap = None;
            }
            LookRequest::Look { hex } => self.look_at_tile(hex),
            LookRequest::LookCity { city } => {
                self.open_entry(CycleEntry::City(city));
            }
            LookRequest::LookUnit { unit } => {
                self.open_entry(CycleEntry::Unit(unit));
            }
            // A tap that comes late, for a city no longer looked at, does nothing.
            LookRequest::LookAttack { city }
            | LookRequest::LookShoot { city }
            | LookRequest::LookWar { city }
                if self.look.city() != Some(city) => {}
            LookRequest::LookAttack { .. } => self.look_attack(false)?,
            LookRequest::LookShoot { .. } => self.look_attack(true)?,
            LookRequest::LookWar { .. } => {
                if let Some((city, choice)) = self.looked_city_choice()
                    && choice.asks()
                    && choice.war_open()
                {
                    self.ask_war(choice.team, city, None);
                }
            }
        }
        Ok(true)
    }

    fn look_at_tile(&mut self, hex: Hex) {
        if client::tile_look(&self.view, hex, false).is_none() {
            return;
        }
        // The move or attack a tap would preview, when it would: the same rules, asked with no tap waiting, so the
        // answer is never an order.
        let preview = self
            .selected_unit()
            .filter(|_| !self.adding_stops())
            .and_then(|u| {
                match map_tap(
                    &self.planning_view(),
                    &self.plan.orders,
                    Some(u),
                    None,
                    self.me,
                    TapMode::Normal,
                    hex,
                    false,
                ) {
                    MapTap::Preview { order } => Some(order),
                    _ => None,
                }
            });
        self.tap = preview;
        self.look.at = Some(LookAt::Tile(hex));
        self.look.attacker = None;
    }

    /// Open what a row or a tap chose: yours is selected, anything else looked at.
    fn open_entry(&mut self, entry: CycleEntry) {
        if self.open_look(entry) {
            return;
        }
        match entry {
            CycleEntry::Unit(u) if self.own_unit(u).is_some() => {
                self.select(Some(Selection::Unit(u)));
            }
            CycleEntry::City(c) if self.own_city(c) => self.select(Some(Selection::City(c))),
            _ => {}
        }
    }

    /// Look at a city or a unit that is not the player's; false (and nothing done) for the player's own and for what
    /// the view does not show. The army unit in hand is put down but kept as the one to attack a rival city with; a
    /// Settler, a Builder or a Scout is only passing by and stays in hand.
    pub(super) fn open_look(&mut self, entry: CycleEntry) -> bool {
        let view = &self.view;
        let at = match entry {
            CycleEntry::City(id) => view
                .cities
                .iter()
                .any(|c| c.id == id && c.owner != view.me)
                .then_some(LookAt::City(id)),
            CycleEntry::Unit(id) => view
                .units
                .iter()
                .any(|u| u.id == id && u.owner != view.me)
                .then_some(LookAt::Unit(id)),
        };
        let Some(at) = at else {
            return false;
        };
        let attacker = self
            .selected_unit()
            .filter(|u| u.military)
            .map(|u| u.id)
            .or(self.look.attacker.filter(|_| self.look.at == Some(at)))
            .filter(|_| matches!(at, LookAt::City(_)));
        let stays = self
            .selected_unit()
            .is_some_and(|u| !u.military || u.kind == legatum_core::UnitKind::Scout);
        if stays {
            self.tap = None;
        } else {
            self.select(None);
        }
        self.look = LookUi {
            at: Some(at),
            attacker,
        };
        true
    }

    /// The looked-at rival city's tile, and what can be done to it.
    fn looked_city_choice(&self) -> Option<(Hex, client::CityChoice)> {
        let id = self.look.city()?;
        let city = self.view.cities.iter().find(|c| c.id == id)?;
        let choice = city_choice(&self.view, &self.plan.orders, city, self.look.attacker)?;
        Some((city.pos, choice))
    }

    /// Attack the city with the unit that was in hand, as a first tap on it would.
    fn look_attack(&mut self, shoot: bool) -> Result<(), String> {
        let Some((city, choice)) = self.looked_city_choice() else {
            return Ok(());
        };
        let able = if shoot {
            choice.can_shoot
        } else {
            choice.can_attack
        };
        let Some(id) = choice.unit.filter(|_| able) else {
            return Ok(());
        };
        if shoot
            && let Some(unit) = self.own_unit(id)
            && let Some(at) = self.view.cities.iter().find(|c| c.pos == city)
            && let Some(why) = client::shot_refusal(&self.planning_view(), unit, at, choice.asks())
        {
            self.notice = Some(why);
            return Ok(());
        }
        self.select(Some(Selection::Unit(id)));
        self.tap = None;
        if !shoot {
            return self.tap(city);
        }
        if choice.asks() {
            self.ask_war(choice.team, city, Some(id));
            return Ok(());
        }
        self.tap = Some(TapOrder {
            unit: id,
            seat: self.me,
            turn: self.view.turn,
            mode: TapMode::Ranged,
            target: city,
        });
        Ok(())
    }

    /// The tile the open card is about.
    pub(super) fn looked_at(&self) -> Option<Hex> {
        match self.look.at? {
            LookAt::Tile(hex) => Some(hex),
            LookAt::Unit(id) => self.view.units.iter().find(|u| u.id == id).map(|u| u.pos),
            LookAt::City(id) => self.view.cities.iter().find(|c| c.id == id).map(|c| c.pos),
        }
    }

    /// The tile the open look rings on the map (a city wears the selection's ring; a unit in hand keeps its own).
    pub(super) fn look_ring(&self) -> Option<Hex> {
        let in_hand = self.selected.is_some();
        let shown = match self.look.at? {
            LookAt::Tile(_) => !in_hand,
            LookAt::Unit(_) => true,
            LookAt::City(_) => in_hand,
        };
        self.looked_at().filter(|_| shown)
    }

    pub(super) fn look_snapshot(&self) -> LookSnapshot {
        let view = &self.view;
        let figure = |kind, owner: PlayerId| {
            if owner.is_barbarian() {
                barbarian_picture(kind)
            } else {
                unit_picture(kind, client::met_faction(view, owner))
            }
        };
        let rows = |here: &[Occupant]| -> Vec<RowPicture> {
            here.iter()
                .map(|o| {
                    let unit = o.unit.and_then(|id| view.units.iter().find(|u| u.id == id));
                    let city = o
                        .city
                        .and_then(|id| view.cities.iter().find(|c| c.id == id));
                    RowPicture {
                        picture: unit.map(|u| figure(u.kind, u.owner)),
                        faction: city.and_then(|c| client::met_faction(view, c.owner)),
                    }
                })
                .collect()
        };
        let mut out = LookSnapshot::default();
        match self.look.at {
            Some(LookAt::Tile(hex)) => {
                out.tile = client::tile_look(view, hex, self.tap.is_some()).map(|mut look| {
                    let unit = self.selected_unit().map(|u| u.id);
                    if look.explored
                        && self.lens.resolve(view, unit) == legatum_client::lens::Lens::Air
                    {
                        let count = self
                            .lens
                            .coverage(view, unit, &self.plan.orders)
                            .into_iter()
                            .find(|&(at, _)| at == hex)
                            .map_or(0, |(_, n)| n);
                        look.about.push(client::LookLine {
                            text: match count {
                                0 => "None of your Fighters can reach this tile.".into(),
                                1 => "One of your Fighters can reach this tile.".into(),
                                _ => format!("{count} of your Fighters can reach this tile."),
                            },
                            tone: client::Tone::Plain,
                            icon: None,
                        });
                    }
                    TileCard {
                        picture: look.picture.map(tile_picture),
                        rows: rows(&look.here),
                        look,
                    }
                });
            }
            Some(LookAt::City(id)) => {
                out.city = client::city_look(view, &self.plan.orders, id, self.look.attacker).map(
                    |look| CityCard {
                        rows: rows(&look.garrison),
                        ink: look.owner.faction.map(|_| owner_ink(view, id)),
                        look,
                    },
                );
            }
            Some(LookAt::Unit(id)) => {
                let unit = view.units.iter().find(|u| u.id == id);
                out.unit = unit
                    .zip(client::unit_look(view, id))
                    .map(|(u, look)| UnitCard {
                        picture: figure(u.kind, u.owner),
                        look,
                    });
            }
            None => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_resource_and_natural_wonder_has_its_painting() {
        let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
        let resources = legatum_core::resources::Resource::ALL.map(TilePicture::Resource);
        let wonders = legatum_core::wonders::Wonder::ALL.map(TilePicture::Wonder);
        for picture in resources.into_iter().chain(wonders) {
            let art = tile_picture(picture).art.unwrap();
            // `terrain/` is filled from the assets (tools/release/app-dist.sh); `wonders/` is public as it is.
            let file = match art.strip_prefix("../") {
                Some(public) => app.join("public").join(public),
                None => app.join("src/assets").join(&art),
            };
            assert!(file.is_file(), "{art} is not painted");
        }
    }
}
