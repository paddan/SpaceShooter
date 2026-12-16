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

// The moon gradually covers the ember sun. Ash and lava have independent
// drift so the eruption stays rooted in the caldera while the plume rises.
fn caldera_sky(pos: vec2<f32>, t: f32, age: f32) -> vec3<f32> {
    let v = view_bindings::view.viewport;
    let q = (pos-v.xy-v.zw*0.5)/v.w * vec2<f32>(1.,-1.);
    let night = smoothstep(90.,192.,age);
    let ash = clouds(q*vec2<f32>(4.,8.) + vec2<f32>(t*0.09,-t*0.03));
    let horizon = exp(-abs(q.y+0.12)*3.9);
    var skycol = mix(vec3<f32>(0.052,0.008,0.106),vec3<f32>(0.012,0.004,0.046),night)
        + vec3<f32>(1.,0.109,0.038)*horizon*(1.12-night*0.8)*(0.47+ash);
    let sun = q-vec2<f32>(-0.28,0.237);
    let r = length(sun);
    let moon = length(sun-vec2<f32>(0.108*(1.-night),0.008));
    let mantle = vec3<f32>(1.,0.41,0.05);
    skycol += mantle*(exp(-r*7.)*1.6+exp(-abs(r-0.145)*65.)*(1.+ash*2.)+2.3*(1.-smoothstep(0.142,0.145,r)));
    skycol = mix(skycol,vec3<f32>(0.024,0.004,0.041),1.-smoothstep(0.125,0.128,moon));
    skycol = mix(skycol,vec3<f32>(0.104,0.018,0.062),smoothstep(0.46,0.77,ash)*0.82);
    let ridge = clouds(vec2<f32>(q.x*6.+t*0.047,5.));
    skycol = mix(skycol,vec3<f32>(0.19,0.022,0.053),1.-smoothstep(-0.002,0.002,q.y+0.37-ridge*0.53));
    let x = q.x-0.41+0.075*sin(age*0.045);
    let peak = 0.146;
    let slope = max(0.,abs(x)-0.055);
    let shape = peak-0.91*slope+0.048*(noise(vec2<f32>(x*33.,4.))-0.52);
    let surge = pow(max(0.,cos(age*0.67)),8.);
    let plume = clouds(vec2<f32>(x*9.,q.y*5.-t*0.59));
    let smoke = exp(-abs(x+0.26*(q.y-peak)+0.085*(plume-0.5))/(0.054+0.46*max(q.y-peak,0.)));
    skycol = mix(skycol,vec3<f32>(0.051,0.008,0.048),smoothstep(0.1,0.6,smoke*plume));
    let fire = vec3<f32>(1.,0.123,0.008);
    let vent = length(vec2<f32>(x, q.y-peak));
    skycol += fire*exp(-vent*12.)*(2.+surge);
    let flame = max(q.y-peak,0.)/(0.12+surge*0.22);
    skycol += mantle*max(0.,1.4-flame)*smoothstep(0.12,0.48,smoke*plume)*2.;
    // Runnels widen towards the lake and brighten in travelling pulses.
    let drop = max(peak-q.y,0.);
    let ray = x/(drop+0.081)+0.069*sin(drop*62.+x*37.);
    let rock = clouds(vec2<f32>(ray*14.,drop*7.));
    let streak = abs(sin(10.*ray+rock*2.4));
    let molten = (1.-smoothstep(0.01,0.14,streak))*smoothstep(0.3,0.57,rock);
    let cone = vec3<f32>(0.019,0.003,0.027)+vec3<f32>(0.105,0.008,0.022)*rock
        + fire*(molten*(0.66+0.4*sin(t*3.-drop*28.))+exp(-vent*12.)*1.3);
    skycol = mix(skycol,cone,1.-smoothstep(-0.002,0.002,q.y-shape));
    skycol += mantle*exp(-abs(q.y-shape)*240.)*exp(-abs(x)*16.)*3.;
    for(var i=0;i<14;i++){
        let seed = hash(vec2<f32>(f32(i),2.));
        let a = fract(t*0.52 + seed*6.);
        let bomb = vec2<f32>(x, q.y-peak)-vec2<f32>((seed-0.5)*a*0.81,a*(1.-a)*(0.56+seed*0.78+0.44*surge));
        skycol += mantle*exp(-length(bomb*vec2<f32>(1.,0.58))*380.)*2.;
    }
    // Glass Rain: thin, wind-driven trails behind the playable plane.
    let rain = smoothstep(56.,66.,age)*(1.-smoothstep(113.,124.,age));
    if rain > 0. {
        let field = vec2<f32>((q.x-q.y*0.41)*65.,q.y*2.7+t*1.6);
        let seed = hash(vec2<f32>(floor(field.x),7.));
        let trail = fract(field.y+seed*9.);
        let glint = exp(-abs(fract(field.x)-0.5)*12.) * exp(-trail*17.);
        skycol += rain * vec3<f32>(0.38,0.6,0.98)*glint*step(0.52,seed);
    }
    return skycol + fire*0.36*exp(-abs(q.y+0.24)*12.);
}

