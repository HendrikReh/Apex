// Between two stars. The walls are light smeared along the way there.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;
import super::common::{fbm, noise};

// How solid the walls are, white flash, seed, unused.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> tunnel: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let z = in.uv.y;
    let t = globals.time;
    let a = in.uv.x * 6.2831853 + z * 2.4 + 0.25 * sin(t * 1.7 + z * 5.0);
    let d = vec2(cos(a), sin(a));
    // Long threads of light rushing past.
    let fine = pow(noise(vec3(d * 30.0, z * 5.0 + t * 11.0)), 7.0) * 9.0;
    let broad = pow(noise(vec3(d * 9.0 + 5.0, z * 3.0 + t * 6.0)), 4.0) * 2.4;
    let cloud = fbm(vec3(d * 2.1, z * 7.0 + t * 3.2) + tunnel.z, 5);
    let hue = noise(vec3(d * 1.3, z * 2.0 + t * 0.8 + tunnel.z));
    let wall = mix(vec3(0.02, 0.09, 0.16), vec3(0.17, 0.05, 0.22), hue) * smoothstep(0.30, 0.75, cloud) * 1.6;
    let thread = mix(vec3(0.20, 0.85, 0.90), vec3(1.0, 0.62, 0.26), smoothstep(0.52, 0.72, hue));
    // The far end is where all of it comes from.
    let mouth = pow(smoothstep(0.30, 1.0, z), 5.0);
    var c = wall + thread * (fine + broad * 0.35) * (0.35 + 1.3 * z);
    c = mix(c, vec3(2.6, 3.0, 3.3), mouth) + vec3(1.0, 1.05, 1.1) * tunnel.y * 5.0;
    let k = clamp(tunnel.x * (0.75 + 0.5 * z), 0.0, 1.0);
    return vec4(c * k, k);
}
