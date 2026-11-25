import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::globals};

struct Sky {
    sun_color: vec4<f32>,
    weather: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;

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

fn clouds(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55
        + noise(p * 2.03 + 5.7) * 0.26
        + noise(p * 4.13 + 9.1) * 0.13
        + noise(p * 8.29 + 3.2) * 0.06;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xy / 470.0;
    let t = globals.time;
    let elevation = sky.weather.x;
    let dust = sky.weather.y;
    let day = smoothstep(9.0, 29.0, elevation);
    let height = smoothstep(0.005, 0.285, p.y);
    let horizon = mix(vec3<f32>(0.96, 0.47, 0.21), vec3<f32>(0.53, 0.68, 0.76), day);
    let zenith = mix(vec3<f32>(0.07, 0.20, 0.40), vec3<f32>(0.045, 0.30, 0.67), day);
    var color = mix(horizon, zenith, height);
    color = mix(color, mix(vec3<f32>(0.75, 0.35, 0.13), vec3<f32>(0.30, 0.20, 0.15), height), dust);

    // The two cloud layers drift at different speeds and stay above the
    // near-horizon dust. The stretched coordinates suggest windswept cirrus.
    let veil = clouds(p * vec2<f32>(9.0, 32.0) + vec2<f32>(-t * 0.075, 9.4));
    let detail = clouds(p * vec2<f32>(15.0, 51.0) + vec2<f32>(-t * 0.15, 4.1));
    let cloud = smoothstep(0.39, 0.69, veil * 0.72 + detail * 0.28);
    let light = mix(vec3<f32>(0.81, 0.38, 0.26), vec3<f32>(0.82, 0.85, 0.89), day);
    let cloud_color = mix(light, vec3<f32>(0.55, 0.30, 0.15), dust);
    color = mix(color, cloud_color, cloud * smoothstep(-0.02, 0.075, p.y) * 0.89);

    let sun_distance = length(p - vec2<f32>(-0.30, elevation * 0.008));
    let halo = exp(-sun_distance * 14.0) * (1.0 - dust * 0.82);
    let disc = (1.0 - smoothstep(0.009, 0.012, sun_distance)) * (1.0 - dust);
    color += sky.sun_color.rgb * (halo * 0.7 + disc * 2.0) * (1.0 - cloud * 0.6);

    let blowing_dust = clouds(p * vec2<f32>(7.0, 31.0) + vec2<f32>(t * 0.35, 11.3));
    color = mix(color, vec3<f32>(0.76, 0.41, 0.21), dust * blowing_dust * 0.58);
    return vec4<f32>(color, 1.0);
}
