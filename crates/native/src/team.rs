//! Your team and your Age cards on the native screens (`plans/native-client.md` Phase 2b, #2556): giving Gold to a
//! teammate, and paying an Age card after its score check, a Triumph's veterans chosen one by one.
//!
//! A child module of `session` (declared there with `#[path]`), like `economy.rs`: its requests are their own enum
//! (`TeamRequest`), tried before the session's, and its part of the snapshot is `Snapshot::team`. The rules are the
//! core's and their words `legatum_client::age_cards` and `legatum_client::diplomacy`'s (ports of the web's
//! `ageCards.ts`, `payDialog.ts` and `GiveGold.tsx`); every order is validated before it is kept (`edit_plan`), by
//! the host in an online game.

use super::{ClientSession, Page};
use legatum_client::age_cards::{
    AgeCard, PayRow, Status, age_cards, first_veterans, pay_age_card, pay_blocker, pay_era,
    pay_rows, price_words, recommended_card, risk_line, toggle_veteran, vp_after,
};
use legatum_client::deals::thousands;
use legatum_client::diplomacy::{
    GIFT_ARRIVES, can_gift_to, free_gold, gift_recipient, gift_teammates,
};
use legatum_client::founding::empire_of_player;
use legatum_client::report::with_the;
use legatum_core::objectives::Price;
use legatum_core::view::PlayerView;
use legatum_core::{Faction, Order, PlayerId, UnitId};
use serde::{Deserialize, Serialize};

/// This module's requests (`{"m": "give_gold_to", "to": 1, "amount": 50}`).
#[derive(Debug, Deserialize)]
#[serde(tag = "m", rename_all = "snake_case")]
pub(super) enum TeamRequest {
    /// A teammate's page, from the Rivals page's Your team.
    OpenTeammate { player: PlayerId },
    /// Give Gold to a teammate, or to a rival empire's member a gift can reach; a second gift to them adds to the
    /// first, so one order (and one row with its ×) stands for both.
    GiveGoldTo { to: PlayerId, amount: i32 },
    /// Drop this turn's gifts to `to` (its row in This turn).
    CancelGiftTo { to: PlayerId },
    /// The Pay page of the Age `era`'s card (from the Rivals page, or a Triumph's score check).
    OpenAgePay { era: u8 },
    /// Choose or put back a veteran a Triumph retires.
    PickVeteran { unit: UnitId },
    /// Pay the open Pay page's card at turn end, with the veterans chosen.
    PayAgeCard,
}

/// A living teammate's row on the Rivals page (Your team).
#[derive(Debug, Serialize)]
pub struct TeammateRow {
    pub player: PlayerId,
    pub name: String,
    pub faction: Faction,
    pub gold: i32,
    /// "Giving 50 Gold" (the Gold that arrives), with its ×.
    pub queued: Option<String>,
    /// The ×'s VoiceOver label: "Cancel: Giving 50 Gold to the Mongols".
    pub cancel_label: Option<String>,
}

/// The teammates a gift can reach, as the Rivals page lists them.
pub fn teammate_rows(view: &PlayerView, orders: &[Order]) -> Vec<TeammateRow> {
    gift_teammates(view)
        .into_iter()
        .filter_map(|id| {
            let p = view.players.iter().find(|p| p.id == id)?;
            let queued = gift_queued(orders, id) > 0;
            let arrives = gift_words(view, orders, id);
            Some(TeammateRow {
                player: id,
                name: empire_of_player(view, id),
                faction: p.faction,
                gold: p.gold,
                queued: queued.then(|| format!("Giving {arrives} Gold")),
                cancel_label: queued.then(|| format!("Cancel: {}", gift_title(view, orders, id))),
            })
        })
        .collect()
}

/// A teammate's page: who they are, their numbers, and Give Gold.
#[derive(Debug, Serialize)]
pub struct TeammatePage {
    pub player: PlayerId,
    pub name: String,
    pub faction: Faction,
    pub stats: crate::rivals::Stats,
    /// Gold you can still give this turn, after this turn's purchases (which the core pays first).
    pub free: i32,
    /// Their Gold before the gift: the page adds the amount chosen.
    pub their_gold: i32,
    /// Their name to start a sentence: "The Mongols" (… will have 650 Gold).
    pub them: String,
    /// Gold already queued to them, with what arrives when purchases come first.
    pub queued: i32,
    pub queued_line: Option<String>,
    /// Its ×'s VoiceOver label: "Cancel: Giving 4 Gold to Egypt".
    pub cancel_label: Option<String>,
    /// "It arrives next turn, after this turn's purchases." (shown while nothing is queued).
    pub rule: &'static str,
}

