
// -- UNIVERSAL STUFF

/// Vertex shader output and Fragment shader input
struct VertexOutput{
    [[builtin(position)]] proj_pos: vec4<f32>;
    [[location(0)]] world_pos: vec4<f32>;
    [[location(1)]] normal: vec3<f32>;
};

// -- -- BIND GROUP 0

[[block]]
struct CamUniform{
    view_position: vec4<f32>;
    view_projection: mat4x4<f32>;
};

[[group(0), binding(0)]]
var<uniform> cam_uniform: CamUniform;
// -- -- BIND GROUP 1

/// size (2 * 4) * 4  = 32 bytes
struct DirectionalLight{
    direction: vec4<f32>;
    color: vec4<f32>;
};

/// size (4 + 4 + 1 + 1 + 2) * 4 = 48 bytes
struct OmniLight{
    position: vec4<f32>;
    color: vec4<f32>;
    range: f32;
    radius: f32;
    padding: vec2<f32>;
};

/// size (4 + 4 + 4 + 1 + 1 + 1 + 1) * 4 = 64 bytes
struct SpotLight{
    position: vec4<f32>;
    direction: vec4<f32>;
    color: vec4<f32>;
    radius: f32;
    range: f32;
    umbra_angle: f32;
    penumbra_angle: f32;
};

[[block]]
struct DirectionalLightUniforms {
    count: u32;
    lights: array<DirectionalLight>;
};

[[block]]
struct OmniLightUniforms {
    count: u32;
    lights: array<OmniLight>;
};

[[block]]
struct SpotLightUniforms {
   count: u32;
   lights: array<SpotLight>;
};

[[group(1), binding(0)]]
var<storage, read> directional_lights: DirectionalLightUniforms;

[[group(1), binding(1)]]
var<storage, read> omni_lights: OmniLightUniforms;

[[group(1), binding(2)]]
var<storage, read> spot_lights: SpotLightUniforms;

// -- -- BIND GROUP 2

[[block]]
struct StdMaterial{
    base_color: vec4<f32>;
    flags: u32;
};

[[group(2), binding(0)]]
var<uniform> material: StdMaterial;

// -- VERTEX SHADER STUFF

struct TransformInput {
    [[location(5)]] col_0: vec4<f32>;
    [[location(6)]] col_1: vec4<f32>;
    [[location(7)]] col_2: vec4<f32>;
    [[location(8)]] col_3: vec4<f32>;
};


[[stage(vertex)]]
fn vs_main(
    [[builtin(vertex_index)]] v_index: u32,
    [[location(0)]] position: vec3<f32>,
    [[location(1)]] normal: vec3<f32>,
    instance_xform: TransformInput,
) -> VertexOutput {
     let world_xform = mat4x4<f32>(
        instance_xform.col_0,
        instance_xform.col_1,
        instance_xform.col_2,
        instance_xform.col_3
    );
    // let tr_model_matrix: mat4x4<f32> = transpose(world_xform);
    // let normal_xform_matrix: mat4x4<f32> = transpose(inverse(world_xform));
    
    // get the normal matrix by getting the transpose of the inverse/adjoint of model matrix
    // but since we don't need to
    // a) translate normals (they're directions)
    // b) scale normals (the're always unit length)
    // we can just use the top 3x3 matrix (ignoring the scaling by normalizing later)
    // since transposing a rotation matrix gives as it's inverse
    // transpose of the inverse is just two transposes operations 
    // ergo the original roatation matrix 
    let normal_xform = mat3x3<f32>(
        world_xform.x.xyz, 
        world_xform.y.xyz, 
        world_xform.z.xyz
    );
    
    var out: VertexOutput;

    // normalize before interpolation as well
    // or else interpolation of non-unit normals will
    // skew towards the longer vector
    out.normal = normalize(normal_xform * normal);

    out.world_pos = world_xform * vec4<f32>(position, 1.0);
    
    out.proj_pos =  cam_uniform.view_projection * out.world_pos;
    // out.proj_pos = vec4<f32>(out.proj_pos.xy, 0.0, out.proj_pos.w);
    return out;
}

// -- FRAGMENT SHADER STUFF

