// Tells the page it runs in the desktop app (app/src/platform/app.ts) and on which system. Nothing else crosses into
// the page: it gets no Node, no file access and no messages to the main process.
const { contextBridge } = require('electron');

contextBridge.exposeInMainWorld('legatumDesktop', Object.freeze({ platform: process.platform }));
