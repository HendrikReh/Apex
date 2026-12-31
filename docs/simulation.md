# Flight and simulation

## One frame

1. [Menu controls](../src/ui.rs) handle focus loss, controller disconnect and menu actions. The [action dispatcher](../src/ui/actions.rs) checks both the phase and the current sheet. A sheet covers its opening and closing frames as well as the time in between.
2. [FlightStep](../src/play/clock.rs) samples the devices once. Held axes and buttons supply the latest values. Mouse movement accumulates until the next tick. A queue holds up to eight groups of button presses, dropping the oldest group on overflow. A tick consumes at most one group. Menus stay responsive even when the frame has no flight tick.
3. The clock runs [flight rules](../src/play.rs) in order at 60 Hz. Each tick advances `Time<Simulation>` by one step. A 200 ms frame runs five ticks and discards seven. A real-time gap over 250 ms drops the entire interval and pending controls. The [meter](../src/dev/sample.rs) counts discarded ticks. Docking or destruction stops the loop as soon as the screen change is requested.
4. [Scene changes](../src/scene.rs) follow the last tick, then the interface, sound and effects read the results. Before transform propagation, ships, moving objects, shots and the camera blend from their previous pose toward the current one using the fraction of a tick left over. A displacement over 40 metres snaps into place. The next frame restores the simulation poses before targeting or collision checks.

For example, a 120 Hz picture can carry a tap forward to the next tick. A 30 Hz picture can run two ticks with the same held controls. The tap belongs to just one of them.

## Order inside a tick

The [shared schedule](../src/play.rs) orders the feature plugins by named steps. Helm and local encounters precede movement. Movement includes collisions, firing, projectile impacts, recovery and wreck removal. Loose cargo updates next. Traffic then resolves convoy arrivals and [job claims](../src/career/settlement.rs) before any checkpoint.

The contact resolver picks one recipient before boarding, a deal or a demand can change the hold. Docking comes next. A pending screen change prevents jump progress. During transit the tick skips the steps through docking. The arrival systems check transit again after jump progress, so they can run on the tick the tunnel ends. The camera follows last.

## Who may act

| Phase | Simulation | Actions |
| --- | --- | --- |
| Title | Stopped | Pilot selection, new career, lessons, settings |
| Docked | Stopped | Station services, trade, chart, launch |
| Active | Running | Helm, weapons, contacts, chart, jump |
| Charging | Running | Flight and cancellation |
| Transit | Jump and camera | Pause, no helm |
| Terminal | Stopped | Continue or return to title |
| Modal overlay over any phase | Suspended | Only the active sheet accepts input |

[Input resolution](../src/play/input.rs) chooses one recipient of G before a patrol can leave or a hold can change. A boarding party takes priority, then a smuggler within 320 metres, then an eligible hauler within 700 metres. Successful transactions, fines and refusals produce feedback through the note and cue readers. The flight log and spoken warnings can therefore follow the same decision. A held controller button must come up before crossing from menus to flight.

## A jump

Charging is ordinary flight. Cancellation costs nothing. At the end of the charge the career checks the destination and fuel again. A successful check fixes the destination and cost. The [patrol](../src/duty.rs) resolves any outstanding hail or boarding once under departure law.

The tunnel clears pending controls. At its midpoint the career applies fuel, day, system and record together. Traffic, target and position reset. The same frame clears the old scene and shots and builds the destination. Tunnel exit delivers one arrival deed and sets up local jobs. Ordinary simulation resumes on the next tick.

## Calibration

The [balance test](../src/play/checks.rs) uses normal handling, full throttle, a left turn starting one second in and continuous fire. The initial hit takes 80 shield and 10 hull. Beads `Apex-spx.6.1` records the M3 reference.

