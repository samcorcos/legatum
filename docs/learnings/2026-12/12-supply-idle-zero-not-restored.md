# A SupplyShortage event with idle 0 does not mean supply came back

`SupplyShortage` fires whenever a player's idle-consumer count for a resource changes. Idle can drop to 0 because the last unit or building that used the resource was lost, with no supply returning (for example during a Levy). The turn report used to call every `idle === 0` event "supply restored". Check `used` too: `idle === 0 && used === 0` means nothing uses the resource any more, so the report says that instead.
