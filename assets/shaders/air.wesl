// Single scattering through a thin shell of air, marched in the fragment shader.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::common::{Globe, ring_density, sphere};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> globe: Globe;

const PI: f32 = 3.14159265;
const SHELL: f32 = 1.06;
const STEPS: i32 = 14;
const LIGHT_STEPS: i32 = 5;
// Scale heights in planet radii: gas, then haze.
const FALL: vec2<f32> = vec2(0.0095, 0.0035);

fn density(p: vec3<f32>) -> vec2<f32> {
    return exp(-max(length(p) - 1.0, 0.0) / FALL);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Work in planet radii from the centre, so sizes do not matter.
    let eye = (view.world_position.xyz - globe.body.xyz) / globe.body.w;
    let dir = normalize(in.world_position.xyz - view.world_position.xyz);
    let shell = sphere(eye, dir, vec3(0.0), SHELL);
    if shell.x > shell.y {
        discard;
    }
    let solid = sphere(eye, dir, vec3(0.0), 1.0);
    let near = max(shell.x, 0.0);
    let far = select(shell.y, solid.x, solid.x < solid.y && solid.x > 0.0);

    let gas = globe.air.rgb * globe.air.w / FALL.x;
    let haze = vec3(0.045) * globe.air.w / FALL.y;
    let sun = globe.sun.xyz;
    let step_length = (far - near) / f32(STEPS);
    // A little noise per pixel turns banding into grain that TAA removes.
    let jitter = fract(52.9829189 * fract(dot(in.position.xy, vec2(0.06711056, 0.00583715))));

    var passed = vec2(0.0);
    var from_gas = vec3(0.0);
    var from_haze = vec3(0.0);
    for (var i = 0; i < STEPS; i++) {
        let p = eye + dir * (near + (f32(i) + jitter) * step_length);
        let here = density(p) * step_length;
        passed += here;
        let blocked = sphere(p, sun, vec3(0.0), 0.998);
        if blocked.x < blocked.y && blocked.y > 0.0 {
            continue;
        }
        let reach = sphere(p, sun, vec3(0.0), SHELL).y / f32(LIGHT_STEPS);
        var lit = vec2(0.0);
        for (var j = 0; j < LIGHT_STEPS; j++) {
            lit += density(p + sun * (f32(j) + 0.5) * reach) * reach;
        }
        let through = exp(-(gas * (passed.x + lit.x) + haze * 1.1 * (passed.y + lit.y)));
        from_gas += through * here.x;
        from_haze += through * here.y;
    }

    let mu = dot(dir, sun);
    let g = 0.76;
    let phase_gas = 3.0 / (16.0 * PI) * (1.0 + mu * mu);
    let phase_haze = 3.0 / (8.0 * PI) * ((1.0 - g * g) * (1.0 + mu * mu)) / ((2.0 + g * g) * pow(1.0 + g * g - 2.0 * g * mu, 1.5));
    let c = (from_gas * gas * phase_gas + from_haze * haze * phase_haze) * globe.light.rgb * globe.sun.w * PI;
    let through = exp(-(gas * passed.x + haze * 1.1 * passed.y));
    // Where the ring passes in front, its dust hides the air behind it. Both are see-through and
    // share a middle, so sorting cannot be relied on to get this right.
    var veil = 1.0;
    if globe.ring.w > 0.0 {
        let t = -dot(eye, globe.ring.xyz) / dot(dir, globe.ring.xyz);
        if t > 0.0 && t < near {
            veil = 1.0 - 0.92 * ring_density(length(eye + dir * t), globe.ring.w, globe.seed.x);
        }
    }
    return vec4(c, 1.0 - dot(through, vec3(0.3333))) * veil;
}
