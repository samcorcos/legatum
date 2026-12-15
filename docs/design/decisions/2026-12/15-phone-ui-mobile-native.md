# Phone UI is redesigned to feel mobile-native

**Date:** 2026-12-15

**Decision:** The phone game must feel made for a phone, not adapted from the desktop game. The current phone rules in `legatum-ui` are judged to have produced a desktop-adapted UI and are under revision. Agents study mobile games with a compelling UI (Warhammer 40,000: Tacticus is the named example) for what feels good on a phone, and adopt what is relevant, written as Legatum's own rules. The feel is borrowed; the look (art, palette, chrome) stays Legatum's. The revised rules replace the phone section of `legatum-ui` rather than living in a second document.

**Why:** The maintainer's verdict on the shipped phone UI: it "looks like it was lazily adapted from a desktop game -- not something that feels like it was made for a mobile phone." A design review had rejected #1911 because the existing phone rules already covered its principles; the maintainer overruled it, because those rules are the cause.

**Supersedes:** The 2026-12-15 design review on #1911 ("Don't do this"). Pillar 2 (Civ 6 familiarity) still governs rules and controls, not phone feel.

**Issue/PR:** #1911
