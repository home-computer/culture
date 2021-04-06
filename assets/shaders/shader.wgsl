[[block]]
struct CamUniform{
    view_position: vec4<f32>;
    view_projection: mat4x4<f32>;
};

struct TransformInput {
    [[location(5)]] col_0: vec3<f32>;
    [[location(6)]] col_1: vec3<f32>;
    [[location(7)]] col_2: vec3<f32>;
    [[location(8)]] col_3: vec3<f32>;
};

[[group(0), binding(0)]]
var cam_uniform: CamUniform;

[[stage(vertex)]]
fn vs_main(
    [[builtin(vertex_index)]] v_index: u32,
    [[location(0)]] position: vec3<f32>,
    instance_tform: TransformInput,
) -> [[builtin(position)]] vec4<f32> {
     const model_matrix: mat4x4<f32> = mat4x4<f32>(
        instance_tform.col_0,
        instance_tform.col_1,
        instance_tform.col_2,
        instance_tform.col_3
    );
    // const tr_model_matrix: mat4x4<f32> = transpose(model_matrix);
    return cam_uniform.view_projection * model_matrix * vec4<f32>(position, 1.0);
}

[[stage(fragment)]]
fn fs_main() -> [[location(0)]] vec4<f32> {
    return vec4<f32>(1.0, 1.0, 1.0, 1.0);
}