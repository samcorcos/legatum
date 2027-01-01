// The desktop app (Windows, macOS, Linux): the web build in an Electron window, playable with no connection (issue
// 2270). It holds no game code of its own today: the same app/dist the website serves, with the films
// packed in (tools/release/app-dist.sh), is shipped inside the app and served from legatum://app/ (serve.cjs).
// A fixed scheme and host keep one origin across launches, so saves in localStorage and IndexedDB stay put.
//
// What the shell adds, and nothing else: one window, a menu on macOS (where an app needs one), links to the web opened
// in the system browser, and a page that cannot navigate away, open windows or reach Node.
const path = require('node:path');
const { app, BrowserWindow, Menu, protocol, session, shell } = require('electron');
const { tryVulkan } = require('./graphics.cjs');
const { serve, safeExternalUrl, isAppUrl, isAllowedPermissionOrigin } = require('./serve.cjs');

const SCHEME = 'legatum';
const HOST = 'app';
const ORIGIN = `${SCHEME}://${HOST}`;
const START = `${ORIGIN}/`;
// The web build: inside the installed app, or app/dist in a checkout (LEGATUM_WEB_ROOT overrides it for tests).
const ROOT = process.env.LEGATUM_WEB_ROOT
  ? path.resolve(process.env.LEGATUM_WEB_ROOT)
  : app.isPackaged ? path.join(process.resourcesPath, 'web') : path.resolve(__dirname, '../app/dist');
// Settings and saves in their own folder for tests, never the player's.
if (process.env.LEGATUM_USER_DATA) app.setPath('userData', path.resolve(process.env.LEGATUM_USER_DATA));

protocol.registerSchemesAsPrivileged([
  { scheme: SCHEME, privileges: { standard: true, secure: true, supportFetchAPI: true, stream: true, codeCache: true } },
]);

const PERMISSIONS = new Set(['fullscreen', 'keyboardLock', 'pointerLock', 'clipboard-sanitized-write']);

/** Open https links (the privacy notice, credits) in the system browser; never in the app. */
function openOutside(url) {
  const safe = safeExternalUrl(url);
  if (safe) shell.openExternal(safe).catch(() => {});
}

function createWindow() {
  const win = new BrowserWindow({
    width: 1440, height: 900, minWidth: 1000, minHeight: 600,
    title: 'Legatum', backgroundColor: '#e6dcc4', show: false, autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true, sandbox: true, nodeIntegration: false, spellcheck: false,
      devTools: !app.isPackaged || process.env.LEGATUM_DEVTOOLS === '1',
    },
  });
  win.once('ready-to-show', () => win.show());
  win.webContents.setWindowOpenHandler(({ url }) => { openOutside(url); return { action: 'deny' }; });
  win.webContents.on('will-attach-webview', (event) => { event.preventDefault(); });
  const guardNav = (event, url) => {
    if (isAppUrl(url, ORIGIN)) return;
    event.preventDefault();
    openOutside(url);
  };
  win.webContents.on('will-navigate', guardNav);
  win.webContents.on('will-redirect', guardNav);
  void win.loadURL(START);
  return win;
}

function macMenu() {
  return Menu.buildFromTemplate([
    { role: 'appMenu' },
    { role: 'editMenu' },
    { label: 'View', submenu: [{ role: 'togglefullscreen' }] },
    { role: 'windowMenu' },
  ]);
}

if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  const watchStart = tryVulkan(app);
  app.on('second-instance', () => {
    const [win] = BrowserWindow.getAllWindows();
    if (win) { if (win.isMinimized()) win.restore(); win.focus(); }
  });
  app.whenReady().then(() => {
    protocol.handle(SCHEME, (request) => {
      let url;
      try { url = new URL(request.url); } catch { return new Response(null, { status: 404 }); }
      if (!isAppUrl(request.url, ORIGIN) || !['GET', 'HEAD'].includes(request.method)) return new Response(null, { status: 404 });
      return serve(ROOT, url.pathname, { method: request.method, range: request.headers.get('range') });
    });
    session.defaultSession.setPermissionRequestHandler((wc, permission, callback, details) => {
      callback(PERMISSIONS.has(permission) && isAllowedPermissionOrigin(details?.requestingUrl, wc?.getURL?.(), ORIGIN));
    });
    session.defaultSession.setPermissionCheckHandler((wc, permission, requestingOrigin) => {
      return PERMISSIONS.has(permission) && isAllowedPermissionOrigin(requestingOrigin, wc?.getURL?.(), ORIGIN);
    });
    Menu.setApplicationMenu(process.platform === 'darwin' ? macMenu() : null);
    watchStart(createWindow());
    app.on('activate', () => { if (BrowserWindow.getAllWindows().length === 0) createWindow(); });
  });
  app.on('window-all-closed', () => app.quit());
  // Write settings and saves held in memory to disk before the app exits.
  app.on('before-quit', () => session.defaultSession.flushStorageData());
}
