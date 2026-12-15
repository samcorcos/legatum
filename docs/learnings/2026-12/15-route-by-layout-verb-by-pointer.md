# Route by layout, word by pointer

2026-12-15, #1935 review.

The phone Score ledger's Diplomacy button exists only on the phone layout (`usePhoneLayout`, under 700 px). An advisor tip that pointed at it chose its route by `touch`, so a touch tablet at 1024 px was sent to a button that wasn't there, and a narrow window used with a mouse was sent to the desktop rivals list. A reviewer passed it, and the next reviewer caught it.

Touch and phone are independent: tablets are touch with the wide layout, and a narrow desktop window is a mouse with the phone layout. In advisor text, choose **where** to send the player from the layout flag (`phone`), and choose only the **verb** (Tap or Click) from `touch`. When reviewing a lesson that names a control, check the control renders under the same flag the text branches on, and that tests cover both crossed cases (touch + wide, mouse + phone).
