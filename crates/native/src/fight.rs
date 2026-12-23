//! The aimed attack's forecast on the native screens: the card and its "Why?" (`legatum_client::fight`, the words the
//! web phone's strip and sheet say), with each side's picture. The numbers are the engine's own forecasts: of this
//! attack, and at a city of the whole fight with the other attacks you ordered on it. A child module, so it reads the
//! session's state without widening it.

use super::ClientSession;
use crate::art::Picture;
use crate::online::ForecastAsk;
use legatum_client::diplomacy::{queued_war_teams, with_queued_wars};
use legatum_client::fight::{FightCard, alongside, fight_card, later_card};
use legatum_client::preview_route;
use legatum_core::forecast::{
    BattleForecast, CityAssaultForecast, PendingPromotion, project_wars_on_view,
};
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Hex, Order, TeamId, UnitId, UnitKind};
use legatum_render::pieces::art::{unit_art_slug, unit_icon};
use serde::Serialize;
use std::borrow::Cow;

/// The forecast as the strip, the Declare War page and "Why?" draw it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ForecastSummary {
    #[serde(flatten)]
    pub card: FightCard,
    pub you_picture: Option<Picture>,
    pub them_picture: Option<Picture>,
}

/// A unit's painting and glyph; barbarians (no faction) have the plain unit's.
fn picture(kind: UnitKind, faction: Option<Faction>) -> Picture {
    Picture {
        art: unit_art_slug(kind, faction).map(|slug| format!("units/{slug}-256.png")),
        icon: unit_icon(kind, faction),
    }
}

impl From<FightCard> for ForecastSummary {
    fn from(card: FightCard) -> Self {
        let side = |side: &Option<legatum_client::fight::Side>| {
            side.as_ref().map(|s| match s.unit {
                Some((kind, faction)) => picture(kind, faction),
                None => Picture {
                    art: None,
                    icon: "city".into(),
                },
            })
        };
        Self {
            you_picture: side(&card.you),
            them_picture: side(&card.them),
            card,
        }
    }
}

/// The teams a War declared on `team` this turn would open at once; none when it starts later or cannot be declared.
fn war_on(view: &PlayerView, team: TeamId) -> Vec<TeamId> {
    match legatum_client::diplomacy::war_declaration(view, team) {
        Ok(action) if action.effective_turn == view.turn => std::iter::once(team)
            .chain(
                action
                    .new_wars
                    .iter()
                    .filter(|w| w.enemy == view.team)
                    .map(|w| w.team),
            )
            .collect(),
        _ => Vec::new(),
    }
}

impl ClientSession {
    /// The view orders are planned in: a War declared this turn opens before anything moves, so its enemies can be
    /// aimed at, reached and forecast like any others (the web's `warView`).
    pub(super) fn planning_view(&self) -> Cow<'_, PlayerView> {
        with_queued_wars(&self.view, &self.plan.orders)
            .map_or(Cow::Borrowed(&self.view), Cow::Owned)
    }

    /// The teams at War with yours by the time an attack resolves, `war` declared with it.
    fn wars(&self, war: Option<TeamId>) -> Vec<TeamId> {
        let mut wars = queued_war_teams(&self.view, &self.plan.orders);
        for team in war.into_iter().flat_map(|t| war_on(&self.view, t)) {
            if !wars.contains(&team) {
                wars.push(team);
            }
        }
        wars.sort_unstable();
        wars
    }

    /// The view with `wars` in force.
    fn view_at(&self, wars: &[TeamId]) -> Cow<'_, PlayerView> {
        let mut view = Cow::Borrowed(&self.view);
        if !wars.is_empty() {
            project_wars_on_view(view.to_mut(), wars);
        }
        view
    }

    /// How many turns `unit`'s charge on `to` takes to arrive once War on `war` is declared (it opens their border);
    /// None when no route leads there.
    pub(super) fn turns_to_charge(&self, unit: UnitId, to: Hex, war: TeamId) -> Option<i32> {
        let view = self.view_at(&self.wars(Some(war)));
        let rest = legatum_client::marks::others(&self.plan.orders, unit);
        let route = preview_route(&view, &rest, unit, to);
        route.path.is_some().then_some(route.turns)
    }

    /// Online, the host has not answered for this attack yet: its button waits for the forecast.
    pub(super) fn working_out(
        &self,
        unit: UnitId,
        to: Hex,
        ranged: bool,
        war: Option<TeamId>,
    ) -> bool {
        self.online.as_ref().is_some_and(|r| {
            r.forecast_pending(&ForecastAsk {
                unit,
                target: to,
                ranged,
                wars: self.wars(war),
            })
        })
    }

    /// The forecast of `unit`'s attack on `to`, a shot or a charge, with this turn's orders counted: queued
    /// declarations and promotions, and your other attacks on the same city. `war`: a War the attack would declare.
    pub(super) fn fight(
        &self,
        unit: UnitId,
        to: Hex,
        ranged: bool,
        war: Option<TeamId>,
    ) -> Option<ForecastSummary> {
        let orders = &self.plan.orders;
        let wars = self.wars(war);
        let view = self.view_at(&wars);
        let others = alongside(&view, orders, unit, to);
        let u = self.own_unit(unit)?;
        if let Some(remote) = &self.online {
            // Online, the host forecasts this attack alone (an online seat holds no game).
            let f = remote.forecast(ForecastAsk {
                unit,
                target: to,
                ranged,
                wars,
            })?;
            return Some(fight_card(&view, u, to, &f, None, others.len()).into());
        }
        let promotions: Vec<PendingPromotion> = orders
            .iter()
            .filter_map(|o| match o {
                Order::PromoteUnit { unit, perk } => Some(PendingPromotion {
                    unit: *unit,
                    perk: *perk,
                }),
                _ => None,
            })
            .collect();
        let promotions = serde_json::to_string(&promotions).ok()?;
        let wars = serde_json::to_string(&wars).ok()?;
        let mode = if ranged { "Ranged" } else { "Melee" };
        let (me, promotions, wars) = (self.me, Some(promotions.as_str()), Some(wars.as_str()));
        let answer = self
            .with_game(|g| {
                g.forecast_json_with_promotions(me, unit.0, to.q, to.r, mode, promotions, wars)
            })
            .ok()?;
        let f = serde_json::from_str::<Option<BattleForecast>>(&answer).ok()??;
        // At a city the core pools every attack you ordered on it this turn.
        let assault = view.cities.iter().any(|c| c.pos == to).then(|| {
            let others = serde_json::to_string(&others).ok()?;
            let answer = self
                .with_game(|g| {
                    g.assault_json_with_promotions(
                        me, unit.0, to.q, to.r, mode, &others, promotions, wars,
                    )
                })
                .ok()?;
            serde_json::from_str::<Option<CityAssaultForecast>>(&answer).ok()?
        });
        let assault = assault.flatten();
        let left_out = if assault.is_some() { 0 } else { others.len() };
        Some(fight_card(&view, u, to, &f, assault.as_ref(), left_out).into())
    }

    /// The forecast of a previewed charge. One that arrives on a later turn claims no fight: its numbers would be
    /// this turn's, for a fight that is not this turn (#1551).
    pub(super) fn charge(&self, unit: UnitId, to: Hex, turns: i32) -> Option<ForecastSummary> {
        if turns > 1 {
            let u = self.own_unit(unit)?;
            return Some(later_card(&self.view, u, to, turns).into());
        }
        self.fight(unit, to, false, None)
    }
}
