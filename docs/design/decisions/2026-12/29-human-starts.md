# Give rival humans room to expand

Sam asked for distant rival human capitals so players can race to 10 VP without an immediate border dispute ([#3994](https://github.com/samcorcos/legatum/issues/3994)). This makes early rushes between humans harder. AI neighbors can still be close.

We chose to prioritize the closest pair of rival humans over faction terrain preferences. Hex distance matches existing map spacing. Comparing quality bands lets even an all-human lobby benefit, at the cost of sometimes choosing less productive sites across the board. The quality floor, spread limit, early production requirements and teammate connectivity still apply. Among the selected free-for-all sites we check every human subset. Searching every layout across the planet would make game creation too expensive.
