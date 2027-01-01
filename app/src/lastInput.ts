/** Focus last moved with Tab: Return then presses the focused control, as keyboard users expect, and what it opens takes the keyboard. */
let tabbed = false;
export const usingTab = (): boolean => tabbed;
export const noteTab = (): void => { tabbed = true; };
export function notePointerDown(): void { tabbed = false; }
