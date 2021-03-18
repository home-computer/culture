[[block]]
struct CamUniform{
    view_position: vec4<f32>;
    view_projection: mat4x4<f32>;
};

[[group(0), binding(0)]]
var cam_uniform: CamUniform;

[[stage(vertex)]]
fn vs_main(
    [[builtin(vertex_index)]] v_index: u32,
    [[location(0)]] position: vec3<f32>,
) -> [[builtin(position)]] vec4<f32> {
    return cam_uniform.view_projection * vec4<f32>(position, 1.0);
}

[[stage(fragment)]]
fn fs_main() -> [[location(0)]] vec4<f32> {
    return vec4<f32>(1.0, 1.0, 1.0, 1.0);
}