| Measurement | Before at 30 Hz | Before at 60 Hz | Before at 120 Hz | Now at all three rates |
| --- | ---: | ---: | ---: | ---: |
| Speed at 1 s (m/s) | 95 | 95 | 95 | 95 |
| Turn over 1 s (rad) | 0.61308 | 0.60713 | 0.60409 | 0.60713 |
| Shots in 2 s | 15 | 18 | 18 | 19 |
| Heat at 2 s | 0.040 | 0.136 | 0.136 | 0.168 |
| Shield at 5 s | 8 | 8 | 8.06666 | 8 |

Speed tolerance is 0.01 m/s. Turn, heat and shield use 0.001 in their respective units. All three runs take exactly 300 ticks in five seconds. The lance retains the unused fraction of its 0.11 s cooldown during continuous fire. That accounts for the extra shot and its heat. Idle and jammed guns cannot accumulate shots.

The docking boundary remains 45 m/s. At 45.01 m/s the pilot is too fast. Buying one crate of good 1 at home and selling it in system 1 leaves 595, 623 and 597 credits for seeds 0, 37 and 1984 respectively. Each pilot remains Unlisted and qualifies for retirement at 375,000 profit in this fixture.

Traffic, patrol choices and loot have separate random streams. This changes individual encounters while keeping saved careers and seeded galaxy generation compatible. See [replay checks](testing.md) and [decision 002](decisions/002-fixed-simulation.md).

## Combat and cover

The [ship catalogue](../src/ships.rs) supplies handling and weapon mounts. The [flight step](../src/flight.rs) integrates the same motion for every ship. The pilot or AI supplies a stick. Handling sets acceleration and turn rates. The [ship catalogue](../src/play.rs) supplies shield and hull capacity, radius, mounts, damage and reload interval. The player can improve equipment and has aiming assistance near a selected lead point. Difficulty scales incoming projectile damage to the player by 0.55, 1 or 1.45. NPC skill, quarry upgrades and each ship’s equipment still determine its strengths.

[Ship combat rules](../src/combat.rs) take one trigger decision per tick. The first shot starts a full cooldown. Held fire carries any unused fraction of a tick into the next interval. An idle, jammed or unarmed ship cannot store shots. Each shot adds 0.032 heat. The gun shuts down at 1 and recovers below 0.33. Cooling starts at 0.22 per second. A hit drains the shield before the hull and restarts a four-second wait. The shield then recovers 10% of capacity per second. Hull damage persists.

### What changed from M4

The normal player measurements above still apply. Reload state now exists from the moment a ship spawns, so a first-tick trigger can fire. Previously the reload component arrived at the end of that tick. NPCs now produce heat too. The fastest standard NPC mount fires every 0.15 seconds, slowly enough for the standard radiator to keep up. With the same rapid mount and radiator, either pilot overheats and restarts on the same tick.

### One consequence per bolt

1. [Projectile resolution](../src/play/projectiles.rs) limits each segment to the lifetime left on the bolt. It skips destroyed ships, the shooter's side and friendly ships protected by the existing NPC targeting rules.
2. A moving hull is a sphere in its own frame. Subtract the hull's starting and ending positions from the corresponding ends of the bolt's path. For a bolt expiring partway through a tick, shorten both paths by the same fraction. This uses the simulation positions captured before movement, independent of display interpolation.
3. Compare entry fractions against all eligible hulls, rocks, other solid scenery and [station shapes](../src/solid.rs). A covered ship cannot take a hit, draw a fine or change allegiance. Exact ties favour scenery, then the lower entity ID for coincident hulls. Only the chosen hit consumes the bolt and produces effects.
4. Station rods have round ends. Discs have flat ends. Hoops remain open in the middle. The hoop test discards intervals whose midpoint is farther from the surface than half the path length. It examines the nearer half first and treats an unresolved interval at most 0.1 mm long as contact. The catalogue test bounds all seven stations within 300 m so distant shots skip their detailed shapes.

Stations absorb fire without taking damage. See the [combat checks](testing.md) for a reproducible view and the edge cases.
