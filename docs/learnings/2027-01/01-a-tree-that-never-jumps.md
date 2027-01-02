## 2027-01-01: Keep a drawn tree still by placing it from what never changes

- **Symptom:** a click on a far technology moved the tech tree.
- **Cause:** there were two. Card sizes, and so the columns, depended on what was queued. And the effect that scrolls the tree to the current era ran again whenever the layout object changed, which every order did, because each order makes a new view.
- **Fix:** places depend only on the technologies and their prerequisites, every technology keeps the room of its largest state, and the scroll effect depends on the tree's width, a number.
- **Fitting a graph into five lanes:** count the lines passing each column as well as the cards. Dropping the lines that another prerequisite implies, and letting technologies move to a later column of their era, was enough for the whole Industry tree, but only after three prerequisites changed (#5289). No layout found five lanes without that.
- **Test:** compare the middle of every technology before and after the click, after scrolling to it. Playwright scrolls a target into view by itself, which looks like a jump.
