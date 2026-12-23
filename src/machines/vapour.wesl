// Smoke from a stack, drawn on one quad: it leaves the bottom edge, leans
// with the wind, widens and thins out.
import bevy_pbr::render::mesh_view_bindings as view_bindings;
import bevy_pbr::render::forward_io::VertexOutput;

struct Vapour {
    color: vec4<f32>,
    // x: lean at the top. y: speed. z: width at the mouth. w: width at the top.
    shape: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> vapour: Vapour;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(cell), hash(cell + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(cell + vec2<f32>(0.0, 1.0)), hash(cell + vec2<f32>(1.0)), u.x),
        u.y,
    );
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let up = 1.0 - in.uv.y;
    let t = view_bindings::globals.time * vapour.shape.y;
    // Each stack stands somewhere else, which keeps the plumes out of step.
    let own = floor(in.world_position.z * 3.0);
    let lean = vapour.shape.x * up * up;
    let width = mix(vapour.shape.z, vapour.shape.w, pow(up, 0.75));
    let billow = noise(vec2<f32>(in.uv.x * 5.0 + own, up * 6.0 - t * 1.3)) - 0.5;
    let x = (in.uv.x - 0.5 - lean + billow * 0.16 * (0.2 + up)) / width;
    let body = 1.0 - smoothstep(0.35, 1.0, abs(x));
    let curl = noise(vec2<f32>(x * 2.2 + own, up * 7.0 - t * 1.7)) * 0.6
        + noise(vec2<f32>(x * 5.0 - own, up * 15.0 - t * 2.6)) * 0.4;
    let fade = smoothstep(0.0, 0.03, up) * pow(1.0 - up, 1.3);
    let lit = 0.72 + 0.5 * smoothstep(0.6, -0.7, x) * curl;
    return vec4<f32>(vapour.color.rgb * lit, body * smoothstep(0.18, 0.7, curl) * fade * vapour.color.a);
}
