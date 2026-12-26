//! Everything too big to fly to: the star, the planet with its air and rings, and the nebula behind them.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
    shader::ShaderRef,
};

use crate::galaxy::{Rng, System, World as Surface};

/// Brightness of sunlight on a white surface, after exposure. Matches `SUN_LUX` at Bevy's default exposure.
const SUN: f32 = 3.2;
pub const SUN_LUX: f32 = 10_000.0;
const DOME: f32 = 900_000.0;
const STAR_AT: f32 = 420_000.0;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct Globe {
    body: Vec4,
    sun: Vec4,
    light: Vec4,
    air: Vec4,
    seed: Vec4,
    ring: Vec4,
}

macro_rules! globe_material {
    ($name:ident, $shader:literal, $alpha:expr) => {
        #[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
        pub struct $name {
            #[uniform(0)]
            globe: Globe,
        }
        impl Material for $name {
            fn fragment_shader() -> ShaderRef {
                $shader.into()
            }
            fn alpha_mode(&self) -> AlphaMode {
                $alpha
            }
        }
    };
}
globe_material!(Ground, "shaders/planet.wesl", AlphaMode::Opaque);
globe_material!(Air, "shaders/air.wesl", AlphaMode::Premultiplied);
globe_material!(Ring, "shaders/ring.wesl", AlphaMode::Blend);

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct StarGlow {
    #[uniform(0)]
    star: StarUniform,
    corona: bool,
}
#[derive(Clone, Copy, Debug, ShaderType)]
struct StarUniform {
    light: Vec4,
    part: Vec4,
}
impl Material for StarGlow {
    fn fragment_shader() -> ShaderRef {
        "shaders/star.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.corona { AlphaMode::Add } else { AlphaMode::Opaque }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Backdrop {
    #[uniform(0)]
    settings: Vec4,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    nebula: Handle<Image>,
}
impl Material for Backdrop {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
    }
}

/// Removed when the player leaves the system.
#[derive(Component, Clone)]
pub struct Local;

/// Follows the camera, so it can never be reached.
#[derive(Component)]
pub struct Dome;

/// Turns to face the camera.
#[derive(Component)]
pub struct Corona;

#[derive(Component)]
pub struct Sunlight;

/// Where things are in the current system.
#[derive(Resource, Clone, Debug)]
pub struct Place {
    pub to_sun: Vec3,
    pub planet: Vec3,
    pub radius: f32,
    pub nebula: Handle<Image>,
    entered: f32,
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<Ground>::default(),
            MaterialPlugin::<Air>::default(),
            MaterialPlugin::<Ring>::default(),
            MaterialPlugin::<StarGlow>::default(),
            MaterialPlugin::<Backdrop>::default(),
        ))
        .add_systems(Update, tick_globes)
        .add_systems(PostUpdate, follow_camera.before(TransformSystems::Propagate));
    }
}

/// Colour of a black body, scaled so the brightest channel is 1.
pub fn black_body(kelvin: f32) -> LinearRgba {
    let t = kelvin.clamp(1500.0, 20_000.0) / 100.0;
    let r = if t <= 66.0 { 1.0 } else { 1.293 * (t - 60.0).powf(-0.1332) };
    let g = if t <= 66.0 { 0.3901 * t.ln() - 0.6318 } else { 1.1299 * (t - 60.0).powf(-0.0755) };
    let b = if t >= 66.0 { 1.0 } else if t <= 19.0 { 0.0 } else { 0.5432 * (t - 10.0).ln() - 1.1963 };
    Color::srgb(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)).into()
}

