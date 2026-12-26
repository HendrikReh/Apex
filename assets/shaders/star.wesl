import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::common::{fbm, ridged};

struct Star {
    // Colour, seed.
    light: vec4<f32>,
    // 0 draws the surface, 1 the corona on a quad facing the camera.
    part: vec4<f32>,
};
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> star: Star;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    if star.part.x < 0.5 {
        let n = normalize(in.world_normal);
        let facing = max(dot(n, normalize(view.world_position.xyz - in.world_position.xyz)), 0.0);
        let q = n * 7.0 + star.light.w;
        let boil = fbm(q * 2.2 + fbm(q + t * 0.03, 3) * 2.0 - t * 0.02, 5);
        let spots = smoothstep(0.60, 0.76, fbm(n * 2.6 + star.light.w * 3.0, 4));
        let limb = 0.35 + 0.65 * pow(facing, 0.55);
        let heat = (0.55 + boil * 1.1) * (1.0 - spots * 0.75) * limb;
        return vec4(star.light.rgb * star.light.rgb * heat * 60.0, 1.0);
    }
    let p = (in.uv - 0.5) * 2.0;
    let r = length(p);
    let edge = star.part.y;
    if r > 1.0 || r < edge * 0.9 {
        discard;
    }
    let a = atan2(p.y, p.x);
    let rays = ridged(vec3(cos(a) * 2.6, sin(a) * 2.6, star.light.w + t * 0.015 - r * 0.7), 4);
    let fall = pow(edge / max(r, edge), 2.6) * smoothstep(1.0, 0.35, r);
    return vec4(star.light.rgb * fall * (0.35 + rays * 1.1) * 3.4, 0.0);
}
