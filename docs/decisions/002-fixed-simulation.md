# 002 · Run flight at 60 Hz

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

Variable frame duration changes cooldowns and timing. A second 120 Hz simulation would double step frequency.

## Decision

Use a 60 Hz fixed step, interpolation and buffered one-shot actions. Start with a five-step catch-up cap.

## Consequences

Compare controls, heat and damage across render rates. Pause and transit require explicit permissions. The [M4 calibration](../simulation.md) records the changes to sustained fire and heat.
