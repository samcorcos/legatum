# Ranged fire stops at 1 population

Shots, held shots and air strikes never kill a city's last population, by a direct hit or by damage carried past a garrison (#4380). This holds for capitals and occupied cities too (`rules::bombard::POPULATION_FLOOR`). Destroying a city needs a ground unit to take it and raze it. An air strike on an empty city at 0 health with 1 population is refused; a ground shot at it still waits for a defender who moves in. Empty barbarian camps are destroyed from range as before.

`Event::CityRazed` loses `bombed`, `BombardForecast` loses `destroys` and `CityAssaultForecast` loses `city_destroyed`. `Chronicle::Razed` keeps `bombed`, so an upgraded save still names a city that was bombarded to ruins. The save shape does not change.