// The climb to the moon. The horizon sinks and curves into the planet's
// limb, the atmosphere thins to a glowing rim and the moon grows ahead.
fn orbit_sky(pos: vec2<f32>, t: f32, age: f32) -> vec3<f32> {
    let v = view_bindings::view.viewport;
    let q = (pos-v.xy-v.zw*0.5)/v.w * vec2<f32>(1.,-1.);
    let climb = smoothstep(0.,178.,age);
    let space = smoothstep(0.42,0.82,climb);
    // The planet: a circle whose top sinks and tightens as the ship climbs.
    let radius = mix(14.,1.75,pow(climb,1.25));
    let top = mix(-0.06,-0.36,climb);
    let centre = vec2<f32>(0.12,top-radius);
    let above = length(q-centre)-radius;
    let sun = vec2<f32>(-0.62,mix(0.02,0.19,climb));
    let toward = smoothstep(0.9,-0.4,q.x-sun.x);
    // Sky: dawn air below, deep blue above, thinning to black.
    let air = exp(-max(above,0.)*mix(4.5,26.,climb));
    let dawn = mix(vec3<f32>(0.32,0.42,0.9),vec3<f32>(1.,0.58,0.36),toward*0.7);
    var col = mix(vec3<f32>(0.05,0.1,0.36)*(1.-space)+vec3<f32>(0.002,0.003,0.012),dawn,air*(1.-0.35*space));
    // Stars and a faint band of the galaxy once the air is gone.
    let grid = q*vec2<f32>(160.,160.);
    let seed = hash(floor(grid));
    let twinkle = 0.65+0.35*sin(t*(2.+seed*5.)+seed*40.);
    let star = step(0.982,seed)*(1.-smoothstep(0.03,0.2,length(fract(grid)-0.5)))*twinkle;
    let band = exp(-abs(q.y-0.45*q.x-0.18)*9.)*clouds(q*vec2<f32>(9.,22.)+3.1);
    col += (vec3<f32>(0.75,0.82,1.)*star*1.4+vec3<f32>(0.12,0.08,0.22)*band)*space*step(0.,above);
    // Aurora curtains hang over the limb on the way up.
    let aurora = smoothstep(48.,70.,age)*(1.-smoothstep(132.,160.,age));
    if aurora > 0. {
        let base = top+0.36-0.12*climb+0.05*sin(q.x*5.+t*0.21)+0.03*clouds(vec2<f32>(q.x*7.,t*0.1));
        let rise = q.y-base;
        let rays = 0.45+0.55*pow(clouds(vec2<f32>(q.x*38.+sin(q.x*3.+t*0.4)*2.,t*0.35)),1.6);
        let curtain = smoothstep(-0.07,0.02,rise)*exp(-max(rise,0.)*6.)*rays;
        let hue = mix(vec3<f32>(0.1,1.5,0.55),vec3<f32>(0.85,0.18,1.3),smoothstep(0.03,0.24,rise));
        let fold = 0.6+0.4*sin(q.x*21.+t*0.9+3.*clouds(vec2<f32>(q.x*4.,t*0.2)));
        col += hue*curtain*fold*aurora*1.3;
    }
    // The sun: a glare in the air, a hard white star with a streak in space.
    let s = q-sun;
    let r = length(s);
    col += vec3<f32>(1.,0.86,0.7)*(exp(-r*mix(5.,13.,space))*mix(0.9,0.6,space)
        + (1.-smoothstep(0.018,0.022,r))*3.)
        + vec3<f32>(0.6,0.75,1.)*exp(-abs(s.y)*260.)*exp(-abs(s.x)*9.)*space*0.9;
    // The moon, growing ahead in the last minutes.
    let near = smoothstep(140.,255.,age);
    if near > 0. {
        let m = (q-vec2<f32>(0.5,mix(0.25,0.14,near)))/mix(0.035,0.23,near);
        let d = length(m);
        if d < 1.04 {
            let z = sqrt(max(0.,1.-d*d));
            let lit = clamp(dot(vec3<f32>(m,z),normalize(vec3<f32>(-0.85,0.25,0.45))),0.,1.);
            let maria = clouds(m*2.3+vec2<f32>(5.,1.));
            let cell = m*5.;
            let pit = length(fract(cell)-0.5-0.25*(vec2<f32>(hash(floor(cell)),hash(floor(cell)+3.))-0.5));
            let crater = 1.-0.3*step(0.55,hash(floor(cell)+7.))*(1.-smoothstep(0.16,0.2,pit))
                + 0.18*step(0.55,hash(floor(cell)+7.))*exp(-abs(pit-0.2)*40.);
            let rock = mix(vec3<f32>(0.42,0.43,0.5),vec3<f32>(0.2,0.2,0.27),smoothstep(0.45,0.7,maria))*crater;
            let moon = rock*(lit*1.5+0.035) + vec3<f32>(0.02,0.04,0.09);
            col = mix(col,moon,(1.-smoothstep(0.98,1.02,d))*near) + vec3<f32>(0.3,0.4,0.6)*exp(-abs(d-1.)*30.)*lit*near*0.3;
        }
    }
    // Below the limb: a cloud deck seen from above, then the night side with
    // cities and the caldera still burning.
    if above < 0.02 {
        let depth = max(-above,0.0005);
        let fore = vec2<f32>(q.x*mix(2.2,6.,climb)/(0.12+depth*3.),1./(depth+0.02)*0.18);
        let deck = clouds(fore*vec2<f32>(1.,1.)+vec2<f32>(t*mix(0.9,0.12,climb),0.));
        let cloud = smoothstep(0.42,0.75,deck);
        let day = toward*(0.35+0.65*(1.-climb))+0.08;
        var ground = mix(vec3<f32>(0.01,0.018,0.05),vec3<f32>(0.04,0.06,0.13),day);
        let lot = fore*vec2<f32>(9.,4.);
        let cities = step(0.86,hash(floor(lot)))*(1.-smoothstep(0.08,0.2,length(fract(lot)-0.5)))
            *smoothstep(0.45,0.9,climb)*(1.-cloud);
        ground += vec3<f32>(1.2,0.7,0.3)*cities*0.5;
        let caldera = exp(-length((q-vec2<f32>(0.3,top-0.05-0.06*climb))*vec2<f32>(1.,4.))*mix(30.,18.,climb));
        ground += vec3<f32>(2.2,0.35,0.05)*caldera*(1.-cloud*0.7);
        let tops = mix(vec3<f32>(0.18,0.22,0.42),vec3<f32>(1.05,0.78,0.6),day)*(0.55+0.45*deck);
        col = mix(col,mix(ground,tops,cloud*mix(1.,0.6,climb)),smoothstep(0.02,-0.004,above));
    }
    // A thin rim of atmosphere glows along the limb.
    let rim = exp(-abs(above-0.004)*mix(60.,280.,climb));
    col += mix(vec3<f32>(0.25,0.55,1.3),vec3<f32>(1.6,0.6,0.25),toward*0.8)*rim*mix(0.4,1.6,climb);
    // Out of the ash of the caldera in the first seconds.
    let ash = 1.-smoothstep(0.,3.2,age);
    return mix(col,vec3<f32>(0.18,0.03,0.04)*(0.6+0.8*clouds(q*8.+t)),ash*smoothstep(-0.3,0.4,q.y+ash*0.6-0.2));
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
    if sky.clock.y > 1.5 {
        return vec4<f32>(orbit_sky(in.position.xy,t,sky.clock.z), 1.0);
    }
    if sky.clock.y > 0.5 {
        let v = view_bindings::view.viewport;
        let h = (in.position.y-v.y)/v.w;
        let steam = sky.clock.z*0.51-h+detail*0.13-0.23;
        color = mix(color,caldera_sky(in.position.xy,t,sky.clock.z),smoothstep(-0.14,0.14,steam));
        color += vec3<f32>(0.82,0.48,0.25)*exp(-abs(steam)*13.);
    }
    return vec4<f32>(color, 1.0);
}
