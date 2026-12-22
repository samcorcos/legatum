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
    AgeCard, PayRow, Status, age_cards, first_veterans, pay_age_card, pay_blocker, pay_rows,
    price_words, recommended_card, risk_line, toggle_veteran, vp_after,
};
use legatum_client::deals::thousands;
use legatum_client::diplomacy::{
    GIFT_ARRIVES, can_gift_to, free_gold, gift_recipient, gift_teammates,
};
use legatum_client::founding::empire_of_player;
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
    /// Give Gold to a teammate, or to a rival empire's member a gift can reach.
    GiveGoldTo { to: PlayerId, amount: i32 },
    /// Drop this turn's gifts to `to` (its row in the queued strip).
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
    /// "50 Gold to them at turn end", with its ×.
    pub queued: Option<String>,
}

/// The teammates a gift can reach, as the Rivals page lists them.
pub fn teammate_rows(view: &PlayerView, orders: &[Order]) -> Vec<TeammateRow> {
    gift_teammates(view)
        .into_iter()
        .filter_map(|id| {
            let p = view.players.iter().find(|p| p.id == id)?;
            let queued = gift_queued(orders, id);
            Some(TeammateRow {
                player: id,
                name: empire_of_player(view, id),
                faction: p.faction,
                gold: p.gold,
                queued: (queued > 0)
                    .then(|| format!("{} Gold to them at turn end", thousands(queued))),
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
    /// Gold you can still give this turn.
    pub free: i32,
    /// Their Gold before the gift: the page adds the amount chosen.
    pub their_gold: i32,
    /// Gold already queued to them, with what arrives when purchases come first.
    pub queued: i32,
    pub queued_line: Option<String>,
    /// "It arrives next turn, after this turn's purchases."
    pub rule: &'static str,
}

/// A row in the Rivals page's Victory race: your Age card that can be paid now, under your own row.
#[derive(Debug, Serialize)]
pub struct RaceCard {
    pub era: u8,
    /// "Age card: 450 Gold for +1 VP".
    pub line: String,
}

/// The card the race offers to pay now (the web phone's `RaceList` line), none in a finished game.
pub fn race_card(view: &PlayerView, orders: &[Order]) -> Option<RaceCard> {
    if view.finished || !alive(view) {
        return None;
    }
    let cards = age_cards(view, orders);
    let card = recommended_card(view, &cards)?;
    let price = card.price.as_ref()?;
    Some(RaceCard {
        era: card.era,
        line: format!("Age card: {} for +{} VP", price_words(price), card.vp),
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

/// The Gold a queued gift to `to` delivers: the core pays gifts in list order after this turn's purchases and Buy
/// a city, each capped at the Gold left then (`gifts::apply_gifts`; TS `GiftControl`'s `arrives`).
fn gift_arrives(view: &PlayerView, orders: &[Order], to: PlayerId) -> i32 {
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
    let left = view.economy.gold - spent - legatum_client::diplomacy::promised_gold(view, &before);
    promised.min(left.max(0))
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
    let them = legatum_client::report::with_the(&name);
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
        free: free_gold(view, orders),
        their_gold: p.gold,
        queued,
        queued_line: (queued > 0).then(|| {
            let arrives = gift_arrives(view, orders, player);
            if arrives < queued {
                format!(
                    "{} Gold to {them} when you end the turn. Purchases are paid first, so not all {}.",
                    thousands(arrives),
                    thousands(queued)
                )
            } else {
                format!("{} Gold to {them} when you end the turn.", thousands(queued))
            }
        }),
        rule: GIFT_ARRIVES,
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

fn age_pay_page(view: &PlayerView, card: &AgeCard, picked: &[UnitId]) -> AgePayPage {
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
        risk.push_str(&format!(" Next Age it costs {}.", price_words(next)));
    }
    let button = format!("Pay {cost}");
    AgePayPage {
        era: card.era,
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
                    self.edit_plan(|plan, _| plan.orders.push(Order::GiveGold { to, amount }))?;
                }
            }
            TeamRequest::CancelGiftTo { to } => {
                self.plan
                    .orders
                    .retain(|o| !matches!(o, Order::GiveGold { to: t, .. } if *t == to));
                self.close_empty_queue();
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
                    // Paid when the turn ends: its row in the queued strip has the ×.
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
                .map(|card| age_pay_page(view, &card, &self.team.picked)),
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
            paid.economy
                .strip
                .iter()
                .any(|r| r.title == "Paying Triumph at turn end"),
            "{:?}",
            paid.economy.strip
        );
    }
}
