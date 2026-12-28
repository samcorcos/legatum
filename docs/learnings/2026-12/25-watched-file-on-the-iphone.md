# The iPhone refuses a watched game's file; it never plays it (2026-12-25)

A review of #3096 read `first_human().unwrap_or(0)` in `crates/native/src/session.rs` as opening an AI vs AI file in
the first empire's seat, over the player's last game. It doesn't: that line only picks whose queued orders come back.
`ClientSession::start` then refuses a game with no human seat, so nothing is opened and nothing is saved.

What was wrong was the message. The engine's reason was unknown to `load_error_message`, so the player read only "The
saved game could not be opened." A new reason to refuse a save needs its own line there, or it falls into that one.
