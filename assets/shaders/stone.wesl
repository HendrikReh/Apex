// Craters, cracks and dust for the drifting rocks, worked out in each rock's own space.

import bevy_pbr::render::forward_io::{FragmentOutput, VertexOutput};
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import super::common::{fbm, hash3, noise, ridged};

// Radius in metres if the mesh is not a unit ball, 1 for ice, unused, unused.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> stone: vec4<f32>;

// Bowls with a raised lip, one per cell at most.
fn craters(p: vec3<f32>, salt: f32) -> f32 {
    let base = floor(p);
    var h = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            for (var z = -1; z <= 1; z++) {
                let cell = base + vec3(f32(x), f32(y), f32(z));
                let at = cell + vec3(hash3(cell + salt), hash3(cell + salt + 31.0), hash3(cell + salt + 57.0));
                let size = 0.18 + 0.42 * hash3(cell + salt + 83.0);
                let d = length(p - at) / size;
                h += (smoothstep(1.0, 0.25, d) * -1.0 + smoothstep(0.7, 1.0, d) * smoothstep(1.45, 1.0, d) * 0.45) * size;
            }
        }
    }
    return h;
}

fn relief(p: vec3<f32>, fine: f32) -> f32 {
    return craters(p * 2.3, 1.0) * 0.050 + craters(p * 6.5, 7.0) * 0.020 + (fbm(p * 5.0, 6) - 0.5) * 0.085 + (fbm(p * 34.0, 4) - 0.5) * 0.016 * fine;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
@if(VERTEX_OUTPUT_INSTANCE_INDEX) {
    let m = get_world_from_local(in.instance_index);
    let scale = length(m[0].xyz);
    let turn = mat3x3<f32>(m[0].xyz / scale, m[1].xyz / scale, m[2].xyz / scale);
    let p = transpose(turn) * (in.world_position.xyz - m[3].xyz) / (scale * max(stone.x, 1.0));
    let n = normalize(transpose(turn) * pbr.world_normal);
    // Detail finer than a pixel would only sparkle.
    let px = max(length(fwidth(p)), 1e-5);
    let fine = clamp(0.012 / px, 0.0, 1.0);
    let e = max(px, 0.0035);
    let tx = normalize(cross(n, select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(n.y) > 0.8)));
    let ty = cross(n, tx);
    let h = relief(p, fine);
    let slope = vec2(relief(p + tx * e, fine), relief(p + ty * e, fine)) - h;
    let seen = clamp(0.05 / px, 0.0, 1.0);
    let bent = normalize(n - (tx * slope.x + ty * slope.y) / e * 0.85 * seen);
    pbr.N = normalize(turn * bent);

    let vein = smoothstep(0.62, 0.86, ridged(p * 3.1 + 5.0, 5));
    let dust = smoothstep(-0.03, 0.03, h);
    var c = pbr.material.base_color.rgb * (0.62 + 0.76 * noise(p * 17.0) * fine + 0.38 * (1.0 - fine));
    c = mix(c * vec3(0.62, 0.58, 0.56), c * vec3(1.12, 1.06, 0.98), dust);
    c = mix(c, mix(vec3(0.20, 0.095, 0.050), vec3(0.62, 0.80, 0.90), stone.y), vein * 0.55);
    pbr.material.base_color = vec4(c, 1.0);
    pbr.diffuse_occlusion *= mix(0.45, 1.0, smoothstep(-0.05, 0.01, h));
}
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
