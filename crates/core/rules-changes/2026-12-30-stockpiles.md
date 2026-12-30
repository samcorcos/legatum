Strategic resources and Industry goods pile up and are spent (#4200, `stockpile`), in every game.
Each deposit pays its number each turn, with no cap; whatever used 1 supply costs 10 once. A build
sets its materials aside and pays when it finishes; purchases, upgrades and Siege pay at once.
Nothing has material upkeep, idles or fights unsupplied. Works leave 10 of each material. A deal
moves a lump once, when signed; the 30-turn resource leases, their renewals and the shortage events
(`Event::SupplyShortage`, its Industry versions and `Event::ResourceLeaseExpiring`) are gone.
`Player::stock` replaces `supply` and `industry_supply`, and `DiplomacyState::resource_deals` is
removed.
