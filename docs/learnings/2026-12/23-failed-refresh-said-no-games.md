# A failed refresh still said "No synced games yet"

2026-12-23, issue 2459.

- The Account page kept a `listed` flag that turned true at the first list and stayed true until sign-out. When an empty list was followed by a refresh that failed, the page repeated the old answer, although another device could have synced a game since.
- Both now keep whether the last try to read the list worked: `lastList` on the web (`app/src/platform/accounts.ts`), `listed` on the iPhone (`crates/native/src/cloud.rs`). Games already listed stay on screen when a refresh fails.
- A button that sets `disabled` on itself while it works drops the keyboard's focus. The desktop Refresh uses `aria-disabled` and ignores presses instead.
