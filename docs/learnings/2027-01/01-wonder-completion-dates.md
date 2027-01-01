## 2027-01-01. Check both kinds of Great Work events (#5210)

In the investment records from the [Normal census](https://github.com/samcorcos/legatum/issues/1160#issuecomment-8287134701), 1,269 of 1,901 Aztec seats completed the Grand Canal, the Marib Dam or both, according to [our count for #5210](https://github.com/samcorcos/legatum/issues/5210#issuecomment-8287190782). The simulator recorded no Great Work dates for those seats.

Before this fix, `great_work_turns` and `great_works_bought` omitted Great Works placed on tiles. An empty field in an older report cannot rule out a completion or purchase. Check the investment records for completed items. They do not establish the completion turn.

The engine represents a Great Work as either a building or a Wonder with a tile. Check the building kind in both cases because some tile projects, such as the Yam Relay Station, are outside the Great Work list. Count purchases from `ItemBought` and dates from `ProductionCompleted`. Buying an item emits both events.
