# Presentation variants

The app ships Atlas, a paper palette with Cormorant and Libre Franklin.
`app/src/brand/tokens.css` defines the app's colors and type. The former Court
look used lapis, Bodoni Moda and Josefin Sans.

## Celebration layer

Celebrations intentionally retain their gold gradients, glows, light sweeps and
particles. They are a temporary ceremony over the interface, as
requested in `celebration-slots.md`, rather than a new treatment for ordinary
panels or buttons. Keep their current tiering, dismissal controls, readable text
surfaces and reduced-motion behavior. The no-glow/no-gradient chrome rule does
not apply to this layer.

## Historical editorial film and report

The evolution film and its report used an **editorial** variant that paired Court
colors with Atlas typography (Cormorant display, Libre Franklin body and data).
The title and end cards used the canonical SVG wordmark. Charts kept categorical
strategy and player colors and used the shared palette for surfaces, labels and
semantic colors. The film used animation and atmospheric lighting. The report
used flat, square chrome.

The evolution film tools and build dashboard were retired in #546. The report
embedded the bundled Fontsource faces for offline reading. The film renderer
received the shared palette and canonical wordmark, both included in its
render-cache hash. The build dashboard used Court with its own typography.

## Type and actions

Court used Bodoni only at 17 px or above, including italic notes. Body prose had
a 14 px minimum, including Guide prose, lobby subtitles and research navigation.
Small controls and notes used Josefin Sans. Compact tracked labels may use the
existing label scale.

The title menu has one primary action: Resume for an open game, otherwise
Continue when an autosave exists, otherwise Single Player. In the multiplayer
menu, Resume takes precedence over Join. Contextual unit actions and the turn
button share the primary fill and inner rule. Court's buttons had notched corners.
Keyboard focus removed clipping to show the outline, and pointer checks used the
button center or a point at least 9 px inside the notches.

Milestone symbols describe an achievement, not its requirements: Developed
Empire uses a civic emblem and Great Work uses the victory wreath, independent
of city count or the chosen Great Work route. The application icon is the Atlas
Seal. Its canonical source is documented in `tools/design/directions.md`.
