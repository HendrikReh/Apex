// Seams, plates, grime and uneven sheen for every hull, worked out in the ship's own space. No textures.

import bevy_pbr::render::forward_io::{FragmentOutput, VertexOutput};
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import super::common::{fbm, hash3, noise};

// Plate size in metres, wear, seed, unused.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> hull: vec4<f32>;

struct Plate { id: f32, seam: f32, edge: f32 };

// Rows of plates with uneven lengths, like brickwork laid by a shipyard.
fn plate(uv: vec2<f32>, salt: f32) -> Plate {
    let row = floor(uv.y);
    let long = 1.3 + 1.9 * hash3(vec3(row, salt, 3.0));
    let x = uv.x / long + hash3(vec3(row, salt, 9.0)) * 7.0;
    let cell = vec3(floor(x), row, salt);
    let f = vec2(fract(x) * long, fract(uv.y));
    let gap = min(min(f.x, long - f.x), min(f.y, 1.0 - f.y));
    let px = max(fwidth(uv.x), fwidth(uv.y));
    let width = 0.010;
    // Fade seams out before they get thinner than a pixel, or they would crawl.
    let seen = clamp(width * 2.5 / max(px, 1e-5), 0.0, 1.0);
    return Plate(hash3(cell), (1.0 - smoothstep(width, width + px * 1.2, gap)) * seen, (1.0 - smoothstep(0.0, 0.10, gap)) * seen);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
@if(VERTEX_OUTPUT_INSTANCE_INDEX) {
    let m = get_world_from_local(in.instance_index);
    let scale = length(m[0].xyz);
    let turn = mat3x3<f32>(m[0].xyz / scale, m[1].xyz / scale, m[2].xyz / scale);
    let p = transpose(turn) * (in.world_position.xyz - m[3].xyz) / scale;
    let n = transpose(turn) * pbr.world_normal;
    let q = p / hull.x;
    let a = abs(n);

    var s: Plate;
    if a.y >= a.x && a.y >= a.z { s = plate(q.zx, 1.0 + sign(n.y) + hull.z); }
    else if a.x >= a.z { s = plate(q.zy, 5.0 + sign(n.x) + hull.z); }
    else { s = plate(q.xy, 9.0 + sign(n.z) + hull.z); }

    // Soot is dragged backwards along the hull.
    let streak = fbm(vec3(q.x * 2.6, q.y * 2.6, q.z * 0.35) + hull.z, 4);
    let blotch = fbm(q * 0.9 + 17.0, 4);
    let grime = smoothstep(0.42, 0.78, streak * 0.6 + blotch * 0.55) * hull.y;
    let scuff = smoothstep(0.62, 0.80, noise(q * 14.0) * 0.55 + noise(q * 41.0) * 0.45) * s.edge * hull.y;

    var c = pbr.material.base_color.rgb;
    c *= 0.86 + 0.22 * s.id;
    c = mix(c, c * vec3(0.44, 0.38, 0.33), grime * 0.75);
    c = mix(c, vec3(0.46, 0.44, 0.41), scuff * 0.55);
    c *= 1.0 - 0.55 * s.seam;
    pbr.material.base_color = vec4(c, pbr.material.base_color.a);
    pbr.material.metallic = mix(pbr.material.metallic, 0.9, scuff * 0.6);
    pbr.material.perceptual_roughness = clamp(pbr.material.perceptual_roughness + (s.id - 0.5) * 0.20 + grime * 0.28 - scuff * 0.12, 0.08, 1.0);
    pbr.diffuse_occlusion *= 1.0 - 0.6 * s.seam;
}
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
