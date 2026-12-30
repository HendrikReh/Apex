# Flight and simulation

## Current behaviour

The [UI controls](../src/ui.rs) resolve input, focus loss and controller disconnect before [FlightStep](../src/play.rs). Opening, holding or closing a sheet suspends the entire flight step. The clock stops as well. A held controller button must come up before it can press its flight key again. [Lessons](../src/tutor.rs) read outcomes after the step and can finish a trade at the station.

Charging is ordinary flight. Cancellation costs nothing. At the end of the charge the career checks the destination and fuel again. A successful check fixes the destination and cost. The [patrol](../src/duty.rs) resolves any outstanding hail or boarding under departure law, once.

Only the jump and camera continue during transit. At the midpoint the career applies fuel, day, system and record together. Traffic, target and position reset. The same update [clears the old system and builds the new one](../src/scene.rs), including removal of any shots. Tunnel exit delivers the arrival deed and sets up local jobs. Ordinary simulation resumes the following frame. The [flight tests](../src/play/checks.rs) run these systems with synthetic controls and no renderer.

## Accepted phase rules for 0.2.0

| Phase | Simulation | Permitted actions |
| --- | --- | --- |
| Title or destroyed | Stopped | Menu only |
| Docked | Stopped | Station actions, trade, launch |
| Flight | Running | Ship controls and contextual actions |
| Charging | Running | Flight and cancellation |
| Departure | Resolve once | Settle departure law and validate the jump |
| Transit | Ordinary play stopped | Prepare the destination and show the tunnel |
| Arrival | Activate once | Install scene, career location and encounters together |
| Modal overlay | Suspended | Only the active overlay accepts input |

Run input and menus before deciding which simulation systems may run. A patrol at departure uses departure law. A bolt fired there cannot earn credit towards a destination job. Charge cancellation consumes no fuel. Focus loss and controller disconnect pause active play.

Sample held controls each rendered frame. Buffer discrete actions in a bounded queue and consume each once. Resolve G against one context. Discard inappropriate pending actions on transitions. A menu Return must never fire a lance. Keep controller and keyboard paths equivalent.

Run movement and simulation timers at 60 Hz with interpolation for display. Initially limit catch-up to five steps per frame, discard sleep debt and report large delays. Preserve elapsed cooldown remainder during sustained fire and avoid stockpiling shots during idle time.

Choose the earliest valid swept hit across ships, solid obstacles and station geometry before applying consequences. Station structures absorb hits. Share physical rules across pilots and express difficulty and equipment differences explicitly.

Compare recorded inputs at 30, 60 and 120 rendered frames per second on the same build and machine. Check acceleration, turn time, firing, heat, shields, docking, rewards and progress. See [testing](testing.md) and [decision 002](decisions/002-fixed-simulation.md).
