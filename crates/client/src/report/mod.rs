//! The turn report's lines: what the turn's events say to one player, in the web's words. Mirrors
//! `app/src/format.ts` (`formatEvents`, `contextFromViews`) line for line: text, category, weight, tone, place and
//! players, and the icon beside it. A line's expandable details and colour marks are the web's own and are not ported.
//!
//! An empire the player has not met is "an unknown empire" in every line, and a move the player saw only part of
//! arrives with that end missing (`VisibleEvent`), so a line says no more than the web's.
//!
//! The parity test `app/src/report.wasm.test.ts` checks every event type against the TypeScript.

mod battle;
mod event;
mod icon;
mod names;
mod reasons;

use crate::diplomacy::plural_people;
use battle::{Battle, Target};
use legatum_core::event_visibility::{SpatialEvent, VisibleEvent};
use legatum_core::rules::movement::MOVE_STOPPED_PREFIX;
use legatum_core::view::PlayerView;
use legatum_core::{CityId, Event, Faction, Hex, PlayerId, TeamId, UnitId, UnitKind};
pub use names::{UNKNOWN_EMPIRE, age_name, cap, with_the};
use serde::Serialize;

/// TS `EventCategory`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Losses,
    Attack,
    Combat,
    Cities,
    Movement,
    Science,
    Victory,
    Economy,
    Orders,
    Diplomacy,
    Discoveries,
}

/// From the player's side (TS `Tone`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Good,
    Bad,
    Neutral,
}

/// TS `ReportLine`, the parts a report row needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReportLine {
    pub category: Category,
    pub text: String,
    /// Where it happened, for "Show on map".
    pub at: Option<Hex>,
    /// The players it concerns; none for news to everyone.
    pub players: Vec<PlayerId>,
    /// 0 routine, 1 notable, 2 major.
    pub weight: u8,
    pub tone: Tone,
    /// The icon beside it, by its web name (`icon.rs`).
    pub icon: String,
    /// The event it tells, by its place in the turn's events; none for a city's "was attacked" line.
    #[serde(skip)]
    pub event: Option<usize>,
    /// It shows a health change or opens with a player's own name (TS `hp`, `literalPrefix`), so a phone row never cuts it.
    #[serde(skip)]
    whole: bool,
}

fn raw_line(category: Category, text: String) -> ReportLine {
    ReportLine {
        category,
        text,
        at: None,
        players: Vec::new(),
        weight: 0,
        tone: Tone::Neutral,
        icon: icon::category_icon(category).into(),
        event: None,
        whole: false,
    }
}

fn line(category: Category, text: impl Into<String>) -> ReportLine {
    let mut text = text.into();
    // A line that opens with an empire's name starts with a capital: "The Celts", "An unknown empire".
    if text.starts_with(names::UNKNOWN_EMPIRE)
        || text.strip_prefix("the ").is_some_and(plural_people)
    {
        text = names::cap(&text);
    }
    raw_line(category, text)
}

/// Same as `line`, but preserves a player-authored literal prefix (e.g. a veteran unit name) as
/// written without applying empire capitalization (TS `format.ts` `opts.literalPrefix`).
fn literal_line(category: Category, text: impl Into<String>) -> ReportLine {
    raw_line(category, text.into())
}

impl ReportLine {
    /// A phone row's one sentence, and the rest of a long line, which opens under it (TS `turnRows.ts::short`).
    /// "Needs orders." alone is not worth a tap to open, so it is dropped.
    pub fn short(&self) -> (&str, Option<&str>) {
        let length = |s: &str| s.encode_utf16().count();
        if self.whole || length(&self.text) <= 72 {
            return (&self.text, None);
        }
        match self.text.split_once(". ") {
            Some((first, rest)) if length(first) <= 90 => {
                let rest = Some(rest).filter(|r| *r != "Needs orders.");
                (&self.text[..first.len() + 1], rest)
            }
            _ => (&self.text, None),
        }
    }

