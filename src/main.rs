//! Apex: an original open-ended space trading and combat game.

// Everything that leaves safe Rust has to say why it may.
#![deny(clippy::undocumented_unsafe_blocks)]

mod about;
mod adrift;
mod career;
mod combat;
mod dev;
mod diary;
mod duty;
mod effects;
mod flight;
mod folk;
mod galaxy;
mod law;
mod mac;
mod market;
mod menu;
mod pad;
mod picture;
mod profiles;
mod play;
mod radar;
mod scene;
mod settings;
mod ships;
mod sky;
mod solid;
mod sound;
mod tutor;
mod ui;
mod voice;
mod warn;
mod work;

use std::path::{Path, PathBuf};

use bevy::{asset::AssetPlugin, diagnostic::FrameTimeDiagnosticsPlugin, light::DirectionalLightShadowMap, prelude::*, window::{WindowResizeConstraints, WindowResolution}};

/// Inside a .app bundle assets live in Contents/Resources; during development, next to Cargo.toml.
/// The way there starts at the program. A path from the build would tell every player whose Mac it was.
fn asset_dir(program: &Path) -> Option<PathBuf> {
    let bundled = program.parent()?.parent()?.join("Resources/assets");
    std::iter::once(bundled).chain(program.ancestors().skip(1).map(|d| d.join("assets"))).find(|p| p.is_dir())
}

fn main() {
    let (run, dev, settings) = dev::Dev::from_env().unwrap_or_else(|why| {
        eprintln!("Apex: {why}");
        std::process::exit(2);
    });
    let testing = dev.active();
    let seed = run.seed(std::time::Duration::ZERO);
    let meter = dev.meter.clone();
    if run.folder().is_none() {
        eprintln!("Apex view={} seed={seed}", dev.view.as_deref().unwrap_or("game"));
    }
    let first = dev.system.unwrap_or(galaxy::HOME);
    // Bevy looks for the plain name next to Cargo.toml too, if cargo builds somewhere else.
    let assets = std::env::current_exe().ok().and_then(|p| asset_dir(&p)).map_or("assets".into(), |p| p.to_string_lossy().into_owned());
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins.set(AssetPlugin { file_path: assets, ..default() }).set(WindowPlugin {
            primary_window: Some(Window { title: "Apex".into(), visible: !testing, resolution: WindowResolution::new(1600, 900), resize_constraints: WindowResizeConstraints { min_width: 960.0, min_height: 600.0, ..default() }, ..default() }),
            // The game asks first, see `ui::closing`.
            close_when_requested: false,
            ..default()
        })
        // See `pad`.
        .disable::<bevy::gilrs::GilrsPlugin>(),
    )
    .add_plugins((FrameTimeDiagnosticsPlugin::default(), sky::SkyPlugin, play::GameplayPlugin, tutor::TutorPlugin, ui::UiPlugin, sound::SoundPlugin, effects::EffectsPlugin, picture::PicturePlugin, mac::MacPlugin, scene::NebulaLight, pad::PadPlugin, MaterialPlugin::<scene::Hull>::default(), MaterialPlugin::<scene::Stone>::default()))
    .add_observer(scene::plate_hulls)
    .insert_resource(settings)
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(GlobalAmbientLight::NONE)
    .insert_resource(DirectionalLightShadowMap { size: 4096 })
    .insert_resource(scene::Drift(galaxy::Galaxy::new(seed, career::SYSTEMS)))
    .insert_resource(play::Life(career::Career::new(seed)))
    .insert_resource(run)
    .insert_resource(dev)
    .init_resource::<sky::prepare::Destination>()
    .add_message::<scene::Arrive>()
    .add_systems(Startup, (scene::load_models, scene::spawn_camera, move |mut a: MessageWriter<scene::Arrive>| { a.write(scene::Arrive(first)); }))
    .add_systems(Update, (scene::clear_system, scene::arrive, sky::prepare::prepare, scene::turn_rocks, dev::pose, dev::shots).chain().after(play::FlightStep).before(play::clock::Present))
    .add_systems(PreUpdate, dev::learn.after(bevy::input::InputSystems).before(pad::Handled))
    .add_systems(Update, dev::walk.before(ui::Controls).run_if(|dev: Res<dev::Dev>| dev.view.is_some()));
    if app.world().resource::<dev::Dev>().film.is_some() {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 30.0)));
    }
    if testing {
        app.add_systems(PreStartup, dev::off_screen);
        if app.world().resource::<dev::Dev>().view.as_deref() == Some("ui-nav") {
            app.add_systems(PreUpdate, dev::navigate.after(bevy::input::InputSystems).before(bevy::picking::PickingSystems::ProcessInput));
        }
    }
    if let Some(how) = meter {
        if how == "sample" {
            use bevy::render::{Render, RenderApp, RenderSystems};
            let probe = sky::prepare::Upload::default();
            app.insert_resource(probe.clone());
            app.sub_app_mut(RenderApp).insert_resource(probe)
                .add_systems(Render, sky::prepare::uploaded.in_set(RenderSystems::Cleanup));
            app.add_systems(Update, dev::measure.after(sky::prepare::prepare).before(dev::shots));
        } else {
            app.add_systems(Update, dev::meter);
        }
        if how == "free" {
            app.add_systems(PreStartup, |mut w: Query<&mut Window>| w.iter_mut().for_each(|mut w| w.present_mode = bevy::window::PresentMode::AutoNoVsync));
        }
    }
    app.add_systems(Last, leave);
    app.run();
}

/// Quit at once. Bevy's orderly shutdown can lock up on macOS while the window surface changes.
/// Progress is on disk before anyone asks to leave.
fn leave(mut exits: MessageReader<AppExit>) {
    match exits.read().next() {
        Some(AppExit::Error(code)) => std::process::exit(code.get().into()),
        Some(AppExit::Success) => std::process::exit(0),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assets_are_found_from_the_program() {
        career::scratch(|root| {
            let near = |program: &str| asset_dir(&root.join(program)).map(|p| p.strip_prefix(root).unwrap().to_owned());
            let folder = |name: &str| std::fs::create_dir_all(root.join(name)).unwrap();
            folder("checkout/assets");
            folder("checkout/dist/Apex.app/Contents/Resources/assets");
            for program in ["checkout/target/release/apex", "checkout/target/debug/deps/apex-1"] {
                assert_eq!(near(program).as_deref(), Some(Path::new("checkout/assets")));
            }
            assert_eq!(near("checkout/dist/Apex.app/Contents/MacOS/Apex").as_deref(), Some(Path::new("checkout/dist/Apex.app/Contents/Resources/assets")));
        });
    }
}
