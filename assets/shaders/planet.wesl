import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::common::{Globe, fbm, hash3, noise, ridged, ring_density};

// Stable World codes shared with the Rust catalogue.
const WORLD_TEMPERATE: i32 = 0;
const WORLD_DESERT: i32 = 1;
const WORLD_ICE: i32 = 2;
const WORLD_EMBER: i32 = 3;
const WORLD_GIANT: i32 = 4;
const WORLD_JUNGLE: i32 = 5;
const WORLD_SULPHUR: i32 = 6;
const WORLD_BASIN: i32 = 7;
const WORLD_ORCHID: i32 = 8;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> globe: Globe;

struct Ground {
    albedo: vec3<f32>,
    height: f32,
    gloss: f32,
    glow: vec3<f32>,
};

// Bowls with a lip, one per cell at most: height, and how bright the dust is that they threw out.
// Middles keep a quarter away from the edge of their cell, so the eight nearest cells are enough.
fn bowls(p: vec3<f32>, salt: f32) -> vec2<f32> {
    let base = floor(p - 0.5);
    var out = vec2(0.0);
    for (var i = 0; i < 8; i++) {
        let cell = base + vec3(f32(i & 1), f32((i >> 1) & 1), f32(i >> 2));
        let size = 0.09 + 0.40 * pow(hash3(cell + salt + 83.0), 2.0);
        let away = p - cell - 0.25 - 0.5 * vec3(hash3(cell + salt), hash3(cell + salt + 31.0), hash3(cell + salt + 57.0));
        let d = length(away) / size;
        let reach = min(2.4, 0.74 / size);
        if d > reach { continue; }
        out.x += (smoothstep(1.0, 0.45, d) * -1.0 + smoothstep(0.72, 1.0, d) * smoothstep(1.5, 1.0, d) * 0.40) * size;
        // Only the young ones still have their rays.
        if hash3(cell + salt + 19.0) > 0.80 {
            let ray = noise(normalize(away) * 6.0 + cell);
            out.y = max(out.y, smoothstep(reach, 0.9, d) * (0.35 + 0.9 * smoothstep(0.45, 0.75, ray)));
        }
    }
    return out;
}

fn height_at(p: vec3<f32>, kind: i32) -> f32 {
    let q = p + globe.seed.xyz;
    switch kind {
        case WORLD_TEMPERATE: {
            let land = fbm(q * 1.7 + fbm(q * 2.3, 3) * 0.7, 7);
            return max(land + ridged(q * 5.0, 4) * 0.10 - 0.05, 0.505);
        }
        case WORLD_DESERT: { return fbm(q * 2.0, 5) + ridged(q * vec3(3.0, 7.0, 3.0), 5) * 0.22; }
        case WORLD_ICE: { return fbm(q * 2.4, 5) * 0.6 - ridged(q * 3.2, 5) * 0.25; }
        case WORLD_EMBER: { return ridged(q * 2.6 + fbm(q * 1.4, 3), 6); }
        case WORLD_JUNGLE: {
            // More land than sea, and rivers that lead there.
            let land = fbm(q * 2.1 + fbm(q * 2.9, 3) * 0.9, 7) + 0.045;
            return max(land - pow(ridged(q * 4.2, 4), 9.0) * 0.16, 0.505);
        }
        case WORLD_SULPHUR: { return fbm(q * 3.2 + fbm(q * 2.0, 3) * 1.4, 6) * 0.5 - vents(p).x * 0.07; }
        case WORLD_BASIN: { return fbm(q * 1.6, 4) * 0.45 + (bowls(q * 3.2, 1.0).x * 0.30 + bowls(q * 9.0, 7.0).x * 0.115) * 0.65 + fbm(q * 19.0, 4) * 0.06; }
        case WORLD_ORCHID: { return max(fbm(q * 1.9 + fbm(q * 1.6, 4) * 1.1, 7) + 0.01, 0.490); }
        default: { return 0.0; }
    }
}

