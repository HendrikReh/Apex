# 007 · Keep presentation responsive

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

The display resolution can exceed the GPU budget. Jump generation can stall a single frame.

## Decision

Retain a separately scaled 3D image, sharp UI and the every-pixel option. Profile arrival latency before adding bounded prefetching.

## Consequences

Track actual resolution, frame tails and memory together. Rendering pressure must never change gameplay rules.
