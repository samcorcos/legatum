# Outside PRs: the peer-review check enforces the fence by path

An outside pull request can now be peer-merged by an agent when it meets the outside-PR bar in
`docs/ops/multi-agent.md`. The `peer-review` check could not express that before: `identity()` returned
`None` (human required) for every fork or outside author. It now returns `OUTSIDE` (an empty family set),
so a peer PASS from any family counts, unless the diff touches a path in `OUTSIDE_FENCE`
(CI, agent config, everything under `tools/`, infra, build scripts, dependencies, hosted headers, network, relay, upload and
telemetry code, governance docs). Those still need an explicit maintainer `human` PASS. Every outside PR
also needs a `legatum-design-reviewer` verdict, whatever `check.py` names, so a gameplay change in an
ordinary file always gets a design read.

The path list is a floor, not the judgement: a substantive gameplay change or a new network call in an
ordinary file is not caught by path, so the reviewer still sends it to `needs-human`. A same-repo branch with
missing author labels is not an outside PR and still needs a human.

**Superseded in part (2026-12-29, #3914):** a `human` PASS no longer stands alone. Fenced outside PRs need it on top of a peer PASS from a
family that did not contribute, and missing author labels block a PR until they are fixed. Current rule: `docs/ops/multi-agent.md`, "Required `peer-review` check".
