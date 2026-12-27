// The nebula comes from a cube map, which also lights the ships. Stars are drawn here instead, so they
// stay sharp at any resolution.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import super::common::hash3;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> settings: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var nebula: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var nebula_sampler: sampler;

// One layer of stars: at most one per cell of a grid laid over the sky.
fn layer(dir: vec3<f32>, cells: f32, chance: f32, sharp: f32, salt: f32) -> vec3<f32> {
    let p = dir * cells;
    let base = floor(p);
    // Half a cell's diagonal, and as far as the light of the largest star can be seen.
    let reach = 0.87 + cells * sqrt(22.0 / sharp);
    var sum = vec3(0.0);
    for (var x = -1; x <= 1; x++) { for (var y = -1; y <= 1; y++) { for (var z = -1; z <= 1; z++) {
        let cell = base + vec3(f32(x), f32(y), f32(z));
        // Most cells lie beside the line of sight, and this is quicker to find out than whether they hold a star.
        let beside = cross(cell + 0.5, dir);
        if dot(beside, beside) > reach * reach { continue; }
        let pick = hash3(cell + salt);
        if pick > chance { continue; }
        let at = cell + vec3(hash3(cell + salt + 11.0), hash3(cell + salt + 23.0), hash3(cell + salt + 37.0));
        // Only cells the sky sphere passes through hold stars, so none are doubled along the ray.
        if abs(length(at) - cells) > 0.5 { continue; }
        let gap = length(normalize(at) - dir);
        let size = hash3(cell + salt + 53.0);
        let warm = hash3(cell + salt + 71.0);
        let tint = mix(vec3(1.0, 0.70, 0.48), vec3(0.66, 0.80, 1.0), warm);
        // Few bright, many faint: the bright ones are also a touch larger.
        let power = pow(size, 16.0);
        sum += mix(tint, vec3(1.0), 0.25) * exp(-gap * gap * sharp * mix(1.6, 0.55, power)) * (power * 9.0 + 0.05);
    } } }
    return sum;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position.xyz);
    let gas = textureSampleLevel(nebula, nebula_sampler, dir * vec3(1.0, 1.0, -1.0), 0.0).rgb;
    // Dust in front of the stars dims them.
    let clear = 1.0 / (1.0 + dot(gas, vec3(6.0)));
    let px = view.viewport.w * view.clip_from_view[1][1];
    let sharp = px * px * 0.55;
    let stars = layer(dir, 34.0, 0.32, sharp, settings.x) + layer(dir, 95.0, 0.38, sharp * 1.4, settings.x + 5.0) * (0.35 + dot(gas, vec3(3.0)));
    return vec4(gas * settings.y + stars * mix(0.30, 1.0, clear), 1.0);
}
