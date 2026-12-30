# Local verification

Use [justfile](../justfile) from the checkout root. Recipes use this checkout's target directory and the checked-in lockfile. No GitHub workflow is needed. Use a scratch HOME for game runs. The original 9346b5f baseline passed 117 tests and a release build. Clippy reported 25 warnings, including 21 complex types or long signatures. Record new lint exceptions individually.

| Command | Scope |
| --- | --- |
| `just verify-local` | Compilation, Clippy, tests and failure checks for capture tooling |
| `just compatibility-local` | Historical careers, generator identities, recovery and pilot sessions |
| `just scenarios-local` | Release build and five serialized gameplay checks |
| `just verify-full-local` | Quick checks, advisory audit and rendered scenarios |
| `just benchmark-local` | Initial offscreen meter sample. See [performance](performance.md) |

Keep the ordinary command names too, such as `just check` and `just test`. Use a current local RustSec database for offline checks. The optional APEX_OLD_SAVE test exits early unless given a copy. Never use a player's actual path.

## Captures and scenarios

[Developer views](../src/dev.rs) default to seed 1984. Set APEX_SEED to an unsigned decimal seed to repeat another Drift. APEX_SYSTEM selects a place or a view-specific kind. Plain screenshots and films can end at any point in a flight. APEX_VERIFY=1 requests a complete scenario with one APEX_SHOTS deadline.

| View | Seconds | Required outcome |
| --- | ---: | --- |
| ui-learn | 100 | Complete the keyboard lessons |
| ui-pad | 110 | Navigate menus and complete lessons with the simulated controller |
| ui-keys | 110 | Navigate menus and complete lessons with keyboard input |
| ui-tour | 88 | Launch, jump, berth, then trade |
| ui-wreck | 60 | Jump and scoop at least one crate |

Run one example with `APEX_VERIFY=1 APEX_BIN=./target/release/apex tools/shoot.sh 88 ui-tour`. Inspect the scenario result, log and image under shots/. The game checks the outcome at the requested time and then waits for Bevy to finish outstanding captures. A pending request after 30 more seconds fails the run. The runner independently requires a fresh PNG in its temporary directory. Reproduce failures with the same seed. A fixed seed controls starting conditions. Variable frame timing can still affect outcomes.

## Checkpoints and flight transitions

[Synthetic fixtures](../tests/fixtures/) cover both version 1 hold lengths and version 2. They pin seeded system identities and routes. [Pilot tests](../src/profiles/compatibility.rs) exercise index rebuilds, imports, independent copies, writer exclusion and read-only archives. The [menu suite](../src/ui/checks.rs) uses disposable directories to exercise both new-pilot prompts, disposable training, difficulty, recovery and failures during writing, rename and retirement. It checks keyboard defaults, retry without repeating a trade, and explicit exit without saving. The [flight tests](../src/play/checks.rs) exercise menu transitions, control loss, charge cancellation, patrol law and shots across a jump using the Bevy update schedule.

Inspect the dialogs after a release build with the following command. The views stage the messages without opening player files. The scratch tests exercise the actual filesystem failures.

```bash
APEX_BIN=./target/release/apex tools/shoot.sh 6 ui-training ui-new-career ui-save-failed ui-retire-failed
APEX_BIN=./target/release/apex tools/shoot.sh 6 ui-careers ui-rename ui-delete ui-recovery ui-archive ui-duplicate ui-practice
```

## Accepted release checks

The extended suite adds property tests, replay across frame rates and long-running travel. Inspect relevant images and test mouse aiming, real controller disconnect and haptics, both voices, readability and recovery with a human pilot. Record results in Beads. Never use the real career or enable hosted CI for these checks.
