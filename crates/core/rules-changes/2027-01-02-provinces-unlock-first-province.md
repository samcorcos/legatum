# Hand-run cities may join provinces once you have a province (#5373)

`ProvincesView::free_choice`, `Order::JoinProvince`, and unrestricted `Order::RunByHand` now unlock as soon as an empire has formed a province (instead of waiting for the Industrial era), and stay unlocked even if that province later ends. Losing a hand-run city offers a replacement only when the empire was running all five cities before the loss. The save shape does not change.
