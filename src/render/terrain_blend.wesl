// Ground shares one mesh. RGB holds cave shading. Alpha ranges from
// city canals (-1) through sand (0) to grass (1).
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::mesh_view_bindings as view_bindings;

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> grass_tint: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var grass_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var grass_sampler: sampler;

@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> sea: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> machine: vec4<f32>;

// Value noise folded at its middle, which gives crests as sharp as a wave's.
fn ridged(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = p-cell;
    let w = f*f*(3.0-2.0*f);
    let k = vec4<f32>(dot(cell,vec2<f32>(127.1,311.7)),dot(cell+vec2<f32>(1.0,0.0),vec2<f32>(127.1,311.7)),
        dot(cell+vec2<f32>(0.0,1.0),vec2<f32>(127.1,311.7)),dot(cell+vec2<f32>(1.0,1.0),vec2<f32>(127.1,311.7)));
    let n = fract(sin(k)*43758.547);
    return 1.0-abs(2.0*mix(mix(n.x,n.y,w.x),mix(n.z,n.w,w.x),w.y)-1.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let savanna = clamp(in.color.a, 0.0, 1.0);
    // Fine blades times the same texture at a coarse scale, which breaks the
    // repeat into lighter and darker patches across the plain.
    let detail = textureSample(grass_texture, grass_sampler, in.uv).rgb;
    let patches = textureSample(grass_texture, grass_sampler, in.uv * 0.17 + vec2<f32>(0.31, 0.57)).rgb;
    var grass = (detail * patches).grr * 1.8 * grass_tint.rgb * in.color.rgb;
    // Mineral bands follow the mesh UVs as terrain scrolls past.
    let rock = pbr_input.material.base_color.rgb;
    let strata = sin(in.uv.y * 3.2 + 2.7 * sin(in.uv.x * 1.8) + 8.0 * patches.g);
    let basalt = rock.rrr * vec3<f32>(0.29, 0.16, 0.43);
    var sand = mix(rock.rrr * vec3<f32>(0.43, 0.095, 0.32), basalt, smoothstep(-0.6, 0.95, strata) * smoothstep(0.06, 0.43, patches.r) * 0.86);
    // Negative alpha is the third biome. Veins of glass run through the paving.
    let city = clamp(-in.color.a, 0.0, 1.0);
    let fissure = abs(sin(in.uv.y*4.7 + 1.8*strata + 0.31*detail.r));
    let seam = (1.0-smoothstep(0.0,0.065,fissure)) * (0.28+patches.g);
    var mantle = mix(vec3<f32>(1.15,0.28,0.03), vec3<f32>(0.01,0.39,0.32),savanna);
    if machine.x > 0.0 {
        // Ash over the paving of a buried city. Poison seeps from the joints
        // where the sand has blown away.
        let q = in.uv * vec2<f32>(5.0, 7.0);
        let course = floor(q.y);
        let stone = vec2<f32>(q.x + fract(course * 0.5), q.y);
        let from_middle = max(abs(fract(stone.x) - 0.5), abs(fract(stone.y) - 0.5));
        let joint = smoothstep(0.455, 0.49, from_middle);
        let blown = sin(in.uv.x * 1.3 + 1.9 * sin(in.uv.y * 0.9)) + 0.7 * sin(in.uv.y * 2.6 + 1.3 * sin(in.uv.x * 2.3));
        let bare = smoothstep(-0.1, 0.75, blown + 0.9 * (patches.g - 0.35));
        let tone = 0.82 + 0.3 * fract(sin(dot(floor(stone), vec2<f32>(12.99, 78.23))) * 43758.5);
        let ash = rock.rrr * mix(vec3<f32>(0.180, 0.188, 0.196), vec3<f32>(0.118, 0.128, 0.140), smoothstep(-0.6, 0.95, strata));
        let slab = rock.rrr * vec3<f32>(0.158, 0.168, 0.178) * tone * (1.0 - 0.62 * joint);
        let poisoned = mix(ash, slab, bare);
        let leak = joint * bare * smoothstep(0.35, 1.0, sin(in.uv.x * 1.7 + 0.8 * in.uv.y) + patches.r * 0.5);
        sand = mix(sand, poisoned, machine.x);
        mantle = mix(mantle, vec3<f32>(0.0), machine.x);
        // Fields: dead soil in ploughed rows, with a feeding channel between
        // every few of them.
        let row = in.uv.y * 9.0 + 0.10 * sin(in.uv.x * 1.1);
        let furrow = 0.5 + 0.5 * cos(row * 6.2832);
        let clods = 0.72 + 0.7 * (detail.g - 0.4) + 0.5 * (patches.r - 0.4);
        let soil = rock.rrr * mix(vec3<f32>(0.066, 0.068, 0.056), vec3<f32>(0.176, 0.176, 0.140), furrow) * clods;
        let ditch = 1.0 - smoothstep(0.05, 0.085, abs(fract(row / 6.0) - 0.5));
        grass = mix(grass, mix(soil, vec3<f32>(0.018, 0.026, 0.018), ditch) * in.color.rgb, machine.x);
        let feed = 1.0 - smoothstep(0.012, 0.032, abs(fract(row / 6.0) - 0.5));
        let pulse = 0.5 + 0.5 * sin(in.uv.x * 2.3 + 1.4 * sin(in.uv.x * 0.7 + floor(row / 6.0)));
        pbr_input.material.emissive += vec4<f32>(vec3<f32>(0.030, 0.150, 0.026) * feed * pulse * machine.x * savanna * in.color.rgb, 0.0);
        pbr_input.material.emissive += vec4<f32>(vec3<f32>(0.012, 0.085, 0.016) * leak * machine.x * (1.0 - savanna) * (1.0 - city) * in.color.rgb, 0.0);
    }
    pbr_input.material.emissive += vec4<f32>(mantle*seam*in.color.rgb*(1.0-city),0.0);
    let canal = in.uv.y * 6.5 + 0.32 * sin(in.uv.x * 3.2);
    let ripples = sin(in.uv.y * 185.0 + detail.g * 5.0 + 1.8 * sin(in.uv.x * 17.0));
    let veins = abs(sin(canal + 0.045 * ripples));
    var paving = vec3<f32>(0.026,0.052,0.135) * (0.74 + detail.b + ripples * 0.18);
    let reflection = pow(max(0.0,cos(in.uv.x*6.28 + ripples*0.54)), 12.0) * max(0.0, ripples);
    let old = 1.0 - machine.x;
    pbr_input.material.emissive += vec4<f32>(0.19,0.065,0.012,0.0) * city * reflection * old;
    if machine.x > 0.0 && city > 0.0 {
        // Black plates, still wet, over streets that lead nowhere now. Data
        // runs along the joints and the towers shine in the water.
        let plate = in.uv * vec2<f32>(1.6, 2.6);
        let id = floor(plate);
        let gap = max(abs(fract(plate.x + 0.5 * fract(id.y * 0.5) * 2.0) - 0.5), abs(fract(plate.y) - 0.5));
        let joint = smoothstep(0.478, 0.492, gap);
        let tone = 0.7 + 0.6 * fract(sin(dot(id, vec2<f32>(12.99, 78.23))) * 43758.5);
        let wet = smoothstep(0.34, 0.62, patches.g + 0.25 * sin(in.uv.x * 0.9 + 2.0 * sin(in.uv.y * 0.6)));
        let steel = vec3<f32>(0.013, 0.016, 0.020) * tone * (0.7 + 0.8 * detail.g) * (1.0 - 0.7 * joint);
        paving = mix(paving, mix(steel, steel * 0.45, wet), machine.x);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, mix(0.62, 0.16, wet), machine.x * city);
        pbr_input.N = normalize(mix(pbr_input.N, pbr_input.world_normal, machine.x * city * (0.72 + 0.25 * wet)));
        let trace = 1.0 - smoothstep(0.006, 0.016, abs(fract(plate.y * 0.5) - 0.5));
        let packet = pow(0.5 + 0.5 * sin(in.uv.x * 3.1 + 5.0 * fract(id.y * 0.37) * 6.28 - view_bindings::globals.time * 2.6), 14.0);
        let tower = fract(sin(floor(in.uv.x * 3.4) * 91.7) * 43758.5);
        let streak = step(0.62, tower) * pow(max(0.0, 1.0 - abs(fract(in.uv.x * 3.4) - 0.5) * 2.6), 3.0) * (0.6 + 0.4 * sin(in.uv.y * 60.0 + detail.g * 9.0));
        let light = vec3<f32>(0.006, 0.060, 0.078) * trace * (0.35 + 5.0 * packet)
            + vec3<f32>(0.022, 0.092, 0.120) * streak * wet;
        pbr_input.material.emissive += vec4<f32>(light * machine.x * city, 0.0);
    }
    pbr_input.material.base_color = vec4<f32>(mix(mix(sand, grass, savanna), paving, city), 1.0);
    pbr_input.material.emissive += vec4<f32>(0.009,0.095,0.156,0.0) * city * old * (1.0 - smoothstep(0.0,0.072,veins));
    // The sand's ripple normals do not belong in grass: flatten them out.
    pbr_input.N = normalize(mix(pbr_input.N, pbr_input.world_normal, savanna * 0.5));
    pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.95, savanna);

