import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::common::{Globe, fbm, hash3, noise, ridged, ring_density};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> globe: Globe;

struct Ground {
    albedo: vec3<f32>,
    height: f32,
    gloss: f32,
    glow: vec3<f32>,
};

fn height_at(p: vec3<f32>, kind: i32) -> f32 {
    let q = p + globe.seed.xyz;
    switch kind {
        case 0: {
            let land = fbm(q * 1.7 + fbm(q * 2.3, 3) * 0.7, 7);
            return max(land + ridged(q * 5.0, 4) * 0.10 - 0.05, 0.505);
        }
        case 1: { return fbm(q * 2.0, 5) + ridged(q * vec3(3.0, 7.0, 3.0), 5) * 0.22; }
        case 2: { return fbm(q * 2.4, 5) * 0.6 - ridged(q * 3.2, 5) * 0.25; }
        case 3: { return ridged(q * 2.6 + fbm(q * 1.4, 3), 6); }
        default: { return 0.0; }
    }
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

fn ground(p: vec3<f32>, kind: i32) -> Ground {
    let q = p + globe.seed.xyz;
    let h = height_at(p, kind);
    switch kind {
        case 0: { return temperate(p, h); }
        case 1: {
            let band = noise(vec3(0.0, h * 26.0, 0.0) + q * 1.5);
            var c = mix(vec3(0.36, 0.165, 0.075), vec3(0.52, 0.33, 0.175), band);
            c = mix(c, vec3(0.16, 0.070, 0.045), smoothstep(0.55, 0.35, h));
            return Ground(c, h, 0.0, vec3(0.0));
        }
        case 2: {
            let crack = smoothstep(0.70, 0.92, ridged(q * 3.2, 5) * 1.25);
            let c = mix(vec3(0.60, 0.68, 0.74), vec3(0.14, 0.27, 0.36), crack * 0.8);
            return Ground(mix(c, vec3(0.40, 0.33, 0.29), smoothstep(0.55, 0.75, noise(q * 5.0)) * 0.35), h, 0.25, vec3(0.0));
        }
        case 3: {
            let seam = smoothstep(0.34, 0.20, h);
            let pulse = 0.7 + 0.3 * noise(q * 6.0 + globe.light.w * 0.05);
            let c = mix(vec3(0.030, 0.026, 0.026), vec3(0.085, 0.060, 0.050), smoothstep(0.3, 0.7, h));
            return Ground(c, h, 0.0, vec3(5.5, 0.85, 0.10) * seam * seam * pulse);
        }
        default: {
            // Bands sheared by turbulence, with one long-lived storm.
            let t = globe.light.w * 0.0015;
            let swirl = fbm(q * vec3(3.0, 9.0, 3.0) + vec3(t, 0.0, -t), 5) - 0.5;
            let lat = p.y + swirl * 0.085;
            let eye = normalize(vec3(sin(globe.seed.x), -0.32, cos(globe.seed.x)));
            let storm = smoothstep(0.20, 0.05, length((p - eye) * vec3(1.0, 2.0, 1.0)));
            let band = noise(vec3(lat * 11.0, globe.seed.y, 0.0)) * 0.65 + noise(vec3(lat * 38.0, globe.seed.z, 2.0)) * 0.35;
            let hue = fract(globe.seed.x * 0.137);
            let deep = mix(vec3(0.23, 0.115, 0.075), vec3(0.075, 0.140, 0.190), hue);
            let pale = mix(vec3(0.62, 0.50, 0.36), vec3(0.46, 0.58, 0.60), hue);
            var c = mix(deep, pale, smoothstep(0.25, 0.75, band));
            c = mix(c, deep * 1.8 + vec3(0.12, 0.02, 0.0), storm * (0.6 + 0.4 * swirl));
            return Ground(c, 0.0, 0.0, vec3(0.0));
        }
    }
}

fn clouds(p: vec3<f32>) -> f32 {
    let t = globe.light.w * 0.0011;
    let q = p * vec3(1.0, 1.35, 1.0) + globe.seed.zxy + vec3(t, 0.0, t * 0.6);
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

    let g = ground(p, kind);
    var n = up;
    if kind != 4 {
        // Relief from the slope of the height field, sampled finer the closer you are.
        let e = clamp(distance(view.world_position.xyz, in.world_position.xyz) / globe.body.w * 0.0016, 0.0009, 0.006);
        let tx = normalize(cross(p, vec3(0.13, 0.98, 0.15)));
        let ty = cross(p, tx);
        let slope = vec2(height_at(normalize(p + tx * e), kind), height_at(normalize(p + ty * e), kind)) - g.height;
        n = normalize(transpose(spin) * normalize(p - (tx * slope.x + ty * slope.y) / e * 0.075));
    }

    let facing = dot(up, sun);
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
    if kind == 0 {
        cover = clouds(p);
        // Clouds cast a soft shadow, offset towards the star.
        let shadowed = clouds(normalize(p + spin * sun * 0.011));
        shade *= 1.0 - 0.55 * shadowed * (1.0 - cover);
        albedo = mix(albedo, vec3(0.80), cover);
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
    let glow = select(1.0, night * (1.0 - cover * 0.9), kind == 0);
    c += g.glow * glow;
    c += albedo * vec3(0.0009, 0.0011, 0.0016);
    return vec4(c, 1.0);
}
