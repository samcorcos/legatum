# Online turns skip whatever only End turn does

2026-12-22. On the native screens a turn ends in two places: `ClientSession::end_turn` for a game on this phone, and
`ClientSession::remote_view` for an online game (the host sends the next view and the turn's events). Game moments were
added to the first only, so online players saw no era, wonder or loss. Anything new that happens when a turn resolves
must go in both. The test is `both_phones_show_the_end_of_an_online_game` in `crates/native/tests/online.rs`.
