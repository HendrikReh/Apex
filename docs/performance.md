# Measuring Apex

## Baseline at 9346b5f

The quiet M4 Pro comparison recorded in Beads `Apex-yuy.6` on 30 December 2026 used 2560 × 1440 offscreen, four matched Drifts and alternating build order. The earlier build was 3362753.

| View | Earlier | Baseline | Paired two-second readings |
| --- | ---: | ---: | ---: |
| ui-flight | 12.5 ms | 12.5 ms | 64 |
| ui-fight | 11.8 ms | 11.9 ms | 80 |

These are historical offscreen readings. They do not measure displayed frame pacing. A separate 1920 × 1080 fixed-scale combat run during other builds reported 29–39 FPS. Exclude that run from comparisons.

## Reproduce a measurement

Run `just benchmark-local` on an idle Mac. Save copies of the logs before repeating a view. The runner replaces its per-view log. Keep build, chip, display, seed, view, settings and scale with the log. Warm each binary first. Alternate the order of the two builds for each matched seed. Repeat, then compare pairs. Never run two scenarios or a build alongside a measurement. A sustained difference above 5% deserves investigation.

[The meter](../src/dev.rs) reports median and 95th percentile frame times in two-second windows. See the actual drawing resolution too. For a fixed offscreen resolution set APEX_SIZE and APEX_SCALE=1. For the governor use APEX_SCALE=auto. APEX_METER=free also disables display synchronization. An isolated window uses APEX_VIEW with no shot time. Use a scratch HOME.

## Saving a late career

The [checkpoint sample](../src/career/store/compatibility.rs) fills all 3,600 stock entries and visits all 240 systems. On the local Mac the M3 test build took 22.99 ms median, 25.98 ms p95 and 26.03 ms maximum over 20 synchronized writes of 338,026 bytes after a warm-up. Each write changed the balance and rotated history. The sample covers validation and disk work. Measure player-visible stalls separately in a release build.

Reproduce with `CARGO_TARGET_DIR="$PWD/target" cargo test --locked late_career_checkpoint_sample -- --nocapture` on an idle Mac.

## Accepted release targets

With automatic resolution on the M4 Pro, aim for 60 FPS in flight, combat, chart and station after settling. Fewer than 3% of frames should exceed 18.6 ms, p95 at most 18.6 ms and p99 at most 25 ms. Input should register within two displayed frames. Keep visible jump stalls and typical checkpoint writes below 50 ms each. Record maximums as well as percentiles.

The initial meter cannot certify those targets. The extended suite will include travel and memory growth, idle and heavy combat, repeated chart navigation and late-career writes. Profile [sky generation](../src/sky.rs), upload and presentation separately. Measure before changing cache size or concurrency. Compare images and verify cancellation before adopting prefetching.