    fn at(mut self, at: impl Into<Option<Hex>>) -> Self {
        self.at = at.into();
        self
    }
    fn players(mut self, players: impl Into<Vec<PlayerId>>) -> Self {
        self.players = players.into();
        self
    }
    fn weight(mut self, weight: u8) -> Self {
        self.weight = weight;
        self
    }
    fn whole(mut self, whole: bool) -> Self {
        self.whole = whole;
        self
    }
    fn icon(mut self, icon: &str) -> Self {
        self.icon = icon.into();
        self
    }
    fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// A unit's step, with an end the player did not see missing.
struct Step {
    unit: UnitId,
    owner: PlayerId,
    from: Option<Hex>,
    to: Option<Hex>,
}

/// A step that did not happen, with a tile the player did not see missing.
struct Block<'a> {
    unit: UnitId,
    owner: PlayerId,
    at: Option<Hex>,
    toward: Option<Hex>,
    reason: &'a str,
}

fn step(e: &VisibleEvent) -> Option<Step> {
    match *e {
        VisibleEvent::Complete(Event::UnitMoved {
            unit,
            owner,
            from,
            to,
        }) => Some(Step {
            unit,
            owner,
            from: Some(from),
            to: Some(to),
        }),
        VisibleEvent::Spatial(SpatialEvent::UnitMoved {
            unit,
            owner,
            from,
            to,
        }) => Some(Step {
            unit,
            owner,
            from,
            to,
        }),
        _ => None,
    }
}

fn block(e: &VisibleEvent) -> Option<Block<'_>> {
    match e {
        VisibleEvent::Complete(Event::MoveBlocked {
            unit,
            owner,
            at,
            toward,
            reason,
        }) => Some(Block {
            unit: *unit,
            owner: *owner,
            at: Some(*at),
            toward: Some(*toward),
            reason,
        }),
        VisibleEvent::Spatial(SpatialEvent::MoveBlocked {
            unit,
            owner,
            at,
            toward,
            reason,
        }) => Some(Block {
            unit: *unit,
            owner: *owner,
            at: *at,
            toward: *toward,
            reason,
        }),
        _ => None,
    }
}

/// What the lines read (TS `ReportContext`): the views before and after the turn, and its events.
struct Ctx<'a> {
    before: Option<&'a PlayerView>,
    after: &'a PlayerView,
    events: &'a [VisibleEvent],
    battles: Vec<Battle<'a>>,
    /// True when formatting for a spectator (`observer_view` / `observer_view_for`, explicit
    /// `format_events_watching(..., true)`, or an unseated view whose `me` is not in `players`).
    watching: bool,
}

