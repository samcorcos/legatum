# Following a friend that attacks out of its tile (#892)

- Resolution already let a follower enter a friend's tile in the same movement round when the friend advanced (the step 5 dependency link). What forced the long way round was planning only: `attacking_in_place` walled every attacking friend for routing, because nobody could count on the attack clearing the tile.
- The fix is a prediction, not a new resolution rule: an attack that kills on its lowest roll and cannot lose (`movement::sure_to_clear`, matching the forecast's 100% kill / 0% loss) is planned as a free tile in core, the AI preflight and the client preview. With deterministic combat this becomes "kills at the one damage value".
- A confirmed route used to be re-planned round a friend that stayed to attack, which produced detours the player never saw. Such a step is now kept (`charging_tiles`), and a follower whose friend did not clear the tile stays put and needs orders (`behind_attack`).
- The tests `a_rider_follows_straight_through_a_friend_sure_to_clear_its_tile` and `a_confirmed_route_behind_a_failed_attack_stays_put_and_asks_for_orders` both fail without the change.
