## 2026-12-23: Check lazy styles on a retained page after the open-tab window

- With a relative base, Vite can name a screen stylesheet only in the preload array beside the importing chunk. Static and dynamic imports alone miss that stylesheet and its images.
- In #2759 an open tab kept playing after a local update. Continuing the same save in a fresh tab failed before the turn appeared. The two renderer files were present. The old GameScreen stylesheet was absent.
- Test with expired asset history and a fresh tab. Also test an earlier deployment that has already lost a stylesheet. Keep current build checks strict even if an older page refers to the same file.
