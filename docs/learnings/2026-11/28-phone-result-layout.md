## 2026-11-28: Result layouts need width constraints as well as height tiers

- The result reveal's tall-window media query enlarged portraits to 230px and retained a two-column layout even on a 390px-wide phone. Fixed-width score columns then squeezed faction names into single letters and clipped the title and actions.
- At phone widths, the existing portrait and ribbon now sit above the full-width result. Compact score columns keep both the progress bar and VP number. The stage can scroll vertically on shorter windows without widening the page.
- The cinematic tour now checks settled victory, defeat and neutral observer results at 390×844, 1000×600 and 1440×900: titles, reasons, standings and the primary must fit, with no horizontal text overflow. Playback tests alone had passed while the result layout was unusable; inspect the actual screenshots as well.
