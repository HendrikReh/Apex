# 008 · Select storage access at startup

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

A staged flight may use a real window. A screenshot flag alone cannot determine who may access the player's files.

## Decision

Choose the run mode before loading settings or careers. Give only player mode a storage path. Invalid developer configuration fails early.

## Consequences

Guard every storage operation including Continue and retirement. Preserve offscreen and visible developer runs and test both with scratch data.