impl<'a> Ctx<'a> {
    /// The turn's events seen whole.
    fn complete(&self) -> impl Iterator<Item = &'a Event> {
        self.events.iter().filter_map(|e| match e {
            VisibleEvent::Complete(e) => Some(e),
            VisibleEvent::Spatial(_) => None,
        })
    }

    /// The views, the later first.
    fn views(&self) -> impl Iterator<Item = &'a PlayerView> {
        std::iter::once(self.after).chain(self.before)
    }

    /// The seated viewer's player id, or `None` when watching as a spectator.
    fn me(&self) -> Option<PlayerId> {
        (!self.watching).then_some(self.after.me)
    }

    fn is_me(&self, p: PlayerId) -> bool {
        self.me() == Some(p)
    }

    /// The seated viewer's team id, or `None` when watching as a spectator.
    fn own_team(&self) -> Option<TeamId> {
        (!self.watching).then_some(self.after.team)
    }

    fn is_own_team(&self, team: TeamId) -> bool {
        self.own_team() == Some(team)
    }

    fn team_players(&self, team: TeamId) -> Vec<PlayerId> {
        self.after
            .players
            .iter()
            .filter(|p| p.team == team)
            .map(|p| p.id)
            .collect()
    }

    /// The player or a teammate (always false while watching).
    fn mine(&self, p: PlayerId) -> bool {
        self.is_me(p)
            || self.own_team().is_some_and(|team| {
                self.after
                    .players
                    .iter()
                    .any(|q| q.id == p && q.team == team)
            })
    }

    /// Good (or bad) news when it is the player's side's, neutral otherwise.
    fn tone_for(&self, p: PlayerId, good: bool) -> Tone {
        match (self.mine(p), good) {
            (true, true) => Tone::Good,
            (true, false) => Tone::Bad,
            (false, _) => Tone::Neutral,
        }
    }

    /// The faction a name may show: none for an empire not met.
    fn faction(&self, p: PlayerId) -> Option<Faction> {
        self.after
            .players
            .iter()
            .find(|q| q.id == p && !crate::diplomacy::unmet_team(self.after, q.team))
            .map(|q| q.faction)
    }

    /// Whether the seat has met no empire of this people, though one plays.
    fn unmet_faction(&self, faction: Faction) -> bool {
        let mut theirs = self
            .after
            .players
            .iter()
            .filter(|q| q.faction == faction)
            .peekable();
        theirs.peek().is_some() && theirs.all(|q| crate::diplomacy::unmet_team(self.after, q.team))
    }

    fn unit_kind(&self, id: UnitId) -> Option<UnitKind> {
        self.views().find_map(|v| kind_in(v, id))
    }

    fn unit_kind_before(&self, id: UnitId) -> Option<UnitKind> {
        self.before.and_then(|v| kind_in(v, id))
    }

    fn unit_hp_before(&self, id: UnitId) -> Option<i32> {
        self.before?.units.iter().find(|u| u.id == id).map(|u| u.hp)
    }

    fn unit_pos(&self, id: UnitId) -> Option<Hex> {
        self.views()
            .find_map(|v| v.units.iter().find(|u| u.id == id))
            .map(|u| u.pos)
    }

    fn city(&self, id: CityId) -> String {
        self.views()
            .find_map(|v| v.cities.iter().find(|c| c.id == id))
            .map_or_else(|| "a city".into(), |c| c.name.clone())
    }

    fn city_pos(&self, id: CityId) -> Option<Hex> {
        self.views()
            .find_map(|v| v.cities.iter().find(|c| c.id == id))
            .map(|c| c.pos)
    }

    fn city_hp_before(&self, id: CityId) -> Option<i32> {
        self.before?
            .cities
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.hp)
    }

    fn city_walls_before(&self, id: CityId) -> Option<i32> {
        self.before?
            .cities
            .iter()
            .find(|c| c.id == id && c.visible)
            .map(|c| c.walls_hp)
    }

    /// The player's own city on this tile: a move into it was support.
    fn own_city_at(&self, h: Hex) -> Option<&'a str> {
        let me = self.me()?;
        self.after
            .cities
            .iter()
            .find(|c| c.owner == me && c.pos == h)
            .map(|c| c.name.as_str())
    }

    fn camp_at(&self, h: Hex) -> bool {
        self.views()
            .any(|v| v.barbarian_camps.iter().any(|c| c.pos == h))
    }

    /// Whether the player's team had or has an Alliance with `team`.
    fn allied(&self, team: TeamId) -> bool {
        let Some(own) = self.own_team() else {
            return false;
        };
        self.views().any(|v| {
            v.diplomacy.relations.iter().any(|r| {
                r.state == legatum_core::diplomacy::RelationState::Alliance && r.between(own, team)
            })
        })
    }

    fn captured(&self, city: CityId) -> bool {
        self.complete()
            .any(|e| matches!(e, Event::CityCaptured { city: c, .. } if *c == city))
    }
}

fn kind_in(view: &PlayerView, id: UnitId) -> Option<UnitKind> {
    view.aircraft
        .iter()
        .find(|a| a.id == id)
        .map(|a| a.kind)
        .or_else(|| view.units.iter().find(|u| u.id == id).map(|u| u.kind))
}

/// TS `formatEvents`: the turn's lines, in the order it happened, own cities attacked first. `before` is the
/// player's view as the turn was planned, when there is one; `after` the view now.
///
/// Real observer views (`observer_view` / `observer_view_for`, where `after.observer` is true) and
/// unseated views automatically enable watching mode (`format_events_watching`).
pub fn format_events(
    before: Option<&PlayerView>,
    after: &PlayerView,
    events: &[VisibleEvent],
) -> Vec<ReportLine> {
    format_events_watching(before, after, events, after.observer)
}

