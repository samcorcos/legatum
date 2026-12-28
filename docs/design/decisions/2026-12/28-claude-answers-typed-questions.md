# Claude answers typed questions

User, 28 December 2026: “you can pre-write some questions to make the AI caching easier, but what you write in as questions should be routed through a small model like Haiku or something.” This is the hosted half of [issue 3447](https://github.com/samcorcos/legatum/issues/3447).

- **What it does.** A question typed in [the command bar](28-ask-in-the-command-bar.md) goes to Claude Haiku through a Worker of its own (`infra/ask`). The suggested questions keep their written answers and never leave the device.
- **What Claude knows.** The in-game Guide, and the bar's own written answers for this game this turn. Those are worked out from what the player can see, so nothing hidden can leak. The game's state is never sent.
- **What it may say.** It explains the rules and what those facts say; it does not plan moves. The Worker refuses a reply that names a source it was not given, holds a number its sources do not, or is not plain text. An answer can offer “Show me”, which is always one of the bar's own.
- **Consent.** Off until the player says yes. The first question asked explains what is sent and to whom, and Enter alone is not a yes. Settings turns it off. Single player only for now.
- **Without it.** With no yes, no connection, no key or no questions left today, the bar gives the closest written answer.
- **Cost.** Included API credit only, as decided on the issue. 300 questions a day for everyone together, 40 for one address.

Agent's choice, for the maintainer to confirm: the design review on the issue asked for an invite code, so that only playtesters could use it. This has none. The daily limits already bound the cost, consent covers privacy, and a code would keep out the new players it is for.
