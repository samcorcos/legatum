//! Limited wars (issue 4041; the rule in every game since issue 4166): armies occupy, treaties annex.
//!
//! `City::owner` is the empire whose army holds the city; `City::occupied_from` is its legal owner
//! while the two differ. An occupied city pays nobody (`is_occupied`) and scores nothing. Its
//! occupier may only burn it down (`Order::Raze`), or gain it by a settlement: either side offers
//! Peace naming the cities that change hands (`Order::ProposeSettlement`), and every other occupied
//! city goes home. A side may also ask for a city it does not hold.
//!
//! A team with a free city of its own may impose its terms on an enemy with none left
//! (`impose_blocker`): that Peace comes the same turn, unsigned.
//!
//! War weariness ends the wars nobody settles: at `WEARY` on either side, Peace is announced for
//! the end of the second turn after, and each side then keeps what it occupied both times.
//!
//! Every city annexed or destroyed is `CITY_POINTS` conquest points, more for a team ahead of the
//! others and less for one behind (`position`), for `CONQUEST_TURNS` turns. At `CONQUEST_TARGET`
//! points a team is the coalition pact's target (`diplomacy::pact::pact_target`).

use crate::buy_city::Fate;
use crate::concessions::{self, Books, Concession};
use crate::conquest_charge::{self, Gain};
use crate::diplomacy::{DiplomacyState, PeaceProposal, TreatyKind, pair};
use crate::events::Event;
use crate::hex::Hex;
use crate::position::{self, Forecast, Standing};
use crate::state::{City, GameState};
use crate::types::{CityId, PlayerId, TeamId, UnitId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Weariness at which a War is given its last turns.
pub const WEARY: i32 = 100;
pub const WEARY_PER_TURN: i32 = 3;
pub const WEARY_PER_UNIT: i32 = 4;
pub const WEARY_PER_CITY: i32 = 15;
/// City Gold lost is `weariness / WEARY_GOLD_DIVISOR`.
pub const WEARY_GOLD_DIVISOR: i32 = 200;
/// Full planning turns between the announcement of Peace and the Peace.
pub const COUNTDOWN_TURNS: u32 = 2;
/// How long a conquest is remembered.
pub const CONQUEST_TURNS: u32 = 20;
/// Conquest points are kept in hundredths, so a weight never has to be rounded to a whole one.
pub const POINT: i32 = 100;
/// The usual conquest points for an ordinary city, before `Position::weight`. A payment brings fewer
/// (`concessions::points`).
pub const CITY_POINTS: i32 = 4 * POINT;
/// Conquest points that unite the neighbours: three cities for an average team.
pub const CONQUEST_TARGET: i32 = 3 * CITY_POINTS;

/// Why a settlement lapses or can't be sent.
pub const WAR_MOVED_ON: &str = "The war moved on: cities changed hands";

/// What the wars in progress have cost, and recent conquests. Omitted from saves while empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitedWars {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tolls: Vec<WarToll>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conquests: Vec<Conquest>,
    /// Cities already halved by a capture in a War still going: another capture costs no people.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stormed: Vec<Stormed>,
    /// This turn's units lost in battle, until its end counts them: the team that lost each one,
    /// a team that helped kill it, and the unit.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub fallen: BTreeSet<(TeamId, TeamId, UnitId)>,
    /// This turn's cities sacked or razed away, until its end counts them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub destroyed: Vec<Destroyed>,
    /// The usual points of the cities each team's armies kept as Constantinople fell this turn
    /// (`annex_fallen`), until its end counts them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub annexed: BTreeMap<TeamId, i32>,
}

/// A city destroyed in a War: its legal owner's team bears the loss, not its occupier's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Destroyed {
    pub legal: TeamId,
    pub by: TeamId,
    pub points: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stormed {
    pub city: CityId,
    pub by: TeamId,
}

impl LimitedWars {
    pub fn is_empty(&self) -> bool {
        self.tolls.is_empty()
            && self.conquests.is_empty()
            && self.stormed.is_empty()
            && self.fallen.is_empty()
            && self.destroyed.is_empty()
            && self.annexed.is_empty()
    }

    fn toll(&self, a: TeamId, b: TeamId) -> Option<&WarToll> {
        let (a, b) = pair(a, b);
        self.tolls.iter().find(|t| (t.a, t.b) == (a, b))
    }
}

/// What one War has cost its two teams so far (`a` is the lower id; pairs are `[a, b]`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarToll {
    pub a: TeamId,
    pub b: TeamId,
    /// The first turn planned at War.
    pub since: u32,
    pub units_lost: [u32; 2],
    pub cities_destroyed: [u32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub countdown: Option<Countdown>,
}

/// The Peace a weary War is heading for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Countdown {
    /// Peace comes at the end of this turn.
    pub ends_turn: u32,
    pub tired: TeamId,
    /// The occupations when it was announced: later gains are not kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Claim>,
}

/// What one turn's cities and payments brought a team. Its points never change afterwards.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conquest {
    pub team: TeamId,
    pub turn: u32,
    /// What counts: `cities` and `payments` at `weight` percent.
    pub points: i32,
    /// The usual points of the cities annexed or destroyed, and of what was paid for others.
    pub cities: i32,
    #[serde(default, skip_serializing_if = "crate::orders::is_zero")]
    pub payments: i32,
    pub weight: i32,
}

impl Conquest {
    pub fn new(team: TeamId, turn: u32, cities: i32, payments: i32, weight: i32) -> Conquest {
        Conquest {
            team,
            turn,
            points: position::weighed(cities + payments, weight),
            cities,
            payments,
            weight,
        }
    }

    /// `points` that count in full.
    pub fn plain(team: TeamId, turn: u32, points: i32) -> Conquest {
        Conquest::new(team, turn, points, 0, 100)
    }
}

/// What this turn has brought each team so far: the usual points of its cities, and of its payments.
type Gains = BTreeMap<TeamId, (i32, i32)>;

/// One city a settlement covers: who owns it by law and whose army holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Claim {
    pub city: CityId,
    pub legal: PlayerId,
    pub holder: PlayerId,
}

/// The city terms of a Peace offer (`PeaceProposal::settlement`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settlement {
    /// The cities that change legal owner: an occupied one stays with its holder, any other goes
    /// to the proposer.
    pub cities: Vec<CityId>,
    /// Every occupation between the two teams, and every other listed city, when it was offered.
    pub claims: Vec<Claim>,
    /// The proposer dictated these terms: the other side had no free city and couldn't refuse.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imposed: bool,
    /// What the empire that gets cities back pays for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concession: Option<Concession>,
}

/// One city a settlement moved or returned (`Event::WarSettled`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettledCity {
    pub city: CityId,
    pub name: String,
    /// The legal owner before.
    pub legal: PlayerId,
    /// The empire whose army held it before.
    pub holder: PlayerId,
    /// Whose it is now.
    pub to: PlayerId,
}

/// Whether `city` is held by an army that does not own it. A game with no treaties at all
/// (`GameSetup::legacy_all_war`, benchmarks only) has nothing to settle: there a city is its
/// captor's at once. Reads the setup, not `state.diplomacy`, which is taken out of the state while
/// treaties and settlements resolve.
#[inline]
pub fn is_occupied(state: &GameState, city: &City) -> bool {
    city.occupied_from.is_some() && !state.setup.legacy_all_war
}

