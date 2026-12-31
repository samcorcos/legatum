# A free account opens every faction

**Date:** 2026-12-31 ([#4646](https://github.com/samcorcos/legatum/issues/4646))

**Decision (maintainer):** anyone can play at once with the six simpler factions: Athens, Aztecs, Germany, India, Sparta and Switzerland. The other seven need a free account to play as. You can still play against them. Large maps need an account too; the standard size does not. Signing up must be clear and very easy.

**Also included, from the earlier design:** games with 7 or 8 empires need an account, and a host's account covers the guests in their room.

**How it works**

- Sign-up is the email code we already have: an address, six digits, no password. The code creates the account the first time.
- The lobby offers it at the locked choice: the faction, the Large map or the seventh empire. Once the player is signed in, that choice is made for them.
- Hosting and joining online games never need an account.
- Games in progress and saved games are never checked.
- Builds without an accounts service, such as source builds, have everything open.

**Why:** new players start with factions that are easier to learn, and an account gives us a way to reach the people who play. The form and the [privacy page](../../../privacy.md) now say that we may email players about Legatum. People who signed up before this date were told their address was only for sign-in and synced games.

**Not a security boundary:** the check runs in the player's own browser and the source is public. Nothing private is behind it. Accounts and synced games stay protected by the server.
