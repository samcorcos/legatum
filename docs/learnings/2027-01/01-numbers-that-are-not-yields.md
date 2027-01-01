## 2027-01-01: check every kind of number a text gives, not only the kind the ticket names (#4777)

The build rows were tested for yields, and every yield was right. Two other numbers on the same rows were wrong: Walls
promised their Ancient strength and health in every era, and Roadworks counted Food made from converted Science, which one order
stops. When a text must match the engine, list every number in it and where each comes from. A fixed number is safe only if no
era, technology, people or order changes it. Anything passed through `data::era_scaled` is never fixed.
