# A download the title started must stop mattering when the player leaves it (2026-12-24)

`resumeCloudSave` opens the game through the store, not through the title's own state. So a synced game still
downloading when the player pressed Single Player opened over the setup, although the title was gone. React drops state
set by a screen that has left; it does not drop calls to the store. Anything a screen awaits and then hands to the store
needs its own check that the screen is still there (`stillWanted` in `app/src/platform/cloudResume.ts`).

Leaving is not only unmounting. How to Play, Settings and the Load Game file picker open over the title while it stays
mounted, so "is the screen still there?" let the synced game open over them. The title now drops the download when any
other button on it is pressed, and Continue is ready again at once. Checking for an open dialog when the download ends
would miss the browser's file picker, and a window whose code is still loading on the same slow connection.
Once the download has ended, the engine load needs no such check: the loading screen covers the menu from its first step.
