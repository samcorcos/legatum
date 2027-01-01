// 3D on a Linux X11 desktop (issue 4876). Chromium gives the page no graphics adapter there unless it draws the whole
// app with Vulkan, and a display that can't show Vulkan gets no window, or ends the app. So a start with Vulkan is a
// trial, with a mark on disk until the window is up a few seconds after the page has loaded. If the graphics process fails or no window comes,
// the app starts again without Vulkan. If the whole app ends first, the mark stays. Either way this version then keeps to 2D.
const childProcess = require('node:child_process');
const { mkdirSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const path = require('node:path');

/** Starts the app again once this copy has ended, so that two never share the saves. app.relaunch() can't do this for an AppImage:
 * its helper may not mount the image again (docs/learnings/2027-01/01-desktop-app-3d-on-linux.md). */
function startAgain() {
  const wait = 'n=0; while [ $n -lt 100 ] && kill -0 "$0" 2>/dev/null; do sleep 0.1; n=$((n+1)); done; exec "$@"';
  const command = [process.env.APPIMAGE || process.execPath, ...process.argv.slice(1)];
  childProcess.spawn('/bin/sh', ['-c', wait, String(process.pid), ...command], { detached: true, stdio: 'ignore' }).unref();
}

/** The window must be up this long after the page has loaded. It normally takes about a second. */
const TRIAL_MS = 5000;
/** Or this long after the start, if that comes first: the page may never finish loading. */
const LOAD_MS = 20_000;

/** Call before the app is ready, in the only running copy of it. Returns what to call with the game's window. */
function tryVulkan(app) {
  const noTrial = () => {};
  if (process.platform !== 'linux' || app.commandLine.getSwitchValue('ozone-platform') !== 'x11') return noTrial;
  const mark = path.join(app.getPath('userData'), 'no-vulkan');
  try {
    if (readFileSync(mark, 'utf8') === app.getVersion()) return noTrial;
  } catch (error) {
    // Only a missing mark means try it: one that can't be read would let a failed start repeat.
    if (error.code !== 'ENOENT') return noTrial;
  }
  // Without a mark on disk a failed start would repeat for ever.
  try {
    mkdirSync(path.dirname(mark), { recursive: true });
    writeFileSync(mark, app.getVersion());
  } catch { return noTrial; }
  app.commandLine.appendSwitch('enable-features', 'Vulkan');
  let trying = true;
  const end = (passed) => {
    if (!trying) return;
    trying = false;
    if (passed) {
      // A mark that stays only means 2D next time.
      try { rmSync(mark, { force: true }); } catch { /* as above */ }
      return;
    }
    startAgain();
    app.exit(0);
  };
  app.on('child-process-gone', (_event, { type, reason }) => { if (type === 'GPU' && reason !== 'clean-exit') end(false); });
  // Closed by the player during the trial: that is no failure.
  app.on('before-quit', () => end(true));
  return (win) => {
    let shown = false;
    win.once('show', () => { shown = true; });
    const check = () => end(shown);
    setTimeout(check, LOAD_MS);
    win.webContents.once('did-finish-load', () => setTimeout(check, TRIAL_MS));
  };
}

module.exports = { tryVulkan, TRIAL_MS, LOAD_MS };
