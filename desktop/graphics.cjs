// 3D on a Linux X11 desktop (issue 4876). Chromium gives the page no graphics adapter there unless it draws the whole
// app with Vulkan, and a display that can't show Vulkan gets no window, or ends the app. So a start with Vulkan is a
// trial, with a mark on disk until the window has been up for a few seconds. If the graphics process fails or no window comes,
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

/** How long after the page has loaded the window must be up. It normally takes about a second. */
const TRIAL_MS = 5000;

/** Call before the app is ready, in the only running copy of it. Returns what to call with the game's window. */
function tryVulkan(app) {
  const noTrial = () => {};
  if (process.platform !== 'linux' || app.commandLine.getSwitchValue('ozone-platform') !== 'x11') return noTrial;
  const mark = path.join(app.getPath('userData'), 'no-vulkan');
  try {
    if (readFileSync(mark, 'utf8') === app.getVersion()) return noTrial;
  } catch { /* no mark: try it */ }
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
    if (passed) return rmSync(mark, { force: true });
    startAgain();
    app.exit(0);
  };
  app.on('child-process-gone', (_event, { type }) => { if (type === 'GPU') end(false); });
  // Closed by the player during the trial: that is no failure.
  app.on('before-quit', () => end(true));
  return (win) => {
    let shown = false;
    win.once('show', () => { shown = true; });
    win.webContents.once('did-finish-load', () => setTimeout(() => end(shown), TRIAL_MS));
  };
}

module.exports = { tryVulkan, TRIAL_MS };
