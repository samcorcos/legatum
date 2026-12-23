# A name beside a no-wrap value in a flex row breaks mid-word; let the row wrap

**Date:** 2026-12-17. **Issue/PR:** #2167, #2169.

The whole-fight block of the attack forecast drew each row as a flex line: a name with `min-width: 0; overflow-wrap: anywhere`, and a health value with `white-space: nowrap`. When the two did not fit (a long city name beside "Health 40 → 0 carries −4 to the garrison"), the no-wrap value kept its width and the name took all the shrinking, so "Thessalonica" broke as "Thessal / onica".

`overflow-wrap: anywhere` lowers the name's smallest width to one character, which is what lets the flex line squeeze it that far. The fix is `flex-wrap: wrap` on the row with `margin-left: auto` on the value: a flex line wraps before it shrinks, so the value drops to the next line, right-aligned, and the name stays whole. `overflow-wrap: anywhere` stays as the last resort for a single word wider than the card.

Check the text's line boxes, not the element's (a flex item always has one box): select its contents with a `Range` and count the distinct `getClientRects()` tops (`app/e2e/city-assault-forecast.spec.ts`).