#[allow(clippy::too_many_arguments)]
pub fn spawn(
    commands: &mut Commands,
    system: &System,
    now: f32,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    grounds: &mut Assets<Ground>,
    airs: &mut Assets<Air>,
    rings: &mut Assets<Ring>,
    stars: &mut Assets<StarGlow>,
    backdrops: &mut Assets<Backdrop>,
) -> Place {
    let mut rng = Rng::new(system.seed);
    let turn = rng.range(0.0, std::f32::consts::TAU);
    let to_sun = Vec3::new(turn.cos(), rng.range(0.12, 0.42), turn.sin()).normalize();
    // The planet sits off to one side of the star, so it always shows a terminator.
    let swing = rng.range(0.9, 1.7) * if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    let radius = if system.world == Surface::Giant { rng.range(34_000.0, 44_000.0) } else { rng.range(17_000.0, 25_000.0) };
    let away = (Quat::from_rotation_y(swing) * to_sun.with_y(0.0).normalize() + Vec3::Y * rng.range(-0.38, -0.12)).normalize();
    let planet = away * radius * rng.range(2.3, 2.9);
    let light = black_body(system.kelvin);
    // Pull extreme stars towards white, or red dwarfs would drown every other colour.
    let light = LinearRgba::WHITE.mix(&light, 0.7);

    let (tint, thick) = match system.world {
        Surface::Temperate => (Vec3::new(0.17, 0.41, 1.0), 0.20),
        Surface::Desert => (Vec3::new(0.62, 0.50, 0.40), 0.12),
        Surface::Ice => (Vec3::new(0.30, 0.55, 0.90), 0.12),
        Surface::Ember => (Vec3::new(0.70, 0.32, 0.20), 0.16),
        Surface::Giant => (Vec3::new(0.42, 0.52, 0.80), 0.14),
    };
    let tilt = Quat::from_euler(EulerRot::XYZ, rng.range(0.15, 0.5), rng.range(0.0, 6.0), rng.range(-0.4, 0.4));
    let outer = if system.ringed { rng.range(2.0, 2.6) } else { 0.0 };
    let globe = Globe {
        body: planet.extend(radius),
        sun: to_sun.extend(SUN),
        light: Vec4::new(light.red, light.green, light.blue, 0.0),
        air: tint.extend(thick),
        seed: Vec4::new(rng.range(-40.0, 40.0), rng.range(-40.0, 40.0), rng.range(-40.0, 40.0), system.world as u8 as f32),
        ring: (tilt * Vec3::Y).extend(outer),
    };
    let ball = meshes.add(Sphere::new(1.0).mesh().uv(256, 128));
    let quiet = (Local, NotShadowCaster, NotShadowReceiver);
    let at = Transform::from_translation(planet);
    commands.spawn((quiet.clone(), Mesh3d(ball.clone()), MeshMaterial3d(grounds.add(Ground { globe })), at.with_scale(Vec3::splat(radius))));
    commands.spawn((quiet.clone(), Mesh3d(ball.clone()), MeshMaterial3d(airs.add(Air { globe })), at.with_scale(Vec3::splat(radius * 1.06))));
    if outer > 0.0 {
        let flat = Annulus::new(1.45, outer).mesh().resolution(256).build().rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
        let both = with_back(flat);
        commands.spawn((quiet.clone(), Mesh3d(meshes.add(both)), MeshMaterial3d(rings.add(Ring { globe })), at.with_scale(Vec3::splat(radius)).with_rotation(tilt)));
    }

    // Cooler stars are drawn larger, as giants tend to be.
    let size = 11_000.0 * (5400.0 / system.kelvin).powf(0.7).clamp(0.7, 1.6);
    let hue = Vec4::new(light.red, light.green, light.blue, rng.range(0.0, 50.0));
    let reach = 6.5;
    let glow = |part, corona| StarGlow { star: StarUniform { light: hue, part }, corona };
    commands.spawn((quiet.clone(), Dome, Offset(to_sun * STAR_AT), Mesh3d(ball.clone()), MeshMaterial3d(stars.add(glow(Vec4::ZERO, false))), Transform::from_scale(Vec3::splat(size))));
    commands.spawn((
        quiet.clone(),
        Dome,
        Corona,
        Offset(to_sun * STAR_AT * 0.985),
        Mesh3d(meshes.add(Rectangle::new(2.0, 2.0))),
        MeshMaterial3d(stars.add(glow(Vec4::new(1.0, 1.0 / reach, 0.0, 0.0), true))),
        Transform::from_scale(Vec3::splat(size * reach)),
    ));

    let nebula = images.add(nebula(system.seed));
    commands.spawn((
        quiet,
        Dome,
        Offset(Vec3::ZERO),
        NoFrustumCulling,
        // Turned inside out by the negative scale.
        Mesh3d(meshes.add(inside_out(Sphere::new(1.0).mesh().uv(64, 32)))),
        MeshMaterial3d(backdrops.add(Backdrop { settings: Vec4::new((system.seed % 97) as f32, 1.0, 0.0, 0.0), nebula: nebula.clone() })),
        Transform::from_scale(Vec3::splat(DOME)),
    ));

    commands.spawn((
        Local,
        Sunlight,
        DirectionalLight { illuminance: SUN_LUX, color: light.into(), shadow_maps_enabled: true, ..default() },
        bevy::light::CascadeShadowConfigBuilder { num_cascades: 4, first_cascade_far_bound: 45.0, maximum_distance: 1800.0, ..default() }.build(),
        Transform::default().looking_to(-to_sun, Vec3::Y),
    ));
    Place { to_sun, planet, radius, nebula, entered: now }
}

