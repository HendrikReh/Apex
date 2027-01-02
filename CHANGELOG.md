# Changelog

What changed in Apex, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
version numbers follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

Saved careers from 0.1.0 still load.

### Added

- **Careers.** Choose a pilot, rename one, make a copy at a station or read a retired pilot’s record. Each pilot
  keeps a difficulty. Returning pilots can take the lessons in a separate career or train without saving.
- **Recovery.** Apex imports older careers once, keeps the originals and offers recovery from a readable backup.
  Rapid trades share a backup. Only one game at a time can write to a pilot.
- Local checks in `justfile`, [contributor guides](docs/architecture.md) and five self-checking flights.
  Set `APEX_VERIFY=1` with one screenshot deadline to check the lessons, tour or salvage.
- Developer flights start in Drift 1984. `APEX_SEED` chooses another. The bribe view looks for a suitable patrol.

- **Jobs.** Every station has a board with bounties on named raiders, contracts for the military, escorts for convoys that
  launch and jump with you, and work for clients who give no name. You can hold three jobs at a time.
- **Contraband.** Hushdust, stolen lances and captives join the unstamped crates. Loosely watched places sell the goods,
  and well guarded ones pay the most for them. Captives are only traded where there is no law, and can be set free at any
  station with wardens.
- **Boardings.** A patrol may tell you to stop and come aboard. Hold still, offer money (G), dump the crates (C) or run.
- **Piracy.** Shoot down a hauler's shield and demand its cargo (G). Crimes and unpaid fines add to your debt. At 2,000 credits
  you are an outlaw, and raiders leave you alone.
- **More people in the Drift.** Headhunters, smugglers and the military, each with a ship of their own.
- **Unknown contacts.** They answer no hail. What you find out by watching them goes into a new log.
- **Six new stations.** Quarries, orchards, foundries, cisterns, archives and outposts each have their own. The Spindle
  remains where a place is well guarded. Ships now bump into the real shape of a station.
- **Cargo you can recognise.** Every kind of good drifts in a container of its own, so you can tell what is inside before you
  pick it up.
- **Satellites and wrecks.** Relays, telescopes, probes and listening posts line the way in. Lawless systems have broken
  freighters, and some still have cargo.
- **More kinds of rocks.** Fields of metal, ice, rubble, pumice and old cratered stone, depending on what the system lives
  from, with small stones around the large ones.
- **More kinds of planets.** Jungle, sulphur, cratered and violet worlds, five colourings of gas giants with rows of storms,
  whirls in the clouds, and moons. In some skies hangs the shell of a dead star.
- **PS5 controller.** It flies the ship, with vibration, triggers that push back and a light bar that shows how the ship is.
  Hints and lessons name its buttons, and aiming is calmer near the mark. If it loses contact in flight, the game pauses.
  It also works the start screen, the station, the chart and all menus: D-pad to move, Cross to select, Circle to go back,
  L1 and R1 to turn pages. In flight, pressing the touchpad opens the chart.
- **Radar.** A disc at the bottom shows ships, the station, crates, satellites and wrecks around you, and whether they are
  above or below. In a fight it closes in by itself. Every kind of mark has its own shape as well as its own colour.
- **Warnings in plain words.** Lances too hot, with the seconds left, shield down, shield charging, hull failing and low on
  fuel stand above the bars for as long as they are true.
- **Courses over several jumps.** The game remembers where you want to go, counts the jumps left and sets the next stop when
  you arrive.
- **The ship's computer speaks.** It warns you about the ship, raiders and patrols, and comments on jumps and landings.
  Settings, Sound has two voices, The Twins and The Many, with a volume of their own, or none. The music steps back while it
  speaks.
- The game says so when a crate is in reach and the hold is full.
- **Menus on the keyboard.** The arrow keys move from button to button and from system to system on the chart, Return
  presses, Tab turns the page.
- “Copy for a Bug Report” in the About dialog puts version, system, graphics chip, frame time, settings and place on the
  clipboard. It adds how evenly the last pictures came and the last few events, such as a jump, a stall or a save that
  failed. Names, folders and files stay out, and nothing is kept after you quit.
- Ships that blow up leave pieces behind.
- Test views that play out boardings, escorts, bounties, robberies, salvage and meetings by themselves. They are listed at
  the top of `src/dev.rs`.

### Changed

- Apex prepares the next sky while the drive charges. Cancelling a jump discards the spare sky.
- Long flights release unused font textures as the instrument readings change.
- Picking a star keeps the chart buttons in place. Changing desks keeps the station controls in place.
- Local benchmark reports keep short samples and continue after a failed case. An incomplete run still fails.
- **Stations mind being hit.** Hit one faster than 45 and half of the damage goes past the shield. The first dent of a visit is
  a warning, each further one costs 150 credits. The fifth bolt you put into a station adds 400 credits to your criminal
  debt and brings the wardens, unless you have an enemy targeted. Lawless stations ask for a quarter.