// Volcanoes: how deep in the crater, how red the ring of what they threw out, how hot the middle.
fn vents(p: vec3<f32>) -> vec3<f32> {
    let q = p * 3.6 + globe.seed.zxy;
    let base = floor(q - 0.5);
    let rough = (noise(q * 7.0) - 0.5) * 0.35;
    var out = vec3(0.0);
    for (var i = 0; i < 8; i++) {
        let cell = base + vec3(f32(i & 1), f32((i >> 1) & 1), f32(i >> 2));
        if hash3(cell + 5.0) > 0.42 { continue; }
        let away = q - cell - 0.25 - 0.5 * vec3(hash3(cell), hash3(cell + 31.0), hash3(cell + 57.0));
        let d = length(away) / (0.10 + 0.22 * hash3(cell + 83.0)) + rough;
        out = max(out, vec3(smoothstep(0.42, 0.24, d), smoothstep(0.5, 1.1, d) * smoothstep(2.3, 1.3, d), smoothstep(0.24, 0.05, d) * step(0.5, hash3(cell + 71.0))));
    }
    return out;
}

// One lamp per cell at most. The more people, the more cells are lit, and the brighter.
fn lamps(p: vec3<f32>, crowd: f32) -> f32 {
    let cell = floor(p);
    let lit = hash3(cell + 3.0);
    if lit > crowd { return 0.0; }
    let at = vec3(0.3) + 0.4 * vec3(hash3(cell + 11.0), hash3(cell + 23.0), hash3(cell + 37.0));
    let d = length(fract(p) - at);
    return smoothstep(0.34, 0.0, d) * (0.35 + 0.65 * hash3(cell + 51.0));
}

fn temperate(p: vec3<f32>, h: f32) -> Ground {
    let q = p + globe.seed.xyz;
    let cold = smoothstep(0.62, 0.90, abs(p.y) + (noise(q * 9.0) - 0.5) * 0.16 + (h - 0.5) * 0.5);
    if h <= 0.506 {
        let shelf = smoothstep(0.42, 0.505, fbm(q * 1.7 + fbm(q * 2.3, 3) * 0.7, 5));
        let sea = mix(vec3(0.004, 0.014, 0.040), vec3(0.012, 0.085, 0.100), shelf * shelf);
        return Ground(mix(sea, vec3(0.62, 0.68, 0.72), cold), h, 1.0 - cold, vec3(0.0));
    }
    let wet = fbm(q * 3.4 + 11.0, 4);
    let dry = mix(vec3(0.27, 0.185, 0.095), vec3(0.16, 0.115, 0.060), noise(q * 21.0));
    let green = mix(vec3(0.040, 0.075, 0.022), vec3(0.085, 0.105, 0.036), noise(q * 34.0));
    var c = mix(dry, green, smoothstep(0.42, 0.56, wet - abs(p.y) * 0.08));
    c = mix(c, vec3(0.115, 0.100, 0.085), smoothstep(0.60, 0.70, h));
    c = mix(c, vec3(0.70, 0.73, 0.76), max(cold, smoothstep(0.70, 0.76, h)));
    // Towns gather where land is low, wet enough, and not frozen.
    let lived_in = smoothstep(0.38, 0.62, fbm(q * 7.0, 4)) * smoothstep(0.66, 0.52, h) * (1.0 - cold);
    let crowd = lived_in * smoothstep(0.36, 0.68, fbm(q * 31.0, 4));
    let roads = pow(ridged(q * 24.0, 3), 16.0) * lived_in * 0.10;
    let town = lamps(q * 95.0, crowd * 0.55) * 3.6 + lamps(q * 300.0, crowd) * 2.2 + crowd * crowd * 0.16 + roads;
    return Ground(c, h, 0.0, vec3(1.0, 0.56, 0.20) * town * 0.9);
}

