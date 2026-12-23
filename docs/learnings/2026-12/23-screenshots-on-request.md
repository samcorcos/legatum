## 2026-12-23: native screenshots only when asked for

- GitHub runs five of our Mac jobs at once. The simulator tour ran on every push to a pull request that touched the engine or the shell, for up to 55 minutes each. With about ten iPhone branches open, three of the five Macs were taking pictures, two of them for web-only branches, and iPhone builds waited over an hour to start.
- The tour now runs only on a pull request labelled `screens`, or by hand with `screens_of`. The iPhone build still runs on every such push.
- The label is read from the push's event, so a label added after a push counts from the next push; re-running the old run does not pick it up.
