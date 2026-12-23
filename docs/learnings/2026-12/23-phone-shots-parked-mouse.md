# A phone screenshot can show a tooltip no finger opened (2026-12-23)

`loadFixture` (`app/e2e/tour/helpers.ts`) presses Continue with a mouse `.click()`, also on a page that emulates touch.
Playwright's mouse then stays at that point. When a sheet slides up, whichever tile lands under it gets a real mouse
hover, and its tooltip covers the text in the picture. It comes and goes with the sheet's height, so it looks like a
tap that went through.

A finger can't cause it: `Tip` ignores hover from anything but a mouse. For phone pictures, press Continue with
`.tap()`, or move the mouse to a corner after loading. Found in the review of #2674.