/// Whether `pos` is a city `player` occupies, or its land: no base, Siege or upgrades there.
pub fn in_occupied_territory(state: &GameState, player: PlayerId, pos: Hex) -> bool {
    (state.city_at(pos))
        .into_iter()
        .chain((state.map.get(pos).and_then(|t| t.city)).and_then(|c| state.cities.get(&c)))
        .any(|c| c.owner == player && is_occupied(state, c))
}

/// Whether a tile's deposit supplies nobody because the city it belongs to is occupied.
pub fn deposit_suppressed(state: &GameState, tile_city: Option<CityId>) -> bool {
    tile_city
        .and_then(|c| state.cities.get(&c))
        .is_some_and(|c| is_occupied(state, c))
}

/// The empire `city` belongs to by law.
#[inline]
pub fn legal_owner(state: &GameState, city: &City) -> PlayerId {
    city.occupied_from
        .filter(|_| !state.setup.legacy_all_war)
        .unwrap_or(city.owner)
}

/// Whose `city` is by law, when its holder only occupies it (`Event::CityRazed::legal`).
pub(crate) fn legal_if_occupied(state: &GameState, city: &City) -> Option<PlayerId> {
    Some(legal_owner(state, city)).filter(|p| *p != city.owner)
}

/// Whether `city` is `p`'s both on the map and by law: what a mission or a great deed counts.
#[inline]
pub fn owns(state: &GameState, p: PlayerId, city: &City) -> bool {
    city.owner == p && !is_occupied(state, city)
}

/// The cities `p` `owns`, in id order.
pub fn owned_cities(state: &GameState, p: PlayerId) -> impl Iterator<Item = &City> {
    state.cities_of(p).filter(|c| !is_occupied(state, c))
}

/// Why an occupied city can't build or buy.
pub fn occupied_refusal(city: &str) -> String {
    format!("{city} is occupied: keep it in a Peace first")
}

/// Why `city`'s occupier can't raze it; `None` for a city that is not occupied.
pub(crate) fn raze_refusal(state: &GameState, city: &City) -> Option<String> {
    if !is_occupied(state, city) {
        return None;
    }
    if !state.at_war(legal_owner(state, city), city.owner) {
        return Some(format!(
            "You are not at War with the owner of {}",
            city.name
        ));
    }
    (!crate::provinces::city_garrisoned(state, city))
        .then(|| format!("{} needs your military unit in it to be razed", city.name))
}

/// Whether `captor` frees `city` for a legal owner it is not at War with: its own team, or an
/// empire at Peace, which gets the city back at the end of the turn.
pub(crate) fn liberates(state: &GameState, city: CityId, captor: PlayerId) -> bool {
    state
        .cities
        .get(&city)
        .is_some_and(|c| is_occupied(state, c) && !state.at_war(legal_owner(state, c), captor))
}

fn index(team: TeamId, a: TeamId) -> usize {
    usize::from(team != a)
}

/// Every city of one team held by the other's army, in id order.
pub fn occupations(state: &GameState, a: TeamId, b: TeamId) -> Vec<Claim> {
    let wanted = pair(a, b);
    state
        .cities
        .values()
        .filter_map(|c| {
            let legal = c.occupied_from.filter(|_| !c.owner.is_barbarian())?;
            (pair(state.team_of(legal), state.team_of(c.owner)) == wanted).then_some(Claim {
                city: c.id,
                legal,
                holder: c.owner,
            })
        })
        .collect()
}

/// Why `proposer` can't ask for `city`, which no army of theirs holds.
fn demand_blocker(
    state: &GameState,
    proposer: PlayerId,
    to: TeamId,
    city: &City,
) -> Option<String> {
    if city.owner.is_barbarian() || state.team_of(city.owner) != to || city.occupied_from.is_some()
    {
        return Some(format!("{} is not theirs to give", city.name));
    }
    if city.is_capital || city.original_capital {
        return Some(format!(
            "{} is a capital: occupy it before you ask for it",
            city.name
        ));
    }
    if state.player(proposer).faction == crate::types::Faction::Celts
        && !state
            .setup
            .rule_experiments
            .rule_off(crate::experiments::FactionRule::CeltsNoKeep)
        && city.founder != proposer
    {
        return Some("You can’t ask for foreign cities: you sack them instead".into());
    }
    None
}

/// The terms an offer naming `cities` would carry, or why it can't be made.
pub fn terms(
    state: &GameState,
    proposer: PlayerId,
    to: TeamId,
    cities: &[CityId],
) -> Result<Settlement, String> {
    let mut claims = occupations(state, state.team_of(proposer), to);
    let listed: BTreeSet<CityId> = cities.iter().copied().collect();
    if listed.len() != cities.len() {
        return Err("A city is listed twice".into());
    }
    for id in &listed {
        if claims.iter().any(|c| c.city == *id) {
            continue;
        }
        let city = state.cities.get(id).ok_or("No such city")?;
        if let Some(reason) = demand_blocker(state, proposer, to, city) {
            return Err(reason);
        }
        claims.push(Claim {
            city: *id,
            legal: city.owner,
            holder: city.owner,
        });
    }
    claims.sort();
    Ok(Settlement {
        cities: listed.into_iter().collect(),
        claims,
        imposed: false,
        concession: None,
    })
}

/// [`terms`] with a payment.
pub(crate) fn terms_with(
    state: &GameState,
    proposer: PlayerId,
    to: TeamId,
    cities: &[CityId],
    concession: Option<Concession>,
) -> Result<Settlement, String> {
    let settlement = terms(state, proposer, to, cities)?;
    if let Some(c) = &concession {
        concessions::check(state, proposer, to, &settlement, c, Books::of(state))?;
    }
    Ok(Settlement {
        concession,
        ..settlement
    })
}

/// How many cities `team` owns, how many no army occupies, and how many `enemy` holds.
fn city_count(state: &GameState, team: TeamId, enemy: TeamId) -> (i32, i32, i32) {
    let (mut legal, mut free, mut taken) = (0, 0, 0);
    for c in state.cities.values().filter(|c| !c.owner.is_barbarian()) {
        if state.team_of(legal_owner(state, c)) != team {
            continue;
        }
        legal += 1;
        if c.occupied_from.is_none() {
            free += 1;
        } else if state.team_of(c.owner) == enemy {
            taken += 1;
        }
    }
    (legal, free, taken)
}

/// Every city `team` owns is occupied, and `enemy` holds at least one of them.
fn overrun((legal, free, taken): (i32, i32, i32)) -> bool {
    legal > 0 && free == 0 && taken > 0
}

/// Whether the map lets `team` dictate terms to `to`: the enemy has no free city left and `team`
/// does. Two teams that hold each other's last cities can't dictate to one another.
pub(crate) fn can_dictate(state: &GameState, team: TeamId, to: TeamId) -> bool {
    overrun(city_count(state, to, team)) && city_count(state, team, to).1 > 0
}

/// Why `player` can't impose Peace on `to` now, on terms that keep `cities`. It says nothing of
/// cities the player hasn't seen: that every city of an enemy is occupied is in its weariness.
pub fn impose_blocker(
    state: &GameState,
    player: PlayerId,
    to: TeamId,
    cities: &[CityId],
) -> Option<&'static str> {
    let team = state.team_of(player);
    let toll = state
        .diplomacy
        .as_ref()
        .and_then(|d| d.limited.toll(team, to));
    if toll.is_some_and(|t| waits(state, t)) {
        return Some("Peace can’t be imposed while either side holds its victory target");
    }
    if !overrun(city_count(state, to, team)) {
        return Some("First occupy every city they own, at least one of them yourself");
    }
    if city_count(state, team, to).1 == 0 {
        return Some("You need a free city of your own to impose Peace");
    }
    let held = |id: &CityId| {
        state
            .cities
            .get(id)
            .is_some_and(|c| state.team_of(c.owner) == team && c.occupied_from.is_some())
    };
    (!cities.iter().all(held)).then_some("An imposed Peace keeps only cities you occupy")
}

