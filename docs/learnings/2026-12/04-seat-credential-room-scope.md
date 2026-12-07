## 2026-12-04: Scope saved seat credentials to their socket room

- **Cause:** A per-tab seat credential belongs to the room the client's socket actually reaches. Never trust a host-supplied room ID to decide credential scope.
- **Evidence:** The default socket factory routes to this tab's host when present, even if its URL is stale from a previous guest visit. Legacy records without a room match only the in-tab host's empty room, never a relay room.
- **Change:** Hosting after a guest visit must also clear the remembered guest room.
- **Rollout:** a guest seat saved before this change has no `room`, so after deploy a guest in a relay game who reloads no longer auto-rejoins and must take the seat back from the Join screen. The device-kept seat is already room-keyed, so it still shows as "Your seat".
