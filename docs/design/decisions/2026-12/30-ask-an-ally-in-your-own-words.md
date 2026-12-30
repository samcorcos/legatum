# Players ask an AI ally for help in their own words, not with a button (2026-12-30)

**Decision:** Asking an AI ally for something specific in a war, such as a second front, will be a chat. The player writes what they want, and a small model handles basic requests like this one. A single "Ask for a second front" button is rejected. This sets the direction of the design in #4078. It does not approve a rule or a build.

**Why:** The proposal on #4078 asked whether the first version should be one button instead of chat. The maintainer answered: "Sure, but I feel like this needs to be more intelligent than like a button that says ask for a second front... I think we even talked about having some sort of a chat interface with a small model that can handle basic concepts like this." The command bar already sends typed questions to a small Claude model (`28-claude-answers-typed-questions.md`, `29-the-command-bar-is-a-chat.md`), so this builds on something players have.

**What is still open:** where the chat is, which requests it understands, and what the ally does with them. Those are settled in the design on #4078.

**Supersedes:** nothing. The button was a proposal and was never built.

Issue: #4078.
