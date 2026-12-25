# 2026-12-24: a phone page can be one of three kinds, and a floating banner meets each differently

- **With a header row** (Victory race, Deal, Research): the banner goes under the row and the row makes room for it.
- **With a painting and no header row** (an empire's page, the War plate): the page's body has to move instead.
- **Modal** (Settings, Account, Load an earlier turn): a `<dialog>` in the top layer covers the banner, so space kept for
  it shows as an empty gap.

A rule written for the first kind left the banner over the empire's name and a gap in Settings. Check all three.
`e2e/tour/closed-connection.spec.ts` does.