fn gooch_shading(in: VertexOutput) -> vec4<f32> {
    // interpolation can denormalize the normal vectors
    let normal = normalize(in.normal);
    let color = vec3<f32>(1.0, 0.5, 0.5); 
    let cool = vec3<f32>(0.0, 0.0, 0.55) + 0.25 * color; 
    let warm = vec3<f32>(0.3, 0.3, 0.55) + 0.25 * color; 

    let highlight = vec3<f32>(1.0, 1.0, 1.0); 

    let view_dir = vec3<f32>(0.0, 0.0, 1.0);
    let light = directional_lights.lights[0];
    let light_dir: vec3<f32> = light.direction.xyz;
    // let light_dir = vec3<f32>(0.0, 0.0, -1.0);
    
    let light_norm_dot: f32 = dot(normal, light_dir); 
    let t: f32 = light_norm_dot + 1.0 * 0.5;

    // compute reflection vector
    let r: vec3<f32> = ((2.0 * light_norm_dot) * normal) - light_dir;
    let s: f32 = clamp(100.0 * dot(r, view_dir) - 97.0, 0.0, 1.0);

    // linearly interpolate between warm and cool using t
    // linearly interpolate between highlight and clor using s
    return vec4<f32>((s * highlight) +  (1.0 - s) * ((t * warm) + ((1.0 - t)* cool )), 1.0);
}

