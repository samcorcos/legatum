//! Core's reasons as a report line says them: seat names become empires, unit ids become units, and a city's
//! refused production reads as city news (`renamePlayers`, `renameSubject`, `cityProductionFailure` and
//! `plainBlocker` in `app/src/format.ts`, `victorySuffix` in `app/src/victoryReason.ts`).

use super::Ctx;
use super::names::{lower, possessive_of, thousands, with_the};
use crate::diplomacy::plural_people;
use crate::founding::empire_if_met;
use legatum_core::view::PlayerPublic;
use legatum_core::{PlayerId, UnitId};

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The digits `text` starts with, and the rest.
fn number(text: &str) -> Option<(&str, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    (end > 0).then(|| text.split_at(end))
}

/// `text` split at the first `mark` with something before it.
fn split_after<'t>(text: &'t str, mark: &str) -> Option<(&'t str, &'t str)> {
    let first = text.chars().next()?.len_utf8();
    let at = first + text[first..].find(mark)?;
    Some((&text[..at], &text[at + mark.len()..]))
}

impl Ctx<'_> {
    /// Seats by name, the longest first, so "AI 12" is never read as "AI 1".
    fn seats(&self) -> Vec<&PlayerPublic> {
        let mut seats: Vec<_> = self.after.players.iter().collect();
        seats.sort_by_key(|p| std::cmp::Reverse(p.name.encode_utf16().count()));
        seats
    }

    /// A core reason with the empires' names: "AI 3's Scout" is "Sparta's Scout", "Alex was" is "you were".
    pub fn rename(&self, text: &str) -> String {
        let mut out = self.rename_subject(text);
        for p in self.seats() {
            let owner = if p.id == self.me() {
                "your ".to_string()
            } else {
                format!(
                    "{} ",
                    possessive_of(&with_the(&empire_if_met(self.after, p.id)))
                )
            };
            out = replace_owner(&out, &format!("{}'s ", p.name), &owner);
        }
        out
    }

    fn rename_subject(&self, text: &str) -> String {
        const VERBS: [&str; 5] = ["was", "were", "could not", "brought", "took"];
        let seats = self.seats();
        for p in &seats {
            let Some(rest) = text
                .strip_prefix(p.name.as_str())
                .and_then(|t| t.strip_prefix(' '))
            else {
                continue;
            };
            let Some((verb, rest)) = VERBS
                .iter()
                .find_map(|v| Some((*v, rest.strip_prefix(v)?.strip_prefix(' ')?)))
            else {
                continue;
            };
            if seats.iter().filter(|o| o.name == p.name).count() != 1 {
                return text.into();
            }
            let (name, plural) = if p.id == self.me() {
                ("you".into(), true)
            } else {
                let empire = empire_if_met(self.after, p.id);
                (with_the(&empire), plural_people(&empire))
            };
            let verb = if verb == "was" && plural {
                "were"
            } else {
                verb
            };
            return format!("{name} {verb} {rest}");
        }
        text.into()
    }

    /// A unit core names by id, by its kind and place: "Your Settler at Brasslock".
    fn unit_by_id(&self, id: &str, owner: PlayerId) -> String {
        let id = UnitId(id.parse().unwrap_or(u32::MAX));
        let place = self
            .unit_pos(id)
            .map(|h| format!(" {}", self.at(h)))
            .unwrap_or_default();
        format!("{}{place}", self.unit(id, owner, None))
    }

    /// Every "Settler 62", "Unit 62" and "unit 62" by its kind and place, then the empires' names.
    fn name_units(&self, text: &str, owner: PlayerId) -> String {
        let mut out = String::new();
        let mut rest = text;
        'text: while let Some(c) = rest.chars().next() {
            if !out.chars().next_back().is_some_and(is_word) || out.is_empty() {
                for word in ["Settler ", "Unit ", "unit "] {
                    if let Some((id, after)) = rest.strip_prefix(word).and_then(number)
                        && !after.starts_with(is_word)
                    {
                        out.push_str(&lower(self.unit_by_id(id, owner)));
                        rest = after;
                        continue 'text;
                    }
                }
            }
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
        self.rename(&out)
    }

    /// The text of a failed order.
    pub fn order_failed(&self, player: PlayerId, reason: &str) -> String {
        // A reason that starts with the unit is the whole sentence.
        let lead = ["Settler ", "Unit "]
            .iter()
            .find_map(|w| reason.strip_prefix(w).and_then(number))
            .and_then(|(id, rest)| {
                let (colon, rest) = match rest.strip_prefix(':') {
                    Some(rest) => (":", rest),
                    None => ("", rest),
                };
                Some((id, colon, rest.strip_prefix(' ')?))
            });
        if let Some((id, colon, rest)) = lead {
            let unit = self.unit_by_id(id, player);
            return format!("{unit}{colon} {}", self.name_units(rest, player));
        }
        let named = self.name_units(reason, player);
        if player == self.me() {
            format!("Order failed: {named}")
        } else {
            format!("{}: order failed: {named}", self.who(player))
        }
    }
}

