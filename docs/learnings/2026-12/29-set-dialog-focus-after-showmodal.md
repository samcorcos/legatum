# Set a dialog's first focus after showModal (2026-12-29, #4141)

`showModal()` focuses the first control in the dialog. The negotiating table calls it in a layout effect of the parent, and React runs a child's layout effects before its parent's. A child that focused "Decide later" in its own layout effect therefore lost the focus to Close, and an offer opened with the keyboard on the wrong button.

Set the first focus in `useEffect`, which runs after every layout effect. Test it in a browser: a unit test that renders the child without the real dialog passes either way. Close comes first in the dialog, so a keyboard test that counts Tab presses from the first focus must allow for it.
