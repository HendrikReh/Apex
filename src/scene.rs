//! The camera, the models, and the furniture of a star system: station, approach lane and rocks.

use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    core_pipeline::tonemapping::Tonemapping,
    gltf::{GltfAssetLabel, GltfMaterialName},
    light::GeneratedEnvironmentMapLight,
    post_process::{
        bloom::Bloom,
        effect_stack::{ChromaticAberration, Vignette},
        motion_blur::MotionBlur,
    },
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    world_serialization::WorldInstanceReady,
};

use crate::{
    flight::LANE,
    galaxy::{Rng, Harbour, System},
    sky::{self, Local, Place},
};

/// `sky::Local` marks things that belong to one system, so Bevy's own `Local` needs another name here.
type Cached<'s, T> = bevy::prelude::Local<'s, T>;

pub const FOV: f32 = 1.05;
/// The station stands here, turned so its cradle looks back towards the arrival point.
pub const STATION: Vec3 = Vec3::new(0.0, 0.0, 0.0);

#[derive(Component)]
pub struct MainCamera;

#[derive(Component)]
pub struct Station;

/// Something solid that ships and shots can hit.
#[derive(Component)]
pub struct Rock {
    pub radius: f32,
    spin: Vec3,
}

#[derive(Resource)]
pub struct Models {
    pub saltwing: Handle<WorldAsset>,
    pub burr: Handle<WorldAsset>,
    pub drayman: Handle<WorldAsset>,
    pub lantern: Handle<WorldAsset>,
    pub snare: Handle<WorldAsset>,
    pub moth: Handle<WorldAsset>,
    pub rampart: Handle<WorldAsset>,
    pub reeds: Handle<WorldAsset>,
    pub coil: Handle<WorldAsset>,
    pub shard: Handle<WorldAsset>,
    stations: HashMap<Harbour, Handle<WorldAsset>>,
    pub buoy: Handle<WorldAsset>,
    pub creel: Handle<WorldAsset>,
    rocks: Vec<Handle<Mesh>>,
    stone: Handle<Stone>,
}

pub fn load_models(mut commands: Commands, server: Res<AssetServer>, mut stones: ResMut<Assets<Stone>>) {
    let scene = |name: &str| server.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{name}.glb")));
    commands.insert_resource(Models {
        saltwing: scene("saltwing"),
        burr: scene("burr"),
        drayman: scene("drayman"),
        lantern: scene("lantern"),
        snare: scene("snare"),
        moth: scene("moth"),
        rampart: scene("rampart"),
        reeds: scene("reeds"),
        coil: scene("coil"),
        shard: scene("shard"),
        stations: Harbour::ALL.into_iter().map(|h| (h, scene(h.file()))).collect(),
        buoy: scene("buoy"),
        creel: scene("creel"),
        rocks: (0..4).map(|i| server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(format!("models/rock_{i}.glb")))).collect(),
        stone: stones.add(Stone {
            base: StandardMaterial { base_color: Color::srgb(0.42, 0.39, 0.36), perceptual_roughness: 0.94, ..default() },
            extension: Grit::default(),
        }),
    });
}

/// Adds seams, grime and wear on top of the standard material.
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct Plating {
    #[uniform(100)]
    settings: Vec4,
}
impl MaterialExtension for Plating {
    fn fragment_shader() -> ShaderRef {
        "shaders/hull.wesl".into()
    }
}
pub type Hull = ExtendedMaterial<StandardMaterial, Plating>;

/// Craters and dust on the drifting rocks.
#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
pub struct Grit {
    #[uniform(100)]
    settings: Vec4,
}
impl MaterialExtension for Grit {
    fn fragment_shader() -> ShaderRef {
        "shaders/stone.wesl".into()
    }
}
pub type Stone = ExtendedMaterial<StandardMaterial, Grit>;

/// Give a spawned model plated hull materials, with plates of this many metres.
#[derive(Component)]
pub struct Plated(pub f32);

/// Swaps the plain glTF materials of a new model for plated ones, sharing them between models.
pub fn plate_hulls(
    ready: On<WorldInstanceReady>,
    plated: Query<&Plated>,
    children: Query<&Children>,
    parts: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    plain: Res<Assets<StandardMaterial>>,
    mut hulls: ResMut<Assets<Hull>>,
    mut made: Cached<HashMap<(String, u32), Handle<Hull>>>,
    (mut stones, mut cut): (ResMut<Assets<Stone>>, Cached<HashMap<String, Handle<Stone>>>),
    mut commands: Commands,
) {
    let Ok(Plated(size)) = plated.get(ready.entity) else { return };
    for part in children.iter_descendants(ready.entity) {
        let Ok((name, material)) = parts.get(part) else { continue };
        // Glass is smooth and lamps are light. Everything else has been through a few winters.
        let wear = match name.0.as_str() {
            n if n.starts_with("glow") || n == "glass" => continue,
            // No shipyard ever put a seam in these.
            n if n.starts_with("alien") || n.starts_with("leaf") || n == "soil" => continue,
            // What a station holds on to is as rough as the rocks outside.
            n @ ("rock" | "ore" | "ice") => {
                let stone = cut.entry(n.into()).or_insert_with(|| {
                    let base = plain.get(&material.0).cloned().unwrap_or_default();
                    let (radius, ice) = if n == "ice" { (34.0, 1.0) } else { (85.0, 0.0) };
                    stones.add(Stone { base, extension: Grit { settings: Vec4::new(radius, ice, 0.0, 0.0) } })
                });
                commands.entity(part).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(stone.clone()));
                continue;
            }
            "bone" => 0.45,
            "copper" | "machinery" => 0.6,
            _ => 0.85,
        };
        let hull = made.entry((name.0.clone(), (size * 100.0) as u32)).or_insert_with(|| {
            let base = plain.get(&material.0).cloned().unwrap_or_default();
            hulls.add(Hull { base, extension: Plating { settings: Vec4::new(*size, wear, 0.0, 0.0) } })
        });
        commands.entity(part).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(hull.clone()));
    }
}

