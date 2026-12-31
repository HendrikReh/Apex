//! The camera, the models, and the furniture of a star system: station, approach lane and rocks.

#[cfg(test)]
mod catalogue;

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering::Relaxed},
};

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
    pbr::{
        ExtendedMaterial, MaterialExtension,
        generate::{GeneratorBindGroups, GeneratorPipelines, RenderEnvironmentMap},
    },
    platform::collections::HashMap,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{AsBindGroup, PipelineCache},
    },
    shader::ShaderRef,
    world_serialization::WorldInstanceReady,
};

use crate::{
    adrift::{self, Craft, Grain},
    flight::LANE,
    galaxy::{Harbour, System},
    market::GOODS,
    ships::ShipId,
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
#[cfg_attr(test, derive(Default))]
pub struct Rock {
    pub radius: f32,
    spin: Vec3,
}

#[derive(Resource)]
#[cfg_attr(test, derive(Default))]
pub struct Models {
    ships: [Handle<WorldAsset>; ShipId::ALL.len()],
    stations: HashMap<Harbour, Handle<WorldAsset>>,
    pub buoy: Handle<WorldAsset>,
    /// One container for each of the `GOODS`.
    pub cargo: Vec<Handle<WorldAsset>>,
    /// Meshes and stone for each kind of rock.
    rocks: HashMap<Grain, (Vec<Handle<Mesh>>, Handle<Stone>)>,
    pebbles: [Handle<Mesh>; 2],
    pub crafts: HashMap<Craft, Handle<WorldAsset>>,
    /// Pieces of ships.
    pub scrap: [Handle<WorldAsset>; 4],
}

impl Models {
    pub fn ship(&self, id: ShipId) -> &Handle<WorldAsset> { &self.ships[id as usize] }
}

const BUOY: &str = "buoy";
const PEBBLES: [&str; 2] = ["pebble_0", "pebble_1"];
const SCRAP: [&str; 4] = ["scrap_0", "scrap_1", "scrap_2", "scrap_3"];

pub fn load_models(mut commands: Commands, server: Res<AssetServer>, mut stones: ResMut<Assets<Stone>>) {
    let scene = |name: &str| server.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{name}.glb")));
    let mesh = |name: &str| server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(format!("models/{name}.glb")));
    commands.insert_resource(Models {
        ships: ShipId::ALL.map(|id| scene(id.design().model)),
        stations: Harbour::ALL.into_iter().map(|h| (h, scene(h.file()))).collect(),
        buoy: scene(BUOY),
        cargo: GOODS.map(|g| scene(g.container)).into(),
        rocks: Grain::ALL.map(|g| (g, (g.files().iter().map(|f| mesh(f)).collect(), stones.add(stone(g))))).into(),
        pebbles: PEBBLES.map(mesh),
        crafts: Craft::ALL.map(|c| (c, scene(c.file()))).into(),
        scrap: SCRAP.map(scene),
    });
}

