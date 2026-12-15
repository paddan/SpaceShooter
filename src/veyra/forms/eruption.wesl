import bevy_pbr::render::forward_io::VertexOutput;
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> time: f32;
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
    let y = (1.-in.uv.y)*1.18;
    let x = in.world_position.x;
    let p = vec2<f32>(x*2.7,y*4.-time*5.);
    let swirl = clouds(p*0.53);
    let heat = clouds(p+vec2<f32>(swirl*2.2,0.));
    let edge = abs(in.uv.x*2.-1.);
    let height = y + edge*edge*0.09 + (0.5-heat)*0.46;
    let plume = 1.-smoothstep(0.91,1.06,height);
    let core = 0.86-y*0.52-edge*edge*0.25 + 1.65*(heat-0.5);
    let red = mix(vec3<f32>(0.51,0.009,0.002),vec3<f32>(3.6,0.26,0.008),smoothstep(0.05,0.55,core));
    let color = mix(red,vec3<f32>(6.,2.8,0.36),smoothstep(0.52,0.93,core));
    return vec4<f32>(color,plume*(1.-smoothstep(0.91,1.,edge)));
}
