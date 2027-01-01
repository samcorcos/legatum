# The Settle card follows the advisor’s words (#5041)

The Settle inspector measures the speech bubble every frame in `settleInspector.ts`. It can clear the bubble and still sit under the advisor’s sleeve or the tail. Even the small figure’s tail can cross the site breakdown when This Turn grows taller.

Keep the bubble independent of the pinned card. Check the figure after placing the words and check the tail against the card as its endpoints move. The bubble’s entrance animation changes its measured size, so tying that animation to the figure’s presence would move the inspector whenever the figure returned.
