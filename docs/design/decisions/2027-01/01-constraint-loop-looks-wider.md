# The constraint loop looks at the work itself, every 4 hours

**Date:** 2027-01-01

**Decision (maintainer):** the loop runs every 4 hours instead of every hour. When it finds nothing significant for about 24 hours, it steps back and looks more broadly, outside what it is looking at now: "There are always things we can improve about the process."

**Why:** he still finds constraints himself, so a report that nothing is worth doing means the search is too narrow. He wants the loop to understand the goal of the project and the whole path from idea to players. It should ask which tasks we do, whether they could be faster or better, and whether their direction is right. His examples, which he called hypothetical, were the 3D map work and how the neural network is trained.

**Why the loop missed this:** its instructions said it covered the time from a request to the live site, and its script measures pull requests, CI and job queues. It therefore found things that wait, but never asked whether the work itself was slow, repeated or misdirected.

**What changed:** [the loop](../../../ops/loops/constraints.md) has a "Look wider" step. Agents that only read study two or three areas of work at a time, different ones each time. The loop starts the improvements it may make itself. Questions of direction still go to the maintainer.

**The first wider look started the same day,** on the 3D map, AI training and strength, and where all effort goes. It is also the test of this change: it should find causes that the list in issue 4392 does not have.