/// Same as [`format_events`], with explicit `watching` intent.
/// When `watching` is true (or `after.observer` is true, or `after.me` is not a seat in
/// `after.players`), seated-viewer identity is suppressed so player-relative lines (including
/// `WonderRaceLost` refunds) name every empire — including the anchor seat — instead of `"You"`,
/// and every line has [`Tone::Neutral`]. Full TS `watcherLine` rewrites for inherently
/// second-person lines such as `SupplyShortage` are not ported here yet.
pub fn format_events_watching(
    before: Option<&PlayerView>,
    after: &PlayerView,
    events: &[VisibleEvent],
    watching: bool,
) -> Vec<ReportLine> {
    let seated = after.players.iter().any(|p| p.id == after.me);
    let watching = watching || after.observer || !seated;
    let ctx = Ctx {
        before,
        after,
        events,
        battles: battle::battles(events),
        watching,
    };
    let mut out = battle::siege_lines(&ctx);
    let assaults = battle::combined_assaults(&ctx);
    let volleys = battle::ranged_volleys(&ctx);
    // Each moving unit's line and its steps so far: a march is one line.
    let mut moved: Vec<(UnitId, usize, usize)> = Vec::new();
    for (i, e) in events.iter().enumerate() {
        if folded(&ctx, e, &assaults, &volleys) {
            continue;
        }
        let l = if let Some(b) = ctx.battles.iter().find(|b| b.i == i) {
            let target = b.target();
            let by_unit = b.attacker.unit().is_some();
            if let Some(g) = battle::group(&volleys, target).filter(|_| by_unit && b.ranged) {
                (g[0].i == i).then(|| battle::volley_line(&ctx, g))
            } else if let Some(g) =
                battle::group(&assaults, target).filter(|_| by_unit && !b.ranged && !b.meeting)
            {
                // A captured city's line is its capture.
                let taken = matches!(target, Target::City(c) if ctx.captured(c));
                (g[0].i == i && !taken).then(|| battle::assault_line(&ctx, g))
            } else {
                let l = battle::battle_line(&ctx, b);
                Some(l.icon(if b.ranged {
                    "unit-archer"
                } else {
                    "unit-spearman"
                }))
            }
        } else if let Some(s) = step(e) {
            let known = moved.iter().position(|(unit, ..)| *unit == s.unit);
            match (s.from.and(s.to), known) {
                (Some(_), Some(k)) => {
                    let (_, at, steps) = &mut moved[k];
                    *steps += 1;
                    let first = out[*at].event;
                    out[*at] = event::step_line(&ctx, &s, *steps);
                    out[*at].event = first;
                    None
                }
                (whole, known) => {
                    if whole.is_some() {
                        moved.push((s.unit, out.len(), 1));
                    } else if let Some(k) = known {
                        moved.remove(k);
                    }
                    Some(event::step_line(&ctx, &s, 1))
                }
            }
        } else if let Some(b) = block(e) {
            Some(event::blocked_line(&ctx, &b))
        } else if let VisibleEvent::Complete(e) = e {
            event::event_line(&ctx, i, e).map(|l| match icon::event_icon(&ctx, e) {
                Some(icon) => ReportLine { icon, ..l },
                None => l,
            })
        } else {
            None
        };
        out.extend(l.map(|l| ReportLine {
            event: Some(i),
            tone: if watching { Tone::Neutral } else { l.tone },
            ..l
        }));
    }
    out
}

