# "the Mongols" needs its own capital after a full stop (2026-12-24)

The turn report's `who`, `whom` and possessives return "the Mongols". `line()` capitalizes only the start of a line, so a
second sentence, or a detail, that opens with a name must do it itself (`cap`). In Rust, pass the bare name to
`plural_people`: it doesn't accept "the " in front. The web's `pluralPeople` does.