/// Whether `player` knows `city` exists: only a known city may be asked for.
pub fn knows_city(state: &GameState, player: PlayerId, city: &City) -> bool {
    state.map.index(city.pos).is_some_and(|i| {
        let p = state.player(player);
        p.explored.get(i) || p.tile_memory.get(i).is_some_and(Option::is_some)
    })
}

pub fn check_settlement(
    state: &GameState,
    player: PlayerId,
    to: TeamId,
    cities: &[CityId],
    concession: Option<Concession>,
) -> Result<(), String> {
    // Refuse an unknown city exactly as a missing one, so a guessed id tells nothing.
    if cities.iter().any(|id| {
        state
            .cities
            .get(id)
            .is_none_or(|c| !knows_city(state, player, c))
    }) {
        return Err("No such city".into());
    }
    terms_with(state, player, to, cities, concession).map(|_| ())
}

/// Next turn with an offer naming `cities` and a payment open before `to`, in place of any other
/// between the two, and that offer: what `to` would judge, to ask an AI before it is sent. If time
/// alone announces the War's Peace by then, that countdown has begun.
pub fn draft_offer(
    state: &GameState,
    proposer: PlayerId,
    to: TeamId,
    cities: &[CityId],
    concession: Option<Concession>,
) -> Option<(GameState, PeaceProposal)> {
    let from = state.team_of(proposer);
    let id = crate::diplomacy::ProposalId(u32::MAX);
    let mut offer = PeaceProposal {
        explanation: None,
        id,
        kind: TreatyKind::Peace,
        from,
        to,
        proposer,
        created_turn: state.turn + 1,
        respond_by: state.turn + crate::diplomacy::OFFER_TURNS,
        relation_version: 0,
        gold: 0,
        gold_per_turn: 0,
        food_per_turn: 0,
        resources: Vec::new(),
        consents: vec![from],
        settlement: Some(terms_with(state, proposer, to, cities, concession).ok()?),
        needs: vec![to],
        required_teams: Vec::new(),
    };
    let mut state = state.clone();
    let d = state.diplomacy.as_mut()?;
    offer.relation_version = d.relation(from, to)?.version;
    offer.respond_by = answer_by(d, &offer, offer.created_turn);
    d.proposals.retain(|p| pair(p.from, p.to) != pair(from, to));
    d.proposals.push(offer);
    state.turn += 1;
    let next_turn = state.turn;
    start_countdowns(&mut state, next_turn, &mut Vec::new());
    let open = &state.diplomacy.as_ref()?.proposals;
    let offer = open.iter().find(|p| p.id == id)?.clone();
    Some((state, offer))
}

/// Whether an offer's terms still describe the map; `promised` are the cities other settlements
/// took this turn, and `d` the treaties in force (taken out of `state` while a turn resolves).
pub(crate) fn stale(
    state: &GameState,
    d: Option<&DiplomacyState>,
    p: &PeaceProposal,
    promised: &BTreeSet<CityId>,
) -> Option<String> {
    let s = p.settlement.as_ref()?;
    if !state.player(p.proposer).alive {
        return Some("The empire that offered it has fallen".into());
    }
    let same = !s.cities.iter().any(|c| promised.contains(c))
        && terms(state, p.proposer, p.to, &s.cities)
            .is_ok_and(|now| (&now.cities, &now.claims) == (&s.cities, &s.claims));
    if !same {
        return Some(WAR_MOVED_ON.to_string());
    }
    let c = s.concession.as_ref()?;
    let books = Books {
        diplomacy: d,
        promised,
        ..Books::of(state)
    };
    concessions::check(state, p.proposer, p.to, s, c, books).err()
}

/// One side's weariness of one War, by cause. The total is capped at `WEARY`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weariness {
    pub total: i32,
    pub turns: i32,
    pub units: i32,
    pub cities: i32,
    /// Every city it owns is occupied: that alone is `WEARY`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overrun: bool,
}

/// `team`'s weariness of its War with `enemy`; `None` at Peace.
pub fn weariness(state: &GameState, team: TeamId, enemy: TeamId) -> Option<Weariness> {
    let d = state.diplomacy.as_ref()?;
    let toll = d.limited.toll(team, enemy)?;
    Some(weariness_of(state, toll, team, enemy, state.turn))
}

fn weariness_of(
    state: &GameState,
    toll: &WarToll,
    team: TeamId,
    enemy: TeamId,
    turn: u32,
) -> Weariness {
    let me = index(team, toll.a);
    let tally = city_count(state, team, enemy);
    let taken = u32::try_from(tally.2).unwrap_or(0);
    let count = |n: u32, each: i32| i32::try_from(n).unwrap_or(i32::MAX).saturating_mul(each);
    let turns = count(turn.saturating_sub(toll.since), WEARY_PER_TURN);
    let units = count(toll.units_lost[me], WEARY_PER_UNIT);
    let cities = count(toll.cities_destroyed[me] + taken, WEARY_PER_CITY);
    // Only an enemy that holds something of theirs can end it by overrunning them.
    let overrun = overrun(tally);
    let sum = turns.saturating_add(units).saturating_add(cities);
    Weariness {
        total: if overrun { WEARY } else { sum.min(WEARY) },
        turns,
        units,
        cities,
        overrun,
    }
}

/// The weariness that sets an empire's bill: its team's highest, over all its Wars.
pub fn highest_weariness(state: &GameState, player: PlayerId) -> i32 {
    let team = state.team_of(player);
    state.diplomacy.as_ref().map_or(0, |d| {
        d.limited
            .tolls
            .iter()
            .filter(|t| t.a == team || t.b == team)
            .map(|t| {
                let enemy = if t.a == team { t.b } else { t.a };
                weariness_of(state, t, team, enemy, state.turn).total
            })
            .max()
            .unwrap_or(0)
    })
}

/// What weariness takes from `gross` city Gold a turn.
pub fn gold_cut(state: &GameState, player: PlayerId, gross: i32) -> i32 {
    gross.max(0) * highest_weariness(state, player) / WEARY_GOLD_DIVISOR
}

/// `team`'s conquest points still remembered.
pub fn conquest_points(state: &GameState, team: TeamId) -> i32 {
    let ledger = state.diplomacy.as_ref();
    ledger.map_or(0, |d| points_in(&d.limited, team, state.turn))
}

fn points_in(limited: &LimitedWars, team: TeamId, turn: u32) -> i32 {
    limited
        .conquests
        .iter()
        .filter(|c| c.team == team && turn < c.turn + CONQUEST_TURNS)
        .map(|c| c.points)
        .sum()
}

/// The usual conquest points `city` costs whoever annexes it by a settlement.
pub fn city_points(city: &City) -> i32 {
    CITY_POINTS * (1 + i32::from(city.original_capital) + i32::from(city.occupied_from.is_none()))
}

/// The team the neighbours unite against for its conquests: the most points, ties to the lowest id.
pub fn conquest_target(state: &GameState) -> Option<TeamId> {
    conquest_target_in(state, state.diplomacy.as_ref().map(|d| &d.limited))
}

