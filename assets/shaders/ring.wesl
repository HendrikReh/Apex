import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::common::{Globe, noise, ring_density, sphere};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> globe: Globe;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = (in.world_position.xyz - globe.body.xyz) / globe.body.w;
    let r = length(p);
    let d = ring_density(r, globe.ring.w, globe.seed.x);
    let sun = globe.sun.xyz;
    // Soft edge to the planet's shadow.
    let along = dot(p, sun);
    let miss = length(p - along * sun);
    let shadow = select(1.0, smoothstep(0.985, 1.02, miss), along < 0.0);
    // Dust shines when you look through it towards the star.
    let to_eye = normalize(view.world_position.xyz - in.world_position.xyz);
    let through = pow(max(dot(-to_eye, sun), 0.0), 6.0) * 1.6;
    let tint = mix(vec3(0.42, 0.34, 0.26), vec3(0.60, 0.57, 0.52), noise(vec3(r * 24.0, globe.seed.y, 0.0)));
    let c = tint * globe.light.rgb * globe.sun.w * (0.42 + through) * (shadow + 0.004);
    return vec4(c, d * 0.92);
}
