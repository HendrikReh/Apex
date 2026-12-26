import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::common::noise;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> colour: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = in.uv.y;
    let to_eye = normalize(view.world_position.xyz - in.world_position.xyz);
    // Thickest where you look straight through the middle, nothing at the rim.
    let deep = abs(dot(normalize(in.world_normal), to_eye));
    let core = pow(deep, 7.0) * pow(1.0 - t, 1.6);
    let skirt = pow(deep, 2.2) * pow(1.0 - t, 3.2) * 0.35;
    let diamonds = 1.0 + 0.55 * cos(t * 34.0) * exp(-t * 4.5);
    let churn = 0.72 + 0.56 * noise(vec3(in.uv.x * 9.0, t * 7.0 - globals.time * 16.0, globals.time * 3.0));
    let white = mix(colour.rgb, vec3(dot(colour.rgb, vec3(0.45))), core * 0.55);
    return vec4(white * (core * 2.1 + skirt) * diamonds * churn, 0.0);
}
