# The tech tree is drawn "Near and far" (2027-01-01, #5283, #5289)

**What the maintainer said.** Writing "looks like it has dependencies on the earlier things. But I clicked on it and it doesn't look like it actually does." He asked for five variants that stay horizontal and keep the dependency tree, "give a little bit more breathing room and communicate more information and are more image-focused without adding more words". He chose the fourth, Near and far, with two changes: "make sure that the 'far' items are spaced such that when I click on something in the future, the tech tree doesn't jump", and dependencies among the Ancient technologies, with "a rule that there are max of 5 lanes".

**Decision.**
- What can be researched now is a card with a picture and a figure for each thing it gives. What comes later is pictures and a name. What is known is a small disc.
- A click never moves the tree: each technology keeps the room its full card needs in every state.
- The tree never takes more than five lanes. The Ancient prerequisites that make this possible are in `01-ancient-prerequisites.md`.
- A line is drawn only where nothing else shows the prerequisite, and never behind a card it doesn't belong to. That was the fault he reported: Writing stood in front of lines that belonged to other technologies.

**What we chose (the agents).** The side panel starts hidden under a mouse, since hovering shows the same facts beside the card. The research order stands along the bottom, with × and Research now. The nine eras are small pictures in the toolbar, and a click goes to that era. The mouse drags the tree, and its wheel moves along it.
