# Apex

**[Project page](https://hendrikreh.github.io/Apex/)** · **[Controls and help](https://hendrikreh.github.io/Apex/help.html)** · **[Changelog](CHANGELOG.md)** · **[Architecture](docs/architecture.md)**

An open-ended space trading and combat game for Apple silicon Macs, written in Rust with [Bevy](https://bevy.org) 0.20.

You start with a blunt little delta, 600 credits and room for sixteen crates. Buy low, jump, sell high, and keep the
raiders off your back. Or take a job: hunt raiders by name, guard convoys, hire out your guns, smuggle, or rob the haulers
yourself and live with the price on your head. The Sallow Drift has 240 star systems, and every new career draws a new one.
Your name climbs from Unlisted to Apex, and from the top you may retire.

[![A Saltwing chases a raider past the green lamps of an approach lane](pages/assets/fight.webp)](https://hendrikreh.github.io/Apex/)

| Market | Star chart |
| --- | --- |
| ![Prices and stock of eleven goods at the station Underlamp](pages/assets/market.webp) | ![Map of the systems around Underlamp with a course in two jumps](pages/assets/chart.webp) |
| **Jobs** | **A patrol comes aboard** |
| ![Escorts and contracts for the military on the job board](pages/assets/jobs.webp) | ![A patrol ship beside the player's ship](pages/assets/boarding.webp) |
| **First flight** | **Station** |
| ![The first of ten flying lessons: turn the ship](pages/assets/lesson.webp) | ![A Spindle station in front of a blue planet](pages/assets/flight.webp) |

Every model comes from a Blender script, and every sound and piece of music is synthesized. Planets, clouds, rings and
nebulae are worked out on the graphics chip while you fly. The game plays offline, has no account and sends nothing.

## Install

There is no ready-made download. You need a Mac with Apple silicon, Apple’s command line tools (`xcode-select --install`)
and Rust 1.97.1 or newer from [rustup.rs](https://rustup.rs). Blender is only needed to change the models or sounds.

```bash
git clone https://github.com/HendrikReh/Apex.git
cd Apex
./tools/package.sh
open dist/Apex.app
```

The first build compiles the Bevy engine and takes several minutes. Move `dist/Apex.app` to your applications if you want
to keep it. The app is signed for the Mac that built it, not notarized by Apple.

Developed and tested on macOS 27.3 with an M4 Pro.

## Play

Choose “First flight” for ten short lessons, from turning the ship to selling your first crate. Your first berth saves
a new pilot, even if you come home early. “New career” skips the lessons and starts at the station. With pilots on
file, “First flight” also offers “Training”. Leave training and the ship goes back to the school. Nothing is saved.

“Continue” takes the most recently played pilot back to the last berth. Open “Careers” to choose another pilot,
read a retired pilot’s record, rename a pilot with the keyboard (Backspace erases a letter), recover the last
readable backup or delete an active pilot and all their backups. Return defaults to cancelling deletion and recovery.
Names may repeat. The number beside each record tells them apart. “Duplicate career” at the station saves a separate
copy and leaves you in the original ship. Each pilot keeps a difficulty. Your last choice sets the next pilot’s
level. Display, controls and sound apply to everyone.

| Input | Does |
| --- | --- |
| Mouse or arrow keys | Turn |
| A, D | Roll |
| W, S, X | Throttle up, down, stop |
| Q, E, R, F | Slide sideways, up and down |
| Shift | Boost |
| Space | Drift: the ship keeps sliding while you turn |
| Left mouse button or Return | Fire |
| T or right mouse button | Target |
| M, J | Star chart, jump |
| B | Berthing pilot, if you have hired one |
| G | Deal with a smuggler, bribe a patrol, demand a hauler's cargo |
| C | Throw contraband out of the airlock |
| V | Cockpit view |
| Esc | Pause |
| Arrow keys, Return | Move through the menus, press |
| Tab | Next page in a menu; on the chart the whole Drift |
| Cmd and comma | Settings |

The radar at the bottom shows what is around you, with your ship in the middle and its nose up. A stalk shows how far above
or below you something is.

| On the radar | Is |
| --- | --- |
| Red triangle | Somebody who shoots at you |
| Teal diamond, teal dot | The station, a peaceful ship |
| Amber box | A crate |
| Grey dot | A satellite or a wreck |
| White ring | A contact that answers no hail |

It reaches 5,000 metres, and 1,500 while somebody is after you. It has no names, T gives you those, and it leaves out rocks.

Above the bars the ship says what is wrong: lances too hot, with the seconds until they fire again, shield down or charging,
hull failing, low on fuel. A course may take several jumps. The game keeps the goal, shows how many are left and sets the next
stop when you arrive. Press J again while charging to cancel without spending fuel. Jumping away from a patrol
counts as running under the law of the system you leave. Shots stay behind.

Opening a menu or chart, switching away or losing the controller pauses flight. Release the fire control before
firing again after a menu.

The ship's computer says the most important things out loud: trouble with the ship, who is after you, what a patrol wants, and
how the jump and the approach are going. Settings has two voices for it, The Twins and The Many, or none. Everything that
matters is on the display as well.

A PS5 controller can do all of this except G and C, from the start screen to the station.

| Controller | Does in flight |
| --- | --- |
| Left stick | Turn |
| Right stick | Throttle up and down, roll sideways |
| R2, L2 | Fire, boost |
| R1, L1 | Target, drift |
| D-pad | Slide sideways, up and down |
| Cross, Circle | Jump, stop |
| Triangle, Square | Berthing pilot, cockpit view |
| Touchpad, pressed | Star chart |
| Options | Pause |

| Controller | Does in menus, at the station and on the chart |
| --- | --- |
| D-pad | Move |
| Cross, Circle | Select, back |
| L1, R1 | Page before, next page; on the chart the whole Drift |

Connect it by cable or Bluetooth, before or during the game. It shakes when the ship is hit, the triggers push back, and the
light bar turns from teal to amber to red as shield and hull go. Hints and lessons name its buttons while you fly with it.
Other controllers that macOS knows should work as well, but the hints use the names on a PS5 controller. Without a touchpad,
the small button on the left opens the chart.

Settings has the resolution, with the sizes of Apple displays from 14 to 32 inches and of 34 and 38 inch ultrawides,
full screen, separate volumes for effects, music and the ship's computer, its voice, speed and direction of mouse and stick, vibration, and three levels
of difficulty. When the Mac cannot keep up, the game draws the 3D picture with fewer pixels, while text stays sharp. You
can turn that off.

The game saves when you berth, trade, change jobs or fittings, launch or quit at a station. Each pilot has a folder
under `~/Library/Application Support/Apex/careers`. Earlier careers are imported once. The originals stay in place.
Apex keeps up to three earlier checkpoints. Trades less than 30 seconds apart share one backup. If a save fails, check the
disk and choose “Retry”. A purchase goes through only once. “Quit without saving” discards changes since the last
successful save. If retirement fails, you can retry or keep playing.

## Change things

| Path | What |
| --- | --- |
| `src/galaxy.rs`, `src/market.rs` | The star systems, their names and economies; goods and prices |
| `src/career.rs` | Purse, hold, ranks and upgrades |
| `src/career/disk.rs`, `src/career/store.rs` | Read older formats, validate checkpoints, lock, save, retire and recover |
| `src/profiles.rs`, `src/ui/pilots.rs` | Import, list and manage pilots, keep difficulty and separate training |
| `tests/fixtures/`, `src/career/store/compatibility.rs`, `src/profiles/compatibility.rs`, `src/ui/checks.rs` | Historical examples, storage tests and menu checks |
| `src/folk.rs` | Who is out there, who fights whom, and what can be learnt about the visitors |
| `src/work.rs`, `src/duty.rs` | The job board; boardings, convoys, bounties and robbery in flight |
| `src/flight.rs`, `src/play.rs` | How ships move, aim and think; combat, docking and jumps |
| `src/play/checks.rs` | Flight tests with simulated input, patrols and jumps |
| `src/tutor.rs` | The ten lessons |
| `src/solid.rs` | What a ship can bump into at a station |
| `src/radar.rs`, `src/warn.rs` | What the radar shows, where, and how far it reaches; what is wrong with the ship, in words |
| `src/adrift.rs` | Where rocks, satellites and wrecks lie, and what is left in a wreck |
| `src/scene.rs`, `src/sky.rs`, `src/effects.rs` | Models and materials; star, planet, moons and nebula; fire, shields and the jump tunnel |
| `src/picture.rs`, `src/settings.rs` | Size of the 3D picture and the window; everything the player can set |
| `src/ui.rs`, `src/about.rs` | Screens, dialogs and menu actions |
| `src/pad.rs`, `src/menu.rs` | The PS5 controller; menus without a mouse |
| `src/sound.rs` | Effects placed in space, music that follows the danger, and the voice of the ship |
| `src/voice.rs` | What the ship's computer says, what is more important, and how long it waits before it says it again |
| `src/dev.rs`, `src/dev/run.rs` | Test pictures, films, automated flights, run modes and scenario results |
| `justfile`, `tools/shoot.sh`, `tools/shoot.py`, `tools/test_shoot.py` | Local checks, fresh screenshots and tests for the capture tool |
| [Contributor guides](docs/architecture.md) | The current code, accepted decisions and how to verify changes |
| `assets/shaders/` | Planets, sky, star, hulls, rocks and explosions |
| `tools/build_models.py`, `tools/stations.py` | Ships and the build itself; stations |
| `tools/cargo.py`, `tools/orbit.py` | One container for each kind of good; satellites, wrecks and rocks |
| `tools/build_audio.py` | Sounds and music |
| `tools/make_voice.py` | Everything the ship's computer says, in both of its voices |
| `tools/pages.sh` | Takes the pictures and the film for the project page, or only the pictures named (needs ffmpeg and ImageMagick) |
| `AGENTS.md` | Rules and facts for coding agents. `CLAUDE.md` only imports it |
| `pages/` | Project page and help. GitHub publishes it after a push to `main` that changes it |

`cargo run --release` starts the game from the source. The scripts for models and audio run inside Blender 5.3:

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python tools/build_models.py
```

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python tools/build_audio.py
```

The voices of the ship's computer are recorded with the open speech model
[Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M). The model is not in this repository. The top of the script says which
files and packages it needs:

```bash
PYTHON_WITH_KOKORO tools/make_voice.py MODEL_FOLDER
```

## Test

```bash
cargo test
```

For the [local verification commands](docs/testing.md), install `just` and Python 3.11 or newer. Run `just verify-local` for the
quick checks. `just verify-full-local` also needs Metal and `cargo-audit` with a current local advisory database.
It runs five flights in sequence. Each must reach its goal and write a fresh picture. The logs and pictures go to `shots/`.

The game can also look at itself without opening a window. This saves a picture of a fight after four and a half seconds to
`shots/`:

```bash
APEX_VIEW=ui-fight APEX_SHOTS=4.5 cargo run --release
```

`APEX_VIEW=ui-learn` goes through all ten lessons, `ui-pad` does the same with a made-up controller and `ui-keys` with
the menus on the keyboard, `ui-tour` buys, launches, jumps, docks and sells, and `ui-board`, `ui-escort`, `ui-bounty`,
`ui-rob` and `ui-wreck` play out a boarding, an escort, a bounty, a robbery and a salvage. All options are listed at the
top of `src/dev.rs`. These runs never touch your saved career. Developer runs, including a view in a window or the frame meter alone, use isolated settings and
no player files. Leave the developer variables unset for ordinary play.

The default test Drift uses seed 1984. Set `APEX_SEED` to repeat another one. For example, after a release build:

```bash
APEX_SEED=37 APEX_BIN=./target/release/apex tools/shoot.sh 4.5 ui-fight
APEX_VERIFY=1 APEX_BIN=./target/release/apex tools/shoot.sh 88 ui-tour
```

## Licence

© 2026 Hendrik Reh. The source is public, and the game is free for noncommercial use under the
[PolyForm Noncommercial License 1.0.0](LICENSE.md). You may play it, read it, change it and share it, with or without your
changes, as long as nobody makes money with it. Pass the licence and its "Required Notice" line on with every copy. This
covers everything in this repository: code, models, pictures, sounds, music and texts.

The speech model Kokoro-82M is under the Apache License 2.0. Bevy and the other libraries the build downloads have their own
licences. The marked sections at the end of `AGENTS.md` and the folders `.agents`, `.beads`, `.codex` and `.cursor` come from
the issue tracker [Beads](https://github.com/gastownhall/beads) and are under its MIT licence.
