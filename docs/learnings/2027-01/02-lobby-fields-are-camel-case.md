# A two-word lobby switch needs its camelCase name in the app

2027-01-02 (#5298). The Rust `Lobby` (`crates/client/src/lobby.rs`) is written to the app in camelCase, while the staging config, `GameSetup` and the view keep snake_case. `colonies` is one word, so copying how it is switched hides this. A TypeScript `Lobby` field called `peoples_test` type-checks, shows the option, and never reaches the game. The lobby field is `peoplesTest`; `app/src/lobby.wasm.test.ts` now builds the game setup from it.
