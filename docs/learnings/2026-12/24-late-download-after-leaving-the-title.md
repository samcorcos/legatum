# A download the title started must stop mattering when the player leaves it (2026-12-24)

`resumeCloudSave` opens the game through the store, not through the title's own state. So a synced game still
downloading when the player pressed Single Player opened over the setup, although the title was gone. React drops state
set by a screen that has left; it does not drop calls to the store. Anything a screen awaits and then hands to the store
needs its own check that the screen is still there (`stillWanted` in `app/src/platform/cloudResume.ts`).