/// A row in the Rivals page's Victory race, under your own row: your Age card that can be paid now, or this turn's
/// payment already queued (one a turn: the race never offers a second while one waits).
#[derive(Debug, Serialize)]
pub struct RaceCard {
    pub era: u8,
    /// "Age card: 450 Gold for +1 VP", or the queued payment's trace, "Paying Tribute at turn end".
    pub line: String,
    /// The line before its VP, "Age card: 450 Gold for" (the page draws the VP in its own colour).
    pub lead: String,
    /// The VP it scores; 0 for a queued payment.
    pub vp: u32,
    /// A queued payment's cost, "−450 Gold" (`moments::pay_trace`).
    pub detail: Option<String>,
    /// A payment already queued: the row is its trace, and its × cancels it (`cancel_age_payment`).
    pub queued: bool,
}

/// The card the race offers to pay now (the web phone's `RaceList` line), none in a finished game or one continued
/// after a victory (`RacePage.tsx`'s `live`); while a payment is queued, its trace instead.
pub fn race_card(view: &PlayerView, orders: &[Order]) -> Option<RaceCard> {
    if view.finished || view.continued_after_victory || !alive(view) {
        return None;
    }
    if let Some(era) = orders.iter().find_map(pay_era) {
        let (line, detail) = crate::moments::pay_trace(view, era);
        return Some(RaceCard {
            era,
            lead: line.clone(),
            line,
            vp: 0,
            detail,
            queued: true,
        });
    }
    let cards = age_cards(view, orders);
    let card = recommended_card(view, &cards)?;
    let price = card.price.as_ref()?;
    let lead = format!("Age card: {} for", price_words(price));
    Some(RaceCard {
        era: card.era,
        line: format!("{lead} +{} VP", card.vp),
        lead,
        vp: card.vp,
        detail: None,
        queued: false,
    })
}

/// A veteran a Triumph may retire, as its row on the Pay page.
#[derive(Debug, Serialize)]
pub struct VeteranRow {
    pub unit: UnitId,
    /// "Knight · 3 promotions".
    pub name: String,
    /// "In Bern · 63 health", or "Full health".
    pub sub: String,
    pub picked: bool,
    /// False when the price's count is chosen and this one is not among them.
    pub can_pick: bool,
}

/// The Pay page (the web phone's `PayPlate`): the trade spelled out before it is paid.
#[derive(Debug, Serialize)]
pub struct AgePayPage {
    pub era: u8,
    /// The Age's painting (a path inside the app's web folder), as its score check shows it.
    pub art: String,
    /// "Classical Age card · kept for good".
    pub kicker: String,
    /// "Pay the Tribute?".
    pub title: String,
    /// "450 Gold", "2 veterans".
    pub cost: String,
    pub rows: Vec<PayRow>,
    pub vp: u32,
    /// "3 → 4 of 20".
    pub vp_line: String,
    /// "At turn end", or "Once the Science is paid".
    pub when: &'static str,
    pub veterans: Vec<VeteranRow>,
    /// "Retire 2 units · 1 of 2 chosen".
    pub pick_line: Option<String>,
    /// The exposure, and the next Age's price.
    pub risk: String,
    /// Why it can't be paid with these picks ("Choose 2 units to retire."); none when it can.
    pub blocker: Option<String>,
    /// Another Age's payment already queued, which Pay would replace: "Replaces your payment for the Tribute.".
    pub replaces: Option<String>,
    /// "Pay 450 Gold".
    pub button: String,
    /// What the dock's button says to VoiceOver.
    pub spoken: String,
}

/// The open page's state between requests.
#[derive(Debug, Default)]
pub(super) struct TeamUi {
    /// The veterans a Triumph would retire, chosen on its Pay page.
    picked: Vec<UnitId>,
    /// Where back goes from the Pay page: the race, or the map.
    pub(super) pay_from_race: bool,
}

/// This module's part of the snapshot.
#[derive(Debug, Default, Serialize)]
pub struct TeamSnapshot {
    pub teammate: Option<TeammatePage>,
    pub age_pay: Option<AgePayPage>,
}

fn alive(view: &PlayerView) -> bool {
    view.players.iter().any(|p| p.id == view.me && p.alive)
}

fn gift_queued(orders: &[Order], to: PlayerId) -> i32 {
    orders
        .iter()
        .map(|o| match o {
            Order::GiveGold { to: t, amount } if *t == to => *amount,
            _ => 0,
        })
        .sum()
}

/// A gift can go to `to`: a teammate, or the member of a rival team a gift reaches.
fn can_give(view: &PlayerView, to: PlayerId) -> bool {
    if gift_teammates(view).contains(&to) {
        return true;
    }
    let Some(team) = view.players.iter().find(|p| p.id == to).map(|p| p.team) else {
        return false;
    };
    can_gift_to(view, team) && gift_recipient(view, team) == Some(to)
}

