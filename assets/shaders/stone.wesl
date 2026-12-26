// Craters, cracks and dust for the drifting rocks, worked out in each rock's own space.

import bevy_pbr::render::forward_io::{FragmentOutput, VertexOutput};
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing};
import super::common::{fbm, hash3, noise, ridged};

// Radius in metres if the mesh is not a unit ball, 1 for ice, kind (0 rock, 1 metal, 2 full of holes, 3 split ice), unused.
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

// Holes without a lip, of many sizes, as gas leaves them.
fn holes(p: vec3<f32>, salt: f32) -> f32 {
    // Middles keep a quarter away from the edge of their cell, so the eight nearest cells are enough.
    let base = floor(p - 0.5);
    var h = 0.0;
    for (var i = 0; i < 8; i++) {
        let cell = base + vec3(f32(i & 1), f32((i >> 1) & 1), f32(i >> 2));
        let at = cell + 0.25 + 0.5 * vec3(hash3(cell + salt), hash3(cell + salt + 31.0), hash3(cell + salt + 57.0));
        let size = 0.16 + 0.42 * hash3(cell + salt + 83.0);
        h = min(h, -size * smoothstep(1.0, 0.55, length(p - at) / size));
    }
    return h;
}

fn relief(p: vec3<f32>, fine: f32) -> f32 {
    let kind = i32(stone.z);
    if kind == 1 {
        // Thumbprints, as metal gets them when it melts and flows.
        return holes(p * 3.4 + fbm(p * 2.0, 3) * 0.8, 3.0) * 0.045 + holes(p * 8.5, 11.0) * 0.016 + (fbm(p * 26.0, 4) - 0.5) * 0.010 * fine;
    }
    if kind == 2 {
        return holes(p * 5.5 + fbm(p * 3.0, 3), 2.0) * 0.060 + holes(p * 14.0, 9.0) * 0.030 + (fbm(p * 9.0, 6) - 0.5) * 0.06 + (fbm(p * 46.0, 3) - 0.5) * 0.012 * fine;
    }
    if kind == 3 {
        return (fbm(p * vec3(3.0, 9.0, 3.0), 5) - 0.5) * 0.030 - pow(ridged(p * 2.4 + 3.0, 4), 5.0) * 0.05 + (fbm(p * 40.0, 3) - 0.5) * 0.004 * fine;
    }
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

    let kind = i32(stone.z);
    if kind == 1 {
        // Bare metal on the ridges, a dark skin in the hollows, and some rust.
        let deep = smoothstep(0.0, -0.022, h);
        let rust = smoothstep(0.50, 0.68, fbm(p * 3.6 + 8.0, 5));
        var m = pbr.material.base_color.rgb * mix(1.25, 0.42, deep) * (0.80 + 0.40 * noise(p * 13.0));
        m = mix(m, vec3(0.115, 0.050, 0.026), rust * 0.65);
        pbr.material.base_color = vec4(m, 1.0);
        pbr.material.metallic *= 1.0 - rust * 0.7;
        pbr.material.perceptual_roughness = clamp(0.34 + 0.26 * deep + 0.36 * rust + 0.16 * (noise(p * 31.0) - 0.5) * fine, 0.2, 1.0);
        pbr.diffuse_occlusion *= mix(1.0, 0.5, deep);
    } else if kind == 2 {
        let deep = smoothstep(-0.008, -0.040, h);
        let pale = pbr.material.base_color.rgb * (0.72 + 0.50 * fbm(p * 7.0, 5) + 0.25 * (noise(p * 40.0) - 0.5) * fine);
        pbr.material.base_color = vec4(mix(pale * 1.15, pale * vec3(0.34, 0.29, 0.26), deep), 1.0);
        pbr.diffuse_occlusion *= mix(1.0, 0.35, deep);
    } else if kind == 3 {
        // Clear in places, frosted in others, and blue where it is split.
        let split = smoothstep(0.55, 0.86, ridged(p * 2.4 + 3.0, 4));
        let frost = smoothstep(0.42, 0.62, fbm(p * 4.2, 6));
        var i = mix(vec3(0.045, 0.125, 0.170), pbr.material.base_color.rgb * vec3(0.95, 0.90, 0.88), 0.18 + 0.82 * frost);
        i = mix(i, vec3(0.020, 0.120, 0.200), split * 0.75);
        // Dirt it froze around.
        i = mix(i, vec3(0.10, 0.075, 0.055), smoothstep(0.60, 0.72, fbm(p * 2.3 - 4.0, 5)) * 0.8);
        pbr.material.base_color = vec4(i, 1.0);
        pbr.material.perceptual_roughness = clamp(0.10 + 0.55 * frost + 0.10 * noise(p * 30.0), 0.08, 1.0);
        // Light gets a little way in and comes out again.
        pbr.material.emissive += vec4(vec3(0.010, 0.050, 0.075) * (1.0 - frost) * 0.6, 0.0);
    } else {
    let vein = smoothstep(0.62, 0.86, ridged(p * 3.1 + 5.0, 5));
    let dust = smoothstep(-0.03, 0.03, h);
    var c = pbr.material.base_color.rgb * (0.62 + 0.76 * noise(p * 17.0) * fine + 0.38 * (1.0 - fine));
    c = mix(c * vec3(0.62, 0.58, 0.56), c * vec3(1.12, 1.06, 0.98), dust);
    c = mix(c, mix(vec3(0.20, 0.095, 0.050), vec3(0.62, 0.80, 0.90), stone.y), vein * 0.55);
    pbr.material.base_color = vec4(c, 1.0);
    pbr.diffuse_occlusion *= mix(0.45, 1.0, smoothstep(-0.05, 0.01, h));
    }
}
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
