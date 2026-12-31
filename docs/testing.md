# Local verification

Use [justfile](../justfile) from the checkout root. Recipes use this checkout's target directory and the checked-in lockfile. Run the tests directly on the [primary Mac](performance.md#primary-release-target). The local workflow uses neither the GitHub CLI nor GitHub CI. Use a scratch HOME for game runs. The original 9346b5f baseline passed 117 tests and a release build. Clippy reported 25 warnings, including 21 complex types or long signatures. Record new lint exceptions individually.

| Command | Scope |
| --- | --- |
| `just verify-local` | Compilation, Clippy, tests, capture tooling and asset consistency |
| `just assets-local` | Check generator names, GLB structure, collision names and recorded line sets without Blender |
| `just rebuild-models-local` | Regenerate every model and collision shape in a disposable tree and compare with shipped assets |
| `just compatibility-local` | Historical careers, generator identities, recovery and pilot sessions |
| `just replay-local` | Record a fight, docking and trade, then replay at 30, 60 and 120 Hz |
| `just scenarios-local` | Replay, release build and five gameplay checks in sequence |
| `just verify-full-local` | Quick checks, advisory audit and rendered scenarios |
| `just benchmark-local` | Eight rendered cases and one checkpoint workload. See [performance](performance.md) |

Keep the ordinary command names too, such as `just check` and `just test`. Use a current local RustSec database for offline checks. The optional APEX_OLD_SAVE test exits early unless given a copy. Never use a player's actual path.

## First production release

Run `just compatibility-local` followed by `just verify-full-local` on the M4 Pro Mac mini. The second command runs the release flights one at a time. With dependencies and the advisory database already cached, set `CARGO_NET_OFFLINE=true` for both commands. Check the database’s age when reviewing a release candidate.

Keep the test results separate from the [performance report](performance.md). Run `just benchmark-local` on the same Mac when idle. Label a run made alongside other workloads with `APEX_BENCH_CONDITIONS=busy`. [The package script](../tools/package.sh) compiles the program again with other path flags. To check exactly what is handed out, set `APEX_BIN=dist/Apex.app/Contents/MacOS/Apex` for `tools/shoot.sh`. For final acceptance also play the packaged app with a scratch HOME on the target display and check input, audio and recovery.

## Economy and law

Run `just compatibility-local` to exercise the [checkpoint migration](../src/career/disk.rs) and [cargo tests](../src/career/cargo.rs). Run `just test-local` for hunter identity, payments, patrol risk, market thresholds and partial-order feedback. With the release build, use `APEX_BIN=./target/release/apex tools/shoot.sh 3 ui-debts`. Look for three separate balances, outlaw status, two crates bought out of five and a rescue. Hushdust has a bid and no buy button. The wardens collect 2,100 credits, excluding the private bounty.

## Catalogue checks

[Quick asset checks](../tools/check_assets.py) inspect source tables and GLB headers without importing Blender or speech libraries. The [Rust loader tests](../src/scene/catalogue.rs) compare the complete compiled set with the files on disk and verify world codes in the shader. Cargo fixtures exercise missing and duplicate entries. The [negative tests](../tools/test_assets.py) check that comparisons reject missing files, duplicate keys and reversed triangle winding.

Run `just rebuild-models-local` separately with Blender 5.3. Set `BLENDER` to an alternate executable path if needed. The command copies the generators into a temporary directory, builds there and checks every GLB and the parsed collision shapes. A mesh may emit whole triangles in a different order within a primitive. Positions, normals, winding, indices within each triangle and material assignments must agree. Investigate any named difference before refreshing shipped files. The quick and full verification recipes leave all generated assets in place.

## Captures and scenarios

[Developer views](../src/dev.rs) default to seed 1984. Set APEX_SEED to an unsigned decimal seed to repeat another Drift. APEX_SYSTEM selects a place or a view-specific kind. Plain screenshots and films can end at any point in a flight. APEX_VERIFY=1 requests a complete scenario with one APEX_SHOTS deadline.

| View | Seconds | Required outcome |
| --- | ---: | --- |
| ui-learn | 100 | Complete the keyboard lessons |
| ui-pad | 110 | Navigate menus and complete lessons with the simulated controller |
| ui-keys | 110 | Navigate menus and complete lessons with keyboard input |
| ui-tour | 88 | Launch, jump, berth, then trade |
| ui-wreck | 60 | Jump and scoop at least one crate |

The wreck view previews a jump on a copy of the career and selects a reachable wreck with salvage outside patrol territory. The real flight must still jump and scoop a crate. This keeps empty wrecks possible in ordinary play. A cold start can spend several seconds preparing graphics. The deadline includes that time, so inspect the first lesson timestamp and repeat on an idle Mac if the log shows a startup stall.

Run one example with `APEX_VERIFY=1 APEX_BIN=./target/release/apex tools/shoot.sh 88 ui-tour`. Inspect the scenario result, log and image under shots/. The game checks the outcome at the requested time and then waits for Bevy to finish outstanding captures. A pending request after 30 more seconds fails the run. The runner independently requires a fresh PNG in its temporary directory. Reproduce failures with the same seed. A fixed seed controls starting conditions. Variable frame timing can still affect outcomes.