// Everything grows here, up to the edge of the ice.
fn jungle(p: vec3<f32>, h: f32) -> Ground {
    let q = p + globe.seed.xyz;
    let cold = smoothstep(0.86, 0.96, abs(p.y) + (noise(q * 9.0) - 0.5) * 0.10);
    if h <= 0.506 {
        let shelf = smoothstep(0.40, 0.505, fbm(q * 2.1 + fbm(q * 2.9, 3) * 0.9, 5) + 0.045);
        let sea = mix(vec3(0.004, 0.030, 0.042), vec3(0.020, 0.135, 0.105), shelf * shelf);
        return Ground(mix(sea, vec3(0.60, 0.68, 0.70), cold), h, 1.0 - cold, vec3(0.0));
    }
    let wet = fbm(q * 4.6 + 11.0, 5);
    var c = mix(vec3(0.085, 0.120, 0.022), vec3(0.018, 0.070, 0.020), smoothstep(0.38, 0.58, wet));
    c *= 0.70 + 0.60 * noise(q * 41.0);
    c = mix(c, vec3(0.115, 0.165, 0.050), smoothstep(0.525, 0.507, h) * 0.8);
    c = mix(c, vec3(0.095, 0.080, 0.055), smoothstep(0.64, 0.72, h));
    c = mix(c, vec3(0.70, 0.74, 0.76), max(cold, smoothstep(0.735, 0.78, h)));
    // Few people, and all of them near the water.
    let crowd = smoothstep(0.520, 0.508, h) * smoothstep(0.50, 0.66, fbm(q * 13.0, 4)) * (1.0 - cold);
    let town = lamps(q * 110.0, crowd * 0.5) * 3.2 + crowd * crowd * 0.10;
    return Ground(c, h, 0.0, vec3(1.0, 0.62, 0.26) * town * 0.8);
}

// Leaves that live on red light are not green.
fn orchid(p: vec3<f32>, h: f32) -> Ground {
    let q = p + globe.seed.xyz;
    let cold = smoothstep(0.80, 0.94, abs(p.y) + (noise(q * 8.0) - 0.5) * 0.14);
    if h <= 0.491 {
        let shelf = smoothstep(0.38, 0.49, fbm(q * 1.9 + fbm(q * 1.6, 4) * 1.1, 5) + 0.01);
        let sea = mix(vec3(0.010, 0.010, 0.040), vec3(0.055, 0.050, 0.140), shelf * shelf);
        return Ground(mix(sea, vec3(0.66, 0.62, 0.72), cold), h, 1.0 - cold, vec3(0.0));
    }
    let wet = fbm(q * 3.8 + 11.0, 5);
    var c = mix(vec3(0.300, 0.150, 0.130), vec3(0.200, 0.030, 0.110), smoothstep(0.40, 0.56, wet));
    c = mix(c, vec3(0.085, 0.022, 0.100), smoothstep(0.54, 0.64, wet) * 0.8);
    c *= 0.72 + 0.56 * noise(q * 33.0);
    c = mix(c, vec3(0.330, 0.250, 0.240), smoothstep(0.60, 0.72, h));
    c = mix(c, vec3(0.74, 0.70, 0.78), max(cold, smoothstep(0.72, 0.78, h)));
    let crowd = smoothstep(0.56, 0.50, h) * smoothstep(0.50, 0.68, fbm(q * 9.0, 4)) * (1.0 - cold);
    return Ground(c, h, 0.0, vec3(1.0, 0.70, 0.42) * (lamps(q * 100.0, crowd * 0.5) * 3.0 + crowd * crowd * 0.10) * 0.8);
}

