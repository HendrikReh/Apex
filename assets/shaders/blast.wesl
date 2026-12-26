// Fireballs, muzzle-white flashes and shields taking a hit, all on a plain sphere.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::common::{fbm, noise};

struct Blast {
    // Age from 0 to 1, seed, kind (0 fire, 1 flash, 2 shield), brightness.
    params: vec4<f32>,
    // Towards the impact, for shields.
    side: vec4<f32>,
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> blast: Blast;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = blast.params.x;
    let n = normalize(in.world_normal);
    let to_eye = normalize(view.world_position.xyz - in.world_position.xyz);
    let deep = max(dot(n, to_eye), 0.0);

    if blast.params.z > 1.5 {
        // A bubble that is only there where it is being hit.
        let away = acos(clamp(dot(n, blast.side.xyz), -1.0, 1.0));
        let front = away - t * 1.9;
        let ripple = exp(-front * front * 26.0) + 0.5 * exp(-(front + 0.42) * (front + 0.42) * 60.0);
        let core = exp(-away * away * 9.0) * (1.0 - t);
        let grain = 0.55 + 0.9 * noise(n * 23.0 + t * 5.0);
        let near_by = exp(-away * away * 1.5);
        let glow = (ripple * 0.7 * near_by + core * 2.4) * grain * pow(1.0 - t, 1.8) * smoothstep(0.0, 0.45, deep);
        return vec4(mix(vec3(0.10, 0.75, 1.00), vec3(0.75, 1.00, 1.00), core) * glow * blast.params.w, 0.0);
    }
    if blast.params.z > 0.5 {
        let glow = pow(deep, 5.0) * pow(1.0 - t, 3.0);
        return vec4(vec3(1.0, 0.80, 0.52) * glow * blast.params.w, 0.0);
    }
    // Burning gas: it boils, tears open from the rim and goes dark before it is gone.
    let p = n * 1.5 + blast.params.y;
    let warp = vec3(noise(p * 2.0 + t), noise(p * 2.0 + 9.0), noise(p * 2.0 - 7.0)) - 0.5;
    let boil = fbm(p * 1.9 + warp * 1.6 - to_eye * t * 1.2, 6);
    let body = smoothstep(0.0, 0.42, pow(deep, 0.9) * (0.35 + 1.35 * boil) - t * 0.95);
    let cooled = pow(max(1.0 - t * 1.25, 0.0), 1.6);
    let heat = body * cooled * smoothstep(0.28, 0.72, boil + 0.22 * (1.0 - t)) ;
    let fire = vec3(heat * 1.0, pow(heat, 1.9) * 0.62, pow(heat, 3.6) * 0.34) * blast.params.w;
    let soot = body * smoothstep(1.0, 0.55, t) * 0.75;
    return vec4(fire + vec3(0.012, 0.010, 0.009) * soot, soot);
}