/// Colour and finish of each kind of rock. The numbers after the ice flag are the kinds `stone.wesl` knows.
fn stone(grain: Grain) -> Stone {
    let (base_color, metallic, perceptual_roughness, settings) = match grain {
        Grain::Grit => (Color::srgb(0.42, 0.39, 0.36), 0.0, 0.94, Vec4::ZERO),
        Grain::Cratered => (Color::srgb(0.45, 0.445, 0.44), 0.0, 0.92, Vec4::ZERO),
        Grain::Iron => (Color::srgb(0.40, 0.375, 0.37), 0.85, 0.42, Vec4::new(0.0, 0.0, 1.0, 0.0)),
        Grain::Pumice => (Color::srgb(0.50, 0.45, 0.385), 0.0, 0.96, Vec4::new(0.0, 0.0, 2.0, 0.0)),
        Grain::Rubble => (Color::srgb(0.41, 0.35, 0.29), 0.0, 0.95, Vec4::ZERO),
        Grain::Crystal => (Color::srgb(0.60, 0.74, 0.82), 0.0, 0.24, Vec4::new(0.0, 1.0, 3.0, 0.0)),
    };
    Stone { base: StandardMaterial { base_color, metallic, perceptual_roughness, ..default() }, extension: Grit { settings } }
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
    (mut stones, mut cut): (ResMut<Assets<Stone>>, Cached<HashMap<(String, bool), Handle<Stone>>>),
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
            n if n.starts_with("cloth") || n.starts_with("foil") || n == "canvas" || n == "oak" => continue,
            // What a station holds on to is as rough as the rocks outside.
            n @ ("rock" | "ore" | "ice") => {
                let small = *size < 3.0;
                let stone = cut.entry((n.into(), small)).or_insert_with(|| {
                    let base = plain.get(&material.0).cloned().unwrap_or_default();
                    let ice = if n == "ice" { 1.0 } else { 0.0 };
                    // A lump in a tub is not a mountain in a cradle.
                    let radius = if small { 1.0 } else { 85.0 - 51.0 * ice };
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
    // Each cascade is keyed by camera and light. Replacing the light leaves a new set of GPU bindings per jump.
    commands.spawn((
        sky::Sunlight,
        bevy::light::CascadeShadowConfigBuilder { num_cascades: 4, first_cascade_far_bound: 45.0, maximum_distance: 1800.0, ..default() }.build(),
    ));
    commands.spawn((
        MainCamera,
        bevy::camera::ShadowLodOrigin,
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

/// How often the light of the current nebula has been worked out. The renderer counts, the game reads.
#[derive(Resource, Clone, Default)]
struct Lit(Arc<AtomicU32>);

/// Lights the hulls with the nebula of the system they are in.
pub struct NebulaLight;
impl Plugin for NebulaLight {
    fn build(&self, app: &mut App) {
        let lit = Lit::default();
        app.insert_resource(lit.clone()).add_systems(Update, light_from_nebula.after(arrive));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(lit).add_systems(Render, count_light.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Bevy works the light out again for every picture, which takes more of the graphics chip than any other single
/// thing on screen. A nebula never changes, so a few times are enough, and then the finished light stays.
fn light_from_nebula(place: Option<Res<Place>>, lit: Res<Lit>, camera: Query<(Entity, Has<GeneratedEnvironmentMapLight>), With<MainCamera>>, mut commands: Commands) {
    let Some(place) = place else { return };
    for (camera, busy) in &camera {
        if place.is_changed() {
            lit.0.store(0, Relaxed);
            commands.entity(camera).insert(GeneratedEnvironmentMapLight { environment_map: place.nebula.clone(), intensity: 2200.0, ..default() });
        } else if busy && lit.0.load(Relaxed) >= ENOUGH {
            commands.entity(camera).remove::<GeneratedEnvironmentMapLight>();
        }
    }
}

/// The renderer runs a picture or two behind, so the first ones may still show the nebula of the last system.
const ENOUGH: u32 = 12;

/// Counts only once all the steps have been compiled. Until then Bevy skips them without a word.
fn count_light(lit: Res<Lit>, cache: Res<PipelineCache>, steps: Option<Res<GeneratorPipelines>>, ready: Query<(), (With<GeneratorBindGroups>, With<RenderEnvironmentMap>)>) {
    let Some(s) = steps else { return };
    if !ready.is_empty() && [s.copy, s.downsample_first, s.downsample_second, s.radiance, s.irradiance].iter().all(|p| cache.get_compute_pipeline(*p).is_some()) {
        lit.0.fetch_add(1, Relaxed);
    }
}

/// Station, lane, rocks, satellites and wrecks. The same system always looks the same.
pub fn furnish(commands: &mut Commands, system: &System, models: &Models, to_sun: Vec3) {
    commands.spawn((Local, Station, Plated(7.0), WorldAssetRoot(models.stations[&system.harbour()].clone()), Transform::from_translation(STATION)));
    for i in 0..8 {
        for side in [-1.0, 1.0] {
            let z = -240.0 + (LANE.z + 240.0) * i as f32 / 7.0;
            let at = STATION + Vec3::new(side * (34.0 + i as f32 * 4.0), -10.0, z);
            commands.spawn((Local, WorldAssetRoot(models.buoy.clone()), Transform::from_translation(at).with_scale(Vec3::splat(2.0))));
        }
    }
    for lump in adrift::rocks(system) {
        let (shapes, stone) = &models.rocks[&lump.grain];
        commands
            .spawn((
                Local,
                Rock { radius: lump.radius() * 1.05, spin: lump.spin },
                Mesh3d(shapes[lump.shape].clone()),
                MeshMaterial3d(stone.clone()),
                Transform { translation: lump.at, rotation: lump.turn, scale: Vec3::splat(lump.size) },
            ))
            .with_children(|rock| {
                for (i, (at, size)) in lump.crumbs.iter().enumerate() {
                    let turn = Quat::from_scaled_axis(*at * 7.0);
                    rock.spawn((Mesh3d(models.pebbles[i % 2].clone()), MeshMaterial3d(stone.clone()), Transform { translation: *at, rotation: turn, scale: Vec3::splat(size / lump.size) }));
                }
            });
    }
    for relic in adrift::relics(system, to_sun) {
        let craft = relic.craft;
        commands.spawn((
            Local,
            craft,
            Rock { radius: craft.radius() * craft.scale(), spin: relic.spin },
            Plated(if craft.wreck() { 2.6 } else { 1.7 }),
            WorldAssetRoot(models.crafts[&craft].clone()),
            Transform { translation: relic.at, rotation: relic.turn, scale: Vec3::splat(craft.scale()) },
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

/// Remove shots and traffic with the scenery, before any destination entities are spawned.
pub fn clear_system(mut arrivals: MessageReader<Arrive>, mut commands: Commands, old: Query<Entity, With<Local>>) {
    if arrivals.read().count() > 0 {
        for e in &old {
            commands.entity(e).despawn();
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn arrive(
    mut arrivals: MessageReader<Arrive>,
    mut commands: Commands,
    drift: Res<Drift>,
    models: Res<Models>,
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    sunlight: Single<Entity, With<sky::Sunlight>>,
    mut dest: ResMut<sky::prepare::Destination>,
    probe: Option<Res<sky::prepare::Upload>>,
    mut last: Cached<Option<std::time::Instant>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut grounds: ResMut<Assets<sky::Ground>>,
    mut airs: ResMut<Assets<sky::Air>>,
    mut rings: ResMut<Assets<sky::Ring>>,
    mut stars: ResMut<Assets<sky::StarGlow>>,
    mut backdrops: ResMut<Assets<sky::Backdrop>>,
) {
    if let Some(start) = last.take() { eprintln!("APEX_SKY arrival_to_next_update={:?}", start.elapsed()); }
    let Some(Arrive(to)) = arrivals.read().last() else { return };
    *last = probe.as_ref().map(|_| std::time::Instant::now());
    let system = &drift.0.systems[*to];
    let nebula = dest.take(system.seed, &mut images, probe.as_deref());
    let start = std::time::Instant::now();
    let place = sky::spawn(
        &mut commands, system, *sunlight, time.elapsed_secs(), nebula, &mut meshes, &mut grounds, &mut airs, &mut rings, &mut stars, &mut backdrops,
    );
    furnish(&mut commands, system, &models, place.to_sun);
    commands.insert_resource(place);
    if probe.is_some() { eprintln!("APEX_SKY scene_commands={:?}", start.elapsed()); }
}

#[derive(Resource)]
pub struct Drift(pub crate::galaxy::Galaxy);
