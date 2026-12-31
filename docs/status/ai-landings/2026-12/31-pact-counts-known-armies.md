**The AI estimates coalition strength from known armies (#4651, 2026-12-31).**

At every level, the AI counts only the contributions of pact members it has met. It estimates an unmet leader’s army from the living empires it knows. It can miss a launch when an unmet member supplies the deciding points. The game still uses every eligible member to decide whether to launch.

The full paired human benchmark passed for `1dcacd1697` against `063a74a96d`. It covered 16 Proxy seeds, 224 checkpoint runs and four recorded games with 64 runs per game and mode on each side. All recorded-game metrics matched. The benchmark does not establish how often this pact situation occurred.
