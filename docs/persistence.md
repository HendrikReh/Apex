# Careers and checkpoints

## What the player keeps

[The pilot menu](../src/ui/pilots.rs) owns the active session. Continue chooses the most recently played active pilot. Careers shows each pilot’s ID, name, difficulty, checkpoint status and available record. A name is a label of up to 24 Unicode characters. Duplicate names are allowed. A new pilot receives a suggested name automatically. Rename accepts keyboard text and Backspace. Recovery and deletion start on Cancel.

New career starts at a station. First flight starts in space and creates a separate pilot at the first berth, including an early return. A returning player can choose Training instead. Training never acquires a pilot writer, even after a berth, trade, skipped lesson or quit. It cannot duplicate or retire a pilot.

At a station, Duplicate career creates an independent pilot with the same current ship, record and difficulty. Continue still leads to the original until the player flies the copy. A pilot keeps its difficulty. An explicit choice also seeds future pilots, except during training. [Display, audio and input settings](../src/settings.rs) are shared.

## Storage layout

Only player mode opens `~/Library/Application Support/Apex`. [Profiles](../src/profiles.rs) creates a pilot in a staging directory and publishes the completed directory by rename. Only 16-digit hexadecimal IDs are used for pilot paths.

| Path relative to the storage root | Meaning |
| --- | --- |
| `settings.json` | Shared preferences and default difficulty |
| `profiles.json` | Rebuildable list of pilot metadata. Opening Careers scans the authoritative directories and refreshes the list |
| `career.json`, `career.last.json` | Original active and retired files. Successful imports use reserved IDs 1 and 2, leave the sources untouched and record separate import markers |
| `careers/<id>/metadata.json` | ID, display name, difficulty and last played time |
| `careers/<id>/career.json` | Current validated checkpoint |
| `careers/<id>/career.last.json` | Retired checkpoint. The archive is read-only and cannot enter play |
| `careers/<id>/previous-<n>.json` | Up to three previous checkpoints in increasing sequence order |
| `careers/<id>/before-migration.json` | Original imported or migrated bytes, outside rotation |
| `careers/<id>/unreadable-<n>.json` | What stood in place of the checkpoint, set aside during explicit recovery |

Deletion removes the selected active pilot directory including its backups. The import marker prevents a deleted pilot from reappearing. The original top-level files remain on disk.

## Reading earlier formats

[The decoder](../src/career/disk.rs) reads regular files with a 2 MiB limit for careers, 4 KiB for metadata and 64 KiB for settings. Read the version before decoding fields. Version 1 accepts either the original 12 cargo slots or all 15. Pad the shorter hold and its paid totals with zeroes. Versions 2 and 3 require all 15. Keep the order of GOODS and add defaults and migration coverage for new fields.

Later version 2 checkpoints introduced two symbols, retained in version 3. `generation` is `drift_v1` and `ship` is `saltwing`. A missing field implies its historical value. Reject unknown symbols and NPC designs before starting a session. System numbers still refer to the same seed and generation. Numeric job and pilot IDs retain their wire representation. The [owned ship](../src/career/ship.rs) serializes into the same flat fuel, hull, hold, paid and fittings fields. A new generation or playable design that an older reader could misinterpret requires a save version change.

Validate systems and job destinations, counts, escort sizes, progression, tier limits, fuel and hull, stock shifts, cargo capacity, paid values and money before constructing a live [Career](../src/career.rs). Missing, malformed and newer data have separate error paths. A failed import stays in place. A damaged pilot stays visible and a newer pilot requires a newer game. Neither starts a blank career.

## Ship condition at a berth

On launch [Ship::new](../src/combat.rs) reads the stored hull fraction. Damage stays on the live ship across ticks and jumps. When the cradle clamps, [docking](../src/play/docking.rs) passes the live fraction to [Law::berth](../src/law.rs), which settles any surrender and records the berth in the career. Entering the station checkpoints that state. Repair changes the stored fraction for the next launch. Shield charge and heat stay with the live ship. Repairs cap the stored hull at 1.0. The decoder accepts earlier rounding up to 1.00001, normalizes it to 1.0 and rejects larger values. The hull field keeps its original meaning in all three versions.

## Writing and recovery

[The store](../src/career/store.rs) locks one pilot from selection until the player leaves or retires. It uses a separate short root lock for shared operations. The game saves after berthing, transactions, fitting or job changes and before launching or quitting at a station. Jumps and discoveries stay in memory until berthing. Losing the ship or quitting mid-flight loses subsequent progress.

Validate the serialized state and check the existing file before replacement. Write a new adjacent part file, synchronize its contents, rename it and synchronize the directory. Only a locked writer can discard a stale part. Identical checkpoints do not consume history. Each trade writes current progress. Consecutive trades less than 30 seconds apart share a backup. A non-trade save ends the group.

Recover chooses the newest readable backup, falling back to the migration copy. Recovery saves a readable current checkpoint to history when it changes. Anything else under that name, such as a malformed or oversized file or a link, is renamed to `unreadable-<n>.json`. It refuses to overwrite a newer format. An absent backup gives no recovery button. Inspection alone never renames a damaged file.

[The station](../src/ui/trading.rs) updates the saved day only after success. On failure it retains the live state and the pending action. Retry writes that state and then completes the pending action without repeating a purchase. Quitting without saving requires an explicit choice. Retirement renames the last checkpoint. A failed retirement offers retry or a return to the station.

Run `just compatibility-local` using [synthetic fixtures](../tests/fixtures/). See [decision 003](decisions/003-career-persistence.md), [testing](testing.md) and [write timings](performance.md).

## Version 3 migration

The split balances and rescue count affect gameplay. Version 3 prevents older readers from silently dropping them. [The version 3 fixture](../tests/fixtures/apex-v3.json) combines all three balances with a mixed hold.

- Move the version 1 or 2 `price` into `writs.legacy` exactly once, defaulting to zero when absent. Start `writs.criminal` and `writs.private` at zero. Kill counts provide no evidence of past crimes. All three amounts must be nonnegative and within the money limit.
- Preserve `hold` and `paid`. In an old career, set `rescued` to the entire captive count when the total cost is zero. Any positive total keeps the previous classification of the whole group as purchased. New rescues count individually.
- Require both `writs` and `rescued` in version 3. Reject conflicting old and new fields, rescues beyond the hold, costs without purchases, purchases without cost and paid totals above the per-unit limit. Save the original bytes before replacing an older checkpoint.

See [collection and sale rules](content.md) for what happens after migration.
