import { rulesVersion } from './rules-version.mjs';
import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import { readFileSync, realpathSync } from 'node:fs';
import { execSync } from 'node:child_process';
import { webpAssets } from './vite-plugin-webp.ts';

// The title screen's build label (src/buildLabel.ts): the release label if set, else git describe
// against the last playtest-* tag.
const describe = (() => {
  try {
    return execSync("git describe --tags --match 'playtest-*' --always", { stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim();
  } catch {
    return '';
  }
})();

// The web build's public address, for the link-preview tags in index.html (they need absolute URLs).
// package.json's `homepage` is the one place it is written; LEGATUM_SITE_URL overrides it for another host.
const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as { homepage: string; version: string };
const siteUrl = (process.env.LEGATUM_SITE_URL || pkg.homepage).replace(/\/+$/, '');

// The site keeps every build's scripts for days (tools/release/keep-builds.mjs), and a change to one script renames nearly
// all of them, because they name each other by hash. So a build ships a few files, each holding what a screen needs, not one
// per lazy import: the live site has a limit on files (issue 4405). A new lazy screen belongs in one of these lists. What two
// groups both use goes in `shared`; otherwise one group loads the whole of the other. So does `artWarm`, which the title
// screen fetches; `render` is apart because the menus warm up the 3D map, which needs it but not the game.
const files = (...names: string[]) => new RegExp(`[\\\\/]src[\\\\/](.*[\\\\/])?(${names.join('|')})\\.tsx?$`);
const groups = [
  { name: 'index', tags: ['$initial' as const], priority: 5 },
  { name: 'shared', priority: 4, test: files('terrain', 'HexBackdrop', 'JoinCodeField', 'HostSeatButtons', 'ReclaimSeatButton', 'openingFilm', 'momentFilms', 'cityTerritoryText', 'RivalsTable', 'artWarm') },
  { name: 'render', priority: 3, test: files('render') },
  { name: 'guide', priority: 3, test: files('GuideDialog', 'guideIndex') },
  { name: 'game', priority: 2, test: files('GameScreen', 'PerfOverlay', 'Training', 'TechPanel', 'CitiesOverview', 'DiplomacyPanel', 'ObjectiveSheet', 'GameOver', 'PeaceTalks', 'AlarmScreen', 'DeskShell') },
  { name: 'menus', priority: 1, test: files('LobbyScreen', 'JoinScreen', 'OnlineLobbyScreen', 'StagingScreen') },
];

export default defineConfig({
  // The website build (scripts/build-web.sh sets LEGATUM_WEBP=1) serves the bundled PNG art as WebP; the dev server and a plain `npm run build` keep PNG.
  plugins: [react(), ...(process.env.LEGATUM_WEBP === '1' ? [webpAssets()] : []), { name: 'legatum-site-url', transformIndexHtml: (html: string) => html.replaceAll('%SITE_URL%', siteUrl) }],
  define: {
    __BUILD_LABEL__: JSON.stringify(process.env.LEGATUM_BUILD_LABEL ?? ''),
    __BUILD_DESCRIBE__: JSON.stringify(describe),
    __APP_VERSION__: JSON.stringify(pkg.version),
    __RULES_VERSION__: JSON.stringify(rulesVersion),
    // The build's UTC time, for the title screen's "Last updated" line (src/buildTime.ts).
    __BUILD_TIME__: JSON.stringify(process.env.LEGATUM_BUILD_TIME || new Date().toISOString()),
  },
  // A relative base, so the build works from any folder of a static host.
  base: './',
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    // node_modules is
    // allowed by its real path: in worktrees it's a symlink to the main checkout, and fonts 403 otherwise.
    fs: { allow: ['.', realpathSync('node_modules')] },
  },
  build: { target: 'es2022', outDir: 'dist', chunkSizeWarningLimit: 750, rolldownOptions: { output: { codeSplitting: { groups } } } },
  worker: { format: 'es' },
  // 30 s per test and 60 s per hook: several WASM-backed tests take 4 to 10 s on a loaded machine,
  // and the 5 s default failed them on busy shared hosts (2026-11-21 audit).
  test: { environment: 'node', setupFiles: ['src/test/setupOffline.ts', 'src/test/setupWasm.ts'], include: ['src/**/*.test.{ts,tsx}', 'scripts/**/*.test.mjs'], testTimeout: 30_000, hookTimeout: 60_000 },
});
