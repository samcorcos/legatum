# An empty queue is not "nothing chosen" (2026-12-23)

The native Research page said "Nothing is being researched" with a research goal set and nothing queued. The core fills
an empty queue with the way to the goal at the end of the turn (`rules::cities::follow_research_goal`), so the player was
told to choose when the game was about to. The page now names the goal and the first technology on the way
(`heading_for` in `crates/native/src/research_page.rs`), and a test holds that name to what the core researches after
End turn. The turn button, shared with the web, still asks "Choose research" in that state.

The same review found the list gliding back to the advised card every time a technology's details closed: the advisor is
silent while other details are open, so its pick went away and came back, and `onChange` took that for a new pick. A
SwiftUI list that follows advice remembers the last pick it scrolled to.
