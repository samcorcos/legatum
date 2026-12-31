# Keep the client code the game uses (2026-12-31, #4747)

The native client plan ended. The browser still plans routes, draws the map and explains combat in TypeScript. Only comparison tests sent 19 of the 22 requests to `Game.client_call`. Those copies made a change to a rule or sentence more work, and two clients could agree on the same mistake.

Keep the Rust code the game calls for lobby setup, market quotes, post-game reports and checking whether a razing forecast would reveal hidden resources. The turn report, its binding and the combat timeline stayed until #4510 was settled; #4510 and #4832 then deleted them. Remove the other requests and the separate music binding. Test the browser's routes and combat forecasts against the engine and keep the aircraft loss checks (#4774).

This loses a second implementation to compare against and a starting point for a future native client. The copies are in `4cf6fca7cd59`. Reconsider sharing a specific feature when another client needs it, or when moving it would solve a measured problem.
