import bevy_pbr::render::mesh_view_bindings as view_bindings;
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

// Project an inclined ring plane. Its near arc crosses the lit hemisphere.
fn gas_giant(background: vec3<f32>, p: vec2<f32>, t: f32, day: f32) -> vec3<f32> {
    let q = (p - vec2<f32>(0.174, 0.131)) / 0.104;
    let r = length(q);
    if r > 2.4 {
        return background;
    }
    let east = dot(q, vec2<f32>(0.946, 0.324));
    let north = dot(q, vec2<f32>(-0.324, 0.946));
    let ring = length(vec2<f32>(east, north * 4.9));
    let gap = smoothstep(0.012, 0.033, abs(ring - 1.77));
    let ice = smoothstep(1.29, 1.55, ring) * (1.0 - smoothstep(1.98, 2.26, ring))
        * gap * (0.50 + 0.09 * sin(94.0 * ring) + 0.16 * sin(24.0 * ring));
    let depth = sqrt(max(0.0, 1.0 - r*r));
    let latitude = north + depth * 0.205;
    let bands = latitude + 0.09 * noise(vec2<f32>(east * 3.0 + t * 0.018, latitude * 8.0));
    let cloud = 0.5 + 0.31 * sin(bands * 19.0) + 0.14 * sin(bands * 43.0);
    let light = smoothstep(-0.2, 0.95, -q.x * 0.86 + q.y * 0.45 + depth * 0.22);
    let gas = mix(vec3<f32>(0.24,0.17,0.47), vec3<f32>(0.95,0.63,0.52), cloud);
    let globe = mix(vec3<f32>(0.054,0.038,0.144), gas, light);
    let rim = vec3<f32>(0.34,0.68,0.97) * exp(-abs(r - 1.0) * 29.0) * (0.35 + light);
    let disk = 1.0 - smoothstep(0.99, 1.01, r);
    let visible = 1.0 - disk * step(0.0, north);
    let sky_light = mix(vec3<f32>(0.89,0.49,0.33), vec3<f32>(0.69,0.85,1.0), day);
    return mix(mix(background, globe, disk * 0.83) + rim, sky_light, visible * ice);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xy / 470.0;
    let t = sky.clock.x;
    let elevation = sky.weather.x;
    // The amber dust gives way to a cold layer of luminous vapour.
    let savanna = sky.palette.x;
    let dust = sky.weather.y * (1.0 - 0.8 * savanna);
    let day = smoothstep(9.0, 29.0, elevation);
    let height = smoothstep(-0.048, 0.198, p.y);
    let day_horizon = mix(vec3<f32>(0.42, 0.13, 0.26), vec3<f32>(0.037, 0.21, 0.26), savanna);
    let day_zenith = mix(vec3<f32>(0.039, 0.009, 0.12), vec3<f32>(0.012, 0.017, 0.105), savanna);
    let horizon = mix(mix(vec3<f32>(0.37,0.072,0.13), vec3<f32>(0.17,0.11,0.33), savanna), day_horizon, day);
    let zenith = mix(vec3<f32>(0.042, 0.012, 0.105), day_zenith, day);
    var color = mix(horizon, zenith, height);
    color = mix(color, mix(vec3<f32>(0.75, 0.35, 0.13), vec3<f32>(0.30, 0.20, 0.15), height), dust);

    // The inner moon eclipses the giant as the flight reaches the next ring.
    let orbit = (p - vec2<f32>(-0.155, 0.128)) / 0.113;
    let rim_dist = length(orbit);
    let shadow = smoothstep(0.98, 1.02, length(orbit - vec2<f32>(-0.26,0.18)));
    let moon = mix(vec3<f32>(0.041,0.039,0.144),vec3<f32>(0.27,0.76,0.71),shadow);
    let edge = exp(-abs(rim_dist - 1.0)*44.0);
    let eclipse = mix(color,moon,1.0-smoothstep(0.99,1.01,rim_dist)) + edge*vec3<f32>(0.14,0.54,0.75);
    let bodies = mix(gas_giant(color,p,t,day),eclipse,savanna);
    color = mix(color,bodies,(1.0-dust)*smoothstep(0.012,0.091,p.y));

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
    let light = mix(vec3<f32>(0.81, 0.38, 0.26), vec3<f32>(0.59, 0.55, 0.81), day);
    let cloud_color = mix(light, vec3<f32>(0.55, 0.30, 0.15), dust);
    color = mix(color, cloud_color, cloud * smoothstep(-0.02, 0.075, p.y) * 0.19);

    // A lower, denser layer of cumulus near the horizon that races past
    // faster than the high veil and shades darker underneath.
    let low_a = clouds(p * vec2<f32>(6.0, 14.0) + vec2<f32>(-drift * 0.25, 21.0));
    let low_b = clouds(p * vec2<f32>(5.4, 12.6) + vec2<f32>(-drift * 0.23 + 53.0, 17.0));
    let low = smoothstep(0.5, 0.78, mix(low_a, low_b, morph));
    let low_band = smoothstep(0.0, 0.03, p.y) * (1.0 - smoothstep(0.09, 0.16, p.y));
    let low_lit = mix(light * 0.92, vec3<f32>(0.47, 0.27, 0.14), dust);
    let low_shade = mix(low_lit, low_lit * 0.62, smoothstep(0.55, 0.9, low));
    color = mix(color, low_shade, low * low_band * 0.31);

    let sun_distance = length(p - vec2<f32>(-0.30, elevation * 0.008));
    let halo = exp(-sun_distance * 14.0) * (1.0 - dust * 0.82);
    let disc = (1.0 - smoothstep(0.009, 0.012, sun_distance)) * (1.0 - dust);
    color += sky.sun_color.rgb * (halo * 0.7 + disc * 2.0) * (1.0 - cloud * 0.6);

    let blowing_dust = clouds(p * vec2<f32>(7.0, 31.0) + vec2<f32>(drift * 0.35, 11.3));
    color = mix(color, vec3<f32>(0.76, 0.41, 0.21), dust * blowing_dust * 0.58);
    // Gusts darken a storm sky by up to 45 %.
    color *= 1.0 - 0.45 * dust * wind;
    // Long filaments trace the magnetic field over the outer rings.
    let pole = p.y + 0.065 * sin(p.x*8.0 + drift*0.032) + 0.03 * detail;
    let filaments = pow(max(0.0, sin(pole*128.0 + 1.4*veil)), 6.0);
    let curtain = exp(-abs(pole-0.123)*20.0) * (0.32 + 0.68*detail);
    color += mix(vec3<f32>(0.22,0.045,0.19),vec3<f32>(0.017,0.32,0.28),savanna)
        * curtain * (0.56+0.44*filaments) * (1.0-dust);
    let night = smoothstep(0.0, 16.0, -elevation);
    if night > 0.0 {
        let grid = p * 195.0;
        let seed = hash(floor(grid));
        let stars = step(0.984, seed) * (1.0 - smoothstep(0.015, 0.16, length(fract(grid) - 0.5)));
        let ribbon = p.y - 0.12 - 0.055 * sin(p.x * 11.0 + drift * 0.02) + 0.035 * veil;
        let aurora = exp(-abs(ribbon) * 28.0) * (0.2 + detail);
        let dusk = mix(vec3<f32>(0.062,0.043,0.155), vec3<f32>(0.004,0.006,0.036), height);
        let glow = vec3<f32>(0.01,0.084,0.11) * aurora + vec3<f32>(0.038,0.025,0.069) * low * low_band;
        color = mix(color, dusk + glow + vec3<f32>(0.36,0.46,0.62) * stars * (1.0 - cloud), night);
    }
    if sky.palette.y > 0.5 {
        let front = clouds(p*vec2<f32>(6.0,12.0)+vec2<f32>(t*0.31,1.1));
        let dark = smoothstep(0.25,0.78,front*0.64+detail*0.36+height*0.15);
        let anvil = mix(vec3<f32>(0.18,0.36,0.46),vec3<f32>(0.009,0.013,0.055),dark);
        let flash = pow(max(0.0,cos(t*0.83)),150.0);
        let fork_x = 0.28*sin(floor(t*0.1321+0.5)*7.3) + 0.14*p.y + 0.05*noise(p*84.0);
        let strike = exp(-abs(p.x-fork_x)*630.0);
        color = mix(color,anvil,0.92) + vec3<f32>(0.51,0.72,1.0)*flash*(0.17*front+strike*3.0);
    }
    if sky.palette.z > 0.0 {
        // The surface sweeps above the cockpit. Refraction drives the shafts
        // from the same drifting field as the luminous underside of the waves.
        let line = mix(-0.23,0.42,sky.palette.z) + 0.015*sin(p.x*32.0+t*2.7)+0.011*detail;
        let depth = line-p.y;
        let shaft_x = p.x + 0.32*p.y + 0.012*sin(t*0.52+p.y*8.0);
        let bands = clouds(vec2<f32>(shaft_x*22.0+t*0.24,2.1+t*0.26));
        let caustic = clouds(vec2<f32>(p.x*28.0+t*0.68,depth*120.0+t*0.33));
        let shafts = pow(smoothstep(0.25,0.88,bands),2.0);
        let light = exp(-max(0.0,depth)*5.7)*(1.0-0.7*sky.palette.w);
        let sea = mix(vec3<f32>(0.002,0.014,0.054),vec3<f32>(0.017,0.009,0.061),sky.palette.w)
            + light*vec3<f32>(0.058,0.72,0.81)*(0.58+1.6*shafts+0.21*caustic)
            + vec3<f32>(0.22,0.82,0.9)*exp(-abs(depth)*48.0)*(0.4+caustic);
        // Foreshorten the wave field towards the far edge of the surface.
        let viewport = view_bindings::view.viewport;
        let v = (in.position.y-viewport.y)/viewport.w + 0.012*sin(p.x*24.0+t);
        let height_below = max(0.032,0.24-v);
        let uv = vec2<f32>(p.x*5.2+t*0.24,1.04)/height_below;
        let ripple = noise(uv + vec2<f32>(t*0.6,-t*0.77));
        let wave = clouds(uv*0.51 + vec2<f32>(ripple*1.7,t*0.8));
        let lace = 1.0-smoothstep(0.005,0.068,abs(wave-0.53));
        let sparkle = smoothstep(0.58,0.81,wave)*smoothstep(0.39,0.8,ripple);
        let sheen = (1.0-smoothstep(0.045,0.205,v))*smoothstep(0.82,1.0,sky.palette.z)
            * (1.0-0.68*sky.palette.w);
        let reflection = vec3<f32>(0.018,0.48,0.59)*(wave+0.38*shafts)
            + vec3<f32>(0.43,0.96,1.0)*(lace*0.57+sparkle*2.7);
        color = mix(color,sea+reflection*sheen,smoothstep(-0.012,0.008,depth));
    }
    return vec4<f32>(color, 1.0);
}
