# Loading a slightly older save in a screen tour

A save stamped with an older rules version (for example 134 when master is 137) is refused on the title
screen ("saved by an earlier Playtest ... can't continue"). For screenshots only, setting the inner
game JSON's `save_version` to the current `RULES_VERSION` (`crates/core/src/lib.rs`) loads it, as long as
no rule in between changed the state's shape. Use it for UI tours of real late-game positions; never for
AI or balance measurements, where `upgrade_from_49` (`crates/wasm/src/json.rs`) is the supported path.
