# 005 · Make failures repeatable

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

Clock-selected galaxies confound comparisons and make encounter failures hard to reproduce.

## Decision

Default developer runs to seed 1984 with an explicit override. Keep player variation. Extend toward tick-based input replay on the same build and platform.

## Consequences

Record seeds and vary them deliberately. Matching seeds alone cannot guarantee identical flight results.
