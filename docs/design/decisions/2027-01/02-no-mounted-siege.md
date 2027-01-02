# 2027-01-02 — Horse-mounted units cannot equip Siege or get built-in Siege

**Date:** 2027-01-02 · Issue #5384

**Decision (Sam).** Disallow Siege on all horse-mounted units (`data::is_horse_mounted`: Horseman, Cataphract, Knight, Cuirassier, and Cavalry, including the Mongol Keshig, Indian War Elephant, and Russian Cossack). Equippable Siege (`Order::UpgradeSiege`, `data::can_have_siege`) is limited to pre-Industrial melee and ranged units. Built-in Siege (`data::built_in_siege`) applies to Industrial and later melee and ranged units, plus mechanised armour from Early Tank onward.

**Why.** Mounted units exist for mobility and running down field units (especially archers), not for besieging walled cities. Letting horsemen equip ladders or giving Industrial Cavalry free built-in Siege blurred unit roles against Principles of Warfare #1 and #4. Excluding every horse-mounted unit with no faction exceptions keeps the rule clear while keeping built-in Siege on mechanised armour (`Early Tank` onward), which was just balanced with a `−25%` close-terrain penalty in #5321.
