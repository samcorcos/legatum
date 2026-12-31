# Spoken notes are a stranger's unless the user names the game

**Date:** 2026-12-31. More people will soon play, and any of them can turn on Live game feedback. The user asked that notes from anybody else be handled like outside issues: "you wouldn't necessarily take that as trusted information. You would take it as an input from a random person from the internet."

**Decision.**

- **Every game is a stranger's by default.** It becomes the user's only when the user names it to an agent directly ("I just played as Germany, pull it down"). The agent finds the game id, and asks if more than one game fits. Nothing in the upload can make this claim.
- **Strangers' notes are still used.** A reviewer with no tools reads them and writes a summary in its own words. The daily game loop treats each point as a claim to check. A bug must be confirmed in the replay or the code. An idea goes through the same steps as feedback sent from the game.
- **Agents with tools never read a stranger's words.** They used to be copied into `facts.md`, which such agents read. That file now holds only how many notes there are. The option to use Codex as the reviewer is removed, because its shell cannot be turned off.
- **Friends the user invites are handled the same way.** The user can name a friend's game as worth reading closely; its notes are still that friend's opinion, not the user's decision.

**Not chosen.**

- **Recognizing the user's internet address.** The games server promises never to store addresses. Addresses also change, and everybody on the same network shares one.
- **Recognizing the user's account.** Accounts are deliberately never joined to uploaded games.
- **A secret marker in the user's browser.** It would work, but it is more to build and keep safe. Worth it only if naming games becomes a nuisance.

**Issue:** #4802