// Salt, sulphur and soot, laid down by volcanoes that never stop.
fn sulphur(p: vec3<f32>, h: f32) -> Ground {
    let q = p + globe.seed.xyz;
    let v = vents(p);
    let patches = fbm(q * 2.6 + fbm(q * 4.0, 4) * 1.2, 6);
    var c = mix(vec3(0.40, 0.255, 0.060), vec3(0.60, 0.485, 0.150), smoothstep(0.36, 0.50, patches));
    c = mix(c, vec3(0.70, 0.66, 0.50), smoothstep(0.54, 0.64, patches));
    c = mix(c, vec3(0.205, 0.210, 0.080), smoothstep(0.60, 0.74, fbm(q * 3.1 - 7.0, 5)) * 0.8);
    // The poles are darker and redder.
    c = mix(c, vec3(0.270, 0.125, 0.050), smoothstep(0.55, 0.92, abs(p.y) + (patches - 0.5) * 0.5) * 0.85);
    c = mix(c, vec3(0.44, 0.115, 0.035), v.y * 0.75);
    c = mix(c, vec3(0.020, 0.015, 0.013), v.x);
    // Old flows run out from the craters.
    c = mix(c, c * 0.35, smoothstep(0.74, 0.90, ridged(q * 5.0 + patches * 2.0, 5) * 1.2) * 0.6);
    return Ground(c, h, 0.0, vec3(4.5, 0.75, 0.09) * v.z * (0.6 + 0.4 * noise(q * 30.0 + globe.light.w * 0.2)));
}

// No air, no weather: whatever hit it can still be seen.
fn basin(p: vec3<f32>, h: f32) -> Ground {
    let q = p + globe.seed.xyz;
    let hue = fract(globe.seed.x * 0.137);
    var high = mix(vec3(0.33, 0.30, 0.27), vec3(0.42, 0.215, 0.115), smoothstep(0.45, 0.60, hue));
    var low = mix(vec3(0.115, 0.108, 0.108), vec3(0.150, 0.066, 0.040), smoothstep(0.45, 0.60, hue));
    let sea = smoothstep(0.53, 0.43, fbm(q * 1.6, 4) + (fbm(q * 7.0, 4) - 0.5) * 0.16);
    var c = mix(high, low, sea) * (0.72 + 0.56 * fbm(q * 14.0, 5));
    let old = bowls(q * 3.2, 1.0);
    let young = bowls(q * 9.0, 7.0);
    c = mix(c, vec3(0.60, 0.565, 0.52), clamp(old.y * 0.75 + young.y * 0.45, 0.0, 1.0) * (0.55 + 0.45 * noise(q * 60.0)));
    c *= 1.0 + clamp(old.x * 0.35 + young.x * 0.25, -0.35, 0.25);
    return Ground(c, h, 0.0, vec3(0.0));
}

// Ovals in a row along one latitude, some of them missing: how much, how close to the rim.
fn ovals(lat: f32, lon: f32, at: f32, n: f32, wide: f32, salt: f32) -> vec2<f32> {
    let u = lon / 6.2831853 * n + salt;
    let cell = floor(u);
    let id = hash3(vec3(cell - n * floor(cell / n), salt, 4.0));
    if id < 0.38 { return vec2(0.0); }
    let size = 0.55 + 0.45 * hash3(vec3(cell, salt, 8.0));
    let v = vec2((fract(u) - 0.5 - (id - 0.7) * 0.3) * 6.2831853 / n * sqrt(max(1.0 - at * at, 0.05)), (lat - at) * 1.5);
    let d = length(v) / (wide * size);
    return vec2(smoothstep(1.0, 0.72, d), smoothstep(0.55, 0.9, d) * smoothstep(1.35, 0.95, d));
}