pub(crate) fn conquest_target_in(
    state: &GameState,
    limited: Option<&LimitedWars>,
) -> Option<TeamId> {
    let limited = limited?;
    let teams = state.teams().into_iter().filter(|t| state.team_alive(*t));
    most_feared(teams.map(|t| (t, points_in(limited, t, state.turn))))
}

/// The conqueror among `teams` with their conquest points: at [`CONQUEST_TARGET`] or more, the most
/// points, ties to the lowest id.
pub fn most_feared(teams: impl IntoIterator<Item = (TeamId, i32)>) -> Option<TeamId> {
    let over = teams.into_iter().filter(|(_, n)| *n >= CONQUEST_TARGET);
    over.max_by_key(|(t, points)| (*points, std::cmp::Reverse(*t)))
        .map(|(t, _)| t)
}

/// Whether `team` has met `target` and is near enough to act against it (or to be next).
pub(crate) fn within_reach(state: &GameState, team: TeamId, target: TeamId) -> bool {
    state
        .diplomacy
        .as_ref()
        .is_some_and(|d| d.met(team, target))
        && crate::diplomacy::pact::reach_percent(state, team, target) > 0
}

/// Whether this capture of `city` is the first of the War, which halves its people.
pub(crate) fn first_storm(state: &mut GameState, city: CityId, captor: PlayerId) -> bool {
    let by = state.team_of(captor);
    let Some(d) = state.diplomacy.as_mut() else {
        return true;
    };
    if d.limited.stormed.iter().any(|s| s.city == city) {
        return false;
    }
    d.limited.stormed.push(Stormed { city, by });
    true
}

/// A city that returns to its legal owner's team is that empire's capital again if it was the
/// first one and there is no other.
pub(crate) fn restore_capital(state: &mut GameState, city: CityId) {
    let Some(c) = state.cities.get(&city) else {
        return;
    };
    let owner = c.owner;
    if c.original_capital
        && c.founder == owner
        && !state
            .cities
            .values()
            .any(|o| o.owner == owner && o.is_capital)
    {
        state.cities.get_mut(&city).expect("checked").is_capital = true;
    }
}

/// Give `city` back whole. The units in it leave, unless a friend's army `freed` it.
pub(crate) fn send_home(
    state: &mut GameState,
    city: CityId,
    freed: bool,
    events: &mut Vec<Event>,
) -> Option<SettledCity> {
    let c = state.cities.get(&city)?;
    let row = SettledCity {
        city,
        name: c.name.clone(),
        legal: c.occupied_from?,
        holder: c.owner,
        to: c.occupied_from?,
    };
    if freed {
        crate::buy_city::hand_over(state, city, row.to, events);
    } else {
        crate::buy_city::transfer_city(state, city, row.to, events);
    }
    state.cities.get_mut(&city).expect("transferred").resistance = 0;
    restore_capital(state, city);
    Some(row)
}

/// An empire about to fall gives every city its army holds back to its legal owner.
pub(crate) fn release_occupations(state: &mut GameState, p: PlayerId, events: &mut Vec<Event>) {
    let held: Vec<CityId> = state
        .cities_of(p)
        .filter(|c| c.occupied_from.is_some())
        .map(|c| c.id)
        .collect();
    let returned: Vec<SettledCity> = held
        .into_iter()
        .filter_map(|c| send_home(state, c, false, events))
        .collect();
    if !returned.is_empty() {
        events.push(Event::WarSettled {
            ceded: Vec::new(),
            returned,
            forced: false,
            fallen: Some(p),
        });
    }
}

/// The fall of Constantinople: nobody is left to sign a Peace with, so each army that occupies one
/// of `fallen`'s cities owns it at once. The turn's end counts them as a Peace would (`count_gains`).
pub(crate) fn annex_fallen(state: &mut GameState, fallen: PlayerId, events: &mut Vec<Event>) {
    let mut ceded = Vec::new();
    for c in state.cities.values_mut() {
        if c.occupied_from != Some(fallen) {
            continue;
        }
        let points = city_points(c);
        c.occupied_from = None;
        c.razing = false;
        ceded.push((
            SettledCity {
                city: c.id,
                name: c.name.clone(),
                legal: fallen,
                holder: c.owner,
                to: c.owner,
            },
            points,
        ));
    }
    for (row, points) in &ceded {
        let team = state.team_of(row.to);
        if let Some(d) = state.diplomacy.as_mut() {
            *d.limited.annexed.entry(team).or_default() += points;
        }
    }
    if !ceded.is_empty() {
        events.push(Event::WarSettled {
            ceded: ceded.into_iter().map(|(row, _)| row).collect(),
            returned: Vec::new(),
            forced: false,
            fallen: Some(fallen),
        });
    }
}

/// Write down what this turn brought each team, weighed once by where it stands with every change of
/// this turn made: its Power and army as last published, and the cities as they are now.
fn count_gains(
    before: &GameState,
    state: &GameState,
    d: &mut DiplomacyState,
    gains: Gains,
    events: &mut Vec<Event>,
) {
    let turn = before.turn + 1;
    for (team, (cities, payments)) in gains {
        if cities + payments == 0 || !state.team_alive(team) {
            continue;
        }
        let mut rows = position::known(before, team);
        rows.retain(|r| state.player(r.player).alive);
        for r in &mut rows {
            r.cities = position::legal_cities(state, r.player);
        }
        let charge = conquest_charge::charge(&rows, team, cities, payments);
        let position = charge.position;
        let conquest = Conquest {
            team,
            turn,
            points: charge.points,
            cities,
            payments,
            weight: position.weight,
        };
        d.limited.conquests.push(conquest.clone());
        events.push(Event::ConquestsCounted {
            team,
            conquest,
            position,
            total: points_in(&d.limited, team, turn),
        });
    }
}

/// `unit` of `owner` falls in battle, and `by` had a part in it: once for each such enemy.
pub(crate) fn note_loss(state: &mut GameState, unit: UnitId, owner: PlayerId, by: PlayerId) {
    if owner.is_barbarian() || by.is_barbarian() {
        return;
    }
    let (owner, by) = (state.team_of(owner), state.team_of(by));
    if owner != by
        && let Some(d) = &mut state.diplomacy
    {
        d.limited.fallen.insert((owner, by, unit));
    }
}

/// The aircraft based in `city` are lost as `by` takes or destroys it. One already shot down in
/// the air this turn fell to whoever shot it.
pub(crate) fn note_hangar(state: &mut GameState, city: CityId, by: PlayerId) {
    let based = state.aircraft.iter().filter(|a| a.city == city);
    let shot_down = |id: &UnitId| {
        (state.diplomacy.as_ref()).is_some_and(|d| d.limited.fallen.iter().any(|f| f.2 == *id))
    };
    let planes: Vec<UnitId> = based.map(|a| a.id).filter(|id| !shot_down(id)).collect();
    let owner = state.cities[&city].owner;
    for plane in planes {
        note_loss(state, plane, owner, by);
    }
}

/// The usual conquest points for destroying `city`.
fn destroyed_points(city: &City) -> i32 {
    CITY_POINTS * (1 + i32::from(city.original_capital))
}

