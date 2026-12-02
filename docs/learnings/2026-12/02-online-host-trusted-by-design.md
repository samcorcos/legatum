## 2026-12-02: The online host is trusted by design

- Online play keeps the host-runs-the-game model: the host's tab holds the authoritative engine and can change any seat's orders or see the whole state. This is accepted and stated in the Guide (Multiplayer · Host Game) rather than mitigated.
- Options that were weighed and not taken: a neutral referee (the engine in a Durable Object) and post-game tamper evidence (guests keep their own order log; at the end the host reveals the tape and the turn-hash key and each guest replays to check). Either can be revisited if competitive online play with strangers becomes a goal.
- What the engine does guarantee against a guest is in `docs/learnings/2026-12/01-online-host-trust-boundaries.md`.
