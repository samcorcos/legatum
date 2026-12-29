# A player's report cannot say who ended an empire (2026-12-29)

`PlayerEliminated` is public, but captures and sacks are filtered by sight. A team that took one city, while someone else took the last one in the fog, sees its own capture followed by the elimination, and any rule in the UI credits the wrong side. `event_visibility::decisive_losses` reads the full log instead and marks one event for the credited team (#3700).

Two traps beside it. An ordered raze is a loss by `by`; its `from` is a former owner. And `VisibleEvent` is untagged, so a variant that adds a field must come before `Complete`, or JSON drops the field without an error. Read events through `VisibleEvent::as_event`, so a marked one is never skipped.
