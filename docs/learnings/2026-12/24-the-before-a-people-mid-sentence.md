# "the Mongols" needs its own capital after a full stop (2026-12-24)

The turn report's `who`, `whom` and possessives return "the Mongols". `line()` capitalizes only the start of a line, so a
second sentence, or a detail, that opens with a name must do it itself (`cap`). In Rust, pass the bare name
(`empire_of`) to `verb_for` and `plural_people`: they don't accept "the " in front. The web's `pluralPeople` does.