fn shading(in: VertexOutput) -> vec4<f32> {
    
    let surface_color: vec3<f32> = material.base_color.rgb; 

    let ambeint = vec3<f32>(0.01, 0.01, 0.01);
    // let surface_color: vec3<f32> = vec3<f32>(1.0, 0.5, 0.5);
    // let cool: vec3<f32> = vec3<f32>(0.0, 0.0, 0.0);
    // let cool = vec3<f32>(0.0, 0.0, 0.55) + (0.25 * surface_color);
    // let warm: vec3<f32> = vec3<f32>(0.3, 0.3, 0.0) + (0.25 * surface_color); 
    // let warm: vec3<f32> = vec3<f32>(0.3) + (0.25 * surface_color); 
    // let highlight = vec3<f32>(2.0); 
    // let highlight: vec3<f32> = (vec3<f32>(1.0) + surface_color) * 0.5; 
    

    // this is a constant since camera is center of world
    let view_dir = vec3<f32>(0.0, 0.0, 1.0);
    // interpolation can denormalize the normal vectors
    let normal = normalize(in.normal);
    
    // set unlit color
    // var color: vec3<f32> = cool * 0.5; // start wit the unlit value (ambient)
    // var color: vec3<f32> = surface_color * 0.25;
    var color = ambeint * surface_color; 

    // directional light loop
    var ii: u32 = 0u;
    loop {
        if (ii == directional_lights.count) {
            break;
        }
        let light: DirectionalLight = directional_lights.lights[ii];
        let light_dir: vec3<f32> = light.direction.xyz;
        let light_norm_dot: f32 = dot(normal, light_dir);

        // clamp it to positive values
        let diffuse: f32 = max(0.0, light_norm_dot);

        let lit = surface_color;

       // // compute reflection vector
       // let r: vec3<f32> = reflect(normal, light_dir);
       // let s: f32 = clamp((100.0 * dot(r, view_dir)) - 97.0, 0.0, 1.0);

       // // linearly interpolate between highlight and clor using s
       // let lit: vec3<f32> = (s * highlight) + ((1.0 - s) * warm);

        // add light contribution
        color = color + (diffuse * light.color.rgb * lit);
        // color = vec3<f32>(1.0, 0.0, 0.0);
        continuing {
            ii = ii + 1u;
        }    
    }

    // omni light loop
    ii = 0u;
    loop {
        if (ii == omni_lights.count) {
            break;
        }
        let light: OmniLight = omni_lights.lights[ii];
        let to_light: vec3<f32> = light.position.xyz - in.world_pos.xyz;
        let distance_to_light: f32 = length(to_light);
        let light_dir = to_light / distance_to_light;
        let light_norm_dot: f32 = dot(normal, light_dir); 

        // clamp it to positive values
        let diffuse: f32 = max(0.0, light_norm_dot);

        let lit = surface_color;

      //// compute reflection vector
      //let r: vec3<f32> = reflect(normal, light_dir);
      //let s: f32 = clamp((100.0 * dot(r, view_dir)) - 97.0, 0.0, 1.0);

      //// linearly interpolate between highlight and clor using s
      //let lit: vec3<f32> = s * highlight + (1.0 - s) * warm;

        var light_color: vec3<f32> = light.color.rgb;

        // distance attenuation
        var attenuator: f32 = light.range / (2.0 * max(light.radius, distance_to_light));
        attenuator = attenuator * attenuator;

        // light cutoff
        var windowing: f32 = distance_to_light / light.range;
        windowing = windowing * windowing * windowing * windowing;
        windowing = 1.0 - windowing;
        windowing = max(0.0, windowing);
        windowing = windowing * windowing;
        attenuator = attenuator * windowing;

        light_color = light_color * attenuator;

        // add light contribution
        color = color + (diffuse * light_color * lit);
        // color = vec3<f32>(1.0, 0.0, 0.0);
        continuing {
            ii = ii + 1u;
        }    
    }

    // spot light loop
    ii = 0u;
    loop {
        if (ii == spot_lights.count) {
            break;
        }
        let light: SpotLight = spot_lights.lights[ii];
        let to_light: vec3<f32> = light.position.xyz - in.world_pos.xyz;
        let distance_to_light: f32 = length(to_light);
        let light_dir = to_light / distance_to_light;
        let light_norm_dot: f32 = dot(normal, light_dir); 

        // clamp it to positive values
        let diffuse: f32 = max(0.0, light_norm_dot);

        let lit = surface_color;

      //// compute reflection vector
      //let r: vec3<f32> = reflect(normal, light_dir);
      //let s: f32 = clamp((100.0 * dot(r, view_dir)) - 97.0, 0.0, 1.0);

      //// linearly interpolate between highlight and clor using s
      //let lit: vec3<f32> = s * highlight + (1.0 - s) * warm;

        var light_color: vec3<f32> = light.color.rgb;

        // FIXME: this attenuator's too bright
        // distance attenuation
        var attenuator: f32 = light.range / (2.0 * max(light.radius, distance_to_light));
        attenuator = attenuator * attenuator;

        // light cutoff
        var windowing: f32 = distance_to_light / light.range;
        windowing = windowing * windowing * windowing * windowing;
        windowing = 1.0 - windowing;
        windowing = max(0.0, windowing);
        windowing = windowing * windowing;
        attenuator = attenuator * windowing;

        // dir based attenuation

        // - - dot = |a| |b| cos 0
        // -- we just want the cos here and both a and b are unit length
        let cos_to_surface = dot(-light_dir, light.direction.xyz);

        let cos_umbra: f32 = cos(light.umbra_angle);
        let cos_penumbra: f32 = cos(light.penumbra_angle);
        // t is the directional attenuator
        var t: f32 = (cos_to_surface - cos_umbra) / (cos_penumbra - cos_umbra); 
        t = clamp(t, 0.0, 1.0);
        t = t * t;
        attenuator = attenuator * t;

        light_color = light_color * attenuator;

        // add light contribution
        color = color + (diffuse * light_color * lit);
        // color = vec3<f32>(1.0, 0.0, 0.0);
        continuing {
            ii = ii + 1u;
        }    
    }

    return vec4<f32>(color, material.base_color.a);
    // return vec4<f32>(in.proj_pos.z, in.proj_pos.z, in.proj_pos.z, 1.0);
}

[[stage(fragment)]]
fn fs_main_opaque(in: VertexOutput) -> [[location(0)]] vec4<f32> {
    return shading(in);
}

struct TransparentFragOutput{
    [[location(0)]] color: vec4<f32>;
    [[location(1)]] alpha: vec4<f32>;
};

fn wboit_w1(z: f32, IGNORE: f32) -> f32 {
    return clamp(
        10.0 / (0.00001 + pow(z / 5.0, 2.0) + pow(z / 200.0, 6.0)),
        0.01,
        3000.0
    );
}

fn wboit_w2(z: f32, IGNORE: f32) -> f32 {
    return clamp(
        10.0 / (0.00001 + pow(z / 10.0, 3.0) + pow(z / 200.0, 6.0)),
        0.01,
        3000.0
    );
}

fn wboit_w3(z: f32, IGNORE: f32) -> f32 {
    return clamp(
        0.03 / (0.00001 + pow(z / 200.0, 6.0)),
        0.01,
        3000.0
    );
}

