# How Apex fits together

Apex is one Rust binary. Start with [main.rs](../src/main.rs) to see how Bevy plugins, resources and schedules come together. The table describes the code through M11. The design below it is the accepted direction for 0.2.0. Beads epic `Apex-spx` tracks delivery.

| Area | Where to start | Responsibility today |
| --- | --- | --- |
| Startup | [main](../src/main.rs), [dev](../src/dev.rs) | Choose a run mode, seed, settings, storage access and window or image target |
| Rules | [career](../src/career.rs), [market](../src/market.rs), [work](../src/work.rs) | Price trades, keep records, advance jobs and evaluate progression |
| Content | [catalogues](content.md), [designs](../src/ships.rs), [owned ship](../src/career/ship.rs) | Keep IDs, physical designs, equipment and saved state separate |
| Careers | [pilots](../src/ui/pilots.rs), [profiles](../src/profiles.rs) | Select a pilot, own the writer during play, apply difficulty and isolate training |
| Persistence | [disk](../src/career/disk.rs), [store](../src/career/store.rs) | Bound reads, validate, migrate, lock, rotate backups and replace checkpoints |
| Timing and input | [clock](../src/play/clock.rs), [input](../src/play/input.rs) | Gate actions, sample controls, run fixed ticks and interpolate poses |
| Verification | [replay](../src/play/checks/replay.rs), [random careers](../src/career/soak.rs), [random flights](../src/play/checks/soak.rs), [sampler](../src/dev/sample.rs), [benchmarks](../tools/benchmark.py) | Compare seeded tick results, look for states that break a rule and measure isolated workloads |
| Flight | [gameplay](../src/play.rs), [flight rules](../src/flight.rs), [helm](../src/play/helm.rs), [docking](../src/play/docking.rs) | Schedule controls, movement, collision, docking and jumps |
| Combat | [ship rules](../src/combat.rs), [weapons](../src/play/weapons.rs), [projectiles](../src/play/projectiles.rs), [salvage](../src/play/salvage.rs) | Track ship condition, select the earliest hit, handle wrecks and collect cargo |
| Encounters | [writs](../src/career/writs.rs), [law](../src/law.rs), [settlement](../src/career/settlement.rs), [encounters](../src/play/encounters.rs), [duty](../src/duty.rs) | Decide offences and payouts, run patrols and resolve jobs |
| Trading | [cargo](../src/career/cargo.rs), [market](../src/market.rs), [orders](../src/career/station.rs), [in-flight deals](../src/play/trading.rs), [station feedback](../src/ui/trading.rs) | Apply orders and report their results |
| Controls and screens | [ui](../src/ui.rs), [actions](../src/ui/actions.rs), [menu](../src/menu.rs), [pad](../src/pad.rs) | Translate inputs, check menu permissions and display changes |
| Diagnostics | [diary](../src/diary.rs), [about](../src/about.rs) | Keep recent frames and events in memory and word a report when the player asks |
| Presentation | [scene](../src/scene.rs), [destination sky](../src/sky/prepare.rs), [picture](../src/picture.rs), [sound](../src/sound.rs) | Assemble the system, scale the picture and respond to cues |
| Platform | [mac](../src/mac.rs), [pad](../src/pad.rs) | Bridge menu, accessibility, controller and haptics APIs |

## Trace a frame

Menu actions run in `Controls`. The [flight clock](simulation.md) then runs zero to five ticks in `FlightStep`. Systems in the `Tick` schedule use `Time<Simulation>`. Presentation reads the results once per frame in `Present`. For example, a boarding can end on the first tick of a slow frame. A single tap of G cannot buy a crate on the second tick.

## Where to register a system

[`GameplayPlugin`](../src/play.rs) installs the clock and orders the `Step` sets inside `Rules`. Add a system to the plugin that owns its feature. Chain systems there when they depend on each other. Change the shared sequence only for dependencies between features. The [flight harness](../src/play/checks.rs) installs `GameplayPlugin` with empty asset handles.

| Plugin | Work it registers |
| --- | --- |
| [FlightPlugin](../src/play/helm.rs) | Launch, cleanup, helm, ship motion, weapons, wrecks, salvage, camera and flight effects |
| [EncounterPlugin](../src/play/encounters.rs) | Traffic, convoy arrivals, claims, patrols, contact resolution and reinforcements |
| [DockingPlugin](../src/play/docking.rs) | Check for a clamp before allowing a jump to advance |
| [TradingPlugin](../src/play/trading.rs) | Handle the selected deal in flight and open the market with a checkpoint on entering the station |
| [ControlsPlugin](../src/ui.rs) | Resolve input and apply requests in order before flight ticks |
| [UiPlugin](../src/ui.rs) | Set up the pilot list and draw [dialogs](../src/ui/dialogs.rs), [station desks](../src/ui/station.rs) and [instruments](../src/ui/hud.rs) |

