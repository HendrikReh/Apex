# 003 · Version and recover local checkpoints

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

Live structures evolve. Earlier indexed holds and historical writs must retain their meaning.

## Decision

Keep readable JSON with explicit migrations, stable career IDs, one writer and synchronous durable replacement.

## Consequences

Maintain synthetic fixtures, recovery copies and visible failure states. Profile saves before considering background writes.
