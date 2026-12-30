# Local data and privacy

Apex is an offline single-player game. Its main risks are losing progress, using invalid local data and accidentally disclosing player information. Keep runtime networking and telemetry out of the game. Building and auditing dependencies are separate developer operations.

## Current controls

Only ordinary player startup obtains the career directory. Developer runs use isolated settings and no player store, even with a visible window. Never point a test at a real career. Use a scratch HOME for window checks and synthetic fixtures for recovery tests. Developer input is local operator configuration. Validate it before game startup.

[About](../src/about.rs) and [the UI](../src/ui.rs) assemble a report on explicit request. Review fields before adding data. Keep personal paths, raw files and names out. Developer reports stay off the clipboard. Keep native macOS actions and controller calls inside [mac](../src/mac.rs) and [pad](../src/pad.rs). Explain thread, lifetime and selector assumptions at unsafe boundaries.

[The decoder](../src/career/disk.rs) bounds regular file reads and rejects invalid identifiers and values before gameplay. [Pilot paths](../src/profiles.rs) use fixed-width numeric IDs. One writer holds the pilot lock through the session. Catalog reads keep damaged and newer files intact. These controls assume the local user controls the storage directory. File locks coordinate cooperating processes.

## Accepted hardening

Treat editable saves as fallible input. See [persistence](persistence.md) for range checks, recovery and writer exclusion. Derive paths from internal identifiers. Bound queues, caches and any local event history. Only export diagnostics on an explicit player action. Revisit these assumptions before supporting external content or new data transfers.

Use `just audit-local` with an up-to-date advisory database. Check target membership with `cargo tree --locked --target aarch64-apple-darwin -i PACKAGE`. Record database freshness, reachability and decisions. A clean advisory check covers only reported issues in the selected database.