`main` adds `UiPlugin` separately. A test can run menu controls and flight rules without creating display assets.

## Trace a trade

A button or key sends `Do::Order`. The [dispatcher](../src/ui/actions.rs) checks the phase and active dialog. [Order::apply](../src/career/station.rs) asks the career to buy or sell one crate at a time because each trade changes the market. The desk and execution use the same `Counter::quote`. A missing ask or bid blocks that direction of trade. Sell All resolves the current hold at execution. If two crates fit and the pilot orders five, the trade receipt records five requested, two moved and the reason the third failed. A first-unit refusal returns an error before any state change.

[Station feedback](../src/ui/trading.rs) writes one `Deed::Traded` per crate for the lessons, reports partial fills and checkpoints the resulting career before the next request. A refusal with no trade sends a note and denial cue and skips the checkpoint. Training follows the same path without a writer. A failed save opens a dialog that blocks further orders. Retry writes the current state without replaying the transaction. A screen transition discards queued clicks from the old screen.

## Trace a launch

The [career](../src/career.rs) has one [owned ship](../src/career/ship.rs). It holds fuel, cargo, rescued passengers, paid totals, fitting tiers and the stored hull fraction. A [pilot](../src/play.rs) supplies the side, skill and either that owned ship or a stock design. The same [design](../src/ships.rs) supplies the model, handling and mounts for both. The [live ship](../src/combat.rs) applies upgrades or skill when it builds combat state. Role determines who treats the pilot as a friend. Changing a model never changes that relationship.

## Trace a wreck

[Writs](../src/career/writs.rs) holds the three persistent balances. [Law](../src/law.rs) holds hostility for the current visit. Traffic associates a single issued writ with the hunter entity. Wreck removal consumes the matching writ. Only a player kill reduces its balances. A jump discards the encounter and leaves the balances intact. See [market and patrol rules](content.md) and [migration](persistence.md).

[Salvage](../src/play/salvage.rs) removes a destroyed ship. [Career::wreck](../src/career/settlement.rs) applies any immediate bounty or penalty and can return one job claim. An escort loss takes precedence over a hauler contract. After convoy arrivals, [settle](../src/duty.rs) drains the queue and passes each claim by value to `Career::redeem`. A claim cannot be cloned. Docking happens after settlement, so the checkpoint includes the result.

## Trace a jump

The [flight rules](../src/play/docking.rs) own the charge, fuel and system change. After each frame’s ticks, [arrival](../src/scene.rs) consumes the image for the actual system. [Sky preparation](../src/sky/prepare.rs) then checks the next requested seed. This order matters on the midpoint frame, when the pilot is already in the new system and the charge no longer needs a destination. The [main camera and sunlight](../src/scene.rs) survive the swap. Each system supplies a new direction and colour to the same shadow-casting light. The renderer can finish early, fall behind or abandon a job without changing a tick. See [decision 007](decisions/007-rendering.md).

## Trace a chart selection

[Controls](../src/ui/actions.rs) apply requests in order. [Redraw](../src/ui.rs) compares the resulting screen, sheet and selection with the last drawing. A new screen, lesson, controller hint or frame counter redraws the base. On the station and in flight, opening a dialog keeps the underlying screen. The modal still owns input. Zoom changes the projection and rebuilds the chart. Picking another star updates its dot, the previous dot, the route, labels and details. The other stars keep their button identity and [accessibility names](../src/mac.rs).

At the [station](../src/ui/station.rs), changing desks updates the tabs and replaces the desk contents. Successful orders also update the account and service controls. The order counter advances before saving, so a failed checkpoint can display the new balance and offer a retry without repeating the trade. Flight instruments and the warning log continue to read live data.

## Accepted boundaries

Keep pure decisions reachable from tests with ordinary values. Feature plugins register related Bevy systems in a shared order. Input resolves an intention once. The owning rule decides what changes, then typed outcomes feed the display, voice, audio, log and diagnostics. Continuous controls can stay as sampled values. Platform code owns native calls. Rendering consumes gameplay state.

| Owner | Authoritative data |
| --- | --- |
| Career | Pilot progression, credits, jobs, legal record, market shifts and one active ship |
| Owned ship | Design, fuel, cargo, rescue count, total costs, fittings and hull fraction at the last berth or repair |
| Flight | Transforms, motion and live ship condition. Launch reads the stored hull. Only a clamp transfers damage back through `Career::berth` |
| Encounter | Local hostility and patrol state for one visit, temporary traffic and pending job claims for this tick |
| Storage | Last successfully persisted checkpoint and recovery copies |
| UI and renderer | Selection, navigation, presentation resources and the pending action on a failed save |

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
