// Sand and grass on one terrain mesh. The vertex colour carries cave-mouth
// shading in RGB and the savanna amount in alpha; the standard material
// supplies the sand, and the grass texture is mixed in by that alpha.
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
    let grass = detail * patches * 2.4 * grass_tint.rgb * in.color.rgb;
    let sand = pbr_input.material.base_color.rgb;
    pbr_input.material.base_color = vec4<f32>(mix(sand, grass, savanna), 1.0);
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