/// The Gold a queued gift to `to` delivers: the core pays gifts in list order after this turn's purchases, a Gold Age
/// card (`diplomacy::age_gold`, paid with the turn's actions) and Buy a city, each capped at the Gold left then
/// (`gifts::apply_gifts`; TS `GiftControl`'s `arrives`).
pub(super) fn gift_arrives(view: &PlayerView, orders: &[Order], to: PlayerId) -> i32 {
    let promised = gift_queued(orders, to);
    let Some(first) = orders
        .iter()
        .position(|o| matches!(o, Order::GiveGold { to: t, .. } if *t == to))
    else {
        return 0;
    };
    let purchases: Vec<Order> = orders
        .iter()
        .filter(|o| !matches!(o, Order::GiveGold { .. } | Order::BuyCity { .. }))
        .cloned()
        .collect();
    let spent = legatum_client::purchase::spent_elsewhere(view, &purchases, None);
    let before: Vec<Order> = orders
        .iter()
        .enumerate()
        .filter(|(i, o)| {
            matches!(o, Order::BuyCity { .. })
                || (matches!(o, Order::GiveGold { .. }) && *i < first)
        })
        .map(|(_, o)| o.clone())
        .collect();
    let left = view.economy.gold
        - spent
        - legatum_client::diplomacy::age_gold(view, orders)
        - legatum_client::diplomacy::promised_gold(view, &before);
    promised.min(left.max(0))
}

/// The Gold a queued gift delivers, in words: "50", or "0 of 120" when nothing of it is left to arrive.
fn gift_words(view: &PlayerView, orders: &[Order], to: PlayerId) -> String {
    let arrives = gift_arrives(view, orders, to);
    if arrives == 0 {
        format!("0 of {}", thousands(gift_queued(orders, to)))
    } else {
        thousands(arrives)
    }
}

/// A queued gift in words, in the present tense until the turn ends: "Giving 50 Gold to the Mongols" (the Gold that
/// arrives; "Giving 0 of 120 Gold …" when none does), the title of its row in This turn and of its ×.
pub(super) fn gift_title(view: &PlayerView, orders: &[Order], to: PlayerId) -> String {
    format!(
        "Giving {} Gold to {}",
        gift_words(view, orders, to),
        with_the(&empire_of_player(view, to))
    )
}

/// What is paid before this turn's gifts, as a cause in words (one wording per cause, on the strip and the page):
/// "purchases", "Age card" or "purchases and Age card", with its verb.
fn paid_first(view: &PlayerView, orders: &[Order]) -> &'static str {
    let bought: Vec<Order> = orders
        .iter()
        .filter(|o| {
            matches!(
                o,
                Order::UpgradeUnit { .. }
                    | Order::BuyItem { .. }
                    | Order::BuyTile { .. }
                    | Order::BuyCity { .. }
            )
        })
        .cloned()
        .collect();
    let purchases = legatum_client::purchase::spent_elsewhere(view, &bought, None) > 0;
    let age = legatum_client::diplomacy::age_gold(view, orders) > 0;
    match (purchases, age) {
        (true, true) => "purchases and Age card are paid first",
        (false, true) => "Age card is paid first",
        _ => "purchases are paid first",
    }
}

/// A queued gift's cost, its strip row's second line: "−50 Gold", or, when none of it arrives, why: "Purchases are
/// paid first", "Your Age card is paid first", "Purchases and Age card are paid first".
pub(super) fn gift_cost(view: &PlayerView, orders: &[Order], to: PlayerId) -> String {
    match gift_arrives(view, orders, to) {
        0 => match paid_first(view, orders) {
            "Age card is paid first" => "Your Age card is paid first".into(),
            why => cap(why),
        },
        n => format!("\u{2212}{} Gold", thousands(n)),
    }
}

/// A gift queued on a page (a teammate's or a rival's): "Giving 80 Gold to the Mongols.", or, when this turn's
/// purchases (and Gold Age card) leave less, "Giving 80 of 120 Gold to the Mongols: your purchases are paid first."
/// ("… your purchases and Age card are paid first."); none when nothing is queued to them.
pub fn gift_line(view: &PlayerView, orders: &[Order], to: PlayerId) -> Option<String> {
    let queued = gift_queued(orders, to);
    (queued > 0).then(|| {
        let arrives = gift_arrives(view, orders, to);
        let them = with_the(&empire_of_player(view, to));
        if arrives < queued {
            let first = paid_first(view, orders);
            format!(
                "Giving {} of {} Gold to {them}: your {first}.",
                thousands(arrives),
                thousands(queued)
            )
        } else {
            format!("Giving {} Gold to {them}.", thousands(queued))
        }
    })
}