- The station lists criminal debt, private bounties and old writs separately. Bringing down raiders can attract
  a headhunter without making you an outlaw. Defeating the hunter clears the amount on that writ.
- The hold counts rescued people separately. Wardens fine you only for those you bought.
  Checkpoint version 3 keeps older prices as old writs and preserves earlier cargo totals and costs.
- A partial purchase tells you how many crates you got and why the order stopped.
- Ship designs now share one catalogue. Earlier pilots keep their Saltwing, fittings, cargo and condition.
- Stable content identifiers protect cargo slots and planet types when labels change. Local checks compare
  the catalogues with the models, station collision data, voice recordings and shaders.
- Trellis now grows the same foliage on every model build.
- Flight, docking, encounters and trading now share one ordered schedule. Contributors can test ship damage,
  patrol decisions, job claims and station orders without opening a window.
- Other ships use the same rules for hot lances, cooling and reloading as yours.
- Flight now advances 60 times a second. Sustained fire keeps its cadence and heat at different frame rates.
- A pilot can no longer bribe a patrol and buy a crate with one press of G. The boarding party comes first.
- `just soak-local` plays random careers, flights and jumps in a row, and names the seed when something does not add up.
- Local checks replay a fight, docking and trade at three frame rates. `just benchmark-local` measures nine workloads.

- The Saltwing is now a blunt delta with four engines, and Burr, Drayman and Lantern have new models.
- Your engines go dark when you close the throttle.
- Wardens no longer find contraband just by flying past. They have to come aboard.
- A few stray hits on a lawful ship you were not aiming at only earn a warning.
- You can berth while wanted. It counts as giving yourself up.
- The market lists illegal goods only where someone sells them or you carry them.
- The About dialog is shorter and names the address of the source code.
- The key list under Controls also has K, which ends the lessons early.
- The picture needs about a tenth less of the graphics chip, so it is sharper on large displays.
- The project page, its film, the help page and the README show and explain all of this.
- `AGENTS.md` is the one set of instructions for coding agents, and `CLAUDE.md` only imports it.

### Fixed

- Wardens and the Muster leave the practice drone in the lessons to you. They used to shoot one after the other, and the
  crates filled your hold until the next lesson could not be finished.
- Selling contraband to a guarded buyer no longer puts it on sale. The next bid still reflects the delivery.
- Recover now also works when the damaged file is too large or not a regular file. It is set aside, not deleted.
- `Apex.app` no longer contains the folder names and the account name of the Mac it was built on. The package script
  stops if it finds any, or if the program could open a network connection.
- Apex no longer starts without a home folder. It used to put careers wherever it was started from.
- Fully repairing the hull can no longer prevent a save. Earlier repairs that rounded just above 100% still load.
- A click from the previous screen can no longer buy cargo after launch or as a career opens.
- A bolt hits the first ship or solid object in its path. Rocks and stations give cover. The approach lane stays clear.
- A bolt that runs out of time falls short even if it would have reached the target by the end of the frame.
- Offscreen runs wait for the last picture to finish before quitting.
- Starting again keeps earlier pilots. Return cancels deletion and recovery by default.
- A failed save stops launch or quit and offers a retry. A failed retirement leaves the career open.
- Flight and lessons pause while menus are open, including the frames that open and close them.
- Patrols settle departures under local law. Shots and other traffic stay behind when you jump.

- Developer runs, including the frame meter and views in a window, have no access to the player store.
  Invalid capture times stop the run before the game opens.
- `tools/shoot.sh` now requires Python 3.11+, keeps logs and reports a failed run, timeout or missing fresh picture.

- Below 20 pictures a second, ships moved slower than everything else around them.
- In full screen on a 4K display the game could stay at about 43 pictures a second. “Keep it smooth” now counts every late
  picture and holds 60.
- When another program slowed the Mac down for a moment, the picture stayed coarse until the next jump.
- Rocks no longer drift where ships come out of a jump or in the way to the station.
- A test view that opened a window (`APEX_VIEW` without `APEX_SHOTS`) started a new career and saved it over yours.

## [0.1.0] - 2026-12-26

The first public version.

### Added

- Trade, combat, manual docking and jumps between the 240 systems of the Sallow Drift. Every new career draws a new one.
- A market with twelve goods, six upgrades for the ship, a star chart that finds routes, and ranks from Unlisted to Apex.
- Ten flying lessons that end when you have done the thing.
- Start and end screens, About and quit dialogs, and careers that are saved each time you berth or trade.
- Settings for display, sound, controls and difficulty, with the resolutions of Apple displays from 14 to 32 inches and of
  34 and 38 inch ultrawides.
- A 3D picture that shrinks when needed to hold 60 frames per second, while text stays sharp.
- Ships, a station, sounds and music that all come from the scripts in `tools/`.
- `tools/package.sh`, which builds `dist/Apex.app`, and a project page with help.

[Unreleased]: https://github.com/HendrikReh/Apex/compare/4d9c376...main
[0.1.0]: https://github.com/HendrikReh/Apex/tree/4d9c376