// Belts torn at the edges, storms in rows, and one that has been there for ever.
fn giant(p: vec3<f32>) -> Ground {
    let hue = fract(globe.seed.x * 0.137) * 5.0;
    var deep = array<vec3<f32>, 5>(vec3(0.230, 0.115, 0.075), vec3(0.070, 0.135, 0.250), vec3(0.330, 0.085, 0.022), vec3(0.075, 0.205, 0.300), vec3(0.200, 0.140, 0.270));
    var pale = array<vec3<f32>, 5>(vec3(0.620, 0.500, 0.360), vec3(0.600, 0.620, 0.600), vec3(0.660, 0.330, 0.105), vec3(0.420, 0.590, 0.640), vec3(0.580, 0.500, 0.600));
    var spice = array<vec3<f32>, 5>(vec3(0.460, 0.170, 0.075), vec3(0.480, 0.290, 0.130), vec3(0.740, 0.610, 0.420), vec3(0.700, 0.760, 0.760), vec3(0.640, 0.540, 0.400));
    var pole = array<vec3<f32>, 5>(vec3(0.180, 0.150, 0.140), vec3(0.060, 0.110, 0.210), vec3(0.200, 0.055, 0.030), vec3(0.045, 0.130, 0.260), vec3(0.075, 0.130, 0.310));
    let k = min(i32(hue), 4);
    let t = globe.light.w * 0.0015;

    // The great storm winds up whatever comes near.
    let eye = normalize(vec3(sin(globe.seed.x), -0.34, cos(globe.seed.x)));
    let off = (p - eye) * vec3(1.0, 1.9, 1.0);
    let near = length(off);
    let wind = 3.2 * exp(-near * near * 26.0);
    let east = normalize(cross(vec3(0.0, 1.0, 0.0), eye));
    let north = cross(eye, east);
    let u = dot(p - eye, east);
    let v = dot(p - eye, north);
    let turned = p + (east * (u * cos(wind) - v * sin(wind) - u) + north * (u * sin(wind) + v * cos(wind) - v));

    let q = turned + globe.seed.xyz;
    let slow = fbm(q * vec3(2.6, 9.0, 2.6) + vec3(t, 0.0, -t), 5) - 0.48;
    let quick = fbm(q * vec3(8.0, 26.0, 8.0) + slow * 5.0 + vec3(-t * 3.0, 0.0, t * 3.0), 5) - 0.48;
    let lat = turned.y + slow * 0.075 + quick * 0.028;
    let broad = noise(vec3(lat * 9.0, globe.seed.y, 0.0));
    let band = broad * 0.62 + noise(vec3(lat * 31.0, globe.seed.z, 2.0)) * 0.38;
    var c = mix(deep[k], pale[k], smoothstep(0.24, 0.74, band + quick * 0.25));
    c = mix(c, spice[k], smoothstep(0.60, 0.82, noise(vec3(lat * 14.0, globe.seed.x, 5.0)) + slow * 0.4) * 0.75);
    // Thin bright threads where two belts rub against each other.
    c = mix(c, pale[k] * 1.12, pow(ridged(q * vec3(5.0, 34.0, 5.0) + slow * 4.0, 4), 5.0) * 0.55);

    let lon = atan2(p.z, p.x) + t * 0.6;
    for (var i = 0; i < 3; i++) {
        let s = f32(i);
        let at = (hash3(vec3(globe.seed.y, s, 1.0)) - 0.5) * 1.35;
        let o = ovals(p.y + slow * 0.03, lon, at, 9.0 + floor(hash3(vec3(globe.seed.z, s, 2.0)) * 14.0), 0.045 + 0.035 * hash3(vec3(globe.seed.x, s, 3.0)), s * 3.7);
        c = mix(c, deep[k] * 0.8, o.y * 0.6);
        c = mix(c, mix(pale[k], spice[k], 0.25) * (1.05 + quick * 0.8), o.x * 0.9);
    }
    let storm = smoothstep(0.235, 0.10, near);
    let collar = smoothstep(0.17, 0.24, near) * smoothstep(0.33, 0.25, near);
    c = mix(c, pale[k] * 1.1, collar * 0.6);
    c = mix(c, mix(spice[k], deep[k] * 1.5, 0.35 + 0.5 * smoothstep(-0.08, 0.10, quick)), storm * 0.9);
    c = mix(c, pole[k] * (0.85 + quick * 1.2), smoothstep(0.66, 0.95, abs(p.y) + slow * 0.12) * 0.85);
    return Ground(c, 0.0, 0.0, vec3(0.0));
}

