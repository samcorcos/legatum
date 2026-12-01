# 2026-11-29: Built side-effect imports are dependency edges

- Vite emits side-effect imports such as `import"./GameScreen-hash.js"` in built chunks. `refsIn` recognized dynamic and named imports but omitted this form.
- A minimal built tree with `index.html` loading `assets/main.js`, which side-effect imports a missing chunk, incorrectly passed `check-dist-refs.mjs` with only one checked reference.
- The shared parser also feeds `carry-assets.mjs` when crawling an older deployment. Missing that edge can omit chunks needed by preserved builds.
- Treat side-effect imports as relative dependencies in the existing shared parser; exercise both missing and present dependencies with tiny built-tree fixtures. This needs no engine or gameplay change.
