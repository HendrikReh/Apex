# Local data and privacy

Apex is an offline single-player game. Its main risks are losing progress, using invalid local data and accidentally disclosing player information. Keep runtime networking and telemetry out of the game. Building and auditing dependencies are separate developer operations.

## Current controls

Only ordinary player startup obtains the career directory. It needs an absolute HOME and refuses to start without one, so that careers never land in the current folder. Developer runs use isolated settings and no player store, even with a visible window. Never point a test at a real career. Use a scratch HOME for window checks and synthetic fixtures for recovery tests. Developer input is local operator configuration. Validate it before game startup.

[About](../src/about.rs) and [the UI](../src/ui.rs) assemble a report on explicit request. Review fields before adding data. Keep personal paths, raw files and names out. Developer reports stay off the clipboard. Keep native macOS actions and controller calls inside [mac](../src/mac.rs) and [pad](../src/pad.rs). Explain thread, lifetime and selector assumptions at unsafe boundaries.

[The decoder](../src/career/disk.rs) bounds regular file reads and rejects invalid identifiers and values before gameplay. [Pilot paths](../src/profiles.rs) use fixed-width numeric IDs. One writer holds the pilot lock through the session. Catalog reads keep damaged and newer files intact. These controls assume the local user controls the storage directory. File locks coordinate cooperating processes.

## Native boundary

Unsafe Rust appears in two files. `src/main.rs` denies `clippy::undocumented_unsafe_blocks`, so `just lint-local` fails on a block without a reason.

| Place | Calls | Why it holds |
| --- | --- | --- |
| [mac](../src/mac.rs) | Point the Quit menu item at `performClose:` | A main thread marker is required to reach the menu. The selector takes the sender, as every menu action does |
| [pad](../src/pad.rs), reading | Controller, sticks and buttons | The systems take `NonSendMarker` or the non-send `Kit`, which keeps them on the main thread. Optional parts of a controller stay optional |
| [pad](../src/pad.rs), feedback | Light, triggers, haptics | Same thread. Positions and strengths are constants within 0 and 1. `createEngineWithLocality:` is missing from the bindings and was checked against Apple's header: it takes one string and returns a nullable, autoreleased engine |
| [pad](../src/pad.rs), display sleep | `endActivity:` | It receives the token of the matching `beginActivity` once, because `Kit` gives it up |

The game hands no callbacks to Apple's frameworks, so no Rust panic can cross into them.

## What leaves the game

The game only writes to the clipboard and never reads it. The report needs a player run, the open About dialog and a press of its button. It holds the version, macOS version, graphics chip, engine, run mode, frame time, picture size, display settings with difficulty, whether a controller is connected, and the seed, system and day. A pilot's name, ID and paths are not in it.

[The diary](../src/diary.rs) adds the spread of the last 1,024 frames, the flight steps skipped and up to 24 events with their age. It lives in memory only. An event is a fixed kind with numbers, and a failure keeps the kind of the error without its message, because messages can name files. Keep it that way: a free text field would open a way out for paths and names.

[The package script](../tools/package.sh) replaces the build paths that the compiler writes into the program, which include the account name of whoever built it. It stops if one is left or if the program imports the usual calls for opening a connection. A plain `cargo build --release` keeps those paths. Only hand out `dist/Apex.app`.

## Accepted hardening

Treat editable saves as fallible input. See [persistence](persistence.md) for range checks, recovery and writer exclusion. Derive paths from internal identifiers. Bound queues, caches and any local event history. Only export diagnostics on an explicit player action. Revisit these assumptions before supporting external content or new data transfers.

Use `just audit-local` with an up-to-date advisory database. Check target membership with `cargo tree --locked --target aarch64-apple-darwin -i PACKAGE`. Record database freshness, reachability and decisions. A clean advisory check covers only reported issues in the selected database.

## Open exceptions

Reviewed on 31 December 2026 for 0.2.0. Look at them again for each release candidate.

- RUSTSEC-2026-0192, `ttf-parser` 0.25.1 is unmaintained. It is only in the lockfile for the window frames of Linux and is not compiled for Apple silicon. The audit used database 3231c623 of 30 December 2026.
- A crash while a pilot is being deleted or created can leave a hidden `.deleted-` or `.new-` folder in `careers`. The game ignores it, but the data stays on disk until somebody removes it.
- A linked storage folder is refused. Whoever moves `~/Library/Application Support/Apex` to another disk with a symbolic link cannot save.
- The file checks look at a path before opening it. Another program of the same user could swap the file in between. It could also edit the career directly, so nothing is gained.
- A packaged game still obeys the `APEX_` variables. They can only take the player store away. A misspelled name is ignored and starts ordinary play.
- The app is signed for local use only, without the hardened runtime or notarization. Decide on both before offering it for download.
