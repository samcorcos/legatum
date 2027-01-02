## 2027-01-02: At 1000x600 the advisor's card had no clear place, so a better search could not help (#5346)

With a Settler selected on a touch screen, the unit's panel, the Settle legend and This Turn leave no free space as high as the advisor's whole card
(280 px). It went over the Settler on the 2D map, over Found City on the 3D map, and squeezed the "Place for a city" card to 26 px. In the Scout
lesson it went over the Tactical and Empire buttons.

- **Cut the card, not the map.** From the second step the card can leave out the title and the reason. It is then about 140 px high, and the search
  that was already there finds a place clear of everything.
- **Step 2 does not mean the reason has been read.** The Heal and Auto-fire lessons start there, and so does the lesson
  for a unit that is already selected. So the short form has a “Why?” that opens the whole card.
- **The short form stays for the whole step.** A smaller card fits, so a card that measured itself again would grow back and cover the panel. It is
  decided afresh when the step changes, or the player changes between touch and a mouse.
- It is for touch screens only. With a mouse the card is placed as before.
- **A short card must wait for the map.** The map slides a selected unit clear of the panels 420 ms after the tap. The short card was out at 100 ms,
  so the Settler slid under it and it jumped to another place, in 8 of 8 runs. It now waits 600 ms and for the map to rest.