/// `by` sacks or razes `city` away; call before it goes. Razing a city your own team already owns is
/// no conquest.
pub(crate) fn note_destroyed(state: &mut GameState, city: CityId, by: PlayerId) {
    let c = &state.cities[&city];
    let points = destroyed_points(c);
    let legal = legal_owner(state, c);
    if legal.is_barbarian() || by.is_barbarian() {
        return;
    }
    let (legal, by) = (state.team_of(legal), state.team_of(by));
    if legal != by
        && let Some(d) = &mut state.diplomacy
    {
        d.limited.destroyed.push(Destroyed { legal, by, points });
    }
}

/// Count the units each side lost to the other this turn, the cities it destroyed, and those it kept
/// as Constantinople fell.
fn record_losses(d: &mut DiplomacyState, gains: &mut Gains) {
    let dead = std::mem::take(&mut d.limited.fallen);
    let destroyed = std::mem::take(&mut d.limited.destroyed);
    let mut at = |victim: TeamId, by: TeamId, f: &dyn Fn(&mut WarToll, usize)| {
        let (a, b) = pair(victim, by);
        if let Some(t) = d.limited.tolls.iter_mut().find(|t| (t.a, t.b) == (a, b)) {
            f(t, index(victim, a));
        }
    };
    for (victim, by, _) in &dead {
        at(*victim, *by, &|t, i| t.units_lost[i] += 1);
    }
    for c in &destroyed {
        at(c.legal, c.by, &|t, i| t.cities_destroyed[i] += 1);
    }
    for c in destroyed {
        gains.entry(c.by).or_default().0 += c.points;
    }
    for (team, points) in std::mem::take(&mut d.limited.annexed) {
        gains.entry(team).or_default().0 += points;
    }
}

/// Keep one toll per War between living teams: a new War starts one, Peace or a fall drops it.
fn sync_tolls(state: &GameState, d: &mut DiplomacyState, next_turn: u32) {
    let wars: Vec<(TeamId, TeamId)> = d
        .relations
        .iter()
        .filter(|r| r.state == crate::diplomacy::RelationState::War)
        .filter(|r| state.team_alive(r.a) && state.team_alive(r.b))
        .map(|r| pair(r.a, r.b))
        .collect();
    d.limited.tolls.retain(|t| wars.contains(&(t.a, t.b)));
    for (a, b) in wars {
        if d.limited.toll(a, b).is_none() {
            d.limited.tolls.push(WarToll {
                a,
                b,
                since: next_turn,
                units_lost: [0; 2],
                cities_destroyed: [0; 2],
                countdown: None,
            });
        }
    }
    d.limited.tolls.sort_by_key(|t| (t.a, t.b));
}

/// The occupations a countdown's end would settle for their holders if no offer were open: those
/// held at the announcement and still.
fn held_since_announcement(state: &GameState, toll: &WarToll) -> Vec<Claim> {
    let held = toll.countdown.as_ref().map_or(&[][..], |c| &c.held);
    occupations(state, toll.a, toll.b)
        .into_iter()
        .filter(|c| held.contains(c))
        .collect()
}

/// `toll` with the countdown time alone starts while an offer made now could still be open, if none
/// runs yet: more losses only bring it sooner.
fn with_due_countdown(state: &GameState, toll: &WarToll) -> WarToll {
    let mut toll = toll.clone();
    if toll.countdown.is_none() && !waits(state, &toll) {
        let window = state.turn + 1..=state.turn + crate::diplomacy::OFFER_TURNS;
        toll.countdown = window
            .into_iter()
            .find_map(|turn| tired_side(state, &toll, turn).map(|tired| (turn, tired)))
            .map(|(turn, tired)| Countdown {
                ends_turn: turn + COUNTDOWN_TURNS - 1,
                tired,
                held: occupations(state, toll.a, toll.b),
            });
    }
    toll
}

/// The side at full weariness on `turn`, the lower team id first.
fn tired_side(state: &GameState, t: &WarToll, turn: u32) -> Option<TeamId> {
    [(t.a, t.b), (t.b, t.a)]
        .into_iter()
        .find(|(team, enemy)| weariness_of(state, t, *team, *enemy, turn).total >= WEARY)
        .map(|(team, _)| team)
}

/// The cities each side keeps when a countdown runs out: `held_since_announcement`, less those the
/// holder's own offer gives back for nothing if it is still open at the announcement.
fn kept_at_expiry(state: &GameState, d: &DiplomacyState, toll: &WarToll) -> Vec<CityId> {
    let announced = toll
        .countdown
        .as_ref()
        .map_or(0, |c| c.ends_turn + 1 - COUNTDOWN_TURNS);
    let mut kept = held_since_announcement(state, toll);
    for p in d
        .proposals
        .iter()
        .filter(|p| p.kind == TreatyKind::Peace && pair(p.from, p.to) == (toll.a, toll.b))
        .filter(|p| p.respond_by >= announced)
    {
        // Cities offered for payment are given back only if it is agreed.
        let Some(s) = p.settlement.as_ref().filter(|s| s.concession.is_none()) else {
            continue;
        };
        if stale(state, Some(d), p, &BTreeSet::new()).is_some() {
            continue;
        }
        // An open offer can only shorten what its side keeps.
        let own = |c: &Claim| state.team_of(c.holder) == p.from;
        kept.retain(|c| !own(c) || s.cities.contains(&c.city));
    }
    kept.into_iter().map(|c| c.city).collect()
}

/// The Wars whose countdown runs out at the end of `turn`.
fn ending<'a>(
    state: &'a GameState,
    d: &'a DiplomacyState,
    turn: u32,
) -> impl Iterator<Item = &'a WarToll> {
    d.limited.tolls.iter().filter(move |t| {
        t.countdown.as_ref().is_some_and(|c| c.ends_turn <= turn)
            && !waits(state, t)
            && d.at_war(t.a, t.b)
    })
}

/// What `team` knows this turn's end will change, whatever anyone orders: the cities each side
/// keeps in its Wars that run out, and those its own armies finish burning down.
pub(crate) fn certain_gains(state: &GameState, team: TeamId) -> Vec<Gain> {
    let Some(d) = &state.diplomacy else {
        return Vec::new();
    };
    let burning = |c: &&City| {
        c.razing && c.population <= 1 && is_occupied(state, c) && state.team_of(c.owner) == team
    };
    let gone = state.cities.values().filter(burning).map(|c| (c, None));
    let wars = ending(state, d, state.turn).filter(|t| t.a == team || t.b == team);
    let kept = wars.flat_map(|t| kept_at_expiry(state, d, t));
    let kept = kept.map(|id| &state.cities[&id]);
    gone.chain(kept.map(|c| (c, Some(c.owner))))
        .map(|(c, to)| Gain::City {
            city: c.id,
            legal: legal_owner(state, c),
            holder: c.owner,
            to,
            by: state.team_of(c.owner),
            points: match to {
                Some(_) => city_points(c),
                None => destroyed_points(c),
            },
        })
        .collect()
}

