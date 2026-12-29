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

**Superseded in part (2026-12-29, #3914; updated 2026-12-30):** a `human` PASS no longer stands alone. Fenced outside PRs need it on top of the current agent peer approval (a `peer: PASS` from an uninvolved family, or from at least two distinct families on the current head when all three contributed). Missing author labels still block same-repo agent PRs until fixed (forks need no author label). Current rule: `docs/ops/multi-agent.md`, "Required `peer-review` check".