/// Events another line of the same turn already tells.
fn folded(
    ctx: &Ctx,
    e: &VisibleEvent,
    assaults: &[(Target, Vec<Battle>)],
    volleys: &[(Target, Vec<Battle>)],
) -> bool {
    if let Some(b) = block(e) {
        // A support order that stood by a second quiet turn has one line, its stop.
        return b.toward.is_some_and(|h| ctx.own_city_at(h).is_some())
            && !b.reason.starts_with(MOVE_STOPPED_PREFIX)
            && ctx
                .events
                .iter()
                .filter_map(block)
                .any(|x| x.unit == b.unit && x.reason.starts_with(MOVE_STOPPED_PREFIX));
    }
    let VisibleEvent::Complete(e) = e else {
        return false;
    };
    match e {
        // The tomb's goal line says it stands.
        Event::TombRaised { player, .. } => ctx.complete().any(|x| {
            matches!(x, Event::FactionGoalCompleted { faction: Faction::Egypt, player: p, .. } if p == player)
        }),
        // A held goal that changes hands is one line, from the new holder's gain; Sakoku's end tells its own loss.
        Event::FactionGoalLost {
            player, faction, ..
        } => {
            let handed = matches!(
                faction,
                Faction::Mongols | Faction::India | Faction::Rome | Faction::Egypt
            );
            ctx.complete().any(|x| match x {
                Event::FactionGoalCompleted { faction: f, .. } => handed && f == faction,
                Event::SakokuReopened { player: p, .. } => p == player,
                _ => false,
            })
        }
        // The Age line tells who entered the era first.
        Event::EraEntered {
            era, first: true, ..
        } => ctx
            .complete()
            .any(|x| matches!(x, Event::AgeBegan { era: a, .. } if a == era)),
        // When bombardment destroys a city, its destruction carries the loss.
        Event::CityBombarded { city, .. } => ctx
            .complete()
            .any(|x| matches!(x, Event::CityRazed { bombed: true, city: c, .. } if c == city)),
        Event::UnitDestroyed {
            unit,
            owner,
            at,
            unit_name,
            ..
        } => {
            let key = Target::Unit(*unit);
            if battle::group(assaults, key).is_some()
                || battle::group(volleys, key)
                    .is_some_and(|g| g.iter().any(|b| b.defender_hp_after <= 0))
            {
                return true;
            }
            // The garrison of a city a combined assault took.
            if unit_name.is_none()
                && ctx.complete().any(|x| {
                    matches!(x, Event::CityCaptured { city, from, .. }
                        if from == owner
                            && ctx.city_pos(*city) == Some(*at)
                            && battle::group(assaults, Target::City(*city)).is_some())
                })
            {
                return true;
            }
            ctx.battles.iter().any(|b| {
                let attacked = b.attacker.unit() == Some(*unit);
                let defended = b.defender_unit().is_some_and(|(u, _)| u == *unit);
                // An aircraft shot down in an interception: that line says so.
                (!b.ranged && b.air_strike && (attacked || defended))
                    // The player's unit lost in a battle seen: the battle's line. A named veteran keeps its own.
                    || (ctx.mine(*owner)
                        && unit_name.is_none()
                        && ((defended && b.defender_hp_after <= 0)
                            || (attacked && b.attacker_hp_after <= 0)))
            })
        }
        _ => false,
    }
}

/// The supply tip's words (`crate::supply`).
pub use names::{plural_unit, thousands, with_article};

/// TS `wonderRace.ts::wonderLostRefund`: what a lost wonder race gave back, none when nothing had been put into it.
/// `faction` is the city owner's: Egypt builds with Food.
pub fn wonder_lost_refund(
    production: i32,
    gold: i32,
    city: &str,
    faction: Option<Faction>,
) -> Option<String> {
    wonder_lost_refund_for(production, gold, city, faction, None)
}

/// Same as `wonder_lost_refund`, naming `recipient` (capitalized, e.g. `"The Mongols"`) instead of
/// `"You"`: a teammate's city, or any city in a watcher's view (TS `wonderRace.ts::wonderLostRefund`).
pub(crate) fn wonder_lost_refund_for(
    production: i32,
    gold: i32,
    city: &str,
    faction: Option<Faction>,
    recipient: Option<&str>,
) -> Option<String> {
    if production <= 0 {
        return None;
    }
    let spent = format!(
        "{} {} {city} had put into it",
        thousands(production),
        crate::city::cost_yield(faction)
    );
    Some(if gold > 0 {
        let who = recipient.map_or_else(|| "You".into(), names::cap);
        format!("{who} got {} Gold back, half the {spent}.", thousands(gold))
    } else {
        format!("The {spent} is lost.")
    })
}
