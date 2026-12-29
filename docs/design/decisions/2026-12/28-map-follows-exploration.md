## 2026-12-28 · The map follows exploration (#3884)

In an early playtest the player could tell they had started in the bottom right. Discoveries such as polar ice can give clues about location. The interface should keep the distance to each board edge hidden.

The web minimap fits explored land, including land remembered through fog, inside a fixed panel. The camera and compass use the same frame. Leave equal room past each extreme, even where the padding runs off the board. Holes in explored land stay blank.

Include disclosed goal cities, tomb sites and built landmarks so Show on map can reach a wonder in unexplored territory. Apply the [same contact rules as the marks](28-landmarks-of-unmet-empires-stay-hidden.md), including valid queued War declarations. A hidden mark must never move the frame.

A distant team ping appears at the minimap rim. It temporarily extends camera travel so Go to ping works without rescaling the minimap for a turn. Observers, spectators and finished games keep the full board, including when watching through one empire's eyes. Replay and export keep their existing framing. Native follow-up #3902 is parked.