/// Keeps a dome at a fixed offset from the camera.
#[derive(Component)]
struct Offset(Vec3);

fn follow_camera(camera: Query<&Transform, (With<Camera3d>, Without<Dome>)>, mut domes: Query<(&mut Transform, &Offset, Has<Corona>), With<Dome>>) {
    let Ok(camera) = camera.single() else { return };
    for (mut at, offset, corona) in &mut domes {
        at.translation = camera.translation + offset.0;
        if corona {
            at.rotation = Transform::default().looking_to(offset.0, camera.up()).rotation;
        }
    }
}

fn tick_globes(time: Res<Time>, place: Option<Res<Place>>, mut grounds: ResMut<Assets<Ground>>) {
    let Some(place) = place else { return };
    let ids: Vec<_> = grounds.ids().collect();
    for id in ids {
        if let Some(mut g) = grounds.get_mut(id) {
            g.globe.light.w = time.elapsed_secs() - place.entered;
        }
    }
}

fn inside_out(mesh: impl Into<Mesh>) -> Mesh {
    let mut mesh = mesh.into();
    let _ = mesh.invert_winding();
    mesh
}

/// Adds the same triangles facing the other way, so a flat sheet shows from both sides.
fn with_back(mesh: Mesh) -> Mesh {
    let mut back = mesh.clone();
    let _ = back.invert_winding();
    let mut both = mesh;
    let _ = both.merge(&back);
    both
}

// --- nebula ---------------------------------------------------------------

const FACE: usize = 512;

fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ (z as u32).wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn noise(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let edge = |dy, dz| mix(hash(x, y + dy, z + dz), hash(x + 1, y + dy, z + dz), u.x);
    mix(mix(edge(0, 0), edge(1, 0), u.y), mix(edge(0, 1), edge(1, 1), u.y), u.z)
}

fn fbm(mut p: Vec3, octaves: u32) -> f32 {
    let (mut sum, mut amp) = (0.0, 0.5);
    for _ in 0..octaves {
        sum += amp * noise(p);
        p = Vec3::new(p.y * 1.93 + 4.1, p.z * 1.97 - 2.7, p.x * 2.03 + 1.3);
        amp *= 0.5;
    }
    sum
}

/// Shared-exponent packing: high range in four bytes, and the GPU can filter it.
fn rgb9e5(c: Vec3) -> [u8; 4] {
    let c = c.clamp(Vec3::ZERO, Vec3::splat(65_408.0));
    let mut e = (c.max_element().max(1e-9).log2().floor() as i32 + 16).max(0);
    if (c.max_element() / 2f32.powi(e - 24)).round() as u32 >= 512 {
        e += 1;
    }
    let scale = 2f32.powi(e - 24);
    let [r, g, b] = (c / scale).round().to_array().map(|v| v as u32);
    (r | g << 9 | b << 18 | (e as u32) << 27).to_le_bytes()
}

