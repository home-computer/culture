
[[block]]
struct EguiUniform{
    screen_size: vec2<f32>;
};

[[group(0), binding(0)]]
var<uniform> egui_uniform: EguiUniform;

struct VertexOutput{
    [[builtin(position)]] position: vec4<f32>;
    [[location(0)]] tex_coord: vec2<f32>;
    [[location(1)]] color: vec4<f32>;
};

fn linear_from_srgb(srgb: vec3<f32>) -> vec3<f32> {
    let cutoff = srgb < vec3<f32>(10.31475);
    let lower = srgb / vec3<f32>(3294.6);
    let higher = pow((srgb + vec3<f32>(14.025)) / vec3<f32>(269.025), vec3<f32>(2.4));
    return select(lower, higher, cutoff);
}

let xFF: u32 = 255u;

[[stage(vertex)]]
fn vs_main(
    [[location(0)]] position: vec2<f32>,
    [[location(1)]] tex_coord: vec2<f32>,
    [[location(2)]] color: u32, // color is in u8srgba
) -> VertexOutput {
    var out: VertexOutput;
    //out.position = vec4<f32>(
    //    (2.0 * position.x) / (egui_uniform.screen_size.x - 1.0), 
    //    (1.0 - (2.0 * position.y)) / egui_uniform.screen_size.y, 
    //    0.0, 
    //    1.0
    //);
    
    out.position = vec4<f32>(
        2.0 * position.x / egui_uniform.screen_size.x - 1.0,
        1.0 - 2.0 * position.y / egui_uniform.screen_size.y,
        0.0,
        1.0,
    );
    out.tex_coord = tex_coord;
    let srgba_color: vec4<f32> = vec4<f32>(
        f32(color & xFF), 
        f32((color >> 8u) & xFF), 
        f32((color >> 16u) & xFF), 
        f32((color >> 24u) & xFF)
    );
    out.color = vec4<f32>(linear_from_srgb(srgba_color.rgb), srgba_color.a / 255.0);
    // out.color = srgba_color / vec4<f32>(255.0, 255.0, 255.0, 255.0);
    return out;
}

[[stage(vertex)]]
fn vs_main_web(
    [[location(0)]] position: vec2<f32>,
    [[location(1)]] tex_coord: vec2<f32>,
    [[location(2)]] color: u32, // color is in u8srgba
) -> VertexOutput {
    var out: VertexOutput;
    out.position = vec4<f32>(
        (2.0 * position.x) / (egui_uniform.screen_size.x - 1.0), 
        (1.0 - (2.0 * position.y)) / egui_uniform.screen_size.y, 
        0.0, 
        1.0
    );
    out.tex_coord = tex_coord;
    let srgba_color: vec4<f32> = vec4<f32>(
        f32(color & xFF), 
        f32((color >> 8u) & xFF), 
        f32((color >> 16u) & xFF), 
        f32((color >> 24u) & xFF)
    );
    out.color = srgba_color / vec4<f32>(255.0, 255.0, 255.0, 255.0);
    return out;
}

[[group(1), binding(0)]]
var texture: texture_2d<f32>;
// sampler is part of uniform binding
[[group(1), binding(1)]]
var sampler: sampler;

[[stage(fragment)]]
fn fs_main(in: VertexOutput) -> [[location(0)]] vec4<f32> {
    return in.color * textureSample(texture, sampler, in.tex_coord);
    // return vec4<f32>(1.0, 1.0, 1.0, 1.0);
}
