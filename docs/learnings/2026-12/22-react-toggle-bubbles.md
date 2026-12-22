# React's `onToggle` hears nested disclosures

Date: 2026-12-22 (`app/src/ui/DiplomacyPanel.tsx`, PR 2473).

- The browser's `toggle` event does not bubble, but React's `onToggle` does. A handler on an outer `<details>` also runs
  when a `<details>` inside it opens or closes, and `currentTarget.open` is still true then.
- Opening a reply's "How they decided" therefore scrolled the list back to its newest reply.
- Check `e.target === e.currentTarget` first, and toggle a nested one in the test.
