# Measuring Apex

## Primary release target

The first production release prioritizes the Mac mini with Apple M4 Pro, 14 CPU cores, 20 GPU cores and 64 GB of unified memory. The reference system runs macOS 27.3 on arm64 with Metal. This is the machine for [local verification](testing.md#first-production-release), performance comparisons and hands-on acceptance. Minimum requirements for other Macs remain a separate decision.

Record the OS build, active display resolution, graphics settings and background load with each acceptance run. Keep results from busy sessions for diagnostics only. Use a quiet run on this Mac for a release baseline.

## Baseline at 9346b5f

The quiet M4 Pro comparison recorded in Beads `Apex-yuy.6` on 30 December 2026 used 2560 × 1440 offscreen, four matched Drifts and alternating build order. The earlier build was 3362753.

| View | Earlier | Baseline | Paired two-second readings |
| --- | ---: | ---: | ---: |
| ui-flight | 12.5 ms | 12.5 ms | 64 |
| ui-fight | 11.8 ms | 11.9 ms | 80 |

These are historical offscreen readings. They do not measure displayed frame pacing. A separate 1920 × 1080 fixed-scale combat run during other builds reported 29–39 FPS. Exclude that run from comparisons.

## Reproduce a measurement

Run `just benchmark-local` on an idle Mac. The [runner](../tools/benchmark.py) builds the game and test binary before measurement, warms the release binary for six seconds and runs each case alone. It uses fresh scratch homes, seed 1984 and fixed 2560 × 1440 offscreen rendering. Do not run builds or other scenarios alongside it.

| Case | View | Seconds | Required observation |
| --- | --- | ---: | --- |
| Idle | ui-title | 10 | Title screen |
| Flight | ui-flight | 16 | Active flight ticks |
| Combat | ui-fight | 16 | At least two raiders |
| Heavy combat | ui-heavy | 16 | At least eight raiders, with a strengthened player shield for this view |
| Chart | ui-chart | 10 | Chart open |
| Jump | ui-tour | 22 | At least one jump |
| Docking | ui-tour | 88 | Verified launch, jump, berth and sale |
| Repeated travel | ui-course | 72 | At least three jumps |
| Late career | Test fixture, seed 37 | — | Twenty writes followed by a successful reload |

The [sampler](../src/dev/sample.rs) skips the first four seconds of each rendered case. It measures wall-clock frame intervals through the screenshot deadline, including stalls. It reports nearest-rank p50, p95, p99, maximum, fraction over 18.6 ms and total simulated and dropped ticks. The event counters cover the whole run. Each fresh worker measures its child's peak resident bytes, including startup and capture. This measures a process high-water mark. A memory leak needs a time series and a longer run.

Each UTC directory under `target/benchmarks/` holds logs, fresh pictures, individual samples and `report.json`. The report records the revision, local edits flag, executable hashes, compiler, chip, OS and settings. To establish a baseline on a quiet machine, use `APEX_BENCH_BASELINE=1 just benchmark-local`. Only a complete run can create `baseline.json` in the parent directory. Later runs leave it intact. If other workloads are running, set `APEX_BENCH_CONDITIONS=busy` to skip comparisons and prevent publication. Missing metrics, timeouts, missing captures and incomplete outcomes fail the run. Each failed case is listed in `failures`. A short sample keeps its frame count and elapsed time. Fewer than 60 frames after warm-up fails the case. The runner continues independent cases and exits unsuccessfully if any failed, including warm-up. Inspect the failed case’s log and report before repeating it.

Only compare matching machines, settings, workloads and profiles. A mismatched report lists the differences. For a match, inspect percentage changes and repeat differences above 5% with alternating build order. A single run cannot establish a regression. The historical two-second readings above use a different method.

For a short diagnostic use `APEX_METER=1` with [the capture tool](../tools/shoot.py). Use `APEX_SCALE=auto` to exercise the governor. `APEX_METER=free` disables display synchronization. An isolated window uses APEX_VIEW with no shot time and a scratch HOME.

## Arrival and navigation

Run these separately after `just release`. The [capture tool](../tools/shoot.py) supplies a scratch home. Keep the two navigation logs separately when comparing sizes because another run of the same view replaces the log.

```sh
APEX_BIN=./target/release/apex APEX_METER=sample APEX_SCALE=auto APEX_SIZE=2560x1440 tools/shoot.sh 120 ui-shuttle
APEX_BIN=./target/release/apex APEX_METER=sample APEX_SIZE=960x600 tools/shoot.sh 4,7,10,19 ui-nav
APEX_BIN=./target/release/apex APEX_METER=sample APEX_SIZE=3840x2160 tools/shoot.sh 4,7,10,19 ui-nav
```

`ui-shuttle` tops up the tank and flies back and forth. It alternates early and late cancellations before retrying. Compare the same direction after warm-up. `APEX_SKY` records generation, CPU submission, time until a render image exists, wait at arrival, scene command construction and the interval to the next update. These intervals overlap. The last interval includes scheduling and misses display presentation. Use a display trace to assess the 50 ms goal. `APEX_RESOURCES` samples live entities and asset counts every five seconds. Check them against the actual 3D size, discarded ticks, frame tails and process memory. The UI always draws at output resolution.

`APEX_VIEWS` logs changes in the number of keys held by the GPU binding tables for bin unpacking and uniform allocation. At a fixed camera configuration, both should stop growing. The directional light keeps the same shadow views through a jump. Compare `ui-shuttle` over several minutes at one fixed resolution before drawing conclusions about resident memory. Profiling tools can pause the game. Exclude those runs from frame-time comparisons.

Each `fonts_kib` reading counts the CPU image data for Bevy’s font atlases. `cubes` counts RGB9E5 images, including renderer assets, and `skies` counts scene backdrop materials. On this Mac, repeated HUD updates can add font pages even when no ships or skies change. Every two seconds, if atlas data exceeds 32 MiB, [UI cleanup](../src/ui.rs) keeps the pages referenced by current glyph layouts and drops unused ones. Hidden text counts too. The threshold triggers cleanup. Active text can exceed it. Check the image count across several cycles alongside the process resident set. A steady image count alone cannot rule out memory growth elsewhere.

`ui-nav` sends mouse movement, presses and releases to the offscreen target and uses Tab, M and arrows. Inspect `APEX_NAV` for desk changes, an open chart, a changed selection and a return to the market. At a fixed zoom, chart picks preserve the stars and update route labels and details. `cargo test --locked navigation_workload -- --nocapture` measures 24 desk changes and 24 wide chart picks without drawing. It reports live entity counts and retained controls. Those times exclude the GPU.

## M9 measurements on the primary Mac

The M4 Pro ran these offscreen release checks at seed 1984 on 30–31 December 2026 with other workloads active. The fixed suite completed all nine cases. No baseline was published. The figures below describe individual runs and cannot certify performance on the display.

| Workload | Frames | p50 | p95 | p99 | Over 18.6 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fixed 1440p flight | 975 | 12.20 ms | 13.97 ms | 14.93 ms | 0% |
| Fixed 1440p combat | 901 | 12.92 ms | 17.94 ms | 19.51 ms | 2.7% |
| Fixed 1440p chart | 492 | 12.11 ms | 13.44 ms | 14.62 ms | 0% |
| Fixed 1440p travel | 4,913 | 13.52 ms | 17.43 ms | 18.70 ms | 1.2% |
| Adaptive 1440p shuttle, two minutes | 8,209 | 14.18 ms | 17.52 ms | 19.19 ms | 1.94% |
| Fixed 720p shuttle, eight minutes | 33,636 | 14.06 ms | 18.61 ms | 20.64 ms | 5.07% |

The adaptive shuttle drew the scene between 1485 × 835 and 1971 × 1109. The fixed shuttle completed 50 jumps and 51 cancellations. All 50 arrivals used prepared skies and took 11.30 to 21.48 ms to the next update. Neither shuttle discarded ticks. The fixed shuttle exceeded the late-frame target, as did the fixed 1440p title screen at 22.5%. Repeat on a quiet machine before release.

After warm-up the eight-minute run held eight keys in each GPU binding table, one scene backdrop and 28 to 56 image assets. Resident memory fluctuated between 1,705 and 1,724 MiB during minute three and between 1,726 and 1,747 MiB in the last minute. Keep checking the small upward drift on longer runs. See Beads `Apex-spx.11.2` for the allocation investigation and `Apex-spx.16.2` for display acceptance.

## Saving a late career

The [checkpoint sample](../src/career/store/compatibility.rs) fills all 3,600 stock entries and visits all 240 systems. On the local Mac the M3 test build took 22.99 ms median, 25.98 ms p95 and 26.03 ms maximum over 20 synchronized writes of 338,026 bytes after a warm-up. Each write changed the balance and rotated history. The sample covers validation and disk work. Measure player-visible stalls separately in a release build.

Reproduce with `CARGO_TARGET_DIR="$PWD/target" cargo test --locked late_career_checkpoint_sample -- --nocapture` on an idle Mac.

## Accepted release targets

With automatic resolution on the M4 Pro, aim for 60 FPS in flight, combat, chart and station after settling. Fewer than 3% of frames should exceed 18.6 ms, p95 at most 18.6 ms and p99 at most 25 ms. Input should register within two displayed frames. Keep visible jump stalls and typical checkpoint writes below 50 ms each. Record maximums as well as percentiles.

The fixed offscreen suite cannot certify displayed pacing or input latency. Measure those on the target display, including repeated chart navigation. Profile [sky generation](../src/sky.rs), upload and presentation separately. Measure before changing cache size or concurrency. Compare images and verify cancellation before adopting prefetching.
