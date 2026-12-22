# A cancel and the step it cancels must be decided in one place (2026-12-22, #2379)

The native sign-in asked "was this cancelled?" on its own queue, then wrote the session to the Keychain. A Cancel tapped
between the two was accepted by the page, and the phone was signed in all the same: the later check of the request's
number only skipped the message.

- The queue now asks on the main thread, where Cancel runs, and the same step takes Cancel away. Whichever comes first
  wins. A synced game that is opened already worked this way.
- To test such a race without a hook in the app, hold the main thread while the queue works, then cancel before letting it
  go (`cancelLate` in `mobile/ios/screens/AccountTour.swift`). A one-use code shows that the cancel really came late.
