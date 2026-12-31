//! Small helpers for naming empires and things in a sentence (TS `withThe` and `withArticle`).

use legatum_core::Faction;

/// The text with its first letter a capital.
pub fn cap(text: &str) -> String {
    let mut c = text.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// TS `withArticle`: "an Archer", "a Scout".
pub fn with_article(name: &str) -> String {
    let vowel = name.starts_with(['A', 'E', 'I', 'O', 'U', 'a', 'e', 'i', 'o', 'u']);
    format!("{} {name}", if vowel { "an" } else { "a" })
}

/// TS `withThe`: the peoples named in the plural take an article mid-sentence. A team of two, "Mongols & Rome",
/// reads "the Mongols and Rome".
pub fn with_the(name: &str) -> String {
    let empire = |n: &str| {
        Faction::ALL
            .iter()
            .any(|f| n.split(" · ").next() == Some(legatum_core::data::faction_name(*f)))
    };
    let team: Vec<&str> = name.split(" & ").collect();
    if let [first @ .., last] = &team[..]
        && !first.is_empty()
        && team.iter().all(|n| empire(n))
    {
        let first: Vec<String> = first.iter().map(|n| with_the(n)).collect();
        return format!("{} and {}", first.join(", "), with_the(last));
    }
    match name.split(" · ").next() {
        // `PEOPLE_NAME`'s values that are also empire names.
        Some("Mongols" | "Aztecs" | "Celts" | "Inca") => format!("the {name}"),
        _ => name.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::with_the;

    #[test]
    fn a_people_takes_the_and_a_team_of_two_is_joined_with_and() {
        assert_eq!(with_the("Celts · AI 2"), "the Celts · AI 2");
        assert_eq!(with_the("Rome"), "Rome");
        assert_eq!(with_the("Mongols & Aztecs"), "the Mongols and the Aztecs");
        assert_eq!(
            with_the("Mongols & Rome & Celts"),
            "the Mongols, Rome and the Celts"
        );
        assert_eq!(with_the("Rome · Ann & Bo"), "Rome · Ann & Bo");
    }
}