pub fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: FOV, near: 0.2, far: 2_000_000.0, ..default() }),
        Msaa::Off,
        TemporalAntiAliasing::default(),
        Tonemapping::TonyMcMapface,
        Bloom { intensity: 0.16, ..Bloom::NATURAL },
        MotionBlur { shutter_angle: 0.25, samples: 2 },
        ChromaticAberration { intensity: 0.0012, ..default() },
        Vignette { intensity: 0.35, ..default() },
        Transform::default(),
    ));
}

/// Lights the hulls with the nebula of the system they are in.
pub fn light_from_nebula(place: Option<Res<Place>>, camera: Query<Entity, With<MainCamera>>, mut commands: Commands) {
    let Some(place) = place.filter(|p| p.is_changed()) else { return };
    for camera in &camera {
        commands.entity(camera).insert(GeneratedEnvironmentMapLight { environment_map: place.nebula.clone(), intensity: 2200.0, ..default() });
    }
}

/// Station, lane and rocks. The same system always looks the same.
pub fn furnish(commands: &mut Commands, system: &System, models: &Models) {
    commands.spawn((Local, Station, Plated(7.0), WorldAssetRoot(models.stations[&system.harbour()].clone()), Transform::from_translation(STATION)));
    for i in 0..8 {
        for side in [-1.0, 1.0] {
            let z = -240.0 + (LANE.z + 240.0) * i as f32 / 7.0;
            let at = STATION + Vec3::new(side * (34.0 + i as f32 * 4.0), -10.0, z);
            commands.spawn((Local, WorldAssetRoot(models.buoy.clone()), Transform::from_translation(at).with_scale(Vec3::splat(2.0))));
        }
    }
    let mut rng = Rng::new(system.seed ^ 0xA57E);
    let heading = rng.range(0.0, std::f32::consts::TAU);
    let middle = Vec3::new(heading.cos(), rng.range(-0.15, 0.15), heading.sin()) * rng.range(3200.0, 4600.0);
    let along = middle.cross(Vec3::Y).normalize();
    for _ in 0..rng.below(120) + 130 {
        let t = rng.range(-1.0, 1.0);
        let scatter = Vec3::new(rng.range(-1.0, 1.0), rng.range(-0.5, 0.5), rng.range(-1.0, 1.0)) * 620.0;
        let at = middle + along * t * 3400.0 - middle.normalize() * t * t * 900.0 + scatter;
        let radius = 4.0 + 70.0 * rng.unit().powi(4) + 9.0 * rng.unit();
        let turn = Quat::from_euler(EulerRot::XYZ, rng.range(0.0, 6.3), rng.range(0.0, 6.3), rng.range(0.0, 6.3));
        let spin = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * 1.6 / radius.sqrt() * 0.12;
        commands.spawn((
            Local,
            Rock { radius: radius * 1.05, spin },
            Mesh3d(models.rocks[rng.below(4)].clone()),
            MeshMaterial3d(models.stone.clone()),
            Transform { translation: at, rotation: turn, scale: Vec3::splat(radius) },
        ));
    }
}

pub fn turn_rocks(time: Res<Time>, mut rocks: Query<(&mut Transform, &Rock)>) {
    for (mut at, rock) in &mut rocks {
        at.rotate(Quat::from_scaled_axis(rock.spin * time.delta_secs()));
    }
}

/// Clears the old system and builds the one the player is in.
#[derive(Message)]
pub struct Arrive(pub usize);

#[allow(clippy::too_many_arguments)]
pub fn arrive(
    mut arrivals: MessageReader<Arrive>,
    mut commands: Commands,
    old: Query<Entity, With<Local>>,
    drift: Res<Drift>,
    models: Res<Models>,
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut grounds: ResMut<Assets<sky::Ground>>,
    mut airs: ResMut<Assets<sky::Air>>,
    mut rings: ResMut<Assets<sky::Ring>>,
    mut stars: ResMut<Assets<sky::StarGlow>>,
    mut backdrops: ResMut<Assets<sky::Backdrop>>,
) {
    let Some(Arrive(to)) = arrivals.read().last() else { return };
    for e in &old {
        commands.entity(e).despawn();
    }
    let system = &drift.0.systems[*to];
    let place = sky::spawn(
        &mut commands, system, time.elapsed_secs(), &mut images, &mut meshes, &mut grounds, &mut airs, &mut rings, &mut stars, &mut backdrops,
    );
    furnish(&mut commands, system, &models);
    commands.insert_resource(place);
}

#[derive(Resource)]
pub struct Drift(pub crate::galaxy::Galaxy);