For repeated chart and station input, cancellation and adaptive resolution, see [arrival and navigation](performance.md#arrival-and-navigation). These developer views use synthetic inputs. Check the physical mouse, keyboard, controller and VoiceOver on the target display as part of release acceptance.

## Random careers and flights

`just test-local` plays a small sample, `just soak-local` twenty times as much. The second is part of `just verify-full-local` and takes about three minutes.

| Test | What it does | What has to hold |
| --- | --- | --- |
| [Careers](../src/career/soak.rs) | Hundreds of random orders, jumps, searches, wrecks and jobs per pilot | Money and crates add up, a refusal changes nothing, nobody is stranded after a service, every state can be saved, and a pilot who reloads on the way ends up the same |
| Sessions, same file | One pilot over 25 sessions with a real writer | What was saved comes back, and no more than three backups remain |
| Drifts, same file | Many seeds | Every system can be reached with the first drive, and nothing solid stands in the way in |
| [Flights](../src/play/checks/soak.rs) | Random hands at the stick, near a station and in a fight | The same input gives the same flight at 30, 60 and 120 Hz |
| Jumps, same file | 60 jumps in a row | The right system, no shots brought along, and no entities pile up |

A failure names its seed. Repeat it with `APEX_SOAK_SEED=17 cargo test soak -- --nocapture`. When the mistake is fixed, add the seed to `KEPT` in [the career tests](../src/career/soak.rs), so that it is tried first from then on.

[The gate tests](../tools/test_gates.py) run the recipes with stand-ins for every command. They let each step fail in turn and check that the recipe stops there with an error.

## Bug reports

Run `APEX_BIN=./target/release/apex tools/shoot.sh 4 ui-copied` and read the report in the log. Test runs print it there and leave the clipboard alone. The [menu suite](../src/ui/checks.rs) makes a real save fail and looks for the pilot's name, number and folder in the report. The [diary tests](../src/diary.rs) check that only the latest frames and events are kept.

## Replay a flight

`just replay-local` writes `target/flight-replay.json` after the [replay test](../src/play/checks/replay.rs) succeeds. It records seed 1984, settings, initial traffic, patrol and loot streams, tick inputs, observed outcomes, a station purchase and the final career. The test serializes and reads its recording before running the comparisons. A mismatch reports the seed, render cadence, first divergent tick and both observations.

The test uses the same executable and platform for recording and playback. It exercises flight rules against a stationary raider and calls the station action handler after a successful berth. It does not record an arbitrary player session or promise compatibility across builds. The [calibration table](simulation.md) covers the separate handling and balance checks.

## Combat checks

Run `just test-local` for the [combat tests](../src/play/checks/combat.rs) and [station catalogue checks](../src/solid.rs). They exercise overlapping targets in both spawn orders, cover in front of and behind a ship, a moving crossing, lifetime limits, protected allies, difficulty and the open docking lane. The cadence test equips a raider with the player's reload interval and handling. At 30, 60 and 120 Hz, both fire on ticks 1 and 8 after idling, fire 19 times in two seconds and recover from the same forced overheat. Another test checks that an exact tie goes to cover.

After a release build, run `APEX_BIN=./target/release/apex tools/shoot.sh 7,12 ui-cover ui-fight`. In the first view the pilot fires at a warden behind the home station. Check the target's shield, the sparks on the station and the warning after the first bolt. The fifth brings the penalty, because a warden is no enemy. The second view exercises open combat. These pictures supplement the assertions about damage, cargo and legal consequences.

Run `APEX_BIN=./target/release/apex tools/shoot.sh 5,8,11 ui-station-hit` for the consequences of hitting a station. The log must show the warning and the bill for a dent, then the warning and the penalty for firing.

## Rules and plugin order

`just test-local` exercises [ship condition](../src/combat.rs), [patrol decisions](../src/law.rs), [job claims](../src/career/settlement.rs) and [partial trades](../src/career/station.rs) with ordinary values. The [flight harness](../src/play/checks.rs) checks plugin registration, adds probes in reverse order and checks their actual order over a tick. It damages the live hull, docks at 30 Hz and checks the hull at relaunch. The [menu tests](../src/ui/checks.rs) queue actions across both entry and departure to catch stale purchases. Run `just scenarios-local` for the release flights after schedule changes.

## Checkpoints and flight transitions

[Synthetic fixtures](../tests/fixtures/) cover both version 1 hold lengths, version 2 and mixed version 3 cargo and writs. They pin seeded system identities and routes. [Pilot tests](../src/profiles/compatibility.rs) exercise index rebuilds, imports, independent copies, writer exclusion and read-only archives. The [menu suite](../src/ui/checks.rs) uses disposable directories to exercise both new-pilot prompts, disposable training, difficulty, recovery and failures during writing, rename and retirement. It checks keyboard defaults, retry without repeating a trade, and explicit exit without saving. The [flight tests](../src/play/checks.rs) exercise menu transitions, control loss, charge cancellation, patrol law and shots across a jump using the Bevy update schedule.

Inspect the dialogs after a release build with the following command. The views stage the messages without opening player files. The scratch tests exercise the actual filesystem failures.

```bash
APEX_BIN=./target/release/apex tools/shoot.sh 6 ui-training ui-new-career ui-save-failed ui-retire-failed
APEX_BIN=./target/release/apex tools/shoot.sh 6 ui-careers ui-rename ui-delete ui-recovery ui-archive ui-duplicate ui-practice
```

## Accepted release checks

Extend property coverage and run longer travel sessions before release. Inspect relevant images and test mouse aiming, real controller disconnect and haptics, both voices, readability and recovery with a human pilot. Record results in Beads. Never use the real career or enable hosted CI for these checks.
