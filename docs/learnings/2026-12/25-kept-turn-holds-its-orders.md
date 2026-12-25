# A kept turn's save can hold orders for that turn (2026-12-25)

An autosave made in the middle of a turn keeps the orders given so far, and Continue needs them. So whatever opens a kept
turn for another reason must decide about them. The web's `rewindTo` drops them (`openSave` skips the save's
`pendingOrders` on a rewind), but the iPhone's `load_earlier` went through `ClientSession::load`, which brings them back, while its
page said "What you did in it is lost." It now drops them too. Found by reading the code; a test reproduces it.
