# A native picker's one tap replaced the whole queue (2026-12-23)

The native research picker sent `research { tech }`, which set a queue of one. Anything the player had queued was gone,
with no word of it. The request now does what the web's Research button does: the technology goes first with what it
needs, and the rest of the queue stays behind it. When a native request turns a tap into a whole-queue order, build the
new queue from the plan's current one (`research_now` in `crates/native/src/research_page.rs`).

The Mongols' "Horsemen can upgrade to Keshigs" also had no painting and showed as a second line beside the Keshig's own.
Core has no unit called Keshig (`KESHIG_KIND` is the Cataphract), so a lookup by unit name misses it. A test over every
people and every technology found it; the painting fixture checks one picture a technology and did not.