// hopeless
fn wboit_w4(z: f32, IGNORE: f32) -> f32 {
    return max(
        pow(10.0, -2.0),
        3000.0 * pow(1.0 - z, 3.0)
    );
}

fn wboit_w5(z: f32, a: f32) -> f32 {
    let a = min(a, 1.0) * 8.0 + 0.01;
    let a = a * a * a;
    let b = z * 0.95 + 1.0;
    let b = b * b * b;
    return clamp(a * b * 100000000.0, 0.02, 300.0);
}

fn wboit_w6(z: f32, a: f32) -> f32 {
    let a = min(a * 10.0, 1.0) + 0.01;
    let a = a * a * a;
    let b = 1.0 - z * 1.0;
    let b = b * b * b;
    return clamp(a * b * 9000000.0, 0.02, 300.0);
}

fn wboit_w7(z: f32, IGNORE: f32) -> f32 {
    let a = 1.0 - z; 
    let a = a * a;
    return max(0.01, 3000000.0 * a);
}

fn wboit_w8(z: f32, a: f32) -> f32 {
   return pow(a + 0.01, 4.0) + max(0.01, min(3.0 * 1000., 100.0 / (0.00001 + pow(abs(z) / 10.0, 3.0) + pow(abs(z) / 200.0, 6.0))));  
}

fn wboit_w9(z: f32, a: f32) -> f32 {
    let a = min(a * 10.0, 1.0) + 0.01;
    let a = a * a * a;
    // let b = 1.0 - (z * 2000.0);
    let b = z;
    let b = b * b;
    return clamp(a * b * 9000000.0, 0.02, 300.0);
}


[[stage(fragment)]]
fn fs_main_transparent(in: VertexOutput) ->  TransparentFragOutput {
    var out: TransparentFragOutput;
    out.color = shading(in);
    out.color.a = 0.75;
    // premultiply alpha
    out.color = vec4<f32>(out.color.rgb * out.color.a, out.color.a);
    // we're using reverse z
    let w = wboit_w7(1.0 + in.proj_pos.z, out.color.a);

//    let z = in.proj_pos.z;
//    let w = max(min(max(max(out.color.r, out.color.g), out.color.b) * out.color.a, 1.0), out.color.a) *
//            clamp(0.03 / (0.00005 + pow(z / 200.0, 4.0)), 0.02, 3000.0);

    out.color = out.color * w; 
    out.alpha = vec4<f32>(out.color.a);
    return out;
}

// BIND GROUP - WBOIT RESOLVE BIND

[[group(0), binding(0)]]
var wboit_accum: texture_multisampled_2d<f32>;

[[group(0), binding(1)]]
var wboit_revealage: texture_multisampled_2d<f32>;

let big_triangle: array<vec2<f32>, 3> = array<vec2<f32>, 3>(
    vec2<f32>(0.0, 7.0),
    vec2<f32>(-7.0, -1.0),
    vec2<f32>(7.0, -1.0)
);

[[stage(vertex)]]
fn vs_wboit_resolve([[builtin(vertex_index)]] in_vertex_index: u32) -> [[builtin(position)]] vec4<f32> {
    var pos: vec2<f32>;
    // FIXME: please
    if (in_vertex_index == 0u){
        pos = big_triangle[0u];
    } elseif (in_vertex_index == 1u){
        pos = big_triangle[1u];
    } else { 
        pos = big_triangle[2u];
    }
    return vec4<f32>(pos, 1.0, 1.0);
}

// TODO: discard if alpha is greater than one
[[stage(fragment)]]
fn fs_wboit_resolve(
    [[builtin(position)]] coord: vec4<f32>, 
) -> [[location(0)]] vec4<f32> {
    let r = textureLoad(wboit_revealage, vec2<i32>(coord.xy), 0).x; 
    if (r >= 1.0){
        discard;
    }
    var accum = textureLoad(wboit_accum, vec2<i32>(coord.xy), 0); 
    if (isInf(max(max(abs(accum.r), abs(accum.g)), abs(accum.b)))){
        accum = vec4<f32>(accum.a);
    }
    return vec4<f32>(accum.rgb / clamp(accum.a, 0.00001, 50000.0), 1.0 - r);
    // return vec4<f32>(1.0, 1.0, 1.0, 1.0);
}

