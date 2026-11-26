import bevy_pbr::render::forward_io::VertexOutput;

struct Sky {
    sun_color: vec4<f32>,
    weather: vec4<f32>,
    clock: vec4<f32>,
    palette: vec4<f32>,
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
    let t = sky.clock.x;
    let elevation = sky.weather.x;
    // Over the savanna the daytime sky is clearer and bluer and the dust
    // haze thins out; dawn and dusk keep their warm colours.
    let savanna = sky.palette.x;
    let dust = sky.weather.y * (1.0 - 0.8 * savanna);
    let day = smoothstep(9.0, 29.0, elevation);
    let height = smoothstep(0.005, 0.285, p.y);
    let day_horizon = mix(vec3<f32>(0.53, 0.68, 0.76), vec3<f32>(0.604, 0.716, 0.787), savanna);
    let day_zenith = mix(vec3<f32>(0.045, 0.30, 0.67), vec3<f32>(0.084, 0.263, 0.716), savanna);
    let horizon = mix(vec3<f32>(0.96, 0.47, 0.21), day_horizon, day);
    let zenith = mix(vec3<f32>(0.07, 0.20, 0.40), day_zenith, day);
    var color = mix(horizon, zenith, height);
    color = mix(color, mix(vec3<f32>(0.75, 0.35, 0.13), vec3<f32>(0.30, 0.20, 0.15), height), dust);

    // Cloud drift is integrated on the CPU (weather.w) so gusts change the
    // speed without teleporting the clouds. Each layer mixes two noise
    // fields whose weights swap slowly, so clouds build up and dissolve
    // instead of only sliding.
    let drift = sky.weather.w;
    let wind = sky.weather.z;
    let morph = 0.5 + 0.5 * sin(t * 0.05);
    let veil_a = clouds(p * vec2<f32>(9.0, 32.0) + vec2<f32>(-drift * 0.075, 9.4));
    let veil_b = clouds(p * vec2<f32>(8.3, 29.0) + vec2<f32>(-drift * 0.07 + 37.0, 2.6));
    let detail_a = clouds(p * vec2<f32>(15.0, 51.0) + vec2<f32>(-drift * 0.15, 4.1));
    let detail_b = clouds(p * vec2<f32>(13.7, 47.0) + vec2<f32>(-drift * 0.14 + 11.0, 7.7));
    let veil = mix(veil_a, veil_b, morph);
    let detail = mix(detail_a, detail_b, 1.0 - morph);
    let cloud = smoothstep(0.39, 0.69, veil * 0.72 + detail * 0.28);
    let light = mix(vec3<f32>(0.81, 0.38, 0.26), vec3<f32>(0.82, 0.85, 0.89), day);
    let cloud_color = mix(light, vec3<f32>(0.55, 0.30, 0.15), dust);
    color = mix(color, cloud_color, cloud * smoothstep(-0.02, 0.075, p.y) * 0.89);

    // A lower, denser layer of cumulus near the horizon that races past
    // faster than the high veil and shades darker underneath.
    let low_a = clouds(p * vec2<f32>(6.0, 14.0) + vec2<f32>(-drift * 0.25, 21.0));
    let low_b = clouds(p * vec2<f32>(5.4, 12.6) + vec2<f32>(-drift * 0.23 + 53.0, 17.0));
    let low = smoothstep(0.5, 0.78, mix(low_a, low_b, morph));
    let low_band = smoothstep(0.0, 0.03, p.y) * (1.0 - smoothstep(0.09, 0.16, p.y));
    let low_lit = mix(light * 0.92, vec3<f32>(0.47, 0.27, 0.14), dust);
    let low_shade = mix(low_lit, low_lit * 0.62, smoothstep(0.55, 0.9, low));
    color = mix(color, low_shade, low * low_band * 0.8);

    let sun_distance = length(p - vec2<f32>(-0.30, elevation * 0.008));
    let halo = exp(-sun_distance * 14.0) * (1.0 - dust * 0.82);
    let disc = (1.0 - smoothstep(0.009, 0.012, sun_distance)) * (1.0 - dust);
    color += sky.sun_color.rgb * (halo * 0.7 + disc * 2.0) * (1.0 - cloud * 0.6);

    let blowing_dust = clouds(p * vec2<f32>(7.0, 31.0) + vec2<f32>(drift * 0.35, 11.3));
    color = mix(color, vec3<f32>(0.76, 0.41, 0.21), dust * blowing_dust * 0.58);
    // Gusts darken a storm sky by up to 45 %.
    color *= 1.0 - 0.45 * dust * wind;
    return vec4<f32>(color, 1.0);
}
