# Sparta's kill heal is visible to the side that lost the unit

**Date:** 2026-12-16

**Decision:** `Event::SpartaKillHeal` is now reported to the team that lost the unit as well as to the Spartan's team ("Spartan units recovered 60 health by destroying your Tank", with Show on map at the tile where it fell). A melee attack's forecast on a Spartan melee unit shows the heal only when the exact outcome is your unit destroyed and the Spartan alive: in the headline and in the defender's health bar ("100 → 79 → 100").

**Why:** The Spartans' sudden full health had no visible cause for the player who lost the unit, which breaks "no hidden math" (pillar 5). The rule itself is unchanged; only who sees it changes.

**Issue/PR:** #2098, #2113
