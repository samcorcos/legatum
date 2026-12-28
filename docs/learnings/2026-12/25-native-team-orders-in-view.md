# Native iPhone: a teammate's queued diplomacy is already in the view

The host puts the team's queued diplomatic orders in `PlayerView.diplomacy.queued` (`with_pending`) and sends teammates a new view when they change. The native screens only read the phone's own plan, so a guest was still asked about an offer the host's queued War had ended. `legatum_client::diplomacy::team_orders` merges the two in seat order, as the web's `withLocalDiplomacy` does; use it for any rule about what the team has planned. The view's own entry for this seat can be older than the phone's plan, so it is left out.