/// The turn boundary, straight after `diplomacy::resolve_boundary` and before scoring: weary Wars end, settlements
/// move and return cities, and the tolls and countdowns are brought up to date. Returns whether
/// any city moved.
pub fn settle(before: &GameState, state: &mut GameState, events: &mut Vec<Event>) -> bool {
    let Some(mut d) = state.diplomacy.take() else {
        return false;
    };
    let turn = before.turn;
    let next_turn = turn + 1;
    // First, so a War declared this turn counts this turn's losses.
    sync_tolls(state, &mut d, next_turn);
    let mut gains = Gains::new();
    record_losses(&mut d, &mut gains);
    for r in d.concessions.iter().filter(|r| r.signed_turn == turn) {
        let team = state.team_of(r.terms.recipient);
        gains.entry(team).or_default().1 += r.points();
    }

    // Settlements signed this turn, in the order they were signed.
    let mut ceded: Vec<(CityId, PlayerId)> = Vec::new();
    for e in events.iter() {
        if let Event::ProposalAccepted { proposal, .. } = e
            && let Some(s) = &proposal.settlement
        {
            for id in &s.cities {
                let claim = s.claims.iter().find(|c| c.city == *id).expect("listed");
                let to = if claim.holder == claim.legal {
                    proposal.proposer
                } else {
                    claim.holder
                };
                ceded.push((*id, to));
            }
        }
    }

    // Wars whose countdown ran out.
    let due: Vec<WarToll> = ending(state, &d, turn).cloned().collect();
    for toll in &due {
        for id in kept_at_expiry(state, &d, toll) {
            ceded.push((id, state.cities[&id].owner));
        }
        crate::diplomacy::end_weary_war(&mut d, state, toll.a, toll.b, next_turn, events);
    }

    // Annex what was agreed, then send every other city home whose War is over.
    // One report for each War.
    let mut reports: BTreeMap<(TeamId, TeamId), (Vec<SettledCity>, Vec<SettledCity>)> =
        BTreeMap::new();
    for (id, to) in ceded {
        let Some(c) = state.cities.get(&id) else {
            continue;
        };
        let row = SettledCity {
            city: id,
            name: c.name.clone(),
            legal: legal_owner(state, c),
            holder: c.owner,
            to,
        };
        gains.entry(state.team_of(to)).or_default().0 += city_points(c);
        if c.occupied_from.is_some() {
            // Peace stops a raze, whoever gets the city.
            let c = state.cities.get_mut(&id).expect("checked");
            c.occupied_from = None;
            c.razing = false;
        } else {
            crate::buy_city::transfer_city(state, id, to, events);
            if crate::data::never_walls(
                state.setup.rule_experiments.faction_rules_off,
                state.player(to).faction,
            ) {
                crate::rules::battle::destroy_walls(state.cities.get_mut(&id).expect("checked"));
            }
        }
        let other = if row.holder == row.legal {
            to
        } else {
            row.holder
        };
        let war = pair(state.team_of(row.legal), state.team_of(other));
        reports.entry(war).or_default().0.push(row);
    }
    let home: Vec<CityId> = state
        .cities
        .values()
        .filter(|c| {
            c.occupied_from
                .is_some_and(|legal| !d.at_war(state.team_of(c.owner), state.team_of(legal)))
        })
        .map(|c| c.id)
        .collect();
    let stormed = std::mem::take(&mut d.limited.stormed);
    d.limited.stormed = stormed
        .into_iter()
        .filter(|s| {
            state.cities.get(&s.city).is_some_and(|c| {
                let legal = legal_owner(state, c);
                !legal.is_barbarian() && d.at_war(s.by, state.team_of(legal))
            })
        })
        .collect();
    d.limited
        .conquests
        .retain(|c| next_turn < c.turn + CONQUEST_TURNS);
    state.diplomacy = Some(d);
    for id in home {
        if let Some(row) = send_home(state, id, false, events) {
            let war = pair(state.team_of(row.legal), state.team_of(row.holder));
            reports.entry(war).or_default().1.push(row);
        }
    }
    let changed = !reports.is_empty();
    if changed {
        for (war, (ceded, returned)) in reports {
            events.push(Event::WarSettled {
                ceded,
                returned,
                forced: due.iter().any(|t| (t.a, t.b) == war),
                fallen: None,
            });
        }
        crate::rules::units::check_elimination(state, events);
        crate::diplomacy::tidy_after_settlements(state, next_turn, events);
    }
    if let Some(mut d) = state.diplomacy.take() {
        count_gains(before, state, &mut d, gains, events);
        sync_tolls(state, &mut d, next_turn);
        state.diplomacy = Some(d);
    }
    start_countdowns(state, next_turn, events);
    changed
}

/// A War's clock waits while either side holds its victory target (never after the game is won).
fn waits(state: &GameState, t: &WarToll) -> bool {
    !state.continued_after_victory
        && (state.vp_holds.contains_key(&t.a) || state.vp_holds.contains_key(&t.b))
}

fn start_countdowns(state: &mut GameState, next_turn: u32, events: &mut Vec<Event>) {
    let Some(d) = state.diplomacy.as_ref() else {
        return;
    };
    let mut new = Vec::new();
    for (i, t) in d.limited.tolls.iter().enumerate() {
        if t.countdown.is_some() || waits(state, t) {
            continue;
        }
        if let Some(tired) = tired_side(state, t, next_turn) {
            new.push((
                i,
                Countdown {
                    ends_turn: next_turn + COUNTDOWN_TURNS - 1,
                    tired,
                    held: occupations(state, t.a, t.b),
                },
            ));
        }
    }
    let d = state.diplomacy.as_mut().expect("checked above");
    for (i, countdown) in new {
        let t = &mut d.limited.tolls[i];
        // A last chance to agree: a refusal just before the announcement doesn't close the talks.
        d.peace_cooldowns
            .retain(|c| c.kind != TreatyKind::Peace || pair(c.from, c.to) != (t.a, t.b));
        events.push(Event::WarWearied {
            a: t.a,
            b: t.b,
            tired: countdown.tired,
            ends_turn: countdown.ends_turn,
        });
        let last = countdown.ends_turn;
        // An offer made as Peace was announced says its new last day too.
        let made = events.iter_mut().filter_map(|e| match e {
            Event::ProposalCreated { proposal } => Some(proposal),
            _ => None,
        });
        for p in d.proposals.iter_mut().chain(made) {
            if p.kind == TreatyKind::Peace && pair(p.from, p.to) == (t.a, t.b) {
                p.respond_by = last;
            }
        }
        t.countdown = Some(countdown);
    }
}

/// The last turn on which `p` can be answered. In a War's last turns that is the War's own last
/// turn, however long the offer would stand otherwise: it still counts then (`kept_at_expiry`).
pub(crate) fn answer_by(d: &DiplomacyState, p: &PeaceProposal, turn: u32) -> u32 {
    let last = d
        .limited
        .toll(p.from, p.to)
        .filter(|_| p.kind == TreatyKind::Peace)
        .and_then(|t| t.countdown.as_ref());
    last.map_or(p.respond_by, |c| c.ends_turn.max(turn))
}

/// Whether the War between `a` and `b` ends this turn, so a new offer could never be answered.
pub(crate) fn last_turn(state: &GameState, a: TeamId, b: TeamId) -> bool {
    let d = state.diplomacy.as_ref();
    d.and_then(|d| d.limited.toll(a, b)).is_some_and(|t| {
        !waits(state, t)
            && t.countdown
                .as_ref()
                .is_some_and(|c| c.ends_turn <= state.turn)
    })
}

/// Why no Peace can be offered on a War's last turn.
pub const TOO_LATE: &str = "Peace comes at the end of this turn: it’s too late for an offer";

/// Whether a refused or lapsed Peace offer between these teams starts no cooldown.
pub fn counting_down(d: &DiplomacyState, a: TeamId, b: TeamId) -> bool {
    d.limited.toll(a, b).is_some_and(|t| t.countdown.is_some())
}

