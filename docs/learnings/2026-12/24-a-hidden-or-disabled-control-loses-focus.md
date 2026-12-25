# A hidden or disabled control can't hold the keyboard's focus (2026-12-24)

Three focus bugs around the title screen had one cause: the control meant to hold the focus could not.

- **Phone Settings on the title** hid its gear with `visibility: hidden` while open, then called `focus()` on it before
  React had shown it again, so nothing happened. The page is now a modal `<dialog>`, as in a game: it covers the gear,
  Escape closes it, and the browser gives the focus back.
- **A refused sign-in code** left the focus on the page. The field was `disabled` while the code was checked, and Chrome
  drops the focus of a disabled field for good. Use `readOnly` for a text field that is busy; its disabled submit button
  still blocks a second Enter.
- **A right code** removes the field. An effect gives the focus to Refresh. `autoFocus` there would
  also run before `showModal()` on every open, and in happy-dom that takes the focus from the opener.

The ring on the title's Settings button after a mouse click is not a bug: it shows only when Escape closed the window,
because the last input was then a key. Closed with the mouse, there is none.

happy-dom keeps the focus on a disabled or hidden element, so check these in a browser.