fn teammate_page(view: &PlayerView, orders: &[Order], player: PlayerId) -> Option<TeammatePage> {
    gift_teammates(view).contains(&player).then_some(())?;
    let p = view.players.iter().find(|p| p.id == player)?;
    let mine: i32 = view
        .players
        .iter()
        .filter(|x| x.id == view.me)
        .map(|x| x.army)
        .sum();
    let queued = gift_queued(orders, player);
    let name = empire_of_player(view, player);
    let them = cap(&with_the(&name));
    Some(TeammatePage {
        player,
        name,
        faction: p.faction,
        stats: crate::rivals::Stats {
            gold: Some(p.gold),
            army: p.army,
            strong: p.army > 0 && p.army * 2 >= mine * 3,
            cities: p.cities,
            science: p.science,
        },
        free: free_gold(view, orders).max(0),
        their_gold: p.gold,
        them,
        queued,
        queued_line: gift_line(view, orders, player),
        cancel_label: (queued > 0).then(|| format!("Cancel: {}", gift_title(view, orders, player))),
        rule: GIFT_ARRIVES,
    })
}

/// Queue `amount` Gold to `to`, added to a gift already queued to them so one order (one row, one ×) stands for it.
pub(super) fn add_gift(orders: &mut Vec<Order>, to: PlayerId, amount: i32) {
    for o in orders.iter_mut() {
        if let Order::GiveGold { to: t, amount: a } = o
            && *t == to
        {
            *a += amount;
            return;
        }
    }
    orders.push(Order::GiveGold { to, amount });
}

/// Paying the Age `era`'s card would replace another Age's payment queued this turn (one a turn,
/// `age_cards::pay_age_card`): "Replaces your payment for the Tribute.".
pub(super) fn replaces_line(view: &PlayerView, orders: &[Order], era: u8) -> Option<String> {
    orders
        .iter()
        .find_map(pay_era)
        .filter(|e| *e != era)
        .map(|e| {
            let name = view
                .eras
                .iter()
                .find(|x| x.era == e)
                .and_then(|x| x.objectives.first())
                .map_or_else(|| "Age card".to_string(), |c| c.name.clone());
            format!("Replaces your payment for the {name}.")
        })
}

