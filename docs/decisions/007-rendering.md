# 007 · Keep presentation responsive

Accepted for 0.2.0. See [architecture](../architecture.md) for current implementation status.

## Context

The display resolution can exceed the GPU budget. Jump generation can stall a single frame.

## Decision

Retain a separately scaled 3D image, sharp UI and the every-pixel option. Prepare one destination sky while the jump drive charges. A local M8 diagnostic on the busy M4 Pro spent 464 to 679 ms generating one cube at seed 1984. The synchronous work alone exceeded the 50 ms visible-stall budget on that run.

Keep at most one pending job or prepared handle alongside the current sky. The job owns six 512 × 512 faces at four bytes per texel, 6 MiB in total, plus thread and upload overhead. Each face checks cancellation once per row. A replacement waits for the old workers to stop. A cancelled result stays invalid even when the pilot selects the same star again. Dropping the prepared handle releases an unused destination through Bevy’s asset lifecycle.

Only the arrival message can install the destination. On a cold start or a missed deadline, finish the matching job or generate synchronously. A late frame is preferable to showing another star’s sky or changing jump timing. Keep the 50 ms target and check displayed stalls on the primary Mac before release.

Keep the directional light alongside the main camera for the lifetime of the renderer. Change the light’s colour and rotation at arrival. Bevy 0.20 keys a shadow view by light, camera and cascade. Replacing the light gave its four cascades fresh identities on every visit. Allocation traces showed growing bind groups for bin unpacking and uniform allocation. Keep the existing identities so the renderer can reuse those entries.

Text layouts refer to font textures by asset ID. Bevy’s font atlas owns the strong handles. Run cleanup after layout, when those IDs describe the next drawing. Keep all referenced pages, including hidden labels. Check every two seconds of real time so pausing flight does not prevent cleanup. The 32 MiB trigger leaves room for reuse between checks.

## Consequences

Track actual resolution, frame tails and memory together with the [local diagnostics](../performance.md#arrival-and-navigation). The render probe includes queueing and upload preparation. It cannot certify display latency. Keep the six-face calculation and colour packing identical across paths. No persistent sky cache, entity pool or collision partition is justified by a busy run alone. Rendering pressure must never change gameplay rules.
