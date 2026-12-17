# A symlinked node_modules can pass a test CI cannot start (2026-12-16)

**What happened.** A worktree that symlinked the main checkout's `app/node_modules` ran a new test with
`// @vitest-environment jsdom` and it passed. CI failed every `app-test` shard: "Cannot find package 'jsdom'".
The app does not declare jsdom; the main checkout's `node_modules` held it from some earlier install.

**Rule.** The app's declared DOM test environment is happy-dom (`// @vitest-environment happy-dom`, used by most component tests); the default is node. jsdom is not a dependency: never name it. For small DOM-shaped code a plain stand-in object is enough (see `app/src/platform/pageZoom.test.ts`: a fake window that records listeners and fires stubbed events). Don't trust a local pass from a shared or symlinked `node_modules` for a test that names an environment or package the app's `package.json` does not list.