/// Every `name` ("AI 3's ") that starts the text or follows a character no word holds.
fn replace_owner(text: &str, name: &str, with: &str) -> String {
    let mut out = String::new();
    let (mut done, mut from) = (0, 0);
    while let Some(at) = text[from..].find(name).map(|n| from + n) {
        let starts = at == 0
            || text[done..at]
                .chars()
                .next_back()
                .is_some_and(|c| !is_word(c));
        if starts {
            out.push_str(&text[done..at]);
            out.push_str(with);
            done = at + name.len();
            from = done;
        } else {
            from = at + text[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out.push_str(&text[done..]);
    out
}

/// "Pikeman needs population 4 (currently 2)", or "Requires population ...": the two numbers.
fn population_gate(reason: &str) -> Option<(&str, &str)> {
    let rest = match reason.strip_prefix("Requires population ") {
        Some(rest) => rest,
        None => {
            let (item, rest) = split_after(reason, " needs population ")?;
            if !item.starts_with(is_word) || !item.chars().all(|c| is_word(c) || c == ' ') {
                return None;
            }
            rest
        }
    };
    let (needs, rest) = number(rest)?;
    let (has, rest) = number(rest.strip_prefix(" (currently ")?)?;
    (rest == ")").then_some((needs, has))
}

/// A blocker inside a sentence: "it needs 2 population and the city has 1".
fn plain_blocker(reason: &str) -> String {
    let text = match population_gate(reason) {
        Some((needs, has)) => format!("it needs {needs} population and the city has {has}"),
        None => reason.to_string(),
    };
    let mut chars = text.chars();
    let text = match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_ascii_uppercase() && b.is_ascii_lowercase() => {
            format!("{}{}", a.to_ascii_lowercase(), &text[1..])
        }
        _ => text,
    };
    // The caller's sentence already has its colon.
    let text = match text.split_once(" to spare: ") {
        Some((what, rest)) if what.starts_with("no ") && rest.starts_with("all ") => rest.into(),
        _ => text,
    };
    text.trim_end_matches('.').to_string()
}

/// A city's production change it didn't choose, which core reports as a failed order: the city, and the news.
pub fn city_production_failure(reason: &str) -> Option<(&str, String)> {
    if let Some((city, rest)) = split_after(reason, " can no longer produce ")
        && let Some((item, why)) = split_after(rest, ": ")
        && !why.is_empty()
    {
        let banked = why
            .strip_suffix(" Production stays banked")
            .and_then(|w| w.rsplit_once("; its "))
            .filter(|(why, n)| {
                !why.is_empty() && number(n).is_some_and(|(_, rest)| rest.is_empty())
            });
        let (why, kept) = match banked {
            Some((why, n)) => (
                why,
                format!("Its {n} Production stays banked for the {item}. "),
            ),
            None => (why, String::new()),
        };
        let why = plain_blocker(why);
        return Some((
            city,
            format!("{city} can no longer build {item}: {why}. {kept}Choose a new build."),
        ));
    }
    let (city, rest) = split_after(reason, " skipped queued ")?;
    let (item, why) = split_after(rest, ": ").filter(|(_, why)| !why.is_empty())?;
    let text = match why
        .strip_suffix("; kept in queue")
        .filter(|w| !w.is_empty())
    {
        Some(why) => {
            let why = plain_blocker(why);
            let why = why
                .strip_suffix(": move a unit away from the city")
                .unwrap_or(&why);
            format!(
                "{city}'s queued {item} is waiting: {why}. It stays in the queue and starts by itself once it can."
            )
        }
        None => format!(
            "{city} dropped {item} from its plan: {}.",
            plain_blocker(why)
        ),
    };
    Some((city, text))
}

/// How the game was won, from core's reason (which opens with seat names the line leaves out).
pub fn victory_suffix(reason: &str) -> String {
    let digits = |t: &str| number(t).is_some_and(|(_, rest)| rest.is_empty());
    if let Some((_, held)) = reason.rsplit_once(" held ")
        && let Some((vp, rest)) = held.split_once(" of ")
        && let Some((target, rest)) = rest.split_once(" VP for ")
        && let Some(turns) = rest.strip_suffix(" turns")
        && [vp, target, turns].into_iter().all(digits)
    {
        return format!(" by holding {vp} of {target} VP for {turns} turns");
    }
    let at_limit = |mark: &str| {
        let (_, n) = reason
            .strip_suffix(") at the turn limit")?
            .rsplit_once(mark)?;
        digits(n).then_some(n)
    };
    if let Some(vp) = at_limit(" has the most VP (") {
        return format!(" with the most VP ({vp}) at the turn limit");
    }
    if let Some(score) = at_limit(" has the highest score (").and_then(|n| n.parse().ok()) {
        return format!(
            " with the highest score ({}) at the turn limit",
            thousands(score)
        );
    }
    if reason.ends_with(" holds the last capital: every rival's capital has fallen") {
        " by holding the last capital".into()
    } else if reason.ends_with(" is the last team standing") {
        " as the last team standing".into()
    } else {
        String::new()
    }
}

/// Whether an attack's target rode away or took shelter before the attacker reached it.
pub fn quarry_escaped(reason: &str) -> bool {
    [
        " rode away before your ",
        " took shelter in a city before your ",
    ]
    .iter()
    .any(|mark| {
        reason
            .split_once(mark)
            .and_then(|(_, rest)| rest.strip_suffix(" reached it."))
            .is_some_and(|unit| !unit.is_empty())
    })
}

/// "(-2" as "(−2": a true minus before a number.
pub fn true_minus(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let sign = *c == '-'
                && i > 0
                && matches!(chars[i - 1], ' ' | '(')
                && chars.get(i + 1).is_some_and(char::is_ascii_digit);
            if sign { '−' } else { *c }
        })
        .collect()
}