fn veteran_rows(card: &AgeCard, picked: &[UnitId]) -> Vec<VeteranRow> {
    card.veterans
        .iter()
        .map(|v| {
            let on = picked.contains(&v.id);
            let hurt = (v.hp < 100).then(|| format!("{}\u{a0}health", v.hp));
            let sub = [v.at.clone(), hurt]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            VeteranRow {
                unit: v.id,
                name: format!(
                    "{} · {} promotion{}",
                    v.name,
                    v.level,
                    if v.level == 1 { "" } else { "s" }
                ),
                sub: if sub.is_empty() {
                    "Full health".into()
                } else {
                    sub
                },
                picked: on,
                can_pick: on || card.need <= 1 || picked.len() < card.need as usize,
            }
        })
        .collect()
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn age_pay_page(
    view: &PlayerView,
    orders: &[Order],
    card: &AgeCard,
    picked: &[UnitId],
) -> AgePayPage {
    let cost = card
        .price
        .as_ref()
        .map_or_else(|| card.rule.clone(), price_words);
    let vp = vp_after(view, card);
    let triumph = matches!(card.price, Some(Price::Veterans { .. }));
    let mut risk = if matches!(card.price, Some(Price::Gold { .. })) {
        "Rivals will see this.".to_string()
    } else {
        risk_line(card)
    };
    if let Some(next) = &card.next_price {
        // The same words as the web phone's Pay plate (`PayPlate.tsx`).
        risk.push_str(&format!(" Next Age: {}.", price_words(next)));
    }
    let button = format!("Pay {cost}");
    let replaces = replaces_line(view, orders, card.era);
    AgePayPage {
        era: card.era,
        art: crate::moments::age_art(card.era),
        replaces,
        kicker: format!("{} card · kept for good", card.age),
        title: format!("Pay the {}?", card.name),
        cost: cap(&cost),
        rows: pay_rows(view, card),
        vp: card.vp,
        vp_line: format!("{} \u{2192} {} of {}", vp.now, vp.after, vp.target),
        when: if matches!(card.price, Some(Price::Science { .. })) {
            "Once the Science is paid"
        } else {
            "At turn end"
        },
        veterans: if triumph {
            veteran_rows(card, picked)
        } else {
            Vec::new()
        },
        pick_line: triumph.then(|| {
            format!(
                "Retire {} unit{} · {} of {} chosen",
                card.need,
                if card.need == 1 { "" } else { "s" },
                picked.len(),
                card.need
            )
        }),
        risk,
        blocker: pay_blocker(card, picked).map(|b| format!("{b}.")),
        spoken: format!("{button} for {} VP", card.vp),
        button,
    }
}

impl ClientSession {
    /// Answer a team or Age card request; false when `request` is not one.
    pub(super) fn team_call(&mut self, request: &str) -> Result<bool, String> {
        let Ok(request) = serde_json::from_str::<TeamRequest>(request) else {
            return Ok(false);
        };
        self.notice = None;
        self.team_request(request)?;
        Ok(true)
    }

    fn team_request(&mut self, request: TeamRequest) -> Result<(), String> {
        if self.view.finished {
            self.notice = Some("The game is over.".into());
            return Ok(());
        }
        match request {
            TeamRequest::OpenTeammate { player } => {
                if gift_teammates(&self.view).contains(&player) {
                    self.close_page();
                    self.page = Some(Page::Teammate(player));
                    self.picker = None;
                    self.tap = None;
                } else {
                    self.notice = Some("They are not on your team.".into());
                }
            }
            TeamRequest::GiveGoldTo { to, amount } => {
                if !can_give(&self.view, to) {
                    self.notice = Some("You can't give Gold to them now.".into());
                } else if amount < 1 {
                    self.notice = Some("Choose how much Gold to give.".into());
                } else if amount > free_gold(&self.view, &self.plan.orders) {
                    self.notice = Some("You don't have that much Gold to give.".into());
                } else {
                    self.edit_plan(|plan, _| add_gift(&mut plan.orders, to, amount))?;
                }
            }
            TeamRequest::CancelGiftTo { to } => {
                self.plan
                    .orders
                    .retain(|o| !matches!(o, Order::GiveGold { to: t, .. } if *t == to));
            }
            TeamRequest::OpenAgePay { era } => {
                let cards = age_cards(&self.view, &self.plan.orders);
                match cards.iter().find(|c| c.era == era) {
                    Some(card) if card.paid && card.status == Status::Ready => {
                        self.team.pay_from_race = self.page == Some(Page::Rivals);
                        self.team.picked = first_veterans(card);
                        self.close_page();
                        self.page = Some(Page::AgePay(era));
                        self.picker = None;
                        self.tap = None;
                    }
                    Some(card) => {
                        self.notice = Some(format!(
                            "{}.",
                            pay_blocker(card, &[]).unwrap_or_else(|| "It can't be paid now".into())
                        ));
                    }
                    None => self.notice = Some("That Age has not begun.".into()),
                }
            }
            TeamRequest::PickVeteran { unit } => {
                if let Some(card) = self.open_pay_card()
                    && card.veterans.iter().any(|v| v.id == unit)
                {
                    self.team.picked = toggle_veteran(&card, &self.team.picked, unit);
                }
            }
            TeamRequest::PayAgeCard => {
                let Some(card) = self.open_pay_card() else {
                    return Ok(());
                };
                if let Some(why) = pay_blocker(&card, &self.team.picked) {
                    self.notice = Some(format!("{why}."));
                    return Ok(());
                }
                let units = if matches!(card.price, Some(Price::Veterans { .. })) {
                    self.team.picked.clone()
                } else {
                    Vec::new()
                };
                let era = card.era;
                self.edit_plan(|plan, _| plan.orders = pay_age_card(&plan.orders, era, units))?;
                if self.notice.is_none() {
                    // Paid when the turn ends: its row in This turn has the ×.
                    self.page = self.team.pay_from_race.then_some(Page::Rivals);
                    self.team.picked.clear();
                }
            }
        }
        Ok(())
    }

    /// The card of the open Pay page, while it can still be paid.
    fn open_pay_card(&self) -> Option<AgeCard> {
        let Some(Page::AgePay(era)) = self.page else {
            return None;
        };
        age_cards(&self.view, &self.plan.orders)
            .into_iter()
            .find(|c| c.era == era && c.paid && c.status == Status::Ready)
    }

    /// Back from the Pay page: to the race when it opened from there, else to the map.
    pub(super) fn close_age_pay(&mut self) {
        self.page = self.team.pay_from_race.then_some(Page::Rivals);
        self.team.picked.clear();
    }

    pub(super) fn team_snapshot(&self) -> TeamSnapshot {
        let view = &self.view;
        let orders = &self.plan.orders;
        TeamSnapshot {
            teammate: match self.page {
                Some(Page::Teammate(p)) => teammate_page(view, orders, p),
                _ => None,
            },
            age_pay: self
                .open_pay_card()
                .map(|card| age_pay_page(view, orders, &card, &self.team.picked)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ClientSession, Snapshot, solo_setup};
    use legatum_core::objectives::{EraRecord, Objective, drawn_from_pool};
    use legatum_core::orders::Action;
    use legatum_core::{Faction, GameState, Order, PlayerId, UnitId, UnitKind};
    use serde_json::{Value, json};

    fn call(s: &mut ClientSession, request: Value) -> Snapshot {
        s.call(&request.to_string()).unwrap()
    }

    /// `s`'s game with its state edited, reloaded.
    fn edited(s: &mut ClientSession, edit: impl FnOnce(&mut GameState)) -> ClientSession {
        let mut save: Value = serde_json::from_str(&s.game_save().unwrap()).unwrap();
        let fields = save.as_object_mut().unwrap();
        fields.remove("archive");
        fields.remove("ai_opponent_memory");
        let mut state: GameState = legatum_wasm::json::state_from_value(save, true).unwrap();
        edit(&mut state);
        let text = legatum_wasm::json::state_to_value(&state).to_string();
        let mut s = ClientSession::load(&text).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        s
    }

    /// You (Rome) and an AI teammate (Egypt, player 1) with `gold` in your treasury; your capital builds a unit.
    fn team_game(
        gold: i32,
    ) -> (
        ClientSession,
        legatum_core::CityId,
        legatum_core::ProductionItem,
    ) {
        let mut setup = solo_setup(11, Faction::Rome);
        setup.players[1].faction = Faction::Egypt;
        setup.players[1].team = legatum_core::TeamId(0);
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        let mut s = edited(&mut s, |st| st.players[0].gold = gold);
        let city = s
            .view
            .cities
            .iter()
            .find(|c| c.owner == s.view.me)
            .unwrap()
            .id;
        let snap = call(&mut s, json!({ "m": "open_production", "city": city }));
        let Some(super::super::production_page::ProductionPage { rows, .. }) = snap.production_page
        else {
            panic!("the production picker");
        };
        let item = rows
            .iter()
            .find(|r| {
                r.blocked.is_none() && matches!(r.item, legatum_core::ProductionItem::Unit { .. })
            })
            .expect("a unit to build")
            .item;
        call(&mut s, json!({ "m": "build", "city": city, "item": item }));
        call(&mut s, json!({ "m": "close_picker" }));
        (s, city, item)
    }

    /// Give and the × that takes the gift back stand in the same place, so giving changes the screen: a quick second tap
    /// on Give must not take the Gold back (`TapGuard.swift`).
    #[test]
    fn a_queued_gift_changes_the_place() {
        let (mut s, _, _) = team_game(500);
        let open = call(&mut s, json!({ "m": "open_teammate", "player": 1 })).place;
        let give = json!({ "m": "give_gold_to", "to": 1, "amount": 10 });
        let given = call(&mut s, give);
        assert_eq!(super::gift_queued(&given.orders, PlayerId(1)), 10);
        assert_ne!(given.place, open);
        let back = call(&mut s, json!({ "m": "cancel_gift_to", "to": 1 })).place;
        assert_eq!(back, open);
    }

    /// Purchases are paid before gifts (`gifts::apply_gifts`): with a purchase queued, the teammate's page offers
    /// only the Gold left after it and refuses more, and a gift queued first says how much of it arrives, on the page
    /// and in This turn.
    #[test]
    fn a_teammates_page_counts_the_purchases_paid_first() {
        let mate = PlayerId(1);
        // The build's price, from a rich treasury.
        let (mut rich, city, item) = team_game(5_000);
        let snap = call(
            &mut rich,
            json!({ "m": "buy_item", "city": city, "item": item, "on": true }),
        );
        let price = legatum_client::purchase::spent_elsewhere(&rich.view, &snap.orders, None);
        assert!(price > 10, "a unit costs Gold: {price}");

        // Enough for the purchase and 4 more: a gift of 10 first, then the purchase.
        let (mut s, city, item) = team_game(price + 4);
        call(
            &mut s,
            json!({ "m": "give_gold_to", "to": mate, "amount": 10 }),
        );
        let snap = call(
            &mut s,
            json!({ "m": "buy_item", "city": city, "item": item, "on": true }),
        );
        assert!(
            snap.orders
                .iter()
                .any(|o| matches!(o, Order::BuyItem { .. })),
            "{:?} {:?}",
            snap.notice,
            snap.orders
        );
        let snap = call(&mut s, json!({ "m": "open_teammate", "player": mate }));
        let page = snap.team.teammate.expect("the teammate's page");
        assert_eq!(page.free, 0, "nothing left to give: {page:?}");
        assert_eq!(page.queued, 10);
        assert_eq!(
            page.queued_line.as_deref(),
            Some("Giving 4 of 10 Gold to Egypt: your purchases are paid first.")
        );
        assert!(
            s.queued_traces()
                .iter()
                .any(|r| r.title == "Giving 4 Gold to Egypt"),
            "the strip shows what arrives: {:?}",
            s.queued_traces()
        );
        let refused = call(
            &mut s,
            json!({ "m": "give_gold_to", "to": mate, "amount": 1 }),
        );
        assert_eq!(
            refused.notice.as_deref(),
            Some("You don't have that much Gold to give.")
        );
        assert_eq!(
            refused
                .orders
                .iter()
                .filter(|o| matches!(o, Order::GiveGold { .. }))
                .count(),
            1
        );
    }

    /// A new game whose Triumph Age has begun for every empire, with three veterans of yours beside your capital:
    /// the Age with the Triumph card and the veterans' ids.
    fn triumph_game() -> (ClientSession, u8, Vec<UnitId>) {
        let setup = solo_setup(7, Faction::Rome);
        let era = (2..=9)
            .find(|e| drawn_from_pool(&setup, *e).first().map(|d| d.1) == Some(Objective::Triumph))
            .expect("some Age draws the Triumph");
        let mut s = ClientSession::new(&serde_json::to_string(&setup).unwrap()).unwrap();
        let mut save: Value = serde_json::from_str(&s.game_save().unwrap_or_default()).unwrap();
        let fields = save.as_object_mut().unwrap();
        fields.remove("archive");
        fields.remove("ai_opponent_memory");
        let mut state: GameState = legatum_wasm::json::state_from_value(save, true).unwrap();
        let turn = state.turn;
        for p in &mut state.players {
            p.eras.insert(
                era,
                EraRecord {
                    entered: turn,
                    base: Default::default(),
                    scored: None,
                },
            );
        }
        let me = PlayerId(0);
        let at = state.units.values().find(|u| u.owner == me).unwrap().pos;
        let mut ids = Vec::new();
        for (i, tile) in at.neighbors().into_iter().take(3).enumerate() {
            let id = legatum_core::game::spawn_unit(&mut state, me, UnitKind::Spearman, tile);
            // The first the most promoted, so it heads the list.
            state.units.get_mut(&id).unwrap().xp = 5000 - i as u32 * 100;
            ids.push(id);
        }
        let text = legatum_wasm::json::state_to_value(&state).to_string();
        let mut s = ClientSession::load(&text).unwrap();
        s.call(r#"{"m":"plan_ahead","on":false}"#).unwrap();
        (s, era, ids)
    }

    /// A Triumph's score check offers Choose veterans, which opens the card's Pay page with the most promoted chosen;
    /// a tap puts one back or chooses another, and Pay retires exactly the units chosen.
    #[test]
    fn a_triumph_is_paid_with_the_veterans_chosen_on_its_page() {
        let (mut s, era, ids) = triumph_game();
        let m = crate::moments::age_moment_for_tests(&s.view, era);
        assert_eq!(
            (m.primary.as_str(), m.action, m.era),
            ("Choose veterans", Some("choose_veterans"), Some(era)),
            "{m:?}"
        );
        s.queue_moments(vec![m]);
        let snap = call(&mut s, json!({ "m": "dismiss_moment", "act": true }));
        let page = snap.team.age_pay.expect("the Pay page");
        assert_eq!(page.title, "Pay the Triumph?");
        let need = page.veterans.iter().filter(|v| v.picked).count();
        assert!(need >= 1, "{page:?}");
        assert_eq!(page.veterans.len(), 3, "{:?}", page.veterans);
        assert_eq!(page.veterans[0].unit, ids[0], "most promoted first");
        assert!(page.blocker.is_none(), "{:?}", page.blocker);
        assert_eq!(
            page.button,
            format!("Pay {need} veteran{}", if need == 1 { "" } else { "s" })
        );
        assert!(
            page.pick_line
                .unwrap()
                .ends_with(&format!("{need} of {need} chosen"))
        );
        // Put the first back: Pay waits for a choice, and says why.
        let snap = call(&mut s, json!({ "m": "pick_veteran", "unit": ids[0] }));
        let page = snap.team.age_pay.unwrap();
        assert!(!page.veterans[0].picked);
        assert_eq!(
            page.blocker.as_deref(),
            Some(if need == 1 {
                "Choose 1 unit to retire."
            } else {
                "Choose 2 units to retire."
            })
        );
        let refused = call(&mut s, json!({ "m": "pay_age_card" }));
        assert!(refused.notice.is_some());
        assert!(refused.orders.is_empty());
        // Choose the last instead, and pay.
        call(&mut s, json!({ "m": "pick_veteran", "unit": ids[2] }));
        let paid = call(&mut s, json!({ "m": "pay_age_card" }));
        assert!(paid.notice.is_none(), "{:?}", paid.notice);
        let mut want: Vec<UnitId> = ids[1..need].to_vec();
        want.push(ids[2]);
        assert_eq!(
            paid.orders,
            vec![Order::Action {
                action: Action::PayAgeCard { era, units: want }
            }]
        );
        // Opened from the score check, it goes back to the map; the strip holds the payment with its ×.
        assert!(paid.team.age_pay.is_none() && paid.rivals.is_none());
        assert!(
            s.queued_traces()
                .iter()
                .any(|r| r.title == "Paying Triumph at turn end"),
            "{:?}",
            s.queued_traces()
        );
    }

    /// One payment a turn: with another Age's payment queued, the race shows that payment's trace instead of a
    /// second offer, and the Pay page says above its button that it replaces it; Pay then keeps only the new one.
    #[test]
    fn a_second_payment_says_it_replaces_the_first() {
        let (mut s, era, _) = triumph_game();
        let other = s
            .view
            .eras
            .iter()
            .find(|e| e.era != era && !e.objectives.is_empty())
            .expect("another Age with a card");
        let (other, name) = (other.era, other.objectives[0].name.clone());
        s.plan.orders.push(Order::Action {
            action: Action::PayAgeCard {
                era: other,
                units: Vec::new(),
            },
        });
        let race = call(&mut s, json!({ "m": "open_rivals" }));
        let card = race.rivals.expect("the race").age_card.expect("the trace");
        assert!(card.queued, "{card:?}");
        assert_eq!(card.era, other);
        assert_eq!(card.line, crate::moments::pay_trace(&s.view, other).0);

        let snap = call(&mut s, json!({ "m": "open_age_pay", "era": era }));
        let page = snap.team.age_pay.expect("the Pay page");
        assert_eq!(
            page.replaces.as_deref(),
            Some(format!("Replaces your payment for the {name}.").as_str())
        );
        assert!(
            page.art.starts_with("art/") || !page.art.is_empty(),
            "{}",
            page.art
        );
        let paid = call(&mut s, json!({ "m": "pay_age_card" }));
        let payments: Vec<u8> = paid
            .orders
            .iter()
            .filter_map(ClientSession::age_payment_era)
            .collect();
        assert_eq!(payments, vec![era]);
    }

    /// A Gold Age card (a Tribute) is paid with the turn's actions, before gifts: with one queued, the teammate's page
    /// offers only the Gold left after it, and a gift queued first says how much of it arrives.
    #[test]
    fn a_gold_age_card_is_paid_before_a_gift() {
        let mate = PlayerId(1);
        // Every Age begun, to find one whose card costs Gold.
        let (mut s, city, item) = team_game(0);
        let mut s = edited(&mut s, |st| {
            let turn = st.turn;
            for p in &mut st.players {
                for era in 2..=9 {
                    p.eras.entry(era).or_insert(EraRecord {
                        entered: turn,
                        base: Default::default(),
                        scored: None,
                    });
                }
            }
        });
        let (era, price) = s
            .view
            .eras
            .iter()
            .find_map(
                |e| match e.objectives.first().and_then(|c| c.price.as_ref()) {
                    Some(legatum_core::objectives::Price::Gold { amount }) => {
                        Some((e.era, *amount as i32))
                    }
                    _ => None,
                },
            )
            .expect("some Age's card costs Gold");
        // Enough for the card and 4 more: a gift of 10, then the payment.
        let mut s = edited(&mut s, |st| st.players[0].gold = price + 4);
        call(
            &mut s,
            json!({ "m": "give_gold_to", "to": mate, "amount": 10 }),
        );
        s.plan.orders = legatum_client::age_cards::pay_age_card(&s.plan.orders, era, Vec::new());
        assert_eq!(
            legatum_client::diplomacy::age_gold(&s.view, &s.plan.orders),
            price
        );
        let snap = call(&mut s, json!({ "m": "open_teammate", "player": mate }));
        let page = snap.team.teammate.expect("the teammate's page");
        assert_eq!(page.free, 0, "{page:?}");
        assert_eq!(
            page.queued_line.as_deref(),
            Some("Giving 4 of 10 Gold to Egypt: your Age card is paid first.")
        );
        let row = s
            .queued_traces()
            .into_iter()
            .find(|r| r.title == "Giving 4 Gold to Egypt")
            .unwrap_or_else(|| panic!("the strip shows what arrives: {:?}", s.queued_traces()));
        assert_eq!(row.line.as_deref(), Some("\u{2212}4 Gold"));
        let refused = call(
            &mut s,
            json!({ "m": "give_gold_to", "to": mate, "amount": 1 }),
        );
        assert_eq!(
            refused.notice.as_deref(),
            Some("You don't have that much Gold to give.")
        );
        assert_eq!(
            refused
                .orders
                .iter()
                .filter(|o| matches!(o, Order::GiveGold { .. }))
                .count(),
            1
        );
        // A purchase too: nothing is left for the gift, and both causes are named, alike on the page and the strip.
        s.plan.orders.push(Order::BuyItem { city, item });
        let snap = call(&mut s, json!({ "m": "open_teammate", "player": mate }));
        assert_eq!(
            snap.team.teammate.unwrap().queued_line.as_deref(),
            Some("Giving 0 of 10 Gold to Egypt: your purchases and Age card are paid first.")
        );
        let row = s
            .queued_traces()
            .into_iter()
            .find(|r| r.title == "Giving 0 of 10 Gold to Egypt")
            .unwrap_or_else(|| panic!("{:?}", s.queued_traces()));
        assert_eq!(
            row.line.as_deref(),
            Some("Purchases and Age card are paid first")
        );
        assert_eq!(
            row.cancel_label.as_deref(),
            Some("Cancel the gift to Egypt")
        );
    }
}
