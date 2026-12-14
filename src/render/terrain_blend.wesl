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
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
}
