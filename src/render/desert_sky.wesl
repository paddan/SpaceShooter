import bevy_pbr::render::mesh_view_bindings as view_bindings;
import bevy_pbr::render::forward_io::VertexOutput;

struct Sky {
    sun_color: vec4<f32>,
    weather: vec4<f32>,
    clock: vec4<f32>,
    palette: vec4<f32>,
    machine: vec4<f32>,
    tones: array<vec4<f32>, 4>,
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

// The machine planet: the level's own air, and the orbital ring the AI built
// around the world, with its lights still on. `tones` are the horizon, the
// middle, the zenith and the sun's glow; see `machines::climate`.
fn machine_sky(p: vec2<f32>, t: f32, dust: f32) -> vec3<f32> {
    let drift = sky.weather.w;
    let up = clamp((p.y + 0.055) / 0.31, 0.0, 1.0);
    let low = sky.tones[0];
    let mid = sky.tones[1];
    let top = sky.tones[2];
    let glow = sky.tones[3];
    var col = mix(mix(low.rgb, mid.rgb, smoothstep(0.0, 0.42, up)), top.rgb, smoothstep(0.3, 1.0, up));

    let grid = p * 195.0;
    let seed = hash(floor(grid));
    let star = step(0.982, seed) * (1.0 - smoothstep(0.015, 0.16, length(fract(grid) - 0.5)));
    col += vec3<f32>(0.34, 0.42, 0.50) * star * top.w * smoothstep(0.02, 0.22, p.y);

    let sun = p - vec2<f32>(-0.30, sky.weather.x * 0.008);
    let far = length(sun);
    col += glow.rgb * (exp(-far * 7.0) * 0.6 + exp(-far * 30.0) * 1.2);

    // The giant, drained of colour by the haze in front of it.
    if mid.w > 0.0 {
        let giant = gas_giant(col, p, t, 1.0);
        let grey = dot(giant, vec3<f32>(0.3, 0.55, 0.15));
        let clear = smoothstep(-0.01, 0.16, p.y);
        col = mix(col, mix(vec3<f32>(grey), giant, 0.24) * vec3<f32>(0.62, 0.76, 0.86), clear * 0.8 * mid.w);
    }

    // The ring rises behind the horizon and arcs over everything.
    let near_ground = smoothstep(-0.02, 0.13, p.y) * low.w;
    if near_ground > 0.0 {
        let c = p - vec2<f32>(0.23, -0.86);
        let r = length(c) - 1.045;
        let cell = atan2(c.x, c.y) * 190.0 + t * 0.012;
        let bay = hash(vec2<f32>(floor(cell), 3.0));
        let height = 0.0032 + 0.0030 * step(0.80, bay) + 0.0013 * step(0.4, hash(vec2<f32>(floor(cell * 3.0), 8.0)));
        let body = 1.0 - smoothstep(height, height + 0.0007, abs(r));
        let rail = exp(-abs(r - 0.0088) * 2600.0) * 0.5 + exp(-abs(r + 0.0088) * 2600.0) * 0.5;
        let lit = 0.35 + 0.65 * smoothstep(-0.003, 0.003, r);
        let steel = mix(vec3<f32>(0.045, 0.060, 0.074), vec3<f32>(0.26, 0.29, 0.30), lit * (0.45 + 0.55 * bay));
        col = mix(col, steel, body * near_ground * 0.86);
        col += vec3<f32>(0.16, 0.20, 0.22) * rail * near_ground;
        let lamp = step(0.62, hash(vec2<f32>(floor(cell * 5.0), 1.0)))
            * (1.0 - smoothstep(0.08, 0.3, abs(fract(cell * 5.0) - 0.5)))
            * (1.0 - smoothstep(0.0003, 0.0009, abs(r + 0.0012)));
        let shimmer = 0.55 + 0.45 * sin(t * 1.7 + bay * 40.0);
        col += vec3<f32>(0.7, 1.7, 2.0) * lamp * shimmer * near_ground;
    }

    // Slow, flat strata instead of clouds.
    let veil = clouds(p * vec2<f32>(4.6, 46.0) + vec2<f32>(-drift * 0.045, 3.1));
    let fine = clouds(p * vec2<f32>(11.0, 96.0) + vec2<f32>(-drift * 0.08, 17.0));
    let strata = smoothstep(0.42, 0.78, veil * 0.75 + fine * 0.25) * glow.w;
    let shade = mix(low.rgb * vec3<f32>(0.65, 0.705, 0.80), mid.rgb * vec3<f32>(0.67, 0.57, 0.593), up);
    col = mix(col, shade, strata * (0.60 - 0.32 * up));
    // The sun burns through whatever is in front of it.
    col += glow.rgb * vec3<f32>(14.5, 15.6, 16.7) * (1.0 - smoothstep(0.0062, 0.0078, far)) * (1.0 - 0.6 * strata) * (1.0 - dust);

    let grit = clouds(p * vec2<f32>(7.0, 31.0) + vec2<f32>(drift * 0.35, 11.3));
    let storm = mix(vec3<f32>(0.235, 0.198, 0.145), vec3<f32>(0.095, 0.086, 0.074), up);
    col = mix(col, storm * (0.7 + 0.6 * grit), dust * 0.93);
    return col * (1.0 - 0.35 * dust * sky.weather.z);
}

// The steelworks in the caldera: a lid of smoke lit from below by what is
// being poured, with a dim sun that the moon covers as the level goes on.
fn forge_sky(pos: vec2<f32>, t: f32, age: f32) -> vec3<f32> {
    let v = view_bindings::view.viewport;
    let q = (pos - v.xy - v.zw * 0.5) / v.w * vec2<f32>(1.0, -1.0);
    let night = smoothstep(90.0, 192.0, age);
    let up = clamp((q.y + 0.14) / 0.64, 0.0, 1.0);
    // Two layers of smoke roll at different speeds.
    let slow = clouds(q * vec2<f32>(2.6, 6.4) + vec2<f32>(t * 0.030, -t * 0.012));
    let fast = clouds(q * vec2<f32>(5.1, 12.0) + vec2<f32>(t * 0.071 + slow * 1.4, 4.0 - t * 0.02));
    let smoke = smoothstep(0.26, 0.80, slow * 0.62 + fast * 0.38);
    // Every pour lights the smoke for a while, somewhere else each time.
    let beat = age * 0.19;
    let where_ = hash(vec2<f32>(floor(beat), 4.0)) * 1.5 - 0.75;
    let pour = pow(sin(fract(beat) * 3.14159), 2.0);
    let near = exp(-pow((q.x - where_) * 2.1, 2.0));
    let fire = exp(-max(q.y + 0.12, 0.0) * mix(6.6, 4.2, pour * near)) * (0.42 + 0.95 * pour * near);
    var col = mix(vec3<f32>(0.052, 0.040, 0.038), vec3<f32>(0.0075, 0.0070, 0.0085), smoothstep(0.0, 0.8, up));
    col *= 1.0 - 0.45 * night;
    col += vec3<f32>(0.92, 0.205, 0.030) * fire * (0.30 + 0.95 * smoke) * 0.62;
    // The sun is a coin behind the smoke until the moon takes it.
    let sun = q - vec2<f32>(-0.28, 0.237);
    let r = length(sun);
    let bite = smoothstep(0.0365, 0.0385, length(sun - vec2<f32>(0.075 * (1.0 - night), 0.012 * (1.0 - night))));
    let disc = 1.0 - smoothstep(0.0355, 0.0372, r);
    let corona = exp(-max(r - 0.036, 0.0) * 34.0) * step(0.036, r);
    let haze = 1.0 - 0.72 * smoke;
    col += vec3<f32>(2.5, 0.92, 0.30) * disc * bite * haze;
    col += vec3<f32>(0.55, 0.17, 0.05) * (corona * (0.55 + 0.8 * night) + exp(-r * 8.5) * 0.35 * (1.0 - night)) * haze;
    col = mix(col, col * 0.42 + vec3<f32>(0.010, 0.0075, 0.0070), smoke * smoothstep(-0.05, 0.42, q.y) * 0.8);
    // Jagged crater walls stand around the works.
    let rim = -0.085 + 0.13 * clouds(vec2<f32>(q.x * 3.1 + age * 0.006, 5.0)) + 0.030 * noise(vec2<f32>(q.x * 31.0 + age * 0.06, 2.0));
    let wall = 1.0 - smoothstep(-0.0015, 0.0015, q.y - rim);
    let glow_on_wall = exp(-max(q.y + 0.12, 0.0) * 13.0) * (0.10 + 0.24 * pour * near);
    col = mix(col, vec3<f32>(0.013, 0.0095, 0.0095) + vec3<f32>(0.75, 0.15, 0.02) * glow_on_wall, wall);
    // Lightning crawls inside the plume.
    let flash = pow(max(0.0, cos(t * 0.61 + 2.0 * sin(t * 0.17))), 260.0);
    col += vec3<f32>(0.42, 0.40, 0.55) * flash * smoke * exp(-pow((q.x - 0.34) * 3.6, 2.0)) * up;
    return col;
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
    // The AI's ring runs around the planet, and tethers climb to it.
    if sky.machine.x > 0.0 {
        let grey = dot(col,vec3<f32>(0.3,0.5,0.2));
        col = mix(col,mix(vec3<f32>(grey),col,0.55)*vec3<f32>(0.80,0.90,1.0),sky.machine.x);
        let hoop = q-vec2<f32>(0.46,-1.62);
        let band_r = length(hoop)-1.98;
        let cell = atan2(hoop.x,hoop.y)*150.;
        let bay = hash(vec2<f32>(floor(cell),3.));
        let thick = 0.0046+0.0042*step(0.78,bay)+0.0016*step(0.4,hash(vec2<f32>(floor(cell*3.),8.)));
        let steel = mix(vec3<f32>(0.05,0.06,0.075),vec3<f32>(0.46,0.49,0.52),smoothstep(-0.004,0.005,band_r)*(0.45+0.55*bay));
        let hoop_on = (0.45+0.55*space)*sky.machine.x;
        col = mix(col,steel*(0.55+0.45*space),(1.-smoothstep(thick,thick+0.0009,abs(band_r)))*hoop_on);
        col += vec3<f32>(0.16,0.20,0.23)*exp(-abs(abs(band_r)-0.0135)*1900.)*hoop_on;
        let lamp = step(0.6,hash(vec2<f32>(floor(cell*4.),1.)))*(1.-smoothstep(0.08,0.3,abs(fract(cell*4.)-0.5)))
            *(1.-smoothstep(0.0005,0.0014,abs(band_r+0.0018)));
        col += vec3<f32>(0.6,1.7,2.1)*lamp*(0.6+0.4*sin(t*1.3+bay*40.))*hoop_on;
        for(var i=0;i<3;i++){
            let k = f32(i);
            let root = -0.42+k*0.47-0.0011*age*(1.+0.3*k);
            let line = q.x-root-(q.y+0.3)*(root-0.46)*0.34;
            let on = step(band_r,-thick)*step(0.,above)*sky.machine.x;
            col += vec3<f32>(0.20,0.25,0.29)*exp(-abs(line)*1500.)*on*(0.5+0.5*space);
            let car = fract(q.y*2.2-t*0.05-k*0.37);
            col += vec3<f32>(1.3,2.1,2.4)*exp(-abs(line)*900.)*exp(-abs(car-0.5)*260.)*on;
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
        ground += mix(vec3<f32>(1.2,0.7,0.3),vec3<f32>(0.35,1.1,1.4),sky.machine.x)*cities*0.5;
        let caldera = exp(-length((q-vec2<f32>(0.3,top-0.05-0.06*climb))*vec2<f32>(1.,4.))*mix(30.,18.,climb));
        ground += vec3<f32>(2.2,0.35,0.05)*caldera*(1.-cloud*0.7);
        var tops = mix(vec3<f32>(0.18,0.22,0.42),vec3<f32>(1.05,0.78,0.6),day)*(0.55+0.45*deck);
        // Seen from above, the poison lies over everything.
        tops = mix(tops,mix(vec3<f32>(0.055,0.075,0.080),vec3<f32>(0.42,0.43,0.35),day)*(0.35+0.75*deck),sky.machine.x);
        col = mix(col,mix(ground,tops,cloud*mix(1.,0.6,climb)),smoothstep(0.02,-0.004,above));
    }
    // A thin rim of atmosphere glows along the limb.
    let rim = exp(-abs(above-0.004)*mix(60.,280.,climb));
    col += mix(vec3<f32>(0.25,0.55,1.3),vec3<f32>(1.6,0.6,0.25),toward*0.8)*rim*mix(0.4,1.6,climb);
    // Out of the ash of the caldera in the first seconds.
    let ash = 1.-smoothstep(0.,3.2,age);
    return mix(col,vec3<f32>(0.18,0.03,0.04)*(0.6+0.8*clouds(q*8.+t)),ash*smoothstep(-0.3,0.4,q.y+ash*0.6-0.2));
}


// A pitted surface: one crater per occupied cell, a dark floor and a
// bright rim. Returns a brightness factor.
fn crater(p: vec2<f32>, salt: f32) -> f32 {
    let cell = floor(p);
    let on = step(0.5, hash(cell + salt));
    let off = vec2<f32>(hash(cell + salt + 3.), hash(cell + salt + 5.)) - 0.5;
    let pit = length(fract(p) - 0.5 - off * 0.4);
    let size = 0.12 + 0.18 * hash(cell + salt + 8.);
    return 1. - on * 0.34 * (1. - smoothstep(size * 0.8, size, pit)) + on * 0.24 * exp(-abs(pit - size) * 40.);
}

// Distance to the nearest border between random cells: the seams the
// collapsing moon cracks along.
fn seam(p: vec2<f32>) -> f32 {
    let g = floor(p);
    let f = fract(p);
    var d1 = 8.;
    var d2 = 8.;
    for (var j = -1; j <= 1; j = j + 1) {
        for (var i = -1; i <= 1; i = i + 1) {
            let o = vec2<f32>(f32(i), f32(j));
            let r = o + vec2<f32>(hash(g + o), hash(g + o + 17.)) - f;
            let dd = dot(r, r);
            if dd < d1 {
                d2 = d1;
                d1 = dd;
            } else if dd < d2 {
                d2 = dd;
            }
        }
    }
    return sqrt(d2) - sqrt(d1);
}

// The flight to the moon and its end. The home planet falls behind, the
// moon grows ahead and sinks below as the flight skims it, then rolls into
// place for the fight. `moon` is its disc (centre, radius in screen
// heights) and the glow of its cracks; `burst` counts the seconds since
// the killing blow.
fn moon_sky(pos: vec2<f32>, t: f32, age: f32, moon: vec4<f32>, burst: f32) -> vec3<f32> {
    let v = view_bindings::view.viewport;
    let q = (pos-v.xy-v.zw*0.5)/v.w * vec2<f32>(1.,-1.);
    let broken = smoothstep(3.1,3.3,burst);
    let since = max(burst-3.2,0.);
    // Deep space: stars and the band of the galaxy.
    var col = vec3<f32>(0.002,0.003,0.011);
    let grid = q*160.;
    let seed = hash(floor(grid));
    let twinkle = 0.65+0.35*sin(t*(2.+seed*5.)+seed*40.);
    let star = step(0.982,seed)*(1.-smoothstep(0.03,0.2,length(fract(grid)-0.5)))*twinkle;
    let band = exp(-abs(q.y-0.45*q.x-0.18)*9.)*clouds(q*vec2<f32>(9.,22.)+3.1);
    col += vec3<f32>(0.75,0.82,1.)*star*1.4 + vec3<f32>(0.12,0.08,0.22)*band;
    // The sun: a hard white star with a streak.
    let sun = vec2<f32>(-0.66,0.3);
    let s = q-sun;
    let sr = length(s);
    col += vec3<f32>(1.,0.86,0.7)*(exp(-sr*13.)*0.6 + (1.-smoothstep(0.016,0.02,sr))*3.)
        + vec3<f32>(0.6,0.75,1.)*exp(-abs(s.y)*260.)*exp(-abs(s.x)*9.)*0.9;
    // Home falls away behind: the limb below shrinks to a lit globe.
    let leave = smoothstep(0.,45.,age);
    let far = smoothstep(45.,220.,age);
    let pc = mix(mix(vec2<f32>(0.12,-2.11),vec2<f32>(-0.58,-0.36),leave),vec2<f32>(-0.66,-0.3),far);
    let pr = mix(mix(1.75,0.3,pow(leave,0.6)),0.13,far);
    let pq = (q-pc)/pr;
    let pd = length(pq);
    if pd < 1.2 {
        let n = vec3<f32>(pq,sqrt(max(0.,1.-pd*pd)));
        let light = clamp(dot(n,normalize(vec3<f32>(-0.75,0.45,0.35))),0.,1.);
        let deck = clouds(pq*3.+vec2<f32>(t*0.01,0.));
        let ground = mix(vec3<f32>(0.02,0.04,0.11),vec3<f32>(0.42,0.5,0.75),smoothstep(0.42,0.72,deck));
        let lot = pq*26.;
        let cities = step(0.88,hash(floor(lot)))*(1.-smoothstep(0.1,0.25,length(fract(lot)-0.5)))*(1.-smoothstep(0.,0.12,light));
        let caldera = exp(-length(pq-vec2<f32>(0.25,0.3))*14.);
        var globe = ground*(light*1.5+0.02) + vec3<f32>(1.2,0.7,0.3)*cities*0.5 + vec3<f32>(2.2,0.35,0.05)*caldera*(1.-light*0.5);
        // Lit by the blast once the moon goes.
        globe += vec3<f32>(1.6,1.,0.6)*clamp(dot(n,normalize(vec3<f32>(1.,0.1,0.4))),0.,1.)*exp(-since*0.4)*broken*1.4;
        col = mix(col,globe,1.-smoothstep(1.-0.006/pr,1.,pd));
        col += mix(vec3<f32>(0.25,0.55,1.3),vec3<f32>(1.6,0.6,0.25),broken*exp(-since*0.4))
            *exp(-abs(pd-1.)*pr*260.)*(0.35+light);
    }
    // The moon.
    let mc = moon.xy;
    let mr = moon.z;
    let crack = moon.w;
    let m = (q-mc)/mr;
    let d = length(m);
    // The light swings from full to half moon at the terminator, and back.
    let lz = mix(mix(0.55,-0.05,smoothstep(95.,130.,age)),0.35,smoothstep(170.,200.,age));
    let sunward = normalize(vec3<f32>(-0.85,0.3,lz));
    if d < 1.03 && broken < 1. {
        let z = sqrt(max(0.,1.-d*d));
        let n = vec3<f32>(m,z);
        let lit = clamp(dot(n,sunward),0.,1.);
        let uv = m*(1.+0.3*(1.-z));
        let maria = clouds(uv*2.1+vec2<f32>(5.,1.));
        var rock = mix(vec3<f32>(0.45,0.45,0.51),vec3<f32>(0.19,0.19,0.25),smoothstep(0.45,0.7,maria));
        rock *= crater(uv*4.,7.)*crater(uv*11.,3.)*crater(uv*27.,11.);
        var surface = rock*(lit*1.45+0.03);
        // Base lights on the night side once it turns towards the flight.
        let lot = uv*34.;
        let base = step(0.9,hash(floor(lot)+2.))*(1.-smoothstep(0.08,0.22,length(fract(lot)-0.5)))
            *(1.-smoothstep(0.,0.08,lit))*smoothstep(100.,130.,age);
        surface += mix(mix(vec3<f32>(1.6,0.8,0.25),vec3<f32>(0.3,1.2,2.),hash(floor(lot)+9.)),vec3<f32>(0.3,1.2,1.7),sky.machine.x)*base*0.6;
        // The crust is a shell. Trenches cut it open along two great circles
        // and the machine underneath shows through where plates are missing.
        if sky.machine.x > 0.0 {
            let tilt = normalize(vec3<f32>(0.34,0.93,0.12));
            let lat = dot(n,tilt);
            let lon = atan2(dot(n,vec3<f32>(0.,-0.13,0.99)),dot(n,normalize(cross(tilt,vec3<f32>(0.,-0.13,0.99)))));
            let edge_fade = smoothstep(0.,0.35,z);
            for(var i=0;i<2;i++){
                let at = select(0.10,-0.46,i==1);
                let w = select(0.034,0.017,i==1);
                let across = abs(lat-at);
                let trench = 1.-smoothstep(w,w+0.006,across);
                let cells = select(150.,110.,i==1);
                let slot = hash(vec2<f32>(floor(lon*cells),f32(i)+2.));
                let plate = 0.030+0.075*slot*(lit+0.05);
                surface = mix(surface,vec3<f32>(plate*0.8,plate*0.92,plate),trench*sky.machine.x);
                let row = floor(across/w*4.);
                let lamp = step(0.66,hash(vec2<f32>(floor(lon*cells*3.),row+f32(i)*9.)))
                    *(1.-smoothstep(0.1,0.34,abs(fract(lon*cells*3.)-0.5)))*step(across,w*0.86);
                surface += vec3<f32>(0.30,1.35,1.75)*lamp*trench*edge_fade*0.62*sky.machine.x;
                surface += vec3<f32>(0.35,0.42,0.46)*exp(-abs(across-w-0.004)*420.)*(lit+0.06)*sky.machine.x;
            }
            // Missing plates: hexagons of the frame between lit bays.
            let hole = smoothstep(0.62,0.70,clouds(uv*1.7+vec2<f32>(9.,4.)));
            let bay = abs(fract(uv*vec2<f32>(21.,24.)+vec2<f32>(0.5*floor(uv.y*24.)*0.5,0.))-0.5);
            let frame = smoothstep(0.36,0.45,max(bay.x,bay.y));
            let inside = mix(vec3<f32>(0.006,0.009,0.013),vec3<f32>(0.10,0.11,0.12)*(lit+0.12),frame);
            let core_light = vec3<f32>(0.12,0.62,0.86)*(1.-frame)*step(0.78,hash(floor(uv*vec2<f32>(21.,24.))+5.));
            surface = mix(surface,inside+core_light*0.7,hole*edge_fade*sky.machine.x);
        }
        // Cracks open along the seams as the core collapses, then the whole
        // crust heats up before it breaks.
        let e = seam(m*3.2);
        let heat = smoothstep(0.,3.2,burst);
        let glow = crack*(1.-smoothstep(0.,0.018+0.022*crack,e))*(0.7+0.3*sin(t*9.+hash(floor(m*3.2))*20.));
        let halo = crack*exp(-e*28.)*0.25;
        surface = surface*(1.-0.45*heat) + vec3<f32>(3.,1.3,0.35)*(glow*(1.+3.*heat)+halo*(1.+heat));
        surface += vec3<f32>(0.9,0.18,0.04)*heat*heat*(1.-z)*0.8;
        col = mix(col,surface,(1.-smoothstep(1.-0.004/mr,1.,d))*(1.-broken));
        col += vec3<f32>(0.3,0.4,0.6)*exp(-abs(d-1.)*mr*420.)*lit*0.5*(1.-broken);
        // Domes and masts along the limb over the crater bastions.
        let bastion = smoothstep(170.,190.,age)*(1.-smoothstep(236.,244.,age));
        if bastion > 0. && d > 0.96 {
            let ang = atan2(m.y,m.x);
            let cells = 90.;
            let cell = floor(ang*cells);
            let along = (fract(ang*cells)-0.5)/cells*mr;
            let up = (d-1.)*mr;
            let kind = hash(vec2<f32>(cell,4.));
            let dome = step(0.72,kind)*(1.-smoothstep(0.009,0.011,length(vec2<f32>(along,up))))*step(-0.001,up);
            let mast = step(0.55,kind)*(1.-step(0.72,kind))*step(abs(along),0.0012)*step(0.,up)*step(up,0.03);
            let beacon = step(0.55,kind)*(1.-step(0.72,kind))*exp(-length(vec2<f32>(along,up-0.03))*900.)
                *step(0.5,fract(t*0.7+kind*5.));
            col = mix(col,vec3<f32>(0.05,0.05,0.07),(dome+mast)*bastion);
            col += (vec3<f32>(2.5,0.2,0.15)*beacon + vec3<f32>(1.5,0.9,0.4)*dome*step(0.004,up)*step(fract(along*900.),0.15)*0.4)*bastion;
        }
    }
    // Light pours out of the cracks just before the break.
    if burst > 0. && broken < 1. && d >= 0.99 {
        let ang = atan2(m.y,m.x);
        let rays = pow(clouds(vec2<f32>(ang*16.,t*0.6)),6.)*exp(-(d-1.)*4.);
        col += vec3<f32>(3.,1.5,0.5)*rays*smoothstep(1.,3.2,burst)*1.6;
    }
    // The mass driver: a rail off the moon's shoulder, cargo racing along it.
    let lane = smoothstep(50.,65.,age)*(1.-smoothstep(118.,132.,age));
    if lane > 0. {
        let p0 = mc+vec2<f32>(cos(2.3),sin(2.3))*mr;
        let dir = vec2<f32>(cos(2.55),sin(2.55));
        let along = dot(q-p0,dir);
        let across = dot(q-p0,vec2<f32>(-dir.y,dir.x));
        if along > 0. {
            let fade = exp(-along*0.9)*lane;
            let cargo = fract(along*5.-t*1.1);
            col += vec3<f32>(0.25,0.7,1.6)*(exp(-abs(across)*1400.)*0.8+exp(-abs(across)*90.)*0.08)*fade;
            col += vec3<f32>(3.,2.2,1.2)*exp(-abs(across)*380.)*(1.-smoothstep(0.,0.035,cargo))*fade*2.5
                + vec3<f32>(0.8,1.,1.8)*exp(-abs(across)*600.)*smoothstep(0.,0.035,cargo)*exp(-cargo*9.)*fade*1.4;
        }
    }
    // The break: a fireball, the crust flying apart, a shockwave, a flash,
    // and at last a ring of rubble.
    if burst > 3. {
        let fd = length(q-mc)/mr;
        let fire = exp(-fd*mix(4.,2.2,smoothstep(0.,2.,since)))*smoothstep(3.,3.25,burst)*exp(-since*1.1);
        col += vec3<f32>(3.,1.6,0.6)*fire*1.1;
        for (var i = 0; i < 40; i = i + 1) {
            let fi = f32(i);
            let a = hash(vec2<f32>(fi,1.))*6.2832;
            let dir = vec2<f32>(cos(a),sin(a));
            let start = sqrt(hash(vec2<f32>(fi,2.)))*0.85;
            let speed = 0.12+0.5*hash(vec2<f32>(fi,3.));
            let size = 0.04+0.1*hash(vec2<f32>(fi,4.));
            let c = mc+dir*mr*(start+speed*since*(1.-0.03*since));
            // An angular shard: an uneven polygon, tumbling as it goes.
            let spin = hash(vec2<f32>(fi,5.))*6.2832+since*(hash(vec2<f32>(fi,6.))-0.5)*1.6;
            var lq = (q-c)/(mr*size*(1.+0.1*since));
            lq = vec2<f32>(lq.x*cos(spin)-lq.y*sin(spin),lq.x*sin(spin)+lq.y*cos(spin))
                *vec2<f32>(1.,0.55+0.7*hash(vec2<f32>(fi,7.)));
            let sides = 4.+floor(hash(vec2<f32>(fi,8.))*3.);
            let sector = 6.2832/sides;
            let la = atan2(lq.y,lq.x)+3.1416;
            let facet = floor(la/sector);
            let fd2 = length(lq)*cos(la-(facet+0.5)*sector)/cos(sector*0.5);
            if fd2 < 1. && broken > 0.5 {
                let grain = clouds(lq*2.3+fi*3.);
                let rock = mix(vec3<f32>(0.05,0.05,0.06),vec3<f32>(0.27,0.26,0.29),grain)*crater(lq*1.6+fi,fi);
                let lit = 0.45+0.55*hash(vec2<f32>(facet,fi));
                let hot = exp(-since*0.45);
                let torn = smoothstep(0.1,0.9,dot(normalize(q-c),normalize(mc-c)));
                col = rock*lit*(1.-0.6*smoothstep(0.7,1.,fd2))
                    + vec3<f32>(3.,1.1,0.2)*smoothstep(0.88,1.,fd2)*(0.25+torn)*hot
                    + vec3<f32>(1.6,0.45,0.08)*torn*smoothstep(0.55,1.,fd2)*0.5*hot;
            }
        }
        let wave = exp(-abs(length(q-mc)-mr*(1.+since*2.4))*mix(140.,35.,min(since/2.,1.)))*exp(-since*0.9)*broken;
        col += vec3<f32>(1.5,1.7,2.4)*wave*2.5;
        col += vec3<f32>(1.,0.95,0.85)*2.4*exp(-since*5.)*broken;
        let dr = (q-mc)*vec2<f32>(1.,3.2);
        let belt = exp(-abs(length(dr)/mr-(2.+since*0.08))*5.)*clouds(dr*9./mr+t*0.05)*smoothstep(4.,8.,since);
        col += vec3<f32>(0.9,0.6,0.35)*belt*0.6;
    }
    if sky.machine.x > 0.0 {
        // Bare space: no violet between the stars.
        let grey = dot(col,vec3<f32>(0.3,0.5,0.2));
        let calm = smoothstep(0.35,0.05,grey);
        col = mix(col,mix(vec3<f32>(grey),col,0.38)*vec3<f32>(0.82,0.94,1.0)*0.8,calm*sky.machine.x);
    }
    return col;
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
    if sky.machine.x > 0.0 {
        color = mix(color, machine_sky(p, t, dust), sky.machine.x);
    }
    if sky.palette.y > 0.5 {
        let front = clouds(p*vec2<f32>(6.0,12.0)+vec2<f32>(t*0.31,1.1));
        let dark = smoothstep(0.25,0.78,front*0.64+detail*0.36+height*0.15);
        var anvil = mix(vec3<f32>(0.18,0.36,0.46),vec3<f32>(0.009,0.013,0.055),dark);
        anvil = mix(anvil, mix(sky.tones[0].rgb*0.92, sky.tones[2].rgb*1.2, dark*smoothstep(-0.03,0.09,p.y)), sky.machine.x);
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
        var water = sea+reflection*sheen;
        if sky.machine.x > 0.0 {
            // Colder and thicker: this sea cools the AI and carries its silt.
            let grey = dot(water,vec3<f32>(0.22,0.52,0.26));
            let silt = clouds(vec2<f32>(p.x*9.0+t*0.05,p.y*17.0-t*0.03));
            let murk = mix(vec3<f32>(grey),water,0.46)*vec3<f32>(0.46,0.78,0.80)*(0.72+0.5*silt)
                + vec3<f32>(0.0012,0.0062,0.0078);
            water = mix(water,murk,sky.machine.x);
        }
        color = mix(color,water,smoothstep(-0.012,0.008,depth));
    }
    if sky.clock.y > 2.5 {
        return vec4<f32>(moon_sky(in.position.xy,t,sky.clock.z,sky.palette,sky.clock.w), 1.0);
    }
    if sky.clock.y > 1.5 {
        return vec4<f32>(orbit_sky(in.position.xy,t,sky.clock.z), 1.0);
    }
    if sky.clock.y > 0.5 {
        let v = view_bindings::view.viewport;
        let h = (in.position.y-v.y)/v.w;
        let steam = sky.clock.z*0.51-h+detail*0.13-0.23;
        var ash = caldera_sky(in.position.xy,t,sky.clock.z);
        if sky.machine.x > 0.0 {
            ash = mix(ash,forge_sky(in.position.xy,t,sky.clock.z),sky.machine.x);
        }
        color = mix(color,ash,smoothstep(-0.14,0.14,steam));
        color += vec3<f32>(0.82,0.48,0.25)*exp(-abs(steam)*13.)*(1.0-0.7*sky.machine.x);
    }
    return vec4<f32>(color, 1.0);
}
