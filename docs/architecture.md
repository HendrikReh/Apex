# How Apex fits together

Apex is one Rust binary. Start with [main.rs](../src/main.rs) to see how Bevy plugins, resources and schedules come together. The table describes the code through M3. The design below it is the accepted direction for 0.2.0. Beads epic `Apex-spx` tracks delivery.

| Area | Where to start | Responsibility today |
| --- | --- | --- |
| Startup | [main](../src/main.rs), [dev](../src/dev.rs) | Choose a run mode, seed, settings, storage access and window or image target |
| Rules | [career](../src/career.rs), [market](../src/market.rs), [work](../src/work.rs) | Price trades, keep records, advance jobs and evaluate progression |
| Careers | [pilots](../src/ui/pilots.rs), [profiles](../src/profiles.rs) | Select a pilot, own the writer during play, apply difficulty and isolate training |
| Persistence | [disk](../src/career/disk.rs), [store](../src/career/store.rs) | Bound reads, validate, migrate, lock, rotate backups and replace checkpoints |
| Flight | [play](../src/play.rs), [duty](../src/duty.rs), [flight](../src/flight.rs) | Apply controls, move ships, resolve combat, boardings, jumps and berthing |
| Controls and screens | [ui](../src/ui.rs), [menu](../src/menu.rs), [pad](../src/pad.rs) | Translate inputs, act on menu requests and display changes |
| Presentation | [scene](../src/scene.rs), [picture](../src/picture.rs), [sound](../src/sound.rs) | Assemble the system, scale the picture and respond to cues |
| Platform | [mac](../src/mac.rs), [pad](../src/pad.rs) | Bridge menu, accessibility, controller and haptics APIs |

## Trace a trade

A button or keyboard activation sends a `Do` message. While docked, `ui::act` calls the career rule for each crate. The rule asks the local counter for price and availability, changes the purse, hold and market shift, and returns a price or refusal. Successful trades produce `Deed::Traded`. The tutorial watches deeds. The UI checkpoints the result through the selected pilot’s writer. Training takes the same actions without a writer. A retry writes the current state without replaying the transaction. A bulk transaction can partly succeed before a refusal.

## Accepted boundaries

Keep pure decisions reachable from tests with ordinary values. Feature plugins register related Bevy systems in a shared order. Input resolves an intention once. The owning rule decides what changes, then typed outcomes feed the display, voice, audio, log and diagnostics. Continuous controls can stay as sampled values. Platform code owns native calls. Rendering consumes gameplay state.

| Owner | Authoritative data |
| --- | --- |
| Career | Finances, jobs, legal standing, progression, owned ship and its stored condition |
| Flight | Live transforms, motion and combat condition until checkpoint transfer |
| Encounter | Current local hostility, patrols, temporary traffic |
| Storage | Last successfully persisted checkpoint and recovery copies |
| UI and renderer | Selection, navigation, presentation resources |

Move coherent behaviour in small changes. Separate file moves from rule changes. A module above 400 lines merits a cohesion check. At 700 look for separate responsibilities and above 1,000 explain why they belong together. Allow exceptions for tests and catalogues.

## Contributor guides

Read [simulation](simulation.md), [persistence](persistence.md), [content](content.md), [performance](performance.md), [testing](testing.md) and [security](security.md). Changes to gameplay promises belong in player help and regression tests. Keep discovery details private.

## Accepted decisions

1. [One binary](decisions/001-single-binary.md)
2. [Fixed simulation](decisions/002-fixed-simulation.md)
3. [Career persistence](decisions/003-career-persistence.md)
4. [Content identifiers](decisions/004-content-identifiers.md)
5. [Reproducibility](decisions/005-reproducibility.md)
6. [Offline security](decisions/006-offline-security.md)
7. [Rendering](decisions/007-rendering.md)
8. [Developer isolation](decisions/008-developer-isolation.md)