/// The public facts, and what each of the viewer's Wars could be settled for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitedWarsView {
    /// The living empires the viewer has met, and its own: what its conquests are weighed against.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standings: Vec<Standing>,
    /// Every team with remembered conquests, the most first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conquests: Vec<ConquestView>,
    /// Points at which the neighbours may unite.
    pub target: i32,
    /// Turns a conquest is remembered.
    pub memory: u32,
    /// A team near victory: the neighbours unite against it before any conqueror.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_target: Option<TeamId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wars: Vec<WarFront>,
    /// The share of city Gold the viewer loses to weariness this turn, in percent.
    pub gold_percent: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConquestView {
    pub team: TeamId,
    pub points: i32,
    /// Those still remembered when a Peace signed this turn takes effect, and one offered this
    /// turn (a turn later): older conquests may be forgotten first.
    pub at_signing: i32,
    pub at_answer: i32,
    /// The viewer's own team only: each turn's conquests, forgotten `memory` turns after.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earned: Vec<Conquest>,
}

impl ConquestView {
    /// The viewer's points still remembered on `turn`.
    pub fn remembered(&self, turn: u32) -> i32 {
        let gone = (self.earned.iter()).filter(|c| c.turn + CONQUEST_TURNS <= turn);
        self.points - gone.map(|c| c.points).sum::<i32>()
    }
}

impl LimitedWarsView {
    /// The team of an empire in `standings`.
    fn team_of(&self, p: PlayerId) -> Option<TeamId> {
        let row = self.standings.iter().find(|r| r.player == p)?;
        Some(row.team)
    }

    /// The owner of each listed city of `front` by law now, and under terms from `asker` that name
    /// `cities`: a city nobody took goes to `asker`.
    pub fn moves<'a>(
        front: &'a WarFront,
        cities: &'a BTreeSet<CityId>,
        asker: PlayerId,
    ) -> impl Iterator<Item = (&'a ClaimView, PlayerId)> {
        (front.cities.iter())
            .filter(|c| cities.contains(&c.city))
            .map(move |c| (c, if c.holder == c.legal { asker } else { c.holder }))
    }

    /// The conquest points `team` would get from terms from `asker` with `enemy`, at the position
    /// they leave it in. `payment` is what it is paid (`Concession::points`), and `answered` whether
    /// the terms still need an answer next turn. Another Peace on the same turn can change it.
    pub fn forecast(
        &self,
        enemy: TeamId,
        team: TeamId,
        asker: PlayerId,
        cities: &BTreeSet<CityId>,
        payment: i32,
        answered: bool,
    ) -> Option<Forecast> {
        let front = self.wars.iter().find(|w| w.enemy == enemy)?;
        let moves: Vec<_> = Self::moves(front, cities, asker).collect();
        let gained: Vec<&ClaimView> = (moves.iter())
            .filter(|(_, to)| self.team_of(*to) == Some(team))
            .map(|(c, _)| *c)
            .collect();
        let usual = gained.iter().map(|c| c.points).sum();
        let rows = position::after(
            &self.standings,
            moves.iter().map(|(c, to)| (c.legal, Some(*to))),
        );
        let position = position::position(&rows, team);
        let points = position::weighed(usual + payment, position.weight);
        let row = self.conquests.iter().find(|c| c.team == team);
        let before = row.map_or(0, |c| if answered { c.at_answer } else { c.at_signing });
        Some(Forecast {
            team,
            cities: usual,
            payment,
            position,
            points,
            before,
            after: before + points,
            estimate: enemy == team,
            gained: gained.iter().map(|c| c.city).collect(),
        })
    }
}

/// One War of the viewer's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarFront {
    pub enemy: TeamId,
    pub mine: Weariness,
    pub theirs: Weariness,
    /// Peace comes at the end of this turn, whoever signs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_turn: Option<u32>,
    /// Not announced yet, but time alone brings Peace by the end of this turn, soon enough that an
    /// offer made now could still be open then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_turn: Option<u32>,
    /// The clock waits: a side holds its victory target.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits: bool,
    /// The conquests the viewer's team and the enemy will still have counted against them when that
    /// Peace comes, announced or due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_deadline: Option<[i32; 2]>,
    /// Every city the two could settle: the occupied ones, then those the viewer may ask for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cities: Vec<ClaimView>,
    /// The viewer may impose Peace on this enemy now (`impose_blocker`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub impose: bool,
    /// This enemy may impose Peace on the viewer now, as far as the viewer can tell.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imposed_on: bool,
    /// Enemy empires whose every city is among `cities`: terms that take them all put that empire
    /// out of the game. A player told so must be told the truth, so this says it even when the
    /// viewer hasn't seen who holds the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_cities: Vec<PlayerId>,
    /// What limits a payment for a city handed back (`concessions`): one row for each pair of
    /// empires that could agree one. Empty with deals off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payments: Vec<concessions::PaymentView>,
    /// Third teams that could pledge against the viewer if it reached the target, and against the
    /// enemy. The two sides of a Peace are bound by its truce, so neither is named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joiners: Vec<TeamId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enemy_joiners: Vec<TeamId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimView {
    pub city: CityId,
    pub name: String,
    pub legal: PlayerId,
    pub holder: PlayerId,
    /// The usual conquest points for the empire that gets it (`LimitedWarsView::forecast` weighs
    /// them).
    pub points: i32,
    /// Its holder keeps it if nobody signs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// Its holder's own open offer is all that gives it back then: declining that offer, or
    /// withdrawing it, lets the holder keep it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waived: bool,
}

/// What taking a Byzantium's capital this turn would count against the viewer's team
/// (`fall_forecast`).
pub(crate) struct FallForecast {
    /// The usual points of the cities it gets.
    pub points: i32,
    /// Every empire it knows, once Byzantium is gone and each city is where the fall leaves it.
    pub standings: Vec<Standing>,
    pub joiners: Vec<TeamId>,
    /// Teams missing from `joiners` may be in reach, by cities the viewer has not seen.
    pub others: bool,
}

