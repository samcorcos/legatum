const assert = require('node:assert/strict');
const childProcess = require('node:child_process');
const { EventEmitter } = require('node:events');
const { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { mock, test } = require('node:test');
const { tryVulkan, TRIAL_MS, LOAD_MS } = require('../graphics.cjs');

const onLinux = { skip: process.platform !== 'linux' };

/** One start of the app, keeping its data in `dir`. */
function start(dir, { platform = 'x11', version = '1.0.0' } = {}) {
  const app = Object.assign(new EventEmitter(), {
    switches: [], calls: [],
    commandLine: { getSwitchValue: () => platform, appendSwitch: (...s) => app.switches.push(s.join('=')) },
    getPath: () => dir, getVersion: () => version,
    exit: () => app.calls.push('exit'),
  });
  mock.method(childProcess, 'spawn', (...call) => { app.calls.push('start again'); app.spawned = call; return { unref() {} }; });
  const watchStart = tryVulkan(app);
  const win = Object.assign(new EventEmitter(), { webContents: new EventEmitter() });
  watchStart(win);
  /** The page loads, the window comes up or doesn't, and the trial's time passes. */
  const run = (shown) => {
    if (shown) win.emit('show');
    win.webContents.emit('did-finish-load');
    mock.timers.tick(TRIAL_MS);
  };
  return { app, run, vulkan: app.switches.includes('enable-features=Vulkan') };
}

function withDir(run) {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'legatum-graphics-'));
  mock.timers.enable({ apis: ['setTimeout'] });
  try { run(dir); } finally { mock.timers.reset(); rmSync(dir, { recursive: true, force: true }); }
}

test('on X11 a start that shows its window keeps Vulkan for the next one', onLinux, () => withDir((dir) => {
  const first = start(dir);
  assert.ok(first.vulkan);
  first.run(true);
  first.app.emit('child-process-gone', {}, { type: 'GPU', reason: 'crashed' });
  assert.deepEqual(first.app.calls, [], 'a failure during play is not a failed start');
  assert.ok(start(dir).vulkan);
}));

test('a graphics process that fails at start restarts the app once, without Vulkan until the next version', onLinux, () => withDir((dir) => {
  const first = start(dir);
  first.app.emit('child-process-gone', {}, { type: 'Utility', reason: 'crashed' });
  first.app.emit('child-process-gone', {}, { type: 'GPU', reason: 'clean-exit' });
  assert.deepEqual(first.app.calls, []);
  first.app.emit('child-process-gone', {}, { type: 'GPU', reason: 'crashed' });
  first.app.emit('child-process-gone', {}, { type: 'GPU', reason: 'crashed' });
  assert.deepEqual(first.app.calls, ['start again', 'exit']);
  assert.deepEqual(first.app.spawned[1].slice(2), [String(process.pid), process.execPath, ...process.argv.slice(1)]);
  const second = start(dir);
  assert.ok(!second.vulkan);
  second.run(true);
  second.app.emit('child-process-gone', {}, { type: 'GPU', reason: 'crashed' });
  assert.deepEqual(second.app.calls, []);
  assert.ok(!start(dir).vulkan);
  assert.ok(start(dir, { version: '1.0.1' }).vulkan);
}));

test('a start that brings up no window restarts without Vulkan', onLinux, () => withDir((dir) => {
  const first = start(dir);
  first.run(false);
  assert.deepEqual(first.app.calls, ['start again', 'exit']);
  assert.ok(!start(dir).vulkan);
}));

test('a page that never finishes loading, with no window, restarts without Vulkan too', onLinux, () => withDir((dir) => {
  const first = start(dir);
  mock.timers.tick(LOAD_MS - 1);
  assert.deepEqual(first.app.calls, []);
  mock.timers.tick(1);
  assert.deepEqual(first.app.calls, ['start again', 'exit']);
  assert.ok(!start(dir).vulkan);
}));

test('a mark that can be written but not read means no Vulkan', onLinux, () => withDir((dir) => {
  writeFileSync(path.join(dir, 'no-vulkan'), '', { mode: 0o200 });
  assert.ok(!start(dir).vulkan);
}));

test('a mark that cannot be removed stops nothing', onLinux, () => withDir((dir) => {
  const mark = path.join(dir, 'no-vulkan');
  const first = start(dir);
  // A folder in the mark's place can't be removed as a file.
  rmSync(mark);
  mkdirSync(mark);
  first.run(true);
  assert.deepEqual(first.app.calls, []);
  assert.ok(!start(dir).vulkan);
}));

test('an app that ended before its window showed starts without Vulkan next time, unless the player closed it', onLinux, () => withDir((dir) => {
  start(dir).app.emit('before-quit');
  assert.ok(start(dir).vulkan);
  assert.ok(!start(dir).vulkan);
}));

test('no Vulkan on Wayland, or where the mark cannot be written', onLinux, () => withDir((dir) => {
  assert.ok(!start(dir, { platform: 'wayland' }).vulkan);
  assert.ok(!existsSync(path.join(dir, 'no-vulkan')));
  writeFileSync(path.join(dir, 'file'), '');
  assert.ok(!start(path.join(dir, 'file')).vulkan);
}));
