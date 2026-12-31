**Every level plays the Hard AI (#4324, 2026-12-30).**

On screen the levels are now Normal (id `Hard`), Easy (`Normal`) and Very Easy (`Easy`). Easy and Normal empires now run the Hard AI with its live search. Their cities make less Production, Gold and Science and their units are weaker (`crates/core/src/handicap.rs`). The recorded Hard games are unchanged. [Decision and measurements](../../../design/decisions/2026-12/30-easier-ai-handicaps.md).
