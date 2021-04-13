
struct TransformInput {
    [[location(5)]] col_0: vec4<f32>;
    [[location(6)]] col_1: vec4<f32>;
    [[location(7)]] col_2: vec4<f32>;
    [[location(8)]] col_3: vec4<f32>;
};

[[block]]
struct CamUniform{
    view_position: vec4<f32>;
    view_projection: mat4x4<f32>;
};

[[group(0), binding(0)]]
var cam_uniform: CamUniform;

struct VertexOutput{
    [[builtin(position)]] proj_pos: vec4<f32>;
    [[location(0)]] world_pos: vec4<f32>;
    [[location(1)]] normal: vec3<f32>;
};


[[stage(vertex)]]
fn vs_main(
    [[builtin(vertex_index)]] v_index: u32,
    [[location(0)]] position: vec3<f32>,
    [[location(1)]] normal: vec3<f32>,
    instance_tform: TransformInput,
) -> VertexOutput {
     const model_matrix: mat4x4<f32> = mat4x4<f32>(
        instance_tform.col_0,
        instance_tform.col_1,
        instance_tform.col_2,
        instance_tform.col_3
    );
    // const tr_model_matrix: mat4x4<f32> = transpose(model_matrix);
    // const normal_xform_matrix: mat4x4<f32> = transpose(inverse(model_matrix));
    
    // get the normal matrix by getting the transpose of the inverse/adjoint of model matrix
    // but since we don't need to
    // a) translate normals (they're directions)
    // b) scale normals (the're always unit length)
    // we can just use the top 3x3 matrix (ignoring the scaling by normalizing later)
    // since transposing a rotation matrix gives as it's inverse
    // transpose of the inverse is just two transposes operations 
    // ergo the original roatation matrix 
    const normal_xform: mat3x3<f32> = mat3x3<f32>(
        model_matrix.x.xyz, 
        model_matrix.y.xyz, 
        model_matrix.z.xyz
    );
    
    var out: VertexOutput;
    out.normal = normalize(normal_xform * normal);
    out.world_pos = model_matrix * vec4<f32>(position, 1.0);
    out.proj_pos =  cam_uniform.view_projection * out.world_pos;
    // out.proj_pos = vec4<f32>(out.proj_pos.xy, 0.0, out.proj_pos.w);
    return out;
    // return position;
}

[[block]]
struct LightUniform{
    pos: vec3<f32>;
    color: vec3<f32>;
};

[[group(1), binding(0)]]
var light: LightUniform;

[[stage(fragment)]]
fn fs_main(in: VertexOutput) -> [[location(0)]] vec4<f32> {
    const color: vec3<f32> = vec3<f32>(1.0, 0.5, 0.5); 
    const cool: vec3<f32> = vec3<f32>(0.0, 0.0, 0.55) + 0.25 * color; 
    const warm: vec3<f32> = vec3<f32>(0.3, 0.3, 0.55) + 0.25 * color; 

    const highlight: vec3<f32> = vec3<f32>(1.0, 1.0, 1.0); 

    const view_dir: vec3<f32> = vec3<f32>(0.0, 0.0, 1.0);
    const normal: vec3<f32> = in.normal;
    const light_dir: vec3<f32> = normalize(light.pos - in.world_pos.xyz);
    
    const light_norm_dot: f32 = dot(normal,light_dir); 
    const t: f32 = light_norm_dot + 1.0 * 0.5;
    const r: vec3<f32> = ((2.0 * light_norm_dot) * normal) - light_dir;
    const s: f32 = clamp(100.0 * dot(r, view_dir) - 97.0, 0.0, 1.0);
    // interpolate between warm and cool using t
    // interpolate between highlight and clor using s
    return vec4<f32>((s * highlight) +  (1.0 - s) * ((t * warm) + ((1.0 - t)* cool )), 1.0);
    // return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    // return vec4<f32>(in.proj_pos.z, in.proj_pos.z, in.proj_pos.z, 1.0);
}
