# `disabled(game.busy)` never stopped a second tap on the native screens (2026-12-23, #2797)

`NativeGame.send` answers from the engine's thread and never sets `busy` (only End turn does), so a second tap 100 ms later went through. By then the first answer had often redrawn the foot, and the tap landed on another button: Skip skipped the next unit too, a double tap on the map attacked before its forecast was read, and a toggle took back what the first tap did.

- Dropping every tap while a request is in flight is wrong: fast taps on an unchanged screen (+ on a deal) are meant.
- What works is two layers. The request names what the player saw (the unit, the preview, the wanted state), so a repeat does nothing; and the session's `place` string says when the page, foot or selected unit changed, after which order taps wait 0.35 s.
- A script that drives `NativeGame` (`mobile/ios/screens`) must wait for `!game.isSettling` before it gives an order.
