# Goods in deals (#4202)

A deal can move Steel, Munitions, Machines and Microchips as well as raw resources, under the same rules. Both empires need the technology of the building that makes the good. The works and the market leave alone the goods an open offer promises, and `DiplomacyView::spare_supply` lists goods both empires know. `ResourceTerm::resource` is now a `SupplyKind`; saves and recorded orders that name raw resources load as before.
