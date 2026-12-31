# Keep the questions players ask

User, 30 December 2026: “are we storing the questions that people are asking somewhere? if we're not we should because we will probably use those to inform how the game is played and how we introduce concepts. e.g. if we see the same questions being asked at the same point regualrly we know that we need to do more for onboarding.” [Issue 4575](https://github.com/samcorcos/legatum/issues/4575). It replaces “nothing is saved” in [the command bar is a chat](29-the-command-bar-is-a-chat.md) and the promise that typed questions are not kept.

- **Where.** In the private record each hosted game already uploads, which holds the turn, the people and the whole position. No new server. They are added as the record is sent, so they are never in a save, a synced game or an exported one.
- **A question picked from the list** is kept as its id, with the turn and, for “why?”, the kind of advice. What the advisor brings up by himself is not a question from the player.
- **A typed question** is kept in the player's words, with whether Claude could answer it. The ones it could not are the most useful. The reply the player read is kept too (user, same day: “questions and answers, so we can also see if the AI is giving sensible responses”). The written answers to picked questions are not: the game works them out again from the record.
- **Only after a new yes.** An earlier yes was given when we said nothing was kept, so those players are asked once more. A no stays a no, and nothing typed while Claude is off is kept. Turning Claude off removes the typed words from the browser and from a running game's next upload.
- **Reading them.** `analyse_games.py questions-report` counts games, not questions, by stretch of turns. Typed words are written by strangers, so they go only to a private file and to the reviewer that has no tools.
- **Left out for now:** guests in online games, since only the host's record is uploaded.
