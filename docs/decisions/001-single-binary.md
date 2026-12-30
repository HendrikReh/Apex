# 001 · Keep one binary

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

Rules and engine adapters change together in a small game.

## Decision

Use internal modules with narrow visibility. Feature plugins own registration and share scheduling rules.

## Consequences

The compiler and tests can check boundaries inside one crate. Revisit a workspace if a separate consumer or measured build cost warrants it.