fn ground(p: vec3<f32>, kind: i32) -> Ground {
    let q = p + globe.seed.xyz;
    let h = height_at(p, kind);
    switch kind {
        case WORLD_TEMPERATE: { return temperate(p, h); }
        case WORLD_DESERT: {
            // Red or sand-coloured, with frost at the poles and dust in the lowlands.
            let hue = fract(globe.seed.x * 0.137);
            let band = noise(vec3(0.0, h * 26.0, 0.0) + q * 1.5);
            var c = mix(mix(vec3(0.36, 0.125, 0.050), vec3(0.50, 0.245, 0.115), band), mix(vec3(0.36, 0.200, 0.095), vec3(0.54, 0.375, 0.205), band), hue);
            c = mix(c, vec3(0.135, 0.062, 0.045), smoothstep(0.55, 0.35, h));
            c = mix(c, mix(vec3(0.56, 0.270, 0.125), vec3(0.60, 0.455, 0.270), hue), smoothstep(0.50, 0.68, fbm(q * vec3(2.0, 3.4, 2.0) + 9.0, 5)) * 0.65);
            let frost = smoothstep(0.86, 0.93, abs(p.y) + (fbm(q * 6.0, 4) - 0.5) * 0.22);
            return Ground(mix(c, vec3(0.66, 0.65, 0.64), frost), h, 0.0, vec3(0.0));
        }
        case WORLD_ICE: {
            let crack = smoothstep(0.70, 0.92, ridged(q * 3.2, 5) * 1.25);
            var c = mix(vec3(0.60, 0.68, 0.74), vec3(0.14, 0.27, 0.36), crack * 0.8);
            c = mix(c, vec3(0.40, 0.33, 0.29), smoothstep(0.55, 0.75, noise(q * 5.0)) * 0.35);
            // Long lines where the crust has split and healed, stained by what came up.
            let line = pow(ridged(q * vec3(1.6, 3.4, 1.9) + fbm(q * 2.0, 3) * 0.8, 3), 14.0) * 9.0;
            return Ground(mix(c, vec3(0.30, 0.150, 0.095), min(line, 1.0) * 0.7), h, 0.25, vec3(0.0));
        }
        case WORLD_EMBER: {
            let seam = smoothstep(0.34, 0.20, h);
            // Finer cracks between the plates, brightest near the open seams.
            let crack = pow(ridged(q * 7.0 + fbm(q * 5.0, 3), 4), 9.0) * 3.0 * smoothstep(0.62, 0.32, h);
            let pulse = 0.7 + 0.3 * noise(q * 6.0 + globe.light.w * 0.05);
            let c = mix(vec3(0.030, 0.026, 0.026), vec3(0.085, 0.060, 0.050), smoothstep(0.3, 0.7, h));
            return Ground(c, h, 0.0, vec3(5.5, 0.85, 0.10) * (seam * seam + min(crack, 1.0) * 0.45) * pulse);
        }
        case WORLD_JUNGLE: { return jungle(p, h); }
        case WORLD_SULPHUR: { return sulphur(p, h); }
        case WORLD_BASIN: { return basin(p, h); }
        case WORLD_ORCHID: { return orchid(p, h); }
        default: { return giant(p); }
    }
}

// Air turns around a low and takes the clouds with it.
fn cyclones(p: vec3<f32>) -> vec3<f32> {
    var out = p;
    for (var i = 0; i < 4; i++) {
        let s = f32(i);
        let turn = 6.2831853 * hash3(vec3(globe.seed.x, s, 1.0));
        let high = (0.28 + 0.38 * hash3(vec3(globe.seed.y, s, 2.0))) * select(-1.0, 1.0, i % 2 == 0);
        let eye = vec3(cos(turn) * sqrt(1.0 - high * high), high, sin(turn) * sqrt(1.0 - high * high));
        let d = distance(p, eye);
        let a = 4.2 * exp(-d * d * (30.0 + 50.0 * hash3(vec3(globe.seed.z, s, 3.0)))) * sign(high);
        // Rodrigues' turn around the eye.
        out = out * cos(a) + cross(eye, out) * sin(a) + eye * dot(eye, out) * (1.0 - cos(a));
    }
    return out;
}

