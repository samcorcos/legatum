# Explore smarter ways to ask an AI ally for help (2026-12-30)

**Decision:** The maintainer wants asking an AI ally for something specific, such as a second front, to be more intelligent than a single "Ask for a second front" button. He suggested a chat with a small model that understands basic requests. The design on #4078 now explores that. This approves no rule and no build.

**Why:** The proposal on #4078 asked whether the first version should be one button instead of chat. The maintainer answered: "Sure, but I feel like this needs to be more intelligent than like a button that says ask for a second front... I think we even talked about having some sort of a chat interface with a small model that can handle basic concepts like this." The command bar already sends typed questions to a small Claude model, with the player's consent (`28-claude-answers-typed-questions.md`, `29-the-command-bar-is-a-chat.md`), so there is something to build on.

**Still open on #4078:** where the chat is, which requests it understands, what the ally does with them, and whether it helps enough in real games to be worth building.

**Supersedes:** nothing.

Issue: #4078.
