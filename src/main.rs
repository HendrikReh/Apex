//! Apex: an original open-ended space trading and combat game.

mod about;
mod adrift;
mod career;
mod dev;
mod duty;
mod effects;
mod flight;
mod folk;
mod galaxy;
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
mod sky;
mod solid;
mod sound;
mod tutor;
mod ui;
mod voice;
mod warn;
mod work;

use bevy::{asset::AssetPlugin, diagnostic::FrameTimeDiagnosticsPlugin, light::DirectionalLightShadowMap, prelude::*, window::{WindowResizeConstraints, WindowResolution}};

/// Inside a .app bundle assets live in Contents/Resources; during development, next to Cargo.toml.
fn asset_dir() -> String {
    let bundled = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("Resources/assets")));
    match bundled {
        Some(p) if p.is_dir() => p.to_string_lossy().into_owned(),
        _ => concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
    }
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
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins.set(AssetPlugin { file_path: asset_dir(), ..default() }).set(WindowPlugin {
            primary_window: Some(Window { title: "Apex".into(), visible: !testing, resolution: WindowResolution::new(1600, 900), resize_constraints: WindowResizeConstraints { min_width: 960.0, min_height: 600.0, ..default() }, ..default() }),
            // The game asks first, see `ui::closing`.
            close_when_requested: false,
            ..default()
        })
        // See `pad`.
        .disable::<bevy::gilrs::GilrsPlugin>(),
    )
    .add_plugins((FrameTimeDiagnosticsPlugin::default(), sky::SkyPlugin, play::PlayPlugin, duty::DutyPlugin, tutor::TutorPlugin, ui::UiPlugin, sound::SoundPlugin, effects::EffectsPlugin, picture::PicturePlugin, mac::MacPlugin, scene::NebulaLight, pad::PadPlugin, MaterialPlugin::<scene::Hull>::default(), MaterialPlugin::<scene::Stone>::default()))
    .add_observer(scene::plate_hulls)
    .insert_resource(settings)
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(GlobalAmbientLight::NONE)
    .insert_resource(DirectionalLightShadowMap { size: 4096 })
    .insert_resource(scene::Drift(galaxy::Galaxy::new(seed, career::SYSTEMS)))
    .insert_resource(play::Life(career::Career::new(seed)))
    .insert_resource(run)
    .insert_resource(dev)
    .add_message::<scene::Arrive>()
    .add_systems(Startup, (scene::load_models, scene::spawn_camera, move |mut a: MessageWriter<scene::Arrive>| { a.write(scene::Arrive(first)); }))
    .add_systems(Update, (scene::clear_system, scene::arrive, scene::turn_rocks, dev::pose, dev::shots).chain().after(play::FlightStep))
    .add_systems(PreUpdate, dev::learn.after(bevy::input::InputSystems).before(pad::Handled))
    .add_systems(Update, dev::walk.before(ui::Controls).run_if(|dev: Res<dev::Dev>| dev.view.is_some()));
    if app.world().resource::<dev::Dev>().film.is_some() {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 30.0)));
    }
    if testing {
        app.add_systems(PreStartup, dev::off_screen);
    }
    if let Some(how) = meter {
        app.add_systems(Update, dev::meter);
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
