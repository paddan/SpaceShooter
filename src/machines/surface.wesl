// Metal and stone of the machine planet. Vertex colour alpha 1 is paint on
// the lit surface. Below that the colour is light: steady at 0, blinking with
// the alpha as its phase in between.
import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::mesh_view_bindings as view_bindings;
@if(BEAMED)
import bevy_pbr::render::mesh_functions;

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

struct Surface {
    // rgb: colour of the air. a: how fast it thickens with depth.
    haze: vec4<f32>,
    // x: share of the rim light. y: of the key light. z: height of the ground
    // mist. w: its strength.
    look: vec4<f32>,
    // rgb: the light along every edge. a: strength of the key light.
    rim: vec4<f32>,
    // rgb: light from below.
    under: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> surface: Surface;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let lamp = 1.0 - step(0.99, in.color.a);
    let paint = pbr_input.material.base_color.rgb;
    pbr_input.material.base_color = vec4<f32>(paint * (1.0 - lamp), 1.0);

@if(PREPASS_PIPELINE) {
    return deferred_output(in, pbr_input);
}
@if(!PREPASS_PIPELINE) {
    var seam = 0.0;
@if(BEAMED) {
    // A machine that is being beamed in or out is missing some blocks, and
    // glows along the holes.
    let gone = f32(mesh_functions::get_tag(in.instance_index)) / 255.0;
    if gone > 0.0 {
        let block = floor(in.uv * 26.0);
        let left = fract(sin(dot(block, vec2<f32>(127.1, 311.7))) * 43758.5453) - gone;
        if left <= 0.0 {
            discard;
        }
        seam = (1.0 - smoothstep(0.0, 0.4, left)) * min(gone * 3.0, 1.0);
    }
}

    // A key light and a cool rim that follow the view keep every shape
    // readable, whatever the level does with the sun.
    let n = pbr_input.N;
    let key = max(dot(n, vec3<f32>(-0.42, 0.68, 0.60)), 0.0);
    let edge = pow(1.0 - clamp(dot(n, pbr_input.V), 0.0, 1.0), 3.0) * (0.35 + 0.65 * max(n.y, 0.0));
    var light = paint * key * surface.look.y * surface.rim.a + surface.rim.rgb * edge * surface.look.x;
    light += surface.under.rgb * max(-n.y, 0.0) * (paint + 0.09 * surface.look.x);
    light *= 1.0 - lamp;

    let phase = in.color.a;
    let beat = fract(view_bindings::globals.time * (0.24 + 0.5 * fract(phase * 7.31)) + phase * 13.7);
    let on = mix(1.0, 0.12 + 0.88 * step(0.42, beat), step(0.02, phase));
    light += in.color.rgb * lamp * on + pbr_input.material.emissive.rgb;
    light += vec3<f32>(6.0, 1.6, 0.4) * seam;
    pbr_input.material.emissive = vec4<f32>(light, 0.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // Air between the play plane and the piece, thickest along the ground.
    let depth = max(0.0, -in.world_position.z);
    let low = exp(-max(0.0, in.world_position.y - surface.look.z) * 0.16) * surface.look.w;
    let air = 1.0 - exp(-depth * surface.haze.a * (1.0 + low));
    out.color = vec4<f32>(mix(out.color.rgb, surface.haze.rgb, air * (1.0 - 0.4 * lamp)), 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
}
