# The first five cities may join provinces from the Industrial era (#4846)

Only with Provinces (Beta). `Order::JoinProvince{city}` gives a hand-run city to the nearest province with room, or to a new one, from its owner's Industrial era. From then on `Order::RunByHand` takes any province city back while fewer than five are run by hand; before, it still has to border one of them. A city's project stops when it joins, and other work goes on.

After that era begins, losing a hand-run city offers a replacement only to a player who ran all five. `ProvincesView::free_choice` is new, omitted when false. The save shape does not change, and games without the beta play as before.
