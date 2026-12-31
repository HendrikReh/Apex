//! Fire, shields and the tunnel between stars: the light shows that need a shader of their own.

use bevy::{
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
    shader::ShaderRef,
};

use crate::{
    galaxy::Rng,
    play::{Course, JUMP_CHARGE, JUMP_TUNNEL, Leap, Player, Screen},
    sky::Local as InSystem,
};

/// Burning exhaust: bright in the core, soft at the rim, with standing shock diamonds.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Flame {
    #[uniform(0)]
    pub colour: Vec4,
}
impl Material for Flame {
    fn fragment_shader() -> ShaderRef {
        "shaders/flame.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Blast {
    /// Age from 0 to 1, seed, kind, brightness.
    #[uniform(0)]
    params: Vec4,
    #[uniform(0)]
    side: Vec4,
}
impl Material for Blast {
    fn fragment_shader() -> ShaderRef {
        "shaders/blast.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct Tunnel {
    #[uniform(0)]
    settings: Vec4,
}
impl Material for Tunnel {
    fn fragment_shader() -> ShaderRef {
        "shaders/tunnel.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    /// Behind the ship's own flames, whatever the sorting thinks of its size.
    fn depth_bias(&self) -> f32 {
        -300.0
    }
}

/// Something that swells, burns out and is gone.
#[derive(Component)]
pub struct Puff {
    age: f32,
    life: f32,
    from: f32,
    to: f32,
    /// Peak brightness of the light it throws on hulls nearby.
    light: f32,
}

/// The ball every blast is drawn on.
#[derive(Resource)]
#[cfg_attr(test, derive(Default))]
pub struct Ball(Handle<Mesh>);

#[derive(Component)]
struct Walls;

pub struct EffectsPlugin;
impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((MaterialPlugin::<Flame>::default(), MaterialPlugin::<Blast>::default(), MaterialPlugin::<Tunnel>::default()))
            .add_systems(Startup, load)
            .add_systems(Update, puffs.in_set(crate::play::clock::Present))
            .add_systems(PostUpdate, tunnel.before(TransformSystems::Propagate));
    }
}

fn load(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut tunnels: ResMut<Assets<Tunnel>>) {
    commands.insert_resource(Ball(meshes.add(Sphere::new(1.0).mesh().ico(5).unwrap())));
    // From behind the camera to a point far ahead, seen from the inside.
    let walls = lathe(40, 48, |t| (38.0 * (1.0 - t.powi(6)).max(0.0), 90.0 - 760.0 * t));
    commands.spawn((Walls, NoFrustumCulling, NotShadowCaster, Visibility::Hidden, Transform::default(), Mesh3d(meshes.add(walls)), MeshMaterial3d(tunnels.add(Tunnel { settings: Vec4::ZERO }))));
}

/// A tube turned around the Z axis. `shape` gives radius and z for 0 to 1 along it. Faces the way
/// the outside faces when z grows, and the inside when it shrinks.
pub fn lathe(around: u32, along: u32, shape: impl Fn(f32) -> (f32, f32)) -> Mesh {
    let (mut at, mut normals, mut uvs, mut faces) = (vec![], vec![], vec![], vec![]);
    for i in 0..=along {
        let t = i as f32 / along as f32;
        let (r, z) = shape(t);
        for k in 0..=around {
            let a = k as f32 / around as f32 * std::f32::consts::TAU;
            at.push([a.cos() * r, a.sin() * r, z]);
            normals.push([a.cos(), a.sin(), 0.0]);
            uvs.push([k as f32 / around as f32, t]);
        }
    }
    let row = around + 1;
    for i in 0..along {
        for k in 0..around {
            let (a, b) = (i * row + k, i * row + k + 1);
            faces.extend([a, b, a + row, b, b + row, a + row]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(faces))
}

/// A ship of this size coming apart.
pub fn explode(commands: &mut Commands, ball: &Ball, blasts: &mut Assets<Blast>, at: Vec3, drift: Vec3, size: f32) {
    let mut rng = Rng::new((at.x * 31.0 + at.y * 17.0 + at.z * 5.0).to_bits() as u64);
    let mut puff = |offset: Vec3, delay: f32, life: f32, to: f32, kind: f32, power: f32, light: f32| {
        let mut entity = commands.spawn((
            InSystem,
            Puff { age: -delay, life, from: to * 0.22, to, light },
            Mesh3d(ball.0.clone()),
            MeshMaterial3d(blasts.add(Blast { params: Vec4::new(0.0, rng.range(0.0, 60.0), kind, power), side: Vec4::ZERO })),
            NotShadowCaster,
            Transform::from_translation(at + offset + drift * delay).with_scale(Vec3::splat(0.001)),
        ));
        if light > 0.0 {
            entity.insert(PointLight { color: Color::srgb(1.0, 0.55, 0.22), intensity: 0.0, range: size * 70.0, shadow_maps_enabled: false, ..default() });
        }
    };
    puff(Vec3::ZERO, 0.0, 0.28, size * 6.5, 1.0, 34.0, 1.2e9);
    puff(Vec3::ZERO, 0.0, 1.5, size * 3.0, 0.0, 30.0, 5.0e8);
    let mut around = Rng::new((at.z * 77.0 + at.x).to_bits() as u64);
    for i in 0..5 {
        let d = Vec3::new(around.range(-1.0, 1.0), around.range(-1.0, 1.0), around.range(-1.0, 1.0)).normalize_or(Vec3::Y);
        puff(d * size * around.range(0.8, 1.9), 0.05 + 0.07 * i as f32, around.range(0.8, 1.5), size * around.range(1.1, 2.0), 0.0, 24.0, 0.0);
    }
}

/// The shield lights up where it was struck.
pub fn ripple(commands: &mut Commands, ball: &Ball, blasts: &mut Assets<Blast>, ship: Entity, radius: f32, towards: Vec3) {
    commands.entity(ship).with_child((
        Puff { age: 0.0, life: 0.5, from: radius * 1.12, to: radius * 1.15, light: 0.0 },
        Mesh3d(ball.0.clone()),
        MeshMaterial3d(blasts.add(Blast { params: Vec4::new(0.0, 0.0, 2.0, 3.2), side: towards.normalize_or(Vec3::Z).extend(0.0) })),
        NotShadowCaster,
        Transform::from_scale(Vec3::splat(radius)),
    ));
}

fn puffs(time: Res<Time>, mut commands: Commands, mut blasts: ResMut<Assets<Blast>>, mut all: Query<(Entity, &mut Transform, &mut Puff, &MeshMaterial3d<Blast>, Option<&mut PointLight>)>) {
    for (e, mut at, mut puff, material, light) in &mut all {
        puff.age += time.delta_secs();
        let t = puff.age / puff.life;
        if t >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let shown = t.max(0.0);
        // Fast at first, then nearly standing still.
        let size = puff.from + (puff.to - puff.from) * (1.0 - (1.0 - shown).powi(4));
        at.scale = Vec3::splat(if t < 0.0 { 0.001 } else { size });
        if let Some(mut light) = light {
            light.intensity = if t < 0.0 { 0.0 } else { puff.light * (1.0 - shown).powi(3) };
        }
        if let Some(mut m) = blasts.get_mut(&material.0) {
            m.params.x = shown;
        }
    }
}

/// Closes around the ship at the end of the charge, and opens on another star.
fn tunnel(
    course: Res<Course>,
    screen: Res<State<Screen>>,
    player: Query<&Transform, (With<Player>, Without<Walls>)>,
    walls: Single<(&mut Transform, &mut Visibility, &MeshMaterial3d<Tunnel>), With<Walls>>,
    mut tunnels: ResMut<Assets<Tunnel>>,
) {
    let (mut at, mut seen, material) = walls.into_inner();
    let (solid, flash) = match course.leap {
        _ if *screen.get() != Screen::Flight => (0.0, 0.0),
        Leap::Charging(t) => {
            let k = ((t - (JUMP_CHARGE - 0.55)) / 0.55).max(0.0);
            (k * k, k.powi(6))
        }
        Leap::Tunnel(t, _) => (((JUMP_TUNNEL - t) / 0.55).min(1.0), (-t * 6.0).exp() + (-(JUMP_TUNNEL - 0.5 - t).abs() * 9.0).exp() * 0.5),
        Leap::Idle => (0.0, 0.0),
    };
    seen.set_if_neq(if solid > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    let Ok(ship) = player.single() else { return };
    if solid > 0.0 {
        *at = Transform::from_translation(ship.translation).with_rotation(ship.rotation);
        if let Some(mut m) = tunnels.get_mut(&material.0) {
            m.settings = Vec4::new(solid, flash, 3.0, 0.0);
        }
    }
}

#[cfg(test)]
#[test]
fn explosions_light_only_two_puffs_and_expire() {
    let mut app = App::new();
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_secs(2));
    app.insert_resource(time).init_resource::<Assets<Blast>>().add_systems(Update, puffs);
    for _ in 0..3 {
        let w = app.world_mut();
        w.resource_scope(|w, mut blasts: Mut<Assets<Blast>>| {
            explode(&mut w.commands(), &Ball(default()), &mut blasts, Vec3::ZERO, Vec3::ZERO, 1.0);
        });
        w.flush();
        assert_eq!(w.query::<&Puff>().iter(w).count(), 7);
        assert_eq!(w.query::<&PointLight>().iter(w).count(), 2);
        app.update();
        let w = app.world_mut();
        assert_eq!(w.query::<&Puff>().iter(w).count(), 0);
        assert_eq!(w.query::<&PointLight>().iter(w).count(), 0);
    }
}