fn nebula(seed: u64) -> Image {
    let mut rng = Rng::new(seed ^ 0xD05);
    let offset = Vec3::new(rng.range(-60.0, 60.0), rng.range(-60.0, 60.0), rng.range(-60.0, 60.0));
    let axis = Vec3::new(rng.range(-1.0, 1.0), rng.range(0.4, 1.0), rng.range(-1.0, 1.0)).normalize();
    const PAIRS: [(Vec3, Vec3); 5] = [
        (Vec3::new(0.10, 0.34, 0.42), Vec3::new(0.62, 0.22, 0.07)),
        (Vec3::new(0.30, 0.10, 0.26), Vec3::new(0.10, 0.25, 0.50)),
        (Vec3::new(0.52, 0.27, 0.09), Vec3::new(0.12, 0.20, 0.30)),
        (Vec3::new(0.08, 0.38, 0.27), Vec3::new(0.42, 0.38, 0.14)),
        (Vec3::new(0.48, 0.12, 0.10), Vec3::new(0.22, 0.16, 0.42)),
    ];
    let (cool, warm) = rng.pick(&PAIRS);
    let strength = rng.range(0.10, 0.22);
    let texel = move |d: Vec3| {
        let q = d * 2.1 + offset;
        let warp = Vec3::new(fbm(q * 1.3, 4), fbm(q * 1.3 + 19.0, 4), fbm(q * 1.3 - 31.0, 4)) - 0.47;
        let gas = ((fbm(q + warp * 2.4, 6) - 0.40) * 3.2).clamp(0.0, 1.0);
        let dust = ((fbm(q * 2.2 - warp * 1.6 + 7.0, 6) - 0.42) * 3.6).clamp(0.0, 1.0);
        let hue = ((fbm(q * 0.9 + 43.0, 3) - 0.32) * 3.0).clamp(0.0, 1.0);
        // Seen from inside, the Drift is a pale band around the sky.
        let band = (-(d.dot(axis) * 3.4).powi(2)).exp();
        let c = cool.lerp(warm, hue) * gas * gas * (0.35 + band) + Vec3::new(0.16, 0.145, 0.13) * band * 0.22;
        c * (1.0 - dust * 0.85) * strength + Vec3::splat(0.0006)
    };
    let mut data = vec![0u8; FACE * FACE * 4 * 6];
    std::thread::scope(|s| {
        for (face, rows) in data.chunks_mut(FACE * FACE * 4).enumerate() {
            s.spawn(move || {
                for (i, out) in rows.chunks_exact_mut(4).enumerate() {
                    let u = ((i % FACE) as f32 + 0.5) / FACE as f32 * 2.0 - 1.0;
                    let v = ((i / FACE) as f32 + 0.5) / FACE as f32 * 2.0 - 1.0;
                    let d = [
                        Vec3::new(1.0, -v, -u),
                        Vec3::new(-1.0, -v, u),
                        Vec3::new(u, 1.0, v),
                        Vec3::new(u, -1.0, -v),
                        Vec3::new(u, -v, 1.0),
                        Vec3::new(-u, -v, -1.0),
                    ][face];
                    // Cube maps are left-handed, the world is not.
                    out.copy_from_slice(&rgb9e5(texel(d.normalize() * Vec3::new(1.0, 1.0, -1.0))));
                }
            });
        }
    });
    let size = Extent3d { width: FACE as u32, height: FACE as u32, depth_or_array_layers: 6 };
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgb9e5Ufloat, RenderAssetUsages::RENDER_WORLD);
    image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpack(b: [u8; 4]) -> Vec3 {
        let v = u32::from_le_bytes(b);
        Vec3::new((v & 511) as f32, (v >> 9 & 511) as f32, (v >> 18 & 511) as f32) * 2f32.powi((v >> 27) as i32 - 24)
    }

    #[test]
    fn packed_colours_come_back() {
        for c in [Vec3::ZERO, Vec3::new(0.001, 0.0004, 0.0009), Vec3::new(0.2, 0.7, 0.999), Vec3::new(1.0, 2.0, 511.9), Vec3::splat(4000.0)] {
            assert!(unpack(rgb9e5(c)).distance(c) <= c.max_element() * 0.004 + 1e-6, "{c} became {}", unpack(rgb9e5(c)));
        }
    }

    #[test]
    fn cool_stars_are_red_and_hot_ones_blue() {
        let (cool, hot) = (black_body(2900.0), black_body(12_000.0));
        assert!(cool.red > cool.blue * 2.0 && hot.blue > hot.red);
    }
}