fn clouds(p: vec3<f32>) -> f32 {
    let t = globe.light.w * 0.0011;
    let q = cyclones(p) * vec3(1.0, 1.35, 1.0) + globe.seed.zxy + vec3(t, 0.0, t * 0.6);
    let warp = vec3(fbm(q * 1.8, 4), fbm(q * 1.8 + 7.0, 4), fbm(q * 1.8 - 5.0, 4)) - 0.47;
    let bank = fbm(q * 2.6 + warp * 2.2, 8);
    let wisp = ridged(q * 9.0 + warp * 5.0, 5);
    return smoothstep(0.47, 0.70, bank + (wisp - 0.45) * 0.20);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let kind = i32(globe.seed.w);
    let up = normalize(in.world_position.xyz - globe.body.xyz);
    let sun = globe.sun.xyz;
    let to_eye = normalize(view.world_position.xyz - in.world_position.xyz);

    // The world turns slowly under a fixed star.
    let a = globe.light.w * 0.0009;
    let spin = mat3x3<f32>(cos(a), 0.0, -sin(a), 0.0, 1.0, 0.0, sin(a), 0.0, cos(a));
    let p = spin * up;

    let facing = dot(up, sun);
    let g = ground(p, kind);
    var n = up;
    // Nobody sees relief where the star does not reach, and it takes two more looks at the height field.
    if kind != WORLD_GIANT && facing > -0.10 {
        // Relief from the slope of the height field, sampled finer the closer you are.
        let e = clamp(distance(view.world_position.xyz, in.world_position.xyz) / globe.body.w * 0.0016, 0.0009, 0.006);
        let tx = normalize(cross(p, vec3(0.13, 0.98, 0.15)));
        let ty = cross(p, tx);
        let slope = vec2(height_at(normalize(p + tx * e), kind), height_at(normalize(p + ty * e), kind)) - g.height;
        n = normalize(transpose(spin) * normalize(p - (tx * slope.x + ty * slope.y) / e * 0.075));
    }

    let day = smoothstep(-0.10, 0.12, facing);
    var shade = max(dot(n, sun), 0.0) * smoothstep(-0.02, 0.08, facing);

    // Shadow of the ring on the surface.
    if globe.ring.w > 0.0 {
        let drop = dot(up, globe.ring.xyz);
        let rise = dot(sun, globe.ring.xyz);
        let t = -drop / select(rise, 0.0001, abs(rise) < 0.0001);
        if t > 0.0 {
            shade *= 1.0 - 0.85 * ring_density(length(up + sun * t), globe.ring.w, globe.seed.x);
        }
    }

    var albedo = g.albedo;
    var gloss = g.gloss;
    var cover = 0.0;
    if kind == WORLD_TEMPERATE || kind == WORLD_JUNGLE || kind == WORLD_ORCHID {
        cover = clouds(p);
        // Clouds cast a soft shadow, offset towards the star.
        if shade > 0.0 && cover < 1.0 {
            shade *= 1.0 - 0.55 * clouds(normalize(p + spin * sun * 0.011)) * (1.0 - cover);
        }
        albedo = mix(albedo, select(vec3(0.80), vec3(0.76, 0.66, 0.82), kind == WORLD_ORCHID), cover);
        gloss *= 1.0 - cover;
        shade = mix(shade, max(facing, 0.0), cover * 0.7);
    }

    // Light reddens near the terminator.
    let dusk = mix(vec3(1.0, 0.42, 0.18), vec3(1.0), smoothstep(0.0, 0.32, facing));
    let light = globe.light.rgb * globe.sun.w * mix(vec3(1.0), dusk, min(globe.air.w * 3.0, 1.0));
    var c = albedo * light * shade;

    // The star glinting off open water.
    let half_way = normalize(sun + to_eye);
    let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(to_eye, up), 0.0), 5.0);
    c += light * gloss * fresnel * pow(max(dot(n, half_way), 0.0), 260.0) * 22.0 * day;

    let night = 1.0 - day;
    let glow = select(1.0, night * (1.0 - cover * 0.9), kind == WORLD_TEMPERATE || kind == WORLD_JUNGLE || kind == WORLD_ORCHID);
    c += g.glow * glow;
    c += albedo * vec3(0.0009, 0.0011, 0.0016);
    return vec4(c, 1.0);
}
