// Ground shares one mesh. RGB holds cave shading. Alpha ranges from
// city canals (-1) through sand (0) to grass (1).
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;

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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let savanna = clamp(in.color.a, 0.0, 1.0);
    // Fine blades times the same texture at a coarse scale, which breaks the
    // repeat into lighter and darker patches across the plain.
    let detail = textureSample(grass_texture, grass_sampler, in.uv).rgb;
    let patches = textureSample(grass_texture, grass_sampler, in.uv * 0.17 + vec2<f32>(0.31, 0.57)).rgb;
    let grass = (detail * patches).grr * 1.8 * grass_tint.rgb * in.color.rgb;
    // Mineral bands follow the mesh UVs as terrain scrolls past.
    let rock = pbr_input.material.base_color.rgb;
    let strata = sin(in.uv.y * 3.2 + 2.7 * sin(in.uv.x * 1.8) + 8.0 * patches.g);
    let basalt = rock.rrr * vec3<f32>(0.29, 0.16, 0.43);
    let sand = mix(rock.rrr * vec3<f32>(0.43, 0.095, 0.32), basalt, smoothstep(-0.6, 0.95, strata) * smoothstep(0.06, 0.43, patches.r) * 0.86);
    // Negative alpha is the third biome. Veins of glass run through the paving.
    let city = clamp(-in.color.a, 0.0, 1.0);
    let fissure = abs(sin(in.uv.y*4.7 + 1.8*strata + 0.31*detail.r));
    let seam = (1.0-smoothstep(0.0,0.065,fissure)) * (0.28+patches.g);
    let mantle = mix(vec3<f32>(1.15,0.28,0.03), vec3<f32>(0.01,0.39,0.32),savanna);
    pbr_input.material.emissive += vec4<f32>(mantle*seam*in.color.rgb*(1.0-city),0.0);
    let canal = in.uv.y * 6.5 + 0.32 * sin(in.uv.x * 3.2);
    let ripples = sin(in.uv.y * 185.0 + detail.g * 5.0 + 1.8 * sin(in.uv.x * 17.0));
    let veins = abs(sin(canal + 0.045 * ripples));
    let paving = vec3<f32>(0.026,0.052,0.135) * (0.74 + detail.b + ripples * 0.18);
    let reflection = pow(max(0.0,cos(in.uv.x*6.28 + ripples*0.54)), 12.0) * max(0.0, ripples);
    pbr_input.material.emissive += vec4<f32>(0.19,0.065,0.012,0.0) * city * reflection;
    pbr_input.material.base_color = vec4<f32>(mix(mix(sand, grass, savanna), paving, city), 1.0);
    pbr_input.material.emissive += vec4<f32>(0.009,0.095,0.156,0.0) * city * (1.0 - smoothstep(0.0,0.072,veins));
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
        out.color = vec4<f32>(mix(out.color.rgb,(water*vec3<f32>(0.38,0.54,0.69)+foam)*sea.z,sea.x),1.0);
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
        out.color = vec4<f32>(mix(hot,vec3<f32>(0.31,0.028,0.019),haze),1.);
    }
    if sea.w > 0.5 {
        // Fade into the water column without picking up the desert sun fog.
        let grain = fract(52.982 * fract(dot(in.position.xy, vec2<f32>(0.06711,0.005837))));
        if grain < smoothstep(25.0,65.0,-in.world_position.z) { discard; }
        let q = in.uv*8.0;
        let caustic = abs(sin(1.71*q.x + sin(q.y*1.6+sea.y)) + sin(1.39*q.y+sin(q.x+sea.y*0.82)));
        let glint = 1.0-smoothstep(0.0,0.14,caustic);
        let reef = vec3<f32>(0.006,0.047,0.095)*(0.44+detail.b+patches.g)
                 + vec3<f32>(0.012,0.19,0.22)*glint*(0.18+patches.g);
        out.color = vec4<f32>(reef,1.0);
    }
    return out;
}
}
