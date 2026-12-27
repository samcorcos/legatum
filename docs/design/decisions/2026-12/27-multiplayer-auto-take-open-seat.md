# Multiplayer: automatically fill an open seat on join

On 2026-12-27 the maintainer decided that players joining an unlocked multiplayer waiting room should automatically fill an open seat instead of having to click **Take seat** ([#3423](https://github.com/samcorcos/legatum/issues/3423)).

- **Unlocked waiting room:** on initial arrival (when not restoring an existing saved seat credential), the guest client automatically claims the first open seat using the player's saved name. If that seat is taken or closed in a concurrent join race, the client falls back to the next open seat without showing an error banner.
- **Locked waiting room:** rooms protected by a private code still wait for the guest to type the code and press **Take seat**. Invite-link joins that discover `join_code_needed` reveal the private-code box cleanly and stop retrying.
- **After leaving or losing a seat:** clicking **Leave seat**, being removed by the host, or losing a confirmed seat disarms automatic claiming for that room session so the player can intentionally choose another seat (for example, another team) or remain unseated.
- **Pressing Back:** leaving the waiting room via **Back** while connected sends `staging_leave` before closing the socket (both when seated and while an initial claim is in flight) and forgets the room credential so an auto-taken seat does not remain reserved and block the host or other guests. Pressing **Back** while disconnected cannot free the seat on the host, so it preserves the reservation credential for rejoining, just as reloads and dropped connections do.
- **Running games (`JoinScreen`):** unchanged — in-progress empires keep explicit selection alongside existing kept-seat auto-rejoin.
- **Native / iPhone:** deferred under [Web first](27-web-first-defer-native-iphone.md) and tracked in [#3432](https://github.com/samcorcos/legatum/issues/3432).
