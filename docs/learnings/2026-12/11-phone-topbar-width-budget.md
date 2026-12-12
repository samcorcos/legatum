# Phone top bar: a new cell must fit a 320 px budget

2026-12-11. Egypt's Royal Tomb readout drew its long label ("Royal Tomb · 6 of 15 turns") over the Gold figure on phones, because the desktop compaction (`data-compact`) is switched off at phone width, so the short form never appeared.

The phone bar's cells already fill an iPhone SE exactly: Gold 64 px, Science 44, Research 92, turn + menu 120 = 320 px. Any extra cell (here the tomb count, ~55 px even in short form) squeezes Research until its label overflows into Science. Fix used: the readout takes a `short` prop on phones (icon, "6/15" and progress underline), and under 360 px only the icon and underline stay, with the count in the tap tip. A regression test (`app/e2e/phone-tomb-readout.spec.ts`) checks that no cell overlaps or overflows another (Gold, tomb, Science, Research) on iPhone SE and iPhone 13, with 300 Gold and, on the iPhone 13, 12,345 Gold.

When adding anything to the phone top bar, measure on iPhone SE (320 px), not only iPhone 13 (390 px).

Closed (issue #1585, 2026-12-12): the phone Gold figure is grouped ("1,234", "12k" from 10,000), and under 360 px beside the tomb cell it shortens from 1,000 ("1.2k", `TopBar.tsx::tinyGold`, switched by `touch.css`). The exact treasury is a "Treasury 1,234 Gold" line in the Gold tap tip. The iPhone SE case now checks 300, 1,234 and 12,345 Gold.