@if(PREPASS_PIPELINE) {
    return deferred_output(in, pbr_input);
}
@if(!PREPASS_PIPELINE) {
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    if sea.x > 0.0 {
        // Long swells carry short cross-waves. The reflection narrows at the horizon.
        let p = in.uv * 8.0;
        let drift = sin(1.7*p.x + 0.71*p.y + sea.y) + 0.55*sin(p.x*3.1 - p.y*2.0);
        let swell = sin(p.x*0.93 + p.y*2.7 + sea.y*1.6 + drift);
        let chop = sin(p.y*9.7 - sea.y*2.8 + swell*1.9 + sin(p.x*2.4));
        let noise = detail.g * 0.7 + patches.r * 0.3;
        let crest = smoothstep(0.82,1.18,0.42*swell + 0.53*chop + noise*0.42);
        let far_mix = smoothstep(3.0,76.0,p.y);
        let blue = mix(vec3<f32>(0.005,0.074,0.19),vec3<f32>(0.018,0.44,0.52),0.5+0.22*swell+0.13*chop);
        let water = mix(blue,vec3<f32>(0.21,0.48,0.64),far_mix);
        let dx = in.world_position.x - 6.0 + chop*2.6 + swell*1.7;
        let glitter = exp(-dx*dx*0.056) * smoothstep(0.62,1.15,chop+noise*0.35 - abs(drift)*0.32);
        let breaker = smoothstep(-4.9,-2.35,in.world_position.y + 0.41*chop + noise*0.58);
        let foam = (crest + breaker*(0.52+0.48*swell))*vec3<f32>(0.52,0.88,0.98) + glitter*vec3<f32>(0.47,0.64,0.82);
        var surface = water*vec3<f32>(0.38,0.54,0.69)+foam;
        if machine.x > 0.0 {
            // Lead-coloured water. Three sizes of sharp-crested waves run
            // over each other, and their upper faces catch the grey sky.
            let t = sea.y;
            let long = ridged(p*vec2<f32>(0.16,0.42)+vec2<f32>(0.13*t,-0.05*t));
            let mid = ridged(p*vec2<f32>(0.47,1.05)+vec2<f32>(-0.17*t,0.11*t)+0.55*long);
            let fine = ridged(p*vec2<f32>(1.35,2.7)+vec2<f32>(0.31*t,0.19*t)+0.7*mid);
            let near = 1.0-far_mix;
            let face = clamp(0.46*long+0.34*mid+0.20*fine*near+0.10*far_mix,0.0,1.0);
            let lead = mix(vec3<f32>(0.0030,0.0088,0.0112),vec3<f32>(0.050,0.080,0.088),face*face*face);
            let distant = mix(lead,vec3<f32>(0.105,0.132,0.138),far_mix*0.86);
            let torn = smoothstep(0.42,0.80,detail.g*0.55+0.6*fine);
            let white = (smoothstep(0.80,0.97,face)*0.34
                + smoothstep(-3.9,-1.7,in.world_position.y+noise*0.7)*0.55)*torn;
            let gleam = pow(mid*fine,7.0)*0.20*(0.35+0.65*far_mix);
            surface = mix(surface,distant+white*vec3<f32>(0.40,0.47,0.49)+gleam*vec3<f32>(0.62,0.74,0.78),machine.x);
        }
        out.color = vec4<f32>(mix(out.color.rgb,surface*sea.z,sea.x),1.0);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    if sea.w < -0.5 {
        let p = in.uv*vec2<f32>(3.,5.) + vec2<f32>(sea.y*0.23,0.);
        let bend = vec2<f32>(sin(p.y*0.7+sin(p.x)),sin(p.x*0.94+sea.y*0.3));
        let flow = p + bend*0.43 + 0.12*detail.rg;
        var first = 8.;
        var second = 8.;
        // The narrow gaps between drifting plates expose the molten lake.
        for (var k = 0; k < 9; k++) {
            let cell = vec2<f32>(f32(k%3)-1.,f32(k/3)-1.);
            let id = floor(flow)+cell;
            let seed = fract(sin(vec2<f32>(dot(id,vec2<f32>(23.7,85.1)),dot(id,vec2<f32>(73.2,15.3))))*4558.);
            let d = length(cell+0.08+0.84*seed-fract(flow));
            second = min(second,max(first,d));
            first = min(first,d);
        }
        let rim = second-first;
        let crust = smoothstep(0.012,0.19,rim+0.055*sin(p.x*3.+sea.y)+detail.r*0.048);
        let lava = mix(vec3<f32>(2.8,0.4,0.012),vec3<f32>(0.75,0.025,0.005),smoothstep(0.,0.12,rim));
        let basalt = vec3<f32>(0.017,0.004,0.024)+vec3<f32>(0.24,0.011,0.008)*patches.r;
        let hot = mix(lava,basalt,crust);
        let haze = smoothstep(6.,72.,-in.world_position.z);
        var lake = mix(hot,vec3<f32>(0.31,0.028,0.019),haze);
        if machine.x > 0.0 {
            // Slag that has almost set: a few hot rivers between black floes,
            // with only a hairline of heat in the smaller cracks.
            let pool = sin(in.uv.x*1.1+sea.y*0.05+1.7*sin(in.uv.y*1.4))+0.9*sin(in.uv.y*2.1-0.8*sin(in.uv.x*0.9))+1.3*(patches.r-0.4);
            let open = smoothstep(0.75,1.75,pool);
            let width = mix(0.016,0.135,open);
            let edge = rim+0.05*sin(p.x*3.+sea.y)+detail.r*0.05-0.03;
            let heat = 1.-smoothstep(0.,width,edge);
            let floe = vec3<f32>(0.0125,0.0105,0.0105)*(0.5+1.5*detail.g)*(0.7+0.6*patches.g)
                + vec3<f32>(0.20,0.030,0.004)*(1.-smoothstep(width,width+0.13+0.2*open,edge));
            let flowing = mix(vec3<f32>(0.62,0.075,0.006),vec3<f32>(2.7,0.72,0.095),heat*(0.25+0.75*open));
            let slag = mix(floe,flowing*(0.55+0.45*open),heat);
            lake = mix(lake,mix(slag,vec3<f32>(0.072,0.026,0.014),haze*0.92),machine.x);
        }
        out.color = vec4<f32>(lake,1.);
    }
    if sea.w > 0.5 {
        // Fade into the water column without picking up the desert sun fog.
        let grain = fract(52.982 * fract(dot(in.position.xy, vec2<f32>(0.06711,0.005837))));
        if grain < smoothstep(25.0,65.0,-in.world_position.z) { discard; }
        let q = in.uv*8.0;
        let caustic = abs(sin(1.71*q.x + sin(q.y*1.6+sea.y)) + sin(1.39*q.y+sin(q.x+sea.y*0.82)));
        let glint = 1.0-smoothstep(0.0,0.14,caustic);
        var reef = vec3<f32>(0.006,0.047,0.095)*(0.44+detail.b+patches.g)
                 + vec3<f32>(0.012,0.19,0.22)*glint*(0.18+patches.g);
        if machine.x > 0.0 {
            // Silt over the pavement of the drowned city.
            let slabs = in.uv*vec2<f32>(4.0,6.0);
            let stone = vec2<f32>(slabs.x+fract(floor(slabs.y)*0.5),slabs.y);
            let line = smoothstep(0.44,0.485,max(abs(fract(stone.x)-0.5),abs(fract(stone.y)-0.5)));
            let bare = smoothstep(0.35,0.62,patches.g+0.22*sin(in.uv.x*1.2+1.7*sin(in.uv.y)));
            let shade = 0.8+0.4*fract(sin(dot(floor(stone),vec2<f32>(12.99,78.23)))*43758.5);
            let bed = mix(vec3<f32>(0.0085,0.0250,0.0280)*(0.5+detail.g),
                vec3<f32>(0.0150,0.0380,0.0400)*shade*(1.0-0.75*line),bare);
            let soft = pow(max(0.0,1.0-caustic*0.72),3.0);
            reef = mix(reef,bed+vec3<f32>(0.006,0.034,0.038)*soft,machine.x);
        }
        out.color = vec4<f32>(reef,1.0);
    }
    return out;
}
}
