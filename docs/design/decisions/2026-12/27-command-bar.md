# Keyboard navigation during play

[Request and design review](https://github.com/samcorcos/legatum/issues/3387), 27 December 2026.

On the desktop map, ⌘K or Ctrl+K opens a searchable list of screens and places. A player can type “cities”, “trade” or a name like “Rome” and press Enter. The game menu and Guide teach the shortcut.

A search only knows what the current seat knows. It can switch between ordinary views, including the Guide, but cannot bypass a decision or give an order. Review changes to screens and named places against the list in `app/src/ui/commandDestinations.ts`.
