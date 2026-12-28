# The advisor's ring pulled the phone's scroll back

- **Seen:** at 320x568, opening the Raze question on the city page left "Keep it" and "Raze" cut off at the foot of the sheet (issue 2131).
- **Cause:** `AdvisorRing` retried `scrollIntoView` every half second, up to six times, whenever its control had no ring. A control the player scrolled away from has no ring either, so any scroll in that window was undone, the confirm's own included.
- **Now:** the retry is only for a control that has not had its ring yet. A new element (the same build on another sheet) is brought into view as before.
