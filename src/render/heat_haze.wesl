// Heat haze: offsets the screen UV with scrolling value noise, but only for
// pixels whose depth lies clearly behind the gameplay plane. A shifted sample
// that would land on something in (or in front of) the plane is rejected, so
// bullets and ships never smear into the shimmering background.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;
@if(MULTISAMPLED) {
@group(0) @binding(2) var depth_texture: texture_multisampled_2d<f32>;
}
@else {
@group(0) @binding(2) var depth_texture: texture_2d<f32>;
}

struct HeatHaze {
    strength: f32,
    behind_depth: f32,
    time: f32,
    _padding: f32,
}
@group(0) @binding(3) var<uniform> settings: HeatHaze;

fn depth_at(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth_texture));
    let coords = vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - vec2<f32>(1.0)));
    return textureLoad(depth_texture, coords, 0).x;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let base = textureSample(screen_texture, screen_sampler, uv);
    // Reverse-Z: a smaller depth is farther away.
    if settings.strength <= 0.0 || depth_at(uv) >= settings.behind_depth {
        return base;
    }

    // Hot air rises: the noise field scrolls upwards (towards uv.y = 0).
    let p = uv * vec2<f32>(48.0, 27.0);
    let t = settings.time;
    let n = vec2<f32>(
        value_noise(p + vec2<f32>(0.0, t * 1.6)),
        value_noise(p * 1.3 + vec2<f32>(17.3, t * 2.1)),
    ) * 2.0 - vec2<f32>(1.0);
    let shifted = uv + n * settings.strength;

    if depth_at(shifted) >= settings.behind_depth {
        return base;
    }
    return textureSample(screen_texture, screen_sampler, shifted);
}
