# Claude answers typed questions

User, 28 December 2026: “you can pre-write some questions to make the AI caching easier, but what you write in as questions should be routed through a small model like Haiku or something.” This is the hosted half of [issue 3447](https://github.com/samcorcos/legatum/issues/3447).

- **What it does.** A question typed in [the command bar](28-ask-in-the-command-bar.md) goes to Claude Haiku through a Worker of its own (`infra/ask`). Choosing a suggested question sends nothing: its written answer is worked out on the device.
- **What Claude knows.** The in-game Guide, and the bar's own written questions and answers for this game this turn, all of them, sent with the typed question. They hold city names. Those are worked out from what the player can see, so nothing hidden can leak. The game's state is never sent.
- **What it may say.** It explains the rules and what those facts say; it does not plan moves. The Worker refuses a reply that names a source it was not given, holds a number its sources do not, or is not plain text. An answer can offer “Show me”, which is always one of the bar's own.
- **Consent.** Off until the player says yes. The first question asked explains what is sent and to whom, and that the yes covers later questions. Enter alone is not a yes. Settings turns it on or off and says the same on a computer and a phone. A no in one tab counts in every open tab. Single player only for now, and only on the website: an installed app could not be switched off without an update.
- **Without it.** After a no, the bar offers its written answers. With no connection, no key or no questions left today, it says Claude can't answer and gives the closest written answer, if one is close. If Claude doesn't know, the bar says so.
- **Cost.** Included API credit only, as decided on the issue, and free hosting: nothing deploys until the maintainer has checked both and set a switch (`infra/ask/README.md`). 300 questions a day for everyone together, 40 for one address.

Agent's choice, for the maintainer to confirm: the design review on the issue asked for an invite code, so that only playtesters could use it. This has none. The daily limits already bound the cost, consent covers privacy, and a code would keep out the new players it is for.
