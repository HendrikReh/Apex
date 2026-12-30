# 004 · Keep identity independent of labels

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

Cargo positions, station assets and shader indices cross language and release boundaries.

## Decision

Use compiled catalogues, typed IDs and explicit mappings. New persistent content uses symbolic names. Preserve versioned system numbers.

## Consequences

Validate mappings and freeze representative seeds. Public scripting and third-party packs require separate design.
