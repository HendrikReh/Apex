// Noise, and the description of a planet that its surface, air and rings share.

struct Globe {
    // Centre in world space, radius.
    body: vec4<f32>,
    // Direction to the star, brightness.
    sun: vec4<f32>,
    // Colour of the star, seconds since the system was entered.
    light: vec4<f32>,
    // Scattering colour of the air, optical thickness. No air at 0.
    air: vec4<f32>,
    // Noise offset, kind of world.
    seed: vec4<f32>,
    // Ring normal, outer edge in planet radii. No ring at 0.
    ring: vec4<f32>,
};

const RING_INNER: f32 = 1.45;

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = mix(hash3(i), hash3(i + vec3(1.0, 0.0, 0.0)), u.x);
    let b = mix(hash3(i + vec3(0.0, 1.0, 0.0)), hash3(i + vec3(1.0, 1.0, 0.0)), u.x);
    let c = mix(hash3(i + vec3(0.0, 0.0, 1.0)), hash3(i + vec3(1.0, 0.0, 1.0)), u.x);
    let d = mix(hash3(i + vec3(0.0, 1.0, 1.0)), hash3(i + vec3(1.0, 1.0, 1.0)), u.x);
    return mix(mix(a, b, u.y), mix(c, d, u.y), u.z);
}

// Each octave is turned a little, which hides the lattice.
fn fbm(p: vec3<f32>, octaves: i32) -> f32 {
    let turn = mat3x3<f32>(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
    var q = p;
    var sum = 0.0;
    var amp = 0.5;
    for (var i = 0; i < octaves; i++) {
        sum += amp * noise(q);
        q = turn * q * 2.03;
        amp *= 0.5;
    }
    return sum;
}

fn ridged(p: vec3<f32>, octaves: i32) -> f32 {
    let turn = mat3x3<f32>(0.00, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
    var q = p;
    var sum = 0.0;
    var amp = 0.5;
    for (var i = 0; i < octaves; i++) {
        let n = 1.0 - abs(noise(q) * 2.0 - 1.0);
        sum += amp * n * n;
        q = turn * q * 2.07;
        amp *= 0.5;
    }
    return sum;
}

// Near and far crossing of a ray with a sphere. x > y means it misses.
fn sphere(origin: vec3<f32>, dir: vec3<f32>, centre: vec3<f32>, radius: f32) -> vec2<f32> {
    let m = origin - centre;
    let b = dot(m, dir);
    // Distance of closest approach, taken from the perpendicular part to stay accurate far away.
    let q = m - b * dir;
    let h = radius * radius - dot(q, q);
    if h < 0.0 {
        return vec2(1.0, -1.0);
    }
    let s = sqrt(h);
    return vec2(-b - s, -b + s);
}

// How much of the light gets through the ring at this many planet radii out.
fn ring_density(r: f32, outer: f32, seed: f32) -> f32 {
    let t = (r - RING_INNER) / max(outer - RING_INNER, 0.001);
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }
    let broad = noise(vec3(t * 9.0, seed, 0.5));
    let fine = noise(vec3(t * 70.0, seed, 3.5)) * 0.5 + noise(vec3(t * 260.0, seed, 7.5)) * 0.5;
    let gap = 1.0 - smoothstep(0.018, 0.0, abs(t - 0.62)) * 0.95;
    let edge = smoothstep(0.0, 0.05, t) * smoothstep(1.0, 0.93, t);
    return clamp((0.25 + broad * 0.9) * (0.45 + fine * 0.8), 0.0, 1.0) * gap * edge;
}