/// The points the fall of Byzantium's `capital` charges `me`'s team (`annex_fallen`), and who could
/// then unite against it, from the cities each holds after the fall. Byzantium signs no truce, so a
/// teammate that outlives it may join too. Built only from the cities in `known` (`me`'s view) and
/// public facts: the neighbours the Peace table already names, who holds a rival's first capital,
/// and city counts. None for Byzantium's own team.
pub(crate) fn fall_forecast(
    state: &GameState,
    me: PlayerId,
    byz: PlayerId,
    capital: CityId,
    known: &[crate::view::CityView],
) -> Option<FallForecast> {
    let d = state.diplomacy.as_ref()?;
    let (team, theirs) = (state.team_of(me), state.team_of(byz));
    if team == theirs {
        return None;
    }
    let taken = state.cities.get(&capital)?;
    let known: BTreeSet<CityId> = known.iter().map(|c| c.id).collect();
    let sees = |c: &City| known.contains(&c.id);
    let fate = |c: &City| crate::buy_city::fate(state, c, false, |p| p == byz);
    // By then an army holds the capital, so it no longer counts as one nobody took.
    let annexed = |c: &City| CITY_POINTS * (1 + i32::from(c.original_capital));
    let sacked = crate::rules::battle::celts_sack(state, me, taken);
    let mut points = annexed(taken);
    // Whose each city is by law afterwards: Byzantium itself is out of the comparison.
    let mut owners = vec![me; usize::from(!sacked)];
    for c in state.cities.values().filter(|c| c.id != capital) {
        // Who holds a rival's first capital is public (`scoring::capitals_held`).
        let public = c.original_capital && state.team_of(c.founder) != theirs;
        if !sees(c) && !public {
            continue;
        }
        if c.occupied_from == Some(byz) {
            points += i32::from(state.team_of(c.owner) == team) * city_points(c);
            owners.push(c.owner);
        } else if c.owner == byz && c.occupied_from.is_none() {
            match fate(c) {
                Fate::Taken => {
                    points += annexed(c);
                    owners.push(me);
                }
                Fate::Home(p) => owners.push(p),
                Fate::Lost => {}
            }
        }
    }
    let mut rows = position::known(state, team);
    rows.retain(|r| r.player != byz);
    for r in &mut rows {
        r.cities += owners.iter().filter(|p| **p == r.player).count() as i32;
    }
    let after = |c: &City| {
        if c.id == capital {
            return (!sacked).then_some(team);
        }
        if !sees(c) {
            return None;
        }
        if c.owner != byz {
            return Some(state.team_of(c.owner));
        }
        match fate(c) {
            Fate::Taken => Some(team),
            Fate::Home(p) => Some(state.team_of(p)),
            Fate::Lost => None,
        }
    };
    // Those the viewer's Peace table with Byzantium already names stay in reach: neither side of
    // the pair loses a city.
    let at_table = (d.limited.tolls.iter()).any(|t| pair(t.a, t.b) == pair(team, theirs));
    let named = if at_table {
        joiners(state, d, team, theirs, team)
    } else {
        Vec::new()
    };
    let unseen = |t: TeamId| {
        (state.cities.values()).any(|c| !sees(c) && (c.owner == byz || state.team_of(c.owner) == t))
    };
    let mut out = FallForecast {
        points,
        standings: rows,
        joiners: Vec::new(),
        others: false,
    };
    for t in state.teams() {
        let survives = (state.players.iter()).any(|p| p.team == t && p.id != byz && p.alive);
        if t == team || !survives || !could_join(d, t, team) {
            continue;
        }
        if named.contains(&t) || crate::diplomacy::pact::reach_with(state, t, team, after) > 0 {
            out.joiners.push(t);
        } else {
            out.others |= unseen(t);
        }
    }
    Some(out)
}

/// The third teams, neither `viewer` nor `enemy`, that could unite against `target`.
fn joiners(
    state: &GameState,
    d: &DiplomacyState,
    viewer: TeamId,
    enemy: TeamId,
    target: TeamId,
) -> Vec<TeamId> {
    state
        .teams()
        .into_iter()
        .filter(|t| {
            *t != viewer
                && *t != enemy
                && state.team_alive(*t)
                && d.met(viewer, *t)
                && could_join(d, *t, target)
                && within_reach(state, *t, target)
        })
        .collect()
}

/// Whether `team` has met `target` and is not its ally.
fn could_join(d: &DiplomacyState, team: TeamId, target: TeamId) -> bool {
    d.met(team, target)
        && d.relation(team, target)
            .is_none_or(|r| r.state != crate::diplomacy::RelationState::Alliance)
}

pub fn view(state: &GameState, me: PlayerId) -> Option<LimitedWarsView> {
    let d = state.diplomacy.as_ref()?;
    let team = state.team_of(me);
    let mut conquests: Vec<ConquestView> = state
        .teams()
        .into_iter()
        .filter(|t| state.team_alive(*t))
        .map(|t| ConquestView {
            team: t,
            points: points_in(&d.limited, t, state.turn),
            at_signing: points_in(&d.limited, t, state.turn + 1),
            at_answer: points_in(&d.limited, t, state.turn + 2),
            earned: (d.limited.conquests.iter())
                .filter(|c| t == team && c.team == t && state.turn < c.turn + CONQUEST_TURNS)
                .cloned()
                .collect(),
        })
        .filter(|c| c.points > 0)
        .collect();
    conquests.sort_by_key(|c| (std::cmp::Reverse(c.points), c.team));
    let wars = d
        .limited
        .tolls
        .iter()
        .filter(|t| (t.a == team || t.b == team) && state.team_alive(t.a) && state.team_alive(t.b))
        .map(|t| {
            let enemy = if t.a == team { t.b } else { t.a };
            let occupied = occupations(state, team, enemy);
            let due = with_due_countdown(state, t);
            let held = due
                .countdown
                .as_ref()
                .map(|_| kept_at_expiry(state, d, &due));
            let since = held_since_announcement(state, &due);
            let row = |c: &City, legal: PlayerId, kept: bool| ClaimView {
                city: c.id,
                name: c.name.clone(),
                legal,
                holder: c.owner,
                points: city_points(c),
                kept,
                waived: !kept && since.iter().any(|s| s.city == c.id),
            };
            let mut cities: Vec<ClaimView> = occupied
                .iter()
                .map(|claim| {
                    let kept = held.as_ref().is_none_or(|h| h.contains(&claim.city));
                    row(&state.cities[&claim.city], claim.legal, kept)
                })
                .collect();
            cities.extend(
                state
                    .cities
                    .values()
                    .filter(|c| {
                        demand_blocker(state, me, enemy, c).is_none() && knows_city(state, me, c)
                    })
                    .map(|c| row(c, c.owner, false)),
            );
            let on_table: BTreeSet<CityId> = cities.iter().map(|c| c.city).collect();
            let last_cities = (state.players.iter())
                .filter(|p| p.alive && p.team == enemy)
                .map(|p| p.id)
                .filter(|p| {
                    let owned = |c: &&City| legal_owner(state, c) == *p;
                    (state.cities.values().filter(owned)).all(|c| on_table.contains(&c.id))
                })
                .collect();
            WarFront {
                enemy,
                last_cities,
                payments: concessions::payment_views(state, me, &occupied, &on_table),
                mine: weariness_of(state, t, team, enemy, state.turn),
                theirs: weariness_of(state, t, enemy, team, state.turn),
                // Overdue once a victory hold that stopped the clock breaks: then it is this turn.
                ends_turn: t.countdown.as_ref().map(|c| c.ends_turn.max(state.turn)),
                due_turn: due
                    .countdown
                    .as_ref()
                    .filter(|_| t.countdown.is_none())
                    .map(|c| c.ends_turn),
                at_deadline: due.countdown.as_ref().map(|c| {
                    let peace = c.ends_turn.max(state.turn) + 1;
                    [team, enemy].map(|side| points_in(&d.limited, side, peace))
                }),
                waits: waits(state, t),
                cities,
                impose: impose_blocker(state, me, enemy, &[]).is_none(),
                // Not their own lack of a free city, unless our army holds one: we may not know it.
                imposed_on: !waits(state, t)
                    && overrun(city_count(state, team, enemy))
                    && !overrun(city_count(state, enemy, team)),
                joiners: joiners(state, d, team, enemy, team),
                enemy_joiners: joiners(state, d, team, enemy, enemy),
            }
        })
        .collect();
    Some(LimitedWarsView {
        standings: position::known(state, team),
        conquests,
        target: CONQUEST_TARGET,
        memory: CONQUEST_TURNS,
        first_target: crate::diplomacy::pact::near_victory(state),
        wars,
        gold_percent: if crate::data::no_gold_rules(
            state.setup.rule_experiments.faction_rules_off,
            state.player(me).faction,
        ) {
            0
        } else {
            highest_weariness(state, me) * 100 / WEARY_GOLD_DIVISOR
        },
    })
}
