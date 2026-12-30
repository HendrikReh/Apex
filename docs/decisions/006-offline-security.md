# 006 · Protect local progress and privacy

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

The player owns editable local files and may choose to share a report.

## Decision

Validate before use, preserve recovery copies and require explicit diagnostic export. Keep the game offline.

## Consequences

Review native boundaries and dependencies locally. Reconsider the model if imported assets or networking enter scope.
